//! ATDD tests for consumer-side client filtering (issue #238, ADR-0012).
//!
//! A consumer restricts which clients an install targets, either
//! per-invocation (`--claude` / `--copilot` / `--vscode` / `--opencode`) or
//! persistently via `clients` in config. No selection preserves the default
//! (emit for all clients). Precedence: flag > project config > global config
//! > default (all).

mod common;

use predicates::prelude::*;
use std::fs;
use std::path::Path;

/// Stage a one-skill SSOT registry at `root` so `upskill add <root>` installs
/// a single skill named `skill`.
fn stage_skill_registry(root: &Path, skill: &str) {
    let dir = root.join(skill);
    fs::create_dir_all(&dir).unwrap();
    fs::write(
        dir.join("SKILL.md"),
        format!(
            "---\nschema: 1\nname: {skill}\n\
             description: Test skill exercising consumer-side client filtering.\n---\n\n\
             # {skill}\n\nBody.\n"
        ),
    )
    .unwrap();
}

/// A project dir marked as a git repo so upskill selects project scope.
fn stage_project(root: &Path) -> std::path::PathBuf {
    let project = root.join("project");
    fs::create_dir_all(project.join(".git")).unwrap();
    project
}

fn skill_claude(project: &Path, skill: &str) -> std::path::PathBuf {
    project.join(format!(".claude/skills/{skill}/SKILL.md"))
}
fn skill_copilot(project: &Path, skill: &str) -> std::path::PathBuf {
    project.join(format!(".github/skills/{skill}/SKILL.md"))
}
fn skill_opencode(project: &Path, skill: &str) -> std::path::PathBuf {
    project.join(format!(".agents/skills/{skill}/SKILL.md"))
}

/// AC: with no selection, `add` still emits for all clients (default
/// unchanged) — regression guard.
#[test]
fn default_add_writes_all_three_client_trees() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home");
    fs::create_dir_all(&home).unwrap();
    let registry = tmp.path().join("registry");
    stage_skill_registry(&registry, "code-review");
    let project = stage_project(tmp.path());

    common::upskill_cmd(&home)
        .current_dir(&project)
        .args(["add", registry.to_str().unwrap()])
        .assert()
        .success();

    assert!(skill_claude(&project, "code-review").exists());
    assert!(skill_copilot(&project, "code-review").exists());
    assert!(skill_opencode(&project, "code-review").exists());
}

/// AC: `add --claude` writes only `.claude/**` and no `.github/**` /
/// `.agents/**`.
#[test]
fn claude_flag_writes_only_claude_tree() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home");
    fs::create_dir_all(&home).unwrap();
    let registry = tmp.path().join("registry");
    stage_skill_registry(&registry, "code-review");
    let project = stage_project(tmp.path());

    common::upskill_cmd(&home)
        .current_dir(&project)
        .args(["add", registry.to_str().unwrap(), "--claude"])
        .assert()
        .success();

    assert!(skill_claude(&project, "code-review").exists());
    assert!(!skill_copilot(&project, "code-review").exists());
    assert!(!skill_opencode(&project, "code-review").exists());
}

/// AC: `--copilot --vscode` writes the shared `.github/**` generation once
/// (VS Code reads Copilot's tree) and nothing under `.claude/**` /
/// `.agents/**`.
#[test]
fn copilot_and_vscode_share_github_tree() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home");
    fs::create_dir_all(&home).unwrap();
    let registry = tmp.path().join("registry");
    stage_skill_registry(&registry, "code-review");
    let project = stage_project(tmp.path());

    common::upskill_cmd(&home)
        .current_dir(&project)
        .args(["add", registry.to_str().unwrap(), "--copilot", "--vscode"])
        .assert()
        .success();

    assert!(skill_copilot(&project, "code-review").exists());
    assert!(!skill_claude(&project, "code-review").exists());
    assert!(!skill_opencode(&project, "code-review").exists());
}

/// AC: a persistent project `clients` config restricts an `add` without
/// flags.
#[test]
fn project_config_clients_restricts_without_flags() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home");
    fs::create_dir_all(&home).unwrap();
    let registry = tmp.path().join("registry");
    stage_skill_registry(&registry, "code-review");
    let project = stage_project(tmp.path());
    fs::write(project.join("upskill.toml"), "clients = [\"claude\"]\n").unwrap();

    common::upskill_cmd(&home)
        .current_dir(&project)
        .args(["add", registry.to_str().unwrap()])
        .assert()
        .success();

    assert!(skill_claude(&project, "code-review").exists());
    assert!(!skill_copilot(&project, "code-review").exists());
    assert!(!skill_opencode(&project, "code-review").exists());
}

/// AC: a per-invocation flag overrides the persistent config selection.
#[test]
fn invocation_flag_overrides_config() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home");
    fs::create_dir_all(&home).unwrap();
    let registry = tmp.path().join("registry");
    stage_skill_registry(&registry, "code-review");
    let project = stage_project(tmp.path());
    fs::write(project.join("upskill.toml"), "clients = [\"claude\"]\n").unwrap();

    // Config says claude-only, but the flag selects opencode only.
    common::upskill_cmd(&home)
        .current_dir(&project)
        .args(["add", registry.to_str().unwrap(), "--opencode"])
        .assert()
        .success();

    assert!(skill_opencode(&project, "code-review").exists());
    assert!(!skill_claude(&project, "code-review").exists());
    assert!(!skill_copilot(&project, "code-review").exists());
}

/// AC: precedence is project > global — a project `clients:` wins over a
/// broader global `clients:`.
#[test]
fn project_config_overrides_global_config() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home");
    fs::create_dir_all(home.join(".config/upskill")).unwrap();
    // Global selects all three; project narrows to claude.
    fs::write(
        home.join(".config/upskill/config.toml"),
        "clients = [\"claude\", \"copilot\", \"opencode\"]\n",
    )
    .unwrap();
    let registry = tmp.path().join("registry");
    stage_skill_registry(&registry, "code-review");
    let project = stage_project(tmp.path());
    fs::write(project.join("upskill.toml"), "clients = [\"claude\"]\n").unwrap();

    common::upskill_cmd(&home)
        .current_dir(&project)
        .args(["add", registry.to_str().unwrap()])
        .assert()
        .success();

    assert!(skill_claude(&project, "code-review").exists());
    assert!(!skill_copilot(&project, "code-review").exists());
    assert!(!skill_opencode(&project, "code-review").exists());
}

/// AC: `doctor` does not report unselected-client outputs as missing after a
/// narrowed install.
#[test]
fn doctor_clean_after_narrowed_install() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home");
    fs::create_dir_all(&home).unwrap();
    let registry = tmp.path().join("registry");
    stage_skill_registry(&registry, "code-review");
    let project = stage_project(tmp.path());

    common::upskill_cmd(&home)
        .current_dir(&project)
        .args(["add", registry.to_str().unwrap(), "--claude"])
        .assert()
        .success();

    // doctor must exit 0 — the unwritten .github/** and .agents/** outputs
    // are a deliberate selection, not drift.
    common::upskill_cmd(&home)
        .current_dir(&project)
        .args(["doctor"])
        .assert()
        .success();
}

// ---------------------------------------------------------------------------
// MCP fan-out respects the selection (ADR-0010 targets ∩ ADR-0012 selection)
// ---------------------------------------------------------------------------

const DRAWIO_SKILL_MD: &str = "\
---
schema: 1
name: drawio-diagrams
description: Create diagrams with Draw.io
---

# Draw.io diagrams

Use diagrams to communicate architecture.
";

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
";

/// AC: an item whose selection excludes a client is not MCP-configured for
/// it — `add --claude` records exactly one MCP entry (claude), not four.
#[test]
fn mcp_fanout_respects_selection() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home");
    fs::create_dir_all(&home).unwrap();

    let registry = tmp.path().join("registry");
    let skill_dir = registry.join("drawio-diagrams");
    fs::create_dir_all(&skill_dir).unwrap();
    fs::write(skill_dir.join("SKILL.md"), DRAWIO_SKILL_MD).unwrap();
    let bundles_dir = registry.join("bundles");
    fs::create_dir_all(&bundles_dir).unwrap();
    fs::write(bundles_dir.join("drawio.bundle.yaml"), DRAWIO_BUNDLE_YAML).unwrap();

    let project = stage_project(tmp.path());
    // Force the config-write fallback: no client CLI on PATH.
    let empty_bin = tmp.path().join("empty-bin");
    fs::create_dir_all(&empty_bin).unwrap();

    let bundle_path = bundles_dir.join("drawio.bundle.yaml");
    common::upskill_cmd(&home)
        .current_dir(&project)
        .env("PATH", empty_bin.to_str().unwrap())
        .args(["add", bundle_path.to_str().unwrap(), "--claude"])
        .assert()
        .success();

    let lock_raw = fs::read_to_string(project.join(".upskill-lock.json")).unwrap();
    let lock: serde_json::Value = serde_json::from_str(&lock_raw).unwrap();
    let mcps = lock["mcps"].as_array().expect("mcps array");
    assert_eq!(
        mcps.len(),
        1,
        "--claude must configure only the claude MCP target; got {mcps:?}"
    );
    assert_eq!(mcps[0]["client"], "claude");
}

/// Finding 1 regression: a bare `update` (no flags, no config) must NOT
/// re-expand a flag-narrowed install, nor overwrite the recorded `clients`.
#[test]
fn update_preserves_narrowed_selection() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home");
    fs::create_dir_all(&home).unwrap();
    let registry = tmp.path().join("registry");
    stage_skill_registry(&registry, "code-review");
    let project = stage_project(tmp.path());

    common::upskill_cmd(&home)
        .current_dir(&project)
        .args(["add", registry.to_str().unwrap(), "--claude"])
        .assert()
        .success();
    assert!(skill_claude(&project, "code-review").exists());
    assert!(!skill_copilot(&project, "code-review").exists());

    // Bare update — must stay claude-only.
    common::upskill_cmd(&home)
        .current_dir(&project)
        .args(["update", "--yes"])
        .assert()
        .success();

    assert!(skill_claude(&project, "code-review").exists());
    assert!(
        !skill_copilot(&project, "code-review").exists(),
        "bare update must not re-expand a --claude install to Copilot"
    );
    assert!(!skill_opencode(&project, "code-review").exists());

    // The lockfile record must still be claude-only.
    let lock: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(project.join(".upskill-lock.json")).unwrap())
            .unwrap();
    let item = &lock["items"][0];
    assert_eq!(
        item["clients"],
        serde_json::json!(["claude"]),
        "update must preserve the recorded clients selection; got {}",
        item["clients"]
    );
}

/// Finding 2 regression: a `--global` install must ignore the current
/// directory's project `clients:` config (it belongs to an unrelated project).
#[test]
fn global_install_ignores_project_config() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home");
    fs::create_dir_all(&home).unwrap();
    let registry = tmp.path().join("registry");
    stage_skill_registry(&registry, "code-review");
    // cwd is a project whose config narrows to claude...
    let project = stage_project(tmp.path());
    fs::write(project.join("upskill.toml"), "clients = [\"claude\"]\n").unwrap();

    // ...but --global targets $HOME and must not read that project config.
    common::upskill_cmd(&home)
        .current_dir(&project)
        .args(["add", registry.to_str().unwrap(), "--global"])
        .assert()
        .success();

    assert!(home.join(".claude/skills/code-review/SKILL.md").exists());
    assert!(
        home.join(".copilot/skills/code-review/SKILL.md").exists(),
        "global install must emit for all clients, ignoring the project's clients: config"
    );
    assert!(home.join(".agents/skills/code-review/SKILL.md").exists());
}

/// Finding 3 regression: an item whose `audience:` shares no client with a
/// restrictive selection is warn-skipped (stderr warning, exit 0), not
/// silently dropped.
#[test]
fn empty_audience_selection_warns_and_skips() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home");
    fs::create_dir_all(&home).unwrap();
    let registry = tmp.path().join("registry");
    let dir = registry.join("claude-rule");
    fs::create_dir_all(&dir).unwrap();
    fs::write(
        dir.join("SKILL.md"),
        "---\nschema: 1\nname: claude-rule\n\
         description: A Claude-only skill for testing audience-selection warn-skip.\n\
         audience:\n  - claude\n---\n\n# claude-rule\n\nBody.\n",
    )
    .unwrap();
    let project = stage_project(tmp.path());

    // Select opencode only — disjoint from the item's claude-only audience.
    common::upskill_cmd(&home)
        .current_dir(&project)
        .args(["add", registry.to_str().unwrap(), "--opencode"])
        .assert()
        .success()
        .stderr(predicates::str::contains("warning:").and(predicates::str::contains("skipped")));

    assert!(!skill_claude(&project, "claude-rule").exists());
    assert!(!skill_opencode(&project, "claude-rule").exists());
}

#[test]
fn empty_audience_with_implicit_default_has_no_selection_warning() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home");
    fs::create_dir_all(&home).unwrap();
    let registry = tmp.path().join("registry");
    let dir = registry.join("empty-audience");
    fs::create_dir_all(&dir).unwrap();
    fs::write(
        dir.join("SKILL.md"),
        "---\nschema: 1\nname: empty-audience\n\
         description: A skill with no target audience.\n\
         audience: []\n---\n\n# empty-audience\n",
    )
    .unwrap();
    let project = stage_project(tmp.path());

    common::upskill_cmd(&home)
        .current_dir(&project)
        .args(["add", registry.to_str().unwrap()])
        .assert()
        .success()
        .stderr(predicates::str::contains("warning:").not());

    assert!(!skill_claude(&project, "empty-audience").exists());
    assert!(!skill_copilot(&project, "empty-audience").exists());
    assert!(!skill_opencode(&project, "empty-audience").exists());
}

fn stage_audience_skill(root: &Path, skill: &str, audience: &str) -> std::path::PathBuf {
    let registry = root.join("registry");
    let dir = registry.join(skill);
    fs::create_dir_all(&dir).unwrap();
    fs::write(
        dir.join("SKILL.md"),
        format!(
            "---\nschema: 1\nname: {skill}\n\
             description: A skill for testing audience filtering.\n\
             audience: [{audience}]\n---\n\n# {skill}\n"
        ),
    )
    .unwrap();
    registry
}

/// An item whose only audience is `codex` writes no file when all clients are
/// selected, because no supported client matches the `codex` audience.
#[test]
fn codex_only_audience_writes_no_client_file() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home");
    fs::create_dir_all(&home).unwrap();
    let registry = stage_audience_skill(tmp.path(), "codex-only", "codex");
    let project = stage_project(tmp.path());

    common::upskill_cmd(&home)
        .current_dir(&project)
        .args(["add", registry.to_str().unwrap()])
        .assert()
        .success();

    assert!(!skill_claude(&project, "codex-only").exists());
    assert!(!skill_copilot(&project, "codex-only").exists());
    assert!(!skill_opencode(&project, "codex-only").exists());
}

/// An item with audience `[codex, claude]` writes only the Claude file when all
/// clients are selected, and writes no file when only opencode is selected.
#[test]
fn codex_and_claude_audience_writes_only_claude_file() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home");
    fs::create_dir_all(&home).unwrap();
    let registry = stage_audience_skill(tmp.path(), "mixed", "codex, claude");
    let project = stage_project(tmp.path());

    common::upskill_cmd(&home)
        .current_dir(&project)
        .args(["add", registry.to_str().unwrap()])
        .assert()
        .success();

    assert!(skill_claude(&project, "mixed").exists());
    assert!(!skill_copilot(&project, "mixed").exists());
    assert!(!skill_opencode(&project, "mixed").exists());

    let other = tmp.path().join("other");
    fs::create_dir_all(other.join(".git")).unwrap();
    common::upskill_cmd(&home)
        .current_dir(&other)
        .args(["add", registry.to_str().unwrap(), "--opencode"])
        .assert()
        .success();

    assert!(!skill_claude(&other, "mixed").exists());
    assert!(!skill_opencode(&other, "mixed").exists());
}

/// AC: `clients` in the project manifest `upskill.toml` restricts an `add`.
#[test]
fn clients_from_upskill_toml_restrict_add() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home");
    fs::create_dir_all(&home).unwrap();
    let registry = tmp.path().join("registry");
    stage_skill_registry(&registry, "code-review");
    let project = stage_project(tmp.path());
    fs::write(project.join("upskill.toml"), "clients = [\"claude\"]\n").unwrap();

    common::upskill_cmd(&home)
        .current_dir(&project)
        .args(["add", registry.to_str().unwrap()])
        .assert()
        .success();

    assert!(skill_claude(&project, "code-review").exists());
    assert!(!skill_copilot(&project, "code-review").exists());
}

/// AC: `add` converts `.upskill/config.yaml` to `upskill.toml`, deletes the
/// YAML file, and applies the migrated selection in the same run.
#[test]
fn add_migrates_project_yaml_config() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home");
    fs::create_dir_all(&home).unwrap();
    let registry = tmp.path().join("registry");
    stage_skill_registry(&registry, "code-review");
    let project = stage_project(tmp.path());
    fs::create_dir_all(project.join(".upskill")).unwrap();
    fs::write(
        project.join(".upskill/config.yaml"),
        "clients: [claude]\nregistries:\n  - name: team\n    source: https://git.example.com/team/skills\n",
    )
    .unwrap();

    common::upskill_cmd(&home)
        .current_dir(&project)
        .args(["add", registry.to_str().unwrap()])
        .assert()
        .success()
        .stderr(predicate::str::contains(
            "migrated .upskill/config.yaml to upskill.toml",
        ));

    let manifest = fs::read_to_string(project.join("upskill.toml")).unwrap();
    assert!(manifest.contains("clients = [\"claude\"]"), "{manifest}");
    assert!(manifest.contains("name = \"team\""), "{manifest}");
    assert!(manifest.contains("https://git.example.com/team/skills"));
    assert!(!project.join(".upskill/config.yaml").exists());
    assert!(
        !project.join(".upskill").exists(),
        "an empty .upskill directory is removed"
    );
    assert!(skill_claude(&project, "code-review").exists());
    assert!(!skill_copilot(&project, "code-review").exists());
}

/// AC: `update --global` converts the global `config.yaml` to `config.toml`.
#[test]
fn update_migrates_global_yaml_config() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home");
    fs::create_dir_all(home.join(".config/upskill")).unwrap();
    fs::write(
        home.join(".config/upskill/config.yaml"),
        "clients: [opencode]\n",
    )
    .unwrap();
    let project = stage_project(tmp.path());

    common::upskill_cmd(&home)
        .current_dir(&project)
        .args(["update", "--global"])
        .assert()
        .success()
        .stderr(predicate::str::contains(
            "migrated ~/.config/upskill/config.yaml to ~/.config/upskill/config.toml",
        ));

    let migrated = fs::read_to_string(home.join(".config/upskill/config.toml")).unwrap();
    assert!(migrated.contains("clients = [\"opencode\"]"), "{migrated}");
    assert!(!home.join(".config/upskill/config.yaml").exists());
}

/// AC: when both files exist, nothing is merged or deleted, a warning is
/// printed, and the manifest applies.
#[test]
fn both_configs_present_warns_and_keeps_both() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home");
    fs::create_dir_all(&home).unwrap();
    let registry = tmp.path().join("registry");
    stage_skill_registry(&registry, "code-review");
    let project = stage_project(tmp.path());
    fs::create_dir_all(project.join(".upskill")).unwrap();
    fs::write(project.join(".upskill/config.yaml"), "clients: [copilot]\n").unwrap();
    fs::write(project.join("upskill.toml"), "clients = [\"claude\"]\n").unwrap();

    common::upskill_cmd(&home)
        .current_dir(&project)
        .args(["add", registry.to_str().unwrap()])
        .assert()
        .success()
        .stderr(predicate::str::contains(
            "warning: .upskill/config.yaml is no longer read; move its keys to upskill.toml",
        ));

    assert_eq!(
        fs::read_to_string(project.join(".upskill/config.yaml")).unwrap(),
        "clients: [copilot]\n"
    );
    assert_eq!(
        fs::read_to_string(project.join("upskill.toml")).unwrap(),
        "clients = [\"claude\"]\n"
    );
    assert!(skill_claude(&project, "code-review").exists());
    assert!(!skill_copilot(&project, "code-review").exists());
}

/// AC: a YAML config file that cannot be parsed stops the migration with
/// exit 1, names the file, and is kept.
#[test]
fn malformed_yaml_config_fails_migration() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home");
    fs::create_dir_all(&home).unwrap();
    let registry = tmp.path().join("registry");
    stage_skill_registry(&registry, "code-review");
    let project = stage_project(tmp.path());
    fs::create_dir_all(project.join(".upskill")).unwrap();
    fs::write(project.join(".upskill/config.yaml"), "clients: [").unwrap();

    common::upskill_cmd(&home)
        .current_dir(&project)
        .args(["add", registry.to_str().unwrap()])
        .assert()
        .code(1)
        .stderr(predicate::str::contains(".upskill/config.yaml"));

    assert!(project.join(".upskill/config.yaml").exists());
    assert!(!project.join("upskill.toml").exists());
}

/// AC: a malformed `upskill.toml` stops `add` with exit 1, names the file,
/// and generates nothing.
#[test]
fn malformed_upskill_toml_fails_add() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home");
    fs::create_dir_all(&home).unwrap();
    let registry = tmp.path().join("registry");
    stage_skill_registry(&registry, "code-review");
    let project = stage_project(tmp.path());
    fs::write(project.join("upskill.toml"), "clients = [").unwrap();

    common::upskill_cmd(&home)
        .current_dir(&project)
        .args(["add", registry.to_str().unwrap()])
        .assert()
        .code(1)
        .stderr(predicate::str::contains("upskill.toml"));

    assert!(!skill_claude(&project, "code-review").exists());
    assert!(!skill_copilot(&project, "code-review").exists());
    assert!(!project.join(".upskill-lock.json").exists());
}

/// AC: a malformed `upskill.toml` stops `update` with exit 1 and names the
/// file.
#[test]
fn malformed_upskill_toml_fails_update() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home");
    fs::create_dir_all(&home).unwrap();
    let project = stage_project(tmp.path());
    fs::write(project.join("upskill.toml"), "clients = [").unwrap();

    common::upskill_cmd(&home)
        .current_dir(&project)
        .args(["update"])
        .assert()
        .code(1)
        .stderr(predicate::str::contains("upskill.toml"));
}

/// AC: a malformed global `config.toml` stops `update`, `search` and `index`
/// with exit 1 and names the file.
#[test]
fn malformed_global_config_toml_fails_update_search_and_index() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home");
    fs::create_dir_all(home.join(".config/upskill")).unwrap();
    fs::write(home.join(".config/upskill/config.toml"), "clients = [").unwrap();
    let project = stage_project(tmp.path());

    for args in [vec!["update"], vec!["search", "rust"], vec!["index"]] {
        common::upskill_cmd(&home)
            .current_dir(&project)
            .args(&args)
            .assert()
            .code(1)
            .stderr(predicate::str::contains("config.toml"));
    }
}

/// AC: `doctor` lists an old YAML config file that still exists and keeps its
/// exit code.
#[test]
fn doctor_lists_leftover_yaml_config() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home");
    fs::create_dir_all(&home).unwrap();
    let project = stage_project(tmp.path());
    fs::create_dir_all(project.join(".upskill")).unwrap();
    fs::write(project.join(".upskill/config.yaml"), "clients: [claude]\n").unwrap();

    common::upskill_cmd(&home)
        .current_dir(&project)
        .args(["doctor", "--project"])
        .assert()
        .success()
        .stdout(predicate::str::contains(
            ".upskill/config.yaml is no longer read",
        ));
    assert!(project.join(".upskill/config.yaml").exists());
}

/// AC: `update --dry-run` migrates nothing, says what it would do, and
/// previews with the old file's `clients`.
#[test]
fn update_dry_run_does_not_migrate() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home");
    fs::create_dir_all(&home).unwrap();
    let project = stage_project(tmp.path());
    fs::create_dir_all(project.join(".upskill")).unwrap();
    fs::write(project.join(".upskill/config.yaml"), "clients: [claude]\n").unwrap();

    common::upskill_cmd(&home)
        .current_dir(&project)
        .args(["update", "--dry-run"])
        .assert()
        .success()
        .stderr(predicate::str::contains(
            "would migrate .upskill/config.yaml to upskill.toml",
        ));

    assert!(project.join(".upskill/config.yaml").exists());
    assert!(!project.join("upskill.toml").exists());
}

/// AC: `clients` in `upskill.toml` selects the clients of `update`, which
/// moves an install recorded for another client.
#[test]
fn clients_from_upskill_toml_restrict_update() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home");
    fs::create_dir_all(&home).unwrap();
    let registry = tmp.path().join("registry");
    stage_skill_registry(&registry, "code-review");
    let project = stage_project(tmp.path());

    common::upskill_cmd(&home)
        .current_dir(&project)
        .args(["add", registry.to_str().unwrap(), "--claude"])
        .assert()
        .success();
    assert!(skill_claude(&project, "code-review").exists());
    fs::write(project.join("upskill.toml"), "clients = [\"copilot\"]\n").unwrap();

    common::upskill_cmd(&home)
        .current_dir(&project)
        .args(["update", "--yes"])
        .assert()
        .success();

    assert!(skill_copilot(&project, "code-review").exists());
    assert!(!skill_claude(&project, "code-review").exists());
}

/// AC: `update --dry-run` previews with the `clients` of the old YAML file
/// that a real run would migrate. An install for Copilot only, and a YAML
/// file that selects Claude, make the preview show an update.
#[test]
fn update_dry_run_previews_with_the_clients_of_the_yaml_file() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home");
    fs::create_dir_all(&home).unwrap();
    let registry = tmp.path().join("registry");
    stage_skill_registry(&registry, "code-review");
    let project = stage_project(tmp.path());

    common::upskill_cmd(&home)
        .current_dir(&project)
        .args(["add", registry.to_str().unwrap(), "--copilot"])
        .assert()
        .success();
    fs::create_dir_all(project.join(".upskill")).unwrap();
    fs::write(project.join(".upskill/config.yaml"), "clients: [claude]\n").unwrap();

    common::upskill_cmd(&home)
        .current_dir(&project)
        .args(["update", "--dry-run"])
        .assert()
        .success()
        .stdout(predicate::str::contains("update   skill code-review"));

    assert!(project.join(".upskill/config.yaml").exists());
    assert!(!project.join("upskill.toml").exists());
    assert!(skill_copilot(&project, "code-review").exists());
    assert!(!skill_claude(&project, "code-review").exists());
}

/// AC: an unknown value in `clients` is ignored and the known values keep
/// their meaning, in `upskill.toml` and in the global `config.toml`.
#[test]
fn unknown_client_values_are_ignored_and_known_ones_apply() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home");
    fs::create_dir_all(&home).unwrap();
    let registry = tmp.path().join("registry");
    stage_skill_registry(&registry, "code-review");
    let project = stage_project(tmp.path());
    fs::write(
        project.join("upskill.toml"),
        "clients = [\"claude\", \"codex\"]\n",
    )
    .unwrap();

    common::upskill_cmd(&home)
        .current_dir(&project)
        .args(["add", registry.to_str().unwrap()])
        .assert()
        .success();
    assert!(skill_claude(&project, "code-review").exists());
    assert!(!skill_copilot(&project, "code-review").exists());

    let other = stage_project(&tmp.path().join("second"));
    fs::create_dir_all(home.join(".config/upskill")).unwrap();
    fs::write(
        home.join(".config/upskill/config.toml"),
        "clients = [\"codex\", \"copilot\"]\n",
    )
    .unwrap();
    common::upskill_cmd(&home)
        .current_dir(&other)
        .args(["add", registry.to_str().unwrap()])
        .assert()
        .success();
    assert!(skill_copilot(&other, "code-review").exists());
    assert!(!skill_claude(&other, "code-review").exists());
}

/// AC: a `clients` list with no known value behaves as `clients = []`: the
/// built-in default selects every client.
#[test]
fn only_unknown_client_values_select_the_default() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home");
    fs::create_dir_all(&home).unwrap();
    let registry = tmp.path().join("registry");
    stage_skill_registry(&registry, "code-review");
    let project = stage_project(tmp.path());
    fs::write(project.join("upskill.toml"), "clients = [\"codex\"]\n").unwrap();

    common::upskill_cmd(&home)
        .current_dir(&project)
        .args(["add", registry.to_str().unwrap()])
        .assert()
        .success();

    assert!(skill_claude(&project, "code-review").exists());
    assert!(skill_copilot(&project, "code-review").exists());
    assert!(skill_opencode(&project, "code-review").exists());
}

/// AC: a project `clients` list with no known value yields to the global
/// `config.toml` list.
#[test]
fn only_unknown_project_clients_yield_to_the_global_list() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home");
    fs::create_dir_all(home.join(".config/upskill")).unwrap();
    fs::write(
        home.join(".config/upskill/config.toml"),
        "clients = [\"copilot\"]\n",
    )
    .unwrap();
    let registry = tmp.path().join("registry");
    stage_skill_registry(&registry, "code-review");
    let project = stage_project(tmp.path());
    fs::write(project.join("upskill.toml"), "clients = [\"codex\"]\n").unwrap();

    common::upskill_cmd(&home)
        .current_dir(&project)
        .args(["add", registry.to_str().unwrap()])
        .assert()
        .success();

    assert!(skill_copilot(&project, "code-review").exists());
    assert!(!skill_claude(&project, "code-review").exists());
    assert!(!skill_opencode(&project, "code-review").exists());
}

/// AC: a `clients` value that is not a string is still an error.
#[test]
fn non_string_client_value_fails() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home");
    fs::create_dir_all(&home).unwrap();
    let project = stage_project(tmp.path());
    fs::write(project.join("upskill.toml"), "clients = [1]\n").unwrap();

    common::upskill_cmd(&home)
        .current_dir(&project)
        .args(["update"])
        .assert()
        .code(1)
        .stderr(predicate::str::contains("upskill.toml"));
}
