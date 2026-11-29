//! ATDD tests for global vs project scope.
//!
//! Without a scope flag, the project (`<cwd>/`) is used inside a git repo.
//! Outside one, `update` and `remove` use the global scope (`$HOME/`), and
//! `add` refuses. `list` and `doctor` without a flag report both scopes. `-g/--global` selects global and
//! `-p/--project` selects project regardless of git state. `-g` and `-p` are
//! mutually exclusive at the clap layer.
//!
//! upskill-allow-raw-cargo-bin: this suite tests global scope itself — each
//! test sets `HOME`/`USERPROFILE` to a tempdir (or deliberately removes them to
//! exercise the fallback/error paths), so it cannot route through
//! `common::upskill_cmd`, which always sets both. The exemption is enforced by
//! `tests/cli_test_harness_guard.rs`.

use assert_cmd::Command;
use std::fs;
use std::path::Path;

const FIXTURES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures");

fn stage_source(source: &Path) {
    let from = format!("{FIXTURES}/items");
    copy_dir_all(Path::new(&from), source).unwrap();
}

fn copy_dir_all(from: &Path, to: &Path) -> std::io::Result<()> {
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let to_path = to.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy_dir_all(&entry.path(), &to_path)?;
        } else {
            fs::copy(entry.path(), &to_path)?;
        }
    }
    Ok(())
}

#[test]
fn add_global_writes_under_home_not_cwd() {
    let tmp = tempfile::tempdir().unwrap();
    let source = tmp.path().join("source");
    let home = tmp.path().join("fakehome");
    let cwd = tmp.path().join("cwd");
    stage_source(&source);
    fs::create_dir_all(&home).unwrap();
    fs::create_dir_all(&cwd).unwrap();
    // Mark cwd as a project so without `-g` we'd go project — proves the
    // flag is what flips the scope, not the missing `.git`.
    fs::create_dir_all(cwd.join(".git")).unwrap();

    Command::cargo_bin("upskill")
        .unwrap()
        .current_dir(&cwd)
        .env("HOME", &home)
        .env_remove("XDG_CONFIG_HOME")
        .args(["add", "--global", source.to_str().unwrap()])
        .assert()
        .success();

    // Outputs land under HOME, not cwd.
    assert!(
        home.join(".claude/skills/create-api-endpoint/SKILL.md")
            .exists(),
        "global skill output under HOME"
    );
    assert!(
        home.join(".upskill-lock.json").exists(),
        "global lockfile under HOME"
    );
    assert!(
        !cwd.join(".upskill-lock.json").exists(),
        "no project lockfile under cwd"
    );
    assert!(
        !cwd.join(".claude/skills/create-api-endpoint/SKILL.md")
            .exists(),
        "no project output under cwd"
    );
}

/// A global install writes no `CLAUDE.md` and no `.vscode/settings.json`
/// under `$HOME` (#518): Claude Code reads `~/.claude/rules` and Copilot CLI
/// reads `~/.copilot/instructions` without them. `update --global` neither
/// lists them in its preview nor writes them.
#[test]
fn global_install_writes_no_claude_md_and_no_vscode_settings() {
    let tmp = tempfile::tempdir().unwrap();
    let source = tmp.path().join("source");
    let home = tmp.path().join("fakehome");
    let cwd = tmp.path().join("cwd");
    stage_source(&source);
    fs::create_dir_all(&home).unwrap();
    fs::create_dir_all(&cwd).unwrap();

    let run = |args: &[&str]| {
        Command::cargo_bin("upskill")
            .unwrap()
            .current_dir(&cwd)
            .env("HOME", &home)
            .env("XDG_CONFIG_HOME", home.join(".config"))
            .args(args)
            .output()
            .unwrap()
    };
    let absent = |when: &str| {
        assert!(!home.join("CLAUDE.md").exists(), "CLAUDE.md after {when}");
        assert!(
            !home.join(".vscode/settings.json").exists(),
            ".vscode/settings.json after {when}"
        );
    };

    let out = run(&["add", "--global", source.to_str().unwrap()]);
    assert!(out.status.success(), "{out:?}");
    assert!(home.join(".claude/rules/api-conventions.md").exists());
    assert!(
        home.join(".copilot/instructions/api-conventions.instructions.md")
            .exists()
    );
    absent("add");

    let out = run(&["update", "--global", "--dry-run"]);
    assert!(out.status.success(), "{out:?}");
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(!stdout.contains("CLAUDE.md"), "{stdout}");
    assert!(!stdout.contains("settings.json"), "{stdout}");

    let out = run(&["update", "--global", "--yes"]);
    assert!(out.status.success(), "{out:?}");
    absent("update");
}

#[test]
fn add_short_g_flag_works_too() {
    let tmp = tempfile::tempdir().unwrap();
    let source = tmp.path().join("source");
    let home = tmp.path().join("fakehome");
    let cwd = tmp.path().join("cwd");
    stage_source(&source);
    fs::create_dir_all(&home).unwrap();
    fs::create_dir_all(&cwd).unwrap();
    fs::create_dir_all(cwd.join(".git")).unwrap();

    Command::cargo_bin("upskill")
        .unwrap()
        .current_dir(&cwd)
        .env("HOME", &home)
        .env_remove("XDG_CONFIG_HOME")
        .args(["add", "-g", source.to_str().unwrap()])
        .assert()
        .success();

    assert!(home.join(".upskill-lock.json").exists());
}

#[test]
fn update_outside_a_git_repository_uses_global() {
    // No `.git` anywhere up the tree: `update` without a flag uses global.
    let tmp = tempfile::tempdir().unwrap();
    let source = tmp.path().join("source");
    let home = tmp.path().join("fakehome");
    let cwd = tmp.path().join("cwd");
    stage_source(&source);
    fs::create_dir_all(&home).unwrap();
    fs::create_dir_all(&cwd).unwrap();
    // No `.git` marker: cwd is NOT a project.

    Command::cargo_bin("upskill")
        .unwrap()
        .current_dir(&cwd)
        .env("HOME", &home)
        .env_remove("XDG_CONFIG_HOME")
        .args(["add", "--global", source.to_str().unwrap()])
        .assert()
        .success();

    let out = Command::cargo_bin("upskill")
        .unwrap()
        .current_dir(&cwd)
        .env("HOME", &home)
        .env_remove("XDG_CONFIG_HOME")
        .args(["update", "--yes"])
        .output()
        .unwrap();
    assert!(out.status.success());
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(
        err.contains(&format!("scope: global ({})", home.display())),
        "{err}"
    );
    assert!(
        !cwd.join(".upskill-lock.json").exists(),
        "update did NOT write to cwd"
    );
}

#[test]
fn project_flag_installs_into_cwd_outside_a_git_repository() {
    // `cwd` is NOT in a git repo, so `add` without a flag would refuse.
    // `-p/--project` installs into `cwd` anyway.
    let tmp = tempfile::tempdir().unwrap();
    let source = tmp.path().join("source");
    let home = tmp.path().join("fakehome");
    let cwd = tmp.path().join("cwd");
    stage_source(&source);
    fs::create_dir_all(&home).unwrap();
    fs::create_dir_all(&cwd).unwrap();
    // No `.git` marker.

    Command::cargo_bin("upskill")
        .unwrap()
        .current_dir(&cwd)
        .env("HOME", &home)
        .env_remove("XDG_CONFIG_HOME")
        .args(["add", "--project", source.to_str().unwrap()])
        .assert()
        .success();

    assert!(
        cwd.join(".upskill-lock.json").exists(),
        "--project forced lockfile under cwd despite no .git"
    );
    assert!(
        !home.join(".upskill-lock.json").exists(),
        "--project did NOT write to HOME"
    );
}

#[test]
fn global_and_project_flags_conflict() {
    let tmp = tempfile::tempdir().unwrap();
    Command::cargo_bin("upskill")
        .unwrap()
        .current_dir(tmp.path())
        .args(["add", "--global", "--project", "owner/repo"])
        .assert()
        .failure()
        .code(2);
}

#[test]
fn list_global_reads_home_lockfile() {
    let tmp = tempfile::tempdir().unwrap();
    let source = tmp.path().join("source");
    let home = tmp.path().join("fakehome");
    let cwd = tmp.path().join("cwd");
    stage_source(&source);
    fs::create_dir_all(&home).unwrap();
    fs::create_dir_all(&cwd).unwrap();
    fs::create_dir_all(cwd.join(".git")).unwrap();

    // Install globally.
    Command::cargo_bin("upskill")
        .unwrap()
        .current_dir(&cwd)
        .env("HOME", &home)
        .env_remove("XDG_CONFIG_HOME")
        .args(["add", "--global", source.to_str().unwrap()])
        .assert()
        .success();

    // `list --project` from project cwd: reports nothing (project lockfile is absent).
    let project_assert = Command::cargo_bin("upskill")
        .unwrap()
        .current_dir(&cwd)
        .env("HOME", &home)
        .env_remove("XDG_CONFIG_HOME")
        .args(["list", "--project"])
        .assert()
        .success();
    let project_out = String::from_utf8(project_assert.get_output().stdout.clone()).unwrap();
    assert!(
        project_out.contains("No items installed"),
        "project list empty: {project_out}"
    );

    // `list -g` reads the global lockfile.
    let global_assert = Command::cargo_bin("upskill")
        .unwrap()
        .current_dir(&cwd)
        .env("HOME", &home)
        .env_remove("XDG_CONFIG_HOME")
        .args(["list", "-g"])
        .assert()
        .success();
    let global_out = String::from_utf8(global_assert.get_output().stdout.clone()).unwrap();
    assert!(
        global_out.contains("create-api-endpoint"),
        "global list shows installed skill: {global_out}"
    );
}

#[test]
fn add_global_uses_userprofile_when_home_unset() {
    // Windows compatibility: when HOME is absent, USERPROFILE should be
    // used as the global install target.
    let tmp = tempfile::tempdir().unwrap();
    let source = tmp.path().join("source");
    let home = tmp.path().join("fakehome");
    let cwd = tmp.path().join("cwd");
    stage_source(&source);
    fs::create_dir_all(&home).unwrap();
    fs::create_dir_all(&cwd).unwrap();
    fs::create_dir_all(cwd.join(".git")).unwrap();

    Command::cargo_bin("upskill")
        .unwrap()
        .current_dir(&cwd)
        .env_remove("HOME")
        .env("USERPROFILE", &home)
        .args(["add", "--global", source.to_str().unwrap()])
        .assert()
        .success();

    assert!(
        home.join(".upskill-lock.json").exists(),
        "global lockfile written under USERPROFILE"
    );
    assert!(
        home.join(".claude/skills/create-api-endpoint/SKILL.md")
            .exists(),
        "global skill output under USERPROFILE"
    );
}

#[test]
fn add_global_errors_clearly_when_neither_home_nor_userprofile_set() {
    let tmp = tempfile::tempdir().unwrap();
    let cwd = tmp.path().join("cwd");
    fs::create_dir_all(&cwd).unwrap();
    fs::create_dir_all(cwd.join(".git")).unwrap();

    let assert = Command::cargo_bin("upskill")
        .unwrap()
        .current_dir(&cwd)
        .env_remove("HOME")
        .env_remove("USERPROFILE")
        .args(["add", "--global", "./nonexistent"])
        .assert()
        .failure()
        .code(1);

    let stderr = String::from_utf8(assert.get_output().stderr.clone()).unwrap();
    assert!(
        stderr.contains("USERPROFILE"),
        "error mentions USERPROFILE: {stderr}"
    );
}

#[test]
fn list_and_doctor_report_the_project_scope_only_when_home_is_not_set() {
    let tmp = tempfile::tempdir().unwrap();
    let cwd = tmp.path().join("cwd");
    fs::create_dir_all(cwd.join(".git")).unwrap();
    for args in [["list", "--json"], ["doctor", "--json"]] {
        let assert = Command::cargo_bin("upskill")
            .unwrap()
            .current_dir(&cwd)
            .env_remove("HOME")
            .env_remove("USERPROFILE")
            .args(args)
            .assert()
            .success();
        let out = assert.get_output();
        let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
        let scopes = v["scopes"].as_array().unwrap();
        assert_eq!(scopes.len(), 1, "{args:?}: {v}");
        assert_eq!(scopes[0]["scope"], "project", "{args:?}: {v}");
        let stderr = String::from_utf8(out.stderr.clone()).unwrap();
        assert!(
            stderr.contains("note: the global scope is not shown: HOME is not set"),
            "{args:?}: {stderr}"
        );
    }
}
