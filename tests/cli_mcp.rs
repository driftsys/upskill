//! ATDD tests for MCP server config-write install via `upskill add`.
//!
//! Drives the full install pipeline with `claude` absent from PATH so the
//! config-write fallback runs deterministically into the test's tempdir
//! (never the developer's real home or the worktree root).
//!
//! Covered scenario: a bundle declares a local (stdio) MCP server; with
//! `claude` absent, upskill falls back to writing `.mcp.json` and records
//! the server in `.upskill-lock.json`.

mod common;

use std::fs;
use std::path::Path;

/// Minimal SKILL.md for a skill named `drawio-diagrams`.
const DRAWIO_SKILL_MD: &str = "\
---
schema: 1
name: drawio-diagrams
description: Create diagrams with Draw.io
---

# Draw.io diagrams

Use diagrams to communicate architecture.
";

/// Bundle that declares `drawio-diagrams` and a local MCP server.
const DRAWIO_BUNDLE_YAML: &str = "\
schema: 1
name: drawio
description: Draw.io bundle with MCP server

items:
  skills:
    - drawio-diagrams

mcps:
  drawio:
    local:
      command: npx
      args:
        - \"-y\"
        - drawio-mcp-server
      env:
        DRAWIO_TOKEN: \"${DRAWIO_TOKEN}\"
    requires-env:
      - DRAWIO_TOKEN
";

/// Build a minimal SSOT registry in `root`:
/// - `drawio-diagrams/SKILL.md` — a single skill so `items.skills` resolves.
/// - `bundles/drawio.bundle.yaml` — declares the skill and an MCP server.
fn stage_mcp_registry(root: &Path) {
    let skill_dir = root.join("drawio-diagrams");
    fs::create_dir_all(&skill_dir).unwrap();
    fs::write(skill_dir.join("SKILL.md"), DRAWIO_SKILL_MD).unwrap();

    let bundles_dir = root.join("bundles");
    fs::create_dir_all(&bundles_dir).unwrap();
    fs::write(bundles_dir.join("drawio.bundle.yaml"), DRAWIO_BUNDLE_YAML).unwrap();
}

/// Return a PATH value containing only an empty temp `bin/` directory so
/// that `claude` is not found (config-write fallback triggers) while
/// `upskill` itself — resolved by absolute path via `cargo_bin` — still
/// runs.
fn empty_bin_path(tmp: &Path) -> String {
    let bin = tmp.join("empty-bin");
    fs::create_dir_all(&bin).unwrap();
    bin.to_str().unwrap().to_string()
}

#[test]
fn add_bundle_with_mcp_writes_claude_mcp_json() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home");
    fs::create_dir_all(&home).unwrap();

    let registry = tmp.path().join("registry");
    let project = tmp.path().join("project");
    stage_mcp_registry(&registry);
    fs::create_dir_all(&project).unwrap();
    // Mark project as a git repo so upskill selects project scope.
    fs::create_dir_all(project.join(".git")).unwrap();

    let bundle_path = registry.join("bundles/drawio.bundle.yaml");
    let path_val = empty_bin_path(tmp.path());

    common::upskill_cmd(&home)
        .current_dir(&project)
        .env("PATH", &path_val)
        .args(["add", bundle_path.to_str().unwrap()])
        .assert()
        .success();

    // .mcp.json must exist in the project dir (config-write fallback ran).
    let mcp_json_path = project.join(".mcp.json");
    assert!(
        mcp_json_path.exists(),
        ".mcp.json must be written by the config-write fallback"
    );

    let raw = fs::read_to_string(&mcp_json_path).unwrap();

    // Server name is present.
    assert!(
        raw.contains("\"drawio\""),
        ".mcp.json must contain the server name 'drawio': {raw}"
    );

    // Command is present.
    assert!(
        raw.contains("npx"),
        ".mcp.json must contain the command 'npx': {raw}"
    );

    // Secret reference is preserved verbatim — upskill must NOT expand it.
    assert!(
        raw.contains("${DRAWIO_TOKEN}"),
        ".mcp.json must carry the literal `${{DRAWIO_TOKEN}}` reference verbatim \
         (secret custody stays with the user's environment): {raw}"
    );

    // Lockfile records the MCP entry.
    let lock_path = project.join(".upskill-lock.json");
    assert!(lock_path.exists(), ".upskill-lock.json must exist");
    let lock_raw = fs::read_to_string(&lock_path).unwrap();
    assert!(
        lock_raw.contains("\"mcps\""),
        "lockfile must have a 'mcps' array: {lock_raw}"
    );
    assert!(
        lock_raw.contains("\"drawio\""),
        "lockfile must record the 'drawio' MCP server: {lock_raw}"
    );
}

#[test]
fn add_bundle_with_mcp_is_deterministic_second_run() {
    // Running the same add twice must not accumulate duplicate entries
    // in .mcp.json or .upskill-lock.json (idempotency check).
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home");
    fs::create_dir_all(&home).unwrap();

    let registry = tmp.path().join("registry");
    let project = tmp.path().join("project");
    stage_mcp_registry(&registry);
    fs::create_dir_all(&project).unwrap();
    fs::create_dir_all(project.join(".git")).unwrap();

    let bundle_path = registry.join("bundles/drawio.bundle.yaml");
    let path_val = empty_bin_path(tmp.path());

    for _ in 0..2 {
        common::upskill_cmd(&home)
            .current_dir(&project)
            .env("PATH", &path_val)
            .args(["add", bundle_path.to_str().unwrap()])
            .assert()
            .success();
    }

    // Claude's `.mcp.json` holds exactly the one server (one file per target).
    let raw = fs::read_to_string(project.join(".mcp.json")).unwrap();
    let doc: serde_json::Value = serde_json::from_str(&raw).unwrap();
    let servers = doc["mcpServers"].as_object().expect("mcpServers object");
    assert_eq!(
        servers.len(),
        1,
        "second add must not duplicate the server entry; got {servers:?}"
    );

    // The lockfile records one entry per MCP target (claude, copilot, vscode,
    // opencode) — a single server fans out to four. The second run upserts by
    // (name, client) and must NOT accumulate duplicates beyond those four.
    let lock_raw = fs::read_to_string(project.join(".upskill-lock.json")).unwrap();
    let lock: serde_json::Value = serde_json::from_str(&lock_raw).unwrap();
    let mcps = lock["mcps"].as_array().expect("mcps array");
    assert_eq!(
        mcps.len(),
        4,
        "second add must not duplicate beyond one entry per target; got {mcps:?}"
    );
}

/// `remove` keeps the MCP records of a bundle: MCP removal is explicit,
/// through `remove-mcp` (issue #669 documents this in the `remove` section).
#[test]
fn remove_keeps_the_mcp_record_of_a_bundle() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home");
    fs::create_dir_all(&home).unwrap();
    let registry = tmp.path().join("registry");
    let project = tmp.path().join("project");
    stage_mcp_registry(&registry);
    fs::create_dir_all(project.join(".git")).unwrap();
    let bundle_path = registry.join("bundles/drawio.bundle.yaml");
    let path_val = empty_bin_path(tmp.path());
    common::upskill_cmd(&home)
        .current_dir(&project)
        .env("PATH", &path_val)
        .args(["add", bundle_path.to_str().unwrap()])
        .assert()
        .success();

    common::upskill_cmd(&home)
        .current_dir(&project)
        .env("PATH", &path_val)
        .args(["remove", "drawio-diagrams"])
        .assert()
        .success();

    let lock: serde_json::Value =
        serde_json::from_slice(&fs::read(project.join(".upskill-lock.json")).unwrap()).unwrap();
    assert!(
        lock["items"].as_array().is_none_or(|i| i.is_empty()),
        "{lock}"
    );
    assert_eq!(lock["mcps"][0]["name"], "drawio", "{lock}");
    assert!(
        fs::read_to_string(project.join(".mcp.json"))
            .unwrap()
            .contains("\"drawio\""),
        "the server stays configured"
    );
}

/// Stage the scenario of issue #675 in `project`: server `drawio` recorded
/// for bundle `old` (vscode) and bundle `new` (claude); only `new` is
/// installed. Both client configurations name the server. A fake `claude`
/// on the returned PATH logs its arguments to `<bin>/claude-log.txt`.
fn stage_two_bundle_mcp(tmp: &Path, project: &Path) -> (String, std::path::PathBuf) {
    fs::create_dir_all(project.join(".git")).unwrap();
    let lock = serde_json::json!({
        "schema": 3,
        "items": [],
        "bundles": [{ "name": "new", "source": "local:/r", "items": [] }],
        "mcps": [
            { "name": "drawio", "client": "claude", "bundle": "new",
              "status": "installed" },
            { "name": "drawio", "client": "vscode", "bundle": "old",
              "status": "installed" }
        ]
    });
    fs::write(
        project.join(".upskill-lock.json"),
        serde_json::to_string_pretty(&lock).unwrap(),
    )
    .unwrap();
    fs::create_dir_all(project.join(".vscode")).unwrap();
    fs::write(
        project.join(".vscode/mcp.json"),
        r#"{"servers":{"drawio":{"command":"npx"}}}"#,
    )
    .unwrap();
    fs::write(
        project.join(".mcp.json"),
        r#"{"mcpServers":{"drawio":{"command":"npx"}}}"#,
    )
    .unwrap();

    let bin = tmp.join("bin");
    fs::create_dir_all(&bin).unwrap();
    let log = bin.join("claude-log.txt");
    let script = bin.join("claude");
    fs::write(
        &script,
        format!("#!/bin/sh\necho \"$*\" >> '{}'\nexit 0\n", log.display()),
    )
    .unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).unwrap();
    }
    (bin.to_str().unwrap().to_string(), log)
}

fn read_lock(project: &Path) -> serde_json::Value {
    serde_json::from_slice(&fs::read(project.join(".upskill-lock.json")).unwrap()).unwrap()
}

/// Issue #675: `remove-mcp <name> --bundle <bundle>` removes only the records
/// of that bundle and runs the removal only for their clients.
#[cfg(unix)]
#[test]
fn remove_mcp_with_bundle_removes_only_the_records_of_that_bundle() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home");
    fs::create_dir_all(&home).unwrap();
    let project = tmp.path().join("project");
    let (path_val, log) = stage_two_bundle_mcp(tmp.path(), &project);

    common::upskill_cmd(&home)
        .current_dir(&project)
        .env("PATH", &path_val)
        .args(["remove-mcp", "drawio", "--bundle", "old", "--project"])
        .assert()
        .success();

    let lock = read_lock(&project);
    let mcps = lock["mcps"].as_array().expect("mcps array");
    assert_eq!(mcps.len(), 1, "{lock}");
    assert_eq!(mcps[0]["client"], "claude", "{lock}");
    assert_eq!(mcps[0]["bundle"], "new", "{lock}");
    let vscode = fs::read_to_string(project.join(".vscode/mcp.json")).unwrap();
    assert!(!vscode.contains("drawio"), "{vscode}");
    let claude_log = fs::read_to_string(&log).unwrap_or_default();
    assert!(
        !claude_log.contains("mcp remove"),
        "the claude registration of `new` must stay: {claude_log}"
    );
    let claude = fs::read_to_string(project.join(".mcp.json")).unwrap();
    assert!(claude.contains("drawio"), "{claude}");
}

#[cfg(unix)]
#[test]
fn remove_mcp_with_a_bundle_that_has_no_record_of_the_server_fails() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home");
    fs::create_dir_all(&home).unwrap();
    let project = tmp.path().join("project");
    let (path_val, log) = stage_two_bundle_mcp(tmp.path(), &project);
    let before = fs::read(project.join(".upskill-lock.json")).unwrap();

    let assert = common::upskill_cmd(&home)
        .current_dir(&project)
        .env("PATH", &path_val)
        .args(["remove-mcp", "drawio", "--bundle", "other", "--project"])
        .assert()
        .code(1);
    let stderr = String::from_utf8_lossy(&assert.get_output().stderr).to_string();
    assert!(
        stderr.contains("'drawio'") && stderr.contains("'other'"),
        "{stderr}"
    );

    assert_eq!(
        fs::read(project.join(".upskill-lock.json")).unwrap(),
        before
    );
    assert!(
        fs::read_to_string(project.join(".vscode/mcp.json"))
            .unwrap()
            .contains("drawio")
    );
    assert!(fs::read_to_string(&log).unwrap_or_default().is_empty());
}
