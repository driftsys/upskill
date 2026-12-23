//! Tests of an interrupted operation that run on every platform: the
//! `pending` record is written by hand into the lockfile of a completed
//! `add`, so no write has to fail.

mod common;

use std::fs;
use std::path::{Path, PathBuf};

const NAME: &str = "tool";
const ADD: [&str; 5] = ["add", "./tools", "--claude", "--copilot", "--project"];

/// A project with the skill `tool` installed for Claude and Copilot.
fn installed() -> (tempfile::TempDir, PathBuf) {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home");
    fs::create_dir_all(&home).unwrap();
    fs::create_dir_all(tmp.path().join(".git")).unwrap();
    let dir = tmp.path().join("tools").join(NAME);
    fs::create_dir_all(&dir).unwrap();
    fs::write(
        dir.join("SKILL.md"),
        format!("---\nschema: 1\nname: {NAME}\ndescription: A skill\n---\nBody.\n"),
    )
    .unwrap();
    common::upskill_cmd(&home)
        .current_dir(tmp.path())
        .args(ADD)
        .assert()
        .success();
    (tmp, home)
}

fn lock_path(root: &Path) -> PathBuf {
    root.join(".upskill-lock.json")
}

/// Changes the entry of `tool` in the lockfile with `edit`.
fn edit_entry(root: &Path, edit: impl FnOnce(&mut serde_json::Value)) {
    let mut lock: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(lock_path(root)).unwrap()).unwrap();
    assert_eq!(lock["schema"], 3, "{lock}");
    let entry = lock["items"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|i| i["name"] == NAME)
        .unwrap();
    edit(entry);
    fs::write(
        lock_path(root),
        serde_json::to_string_pretty(&lock).unwrap(),
    )
    .unwrap();
}

/// Copies the `files` record of `tool` into its `pending` record.
fn mark_interrupted(root: &Path) {
    edit_entry(root, |entry| {
        entry["pending"] = entry["files"].clone();
    });
}

fn entry(root: &Path) -> Option<serde_json::Value> {
    let lock: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(lock_path(root)).unwrap()).unwrap();
    lock["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|i| i["name"] == NAME)
        .cloned()
}

fn skill(root: &Path, client_root: &str) -> PathBuf {
    root.join(client_root)
        .join("skills")
        .join(NAME)
        .join("SKILL.md")
}

/// Every file is present and unchanged: the interrupted item is the only
/// thing that `doctor` finds, and it is enough for exit code 1.
#[test]
fn doctor_exits_1_for_an_interrupted_item_when_nothing_else_is_wrong() {
    let (tmp, home) = installed();
    common::upskill_cmd(&home)
        .current_dir(tmp.path())
        .args(["doctor", "--project"])
        .assert()
        .success();
    mark_interrupted(tmp.path());
    let out = common::upskill_cmd(&home)
        .current_dir(tmp.path())
        .args(["doctor", "--json", "--project"])
        .assert()
        .code(1);
    let document: serde_json::Value = serde_json::from_slice(&out.get_output().stdout).unwrap();
    let v = &document["scopes"][0];
    assert_eq!(
        v["interrupted"],
        serde_json::json!([{ "kind": "skill", "name": NAME }]),
        "{v}"
    );
    for key in ["missing_outputs", "modified_files", "stale_hashes"] {
        assert!(v[key].as_array().is_none_or(Vec::is_empty), "{key}: {v}");
    }
    let out = common::upskill_cmd(&home)
        .current_dir(tmp.path())
        .args(["doctor", "--project"])
        .assert()
        .code(1);
    let stdout = String::from_utf8_lossy(&out.get_output().stdout).to_string();
    assert!(stdout.contains("interrupted"), "{stdout}");
}

#[test]
fn doctor_classifies_pending_only_paths() {
    let (tmp, home) = installed();
    let dir = ".claude/skills/tool";
    let paths = ["missing.md", "modified.md", "present.md"].map(|name| format!("{dir}/{name}"));
    let original = fs::read(skill(tmp.path(), ".claude")).unwrap();
    fs::write(tmp.path().join(&paths[1]), "user edit").unwrap();
    fs::write(tmp.path().join(&paths[2]), original).unwrap();
    edit_entry(tmp.path(), |entry| {
        let template = entry["files"]
            .as_array()
            .unwrap()
            .iter()
            .find(|file| file["client"] == "claude")
            .unwrap();
        entry["pending"] = serde_json::json!(
            paths
                .iter()
                .map(|path| {
                    let mut file = template.clone();
                    file["path"] = serde_json::json!(path);
                    file
                })
                .collect::<Vec<_>>()
        );
    });

    let report = doctor_json(tmp.path(), &home, 1);
    assert_eq!(
        report["interrupted"][0]["pending_files"],
        serde_json::json!([
            {"path": paths[0], "state": "missing"},
            {"path": paths[1], "state": "modified"},
            {"path": paths[2], "state": "present"}
        ]),
        "{report}"
    );
    assert_eq!(
        report["missing_outputs"][0]["missing_files"],
        serde_json::json!([paths[0]])
    );
    assert_eq!(
        report["modified_files"][0]["files"],
        serde_json::json!([paths[1]])
    );
}

#[test]
fn doctor_lists_an_interrupted_new_item_once_even_when_a_file_is_missing() {
    let (tmp, home) = installed();
    edit_entry(tmp.path(), |entry| {
        entry["pending"] = entry["files"].take();
        entry["files"] = serde_json::json!([]);
    });
    fs::remove_file(skill(tmp.path(), ".github")).unwrap();
    let report = doctor_json(tmp.path(), &home, 1);
    assert_eq!(report["interrupted"].as_array().unwrap().len(), 1);
    assert_eq!(report["missing_outputs"], serde_json::json!([]), "{report}");
    assert_eq!(
        report["interrupted"][0]["pending_files"][1],
        serde_json::json!({"path": ".github/skills/tool/SKILL.md", "state": "missing"}),
        "{report}"
    );
}

#[test]
fn doctor_json_uses_portable_paths_for_pending_files() {
    let (tmp, home) = installed();
    edit_entry(tmp.path(), |entry| {
        entry["pending"] = entry["files"].clone();
        entry["pending"][0]["path"] = serde_json::json!(".claude//skills/tool/SKILL.md");
        entry["files"] = serde_json::json!([]);
    });

    let report = doctor_json(tmp.path(), &home, 1);
    assert_eq!(
        report["interrupted"][0]["pending_files"][0],
        serde_json::json!({"path": ".claude/skills/tool/SKILL.md", "state": "present"}),
        "{report}"
    );
}

#[test]
fn doctor_reports_stage_and_exclusion_leftovers_as_advisory() {
    let (tmp, home) = installed();
    let dir = ".claude/skills/tool";
    let leftovers = [
        format!("{dir}/.upskill-excluded-example.tmp"),
        format!("{dir}/scripts/old/.upskill-stage-0123456789abcdef"),
    ];
    for path in &leftovers {
        let path = tmp.path().join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, "temporary").unwrap();
    }
    fs::write(
        tmp.path().join(dir).join(".upskill-stage-not-hex"),
        "user file",
    )
    .unwrap();

    let report = doctor_json(tmp.path(), &home, 0);
    assert_eq!(
        report["leftover_files"],
        serde_json::json!(leftovers),
        "{report}"
    );
    let out = common::upskill_cmd(&home)
        .current_dir(tmp.path())
        .args(["doctor", "--project"])
        .assert()
        .success();
    let stdout = String::from_utf8_lossy(&out.get_output().stdout);
    #[cfg(windows)]
    let stdout = stdout.replace('\\', "/");
    for path in &leftovers {
        assert!(stdout.contains(path), "{stdout}");
        assert!(tmp.path().join(path).is_file());
    }
}

#[test]
fn remove_cleans_temporary_files_in_the_items_directories() {
    let (tmp, home) = installed();
    let claude = skill(tmp.path(), ".claude");
    let copilot = skill(tmp.path(), ".github");
    let backups = [
        claude
            .parent()
            .unwrap()
            .join("scripts/old/.upskill-stage-0123456789abcdef"),
        copilot.with_file_name(".upskill-excluded-example.tmp"),
    ];
    for path in &backups {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, "temporary").unwrap();
    }
    let sibling = claude.parent().unwrap().with_file_name("other");
    fs::create_dir(&sibling).unwrap();
    let unrelated = sibling.join(".upskill-stage-0123456789abcdef");
    fs::write(&unrelated, "unrelated").unwrap();
    let user_file = copilot.with_file_name(".upskill-stage-not-hex");
    fs::write(&user_file, "user file").unwrap();

    common::upskill_cmd(&home)
        .current_dir(tmp.path())
        .args(["remove", NAME, "--project"])
        .assert()
        .success();
    for path in &backups {
        assert!(!path.exists(), "{}", path.display());
    }
    assert!(!claude.parent().unwrap().exists());
    assert!(unrelated.is_file());
    assert!(user_file.is_file());
}

/// A recorded resource whose name looks like a stage file, and whose
/// on-disk name differs only in case, is a recorded file and not a
/// temporary file: `remove` without `--force` keeps it when it was edited.
#[test]
fn remove_keeps_an_edited_recorded_file_whose_name_looks_like_a_stage_file() {
    let (tmp, home) = installed();
    let claude = skill(tmp.path(), ".claude");
    let dir = claude.parent().unwrap();
    let probe = dir.join("case-probe");
    fs::write(&probe, "").unwrap();
    let case_insensitive = dir.join("CASE-PROBE").exists();
    fs::remove_file(&probe).unwrap();
    if !case_insensitive {
        return;
    }
    let recorded = format!(
        "{}/.upskill-stage-0123456789abcdef",
        dir.strip_prefix(tmp.path())
            .unwrap()
            .to_string_lossy()
            .replace('\\', "/")
    );
    edit_entry(tmp.path(), |entry| {
        entry["files"]
            .as_array_mut()
            .unwrap()
            .push(serde_json::json!({
                "client": "claude",
                "path": recorded,
                "sha256": "0000000000000000000000000000000000000000000000000000000000000000",
            }));
    });
    let on_disk = dir.join(".upskill-stage-0123456789ABCDEF");
    fs::write(&on_disk, "edited by the user").unwrap();

    common::upskill_cmd(&home)
        .current_dir(tmp.path())
        .args(["remove", NAME, "--project"])
        .assert()
        .success();
    assert_eq!(
        fs::read_to_string(&on_disk).unwrap(),
        "edited by the user",
        "remove deleted an edited recorded file"
    );
}

#[cfg(unix)]
#[test]
fn remove_keeps_temporary_files_in_a_directory_shared_through_a_symlink() {
    let (tmp, home) = installed();
    let root = tmp.path();
    let source = entry(root).unwrap()["source"].as_str().unwrap().to_owned();
    let rule = root.join("rules/tool/RULE.md");
    fs::create_dir_all(rule.parent().unwrap()).unwrap();
    fs::write(
        &rule,
        "---\nschema: 1\nname: tool\ndescription: A rule\n---\nA rule.\n",
    )
    .unwrap();
    common::upskill_cmd(&home)
        .current_dir(root)
        .args(["add", "./rules", "--opencode", "--project"])
        .assert()
        .success();

    let kind_dir = root.join(".agents/rules");
    let skill_dir = root.join(".claude/skills");
    let rule_output = skill_dir.join("tool/RULE.md");
    fs::rename(kind_dir.join("tool/RULE.md"), &rule_output).unwrap();
    fs::remove_dir_all(&kind_dir).unwrap();
    std::os::unix::fs::symlink(&skill_dir, &kind_dir).unwrap();
    let shared = skill_dir.join("tool/.upskill-stage-0123456789abcdef");
    let exclusive = root.join(".github/skills/tool/.upskill-excluded-example.tmp");
    fs::write(&shared, "shared directory").unwrap();
    fs::write(&exclusive, "exclusive directory").unwrap();

    common::upskill_cmd(&home)
        .current_dir(root)
        .args(["remove", "--project", "--source", &source])
        .assert()
        .success();
    assert!(!skill(root, ".claude").exists());
    assert!(rule_output.is_file());
    assert!(!exclusive.exists());
    assert_eq!(fs::read_to_string(shared).unwrap(), "shared directory");
}

fn doctor_json(root: &Path, home: &Path, code: i32) -> serde_json::Value {
    let out = common::upskill_cmd(home)
        .current_dir(root)
        .args(["doctor", "--json", "--project"])
        .assert()
        .code(code);
    let document: serde_json::Value = serde_json::from_slice(&out.get_output().stdout).unwrap();
    document["scopes"][0].clone()
}

/// The files of an item recorded only in `pending` are deleted by `remove`.
#[test]
fn remove_deletes_the_pending_files_of_an_interrupted_item() {
    let (tmp, home) = installed();
    edit_entry(tmp.path(), |entry| {
        entry["pending"] = entry["files"].clone();
        entry["files"] = serde_json::json!([]);
    });
    common::upskill_cmd(&home)
        .current_dir(tmp.path())
        .args(["remove", NAME, "--project"])
        .assert()
        .success();
    assert!(!skill(tmp.path(), ".claude").exists());
    assert!(!skill(tmp.path(), ".github").exists());
    assert!(entry(tmp.path()).is_none());
}

/// The interrupted operation wrote the Claude file but not the Copilot
/// file: the same `add` run again writes it and clears `pending`.
#[test]
fn the_same_add_run_again_completes_an_interrupted_item() {
    let (tmp, home) = installed();
    mark_interrupted(tmp.path());
    let copilot = skill(tmp.path(), ".github");
    fs::remove_file(&copilot).unwrap();
    common::upskill_cmd(&home)
        .current_dir(tmp.path())
        .args(ADD)
        .assert()
        .success();
    assert!(copilot.is_file());
    let entry = entry(tmp.path()).unwrap();
    assert!(entry.get("pending").is_none(), "{entry}");
    assert_eq!(entry["files"].as_array().unwrap().len(), 2, "{entry}");
}

/// The source did not change, but the item has an interrupted operation:
/// `update --dry-run` reports it as one to complete, not as up to date.
#[test]
fn update_dry_run_reports_an_interrupted_item_to_complete() {
    let (tmp, home) = installed();
    mark_interrupted(tmp.path());
    let out = common::upskill_cmd(&home)
        .current_dir(tmp.path())
        .args(["update", "--dry-run", "--project"])
        .env("NO_COLOR", "1")
        .assert()
        .success();
    let stdout = String::from_utf8_lossy(&out.get_output().stdout).to_string();
    assert!(stdout.contains("would update 1 of 1"), "{stdout}");
    assert!(stdout.contains("\n  complete skill "), "{stdout}");
    assert!(!stdout.contains("up to date"), "{stdout}");
}

#[test]
fn update_completes_an_interrupted_item() {
    let (tmp, home) = installed();
    mark_interrupted(tmp.path());
    let copilot = skill(tmp.path(), ".github");
    fs::remove_file(&copilot).unwrap();
    let out = common::upskill_cmd(&home)
        .current_dir(tmp.path())
        .args(["update", "--yes", "--project"])
        .env("NO_COLOR", "1")
        .assert()
        .success();
    let stdout = String::from_utf8_lossy(&out.get_output().stdout).to_string();
    assert!(stdout.contains("completed"), "{stdout}");
    assert!(!stdout.contains("up to date"), "{stdout}");
    assert!(copilot.is_file());
    assert!(entry(tmp.path()).unwrap().get("pending").is_none());
}

/// An interrupted item with a file edited by the user is skipped: the
/// conflict rule wins over the completion of the item.
#[test]
fn update_skips_an_interrupted_item_with_an_edited_file() {
    let (tmp, home) = installed();
    mark_interrupted(tmp.path());
    let claude = skill(tmp.path(), ".claude");
    fs::write(&claude, "my edit\n").unwrap();
    let out = common::upskill_cmd(&home)
        .current_dir(tmp.path())
        .args(["update", "--yes", "--project"])
        .env("NO_COLOR", "1")
        .assert()
        .code(1);
    let stdout = String::from_utf8_lossy(&out.get_output().stdout).to_string();
    assert!(stdout.contains("skipped"), "{stdout}");
    assert!(!stdout.contains("completed"), "{stdout}");
    assert_eq!(fs::read_to_string(&claude).unwrap(), "my edit\n");
}

/// Every file of the interrupted item is written (a stop between the last
/// rename and the final save): `update` still reports the item as
/// completed and clears `pending`.
#[test]
fn update_completes_an_interrupted_item_whose_files_are_all_written() {
    let (tmp, home) = installed();
    mark_interrupted(tmp.path());
    let out = common::upskill_cmd(&home)
        .current_dir(tmp.path())
        .args(["update", "--yes", "--project"])
        .env("NO_COLOR", "1")
        .assert()
        .success();
    let stdout = String::from_utf8_lossy(&out.get_output().stdout).to_string();
    assert!(stdout.contains("completed"), "{stdout}");
    assert!(!stdout.contains("nothing to do"), "{stdout}");
    assert!(entry(tmp.path()).unwrap().get("pending").is_none());
}

/// Writes a new body into the source of `tool`.
fn change_source(root: &Path) {
    fs::write(
        root.join("tools").join(NAME).join("SKILL.md"),
        format!("---\nschema: 1\nname: {NAME}\ndescription: A skill\n---\nChanged.\n"),
    )
    .unwrap();
}

/// An interrupted item whose source also changed is reported as changed,
/// not as one to complete.
#[test]
fn an_interrupted_item_with_a_changed_source_is_reported_as_changed() {
    let (tmp, home) = installed();
    mark_interrupted(tmp.path());
    change_source(tmp.path());
    let out = common::upskill_cmd(&home)
        .current_dir(tmp.path())
        .args(["update", "--dry-run", "--project"])
        .env("NO_COLOR", "1")
        .assert()
        .success();
    let stdout = String::from_utf8_lossy(&out.get_output().stdout).to_string();
    assert!(stdout.contains("\n  update   skill "), "{stdout}");
    assert!(!stdout.contains("\n  complete "), "{stdout}");
    let out = common::upskill_cmd(&home)
        .current_dir(tmp.path())
        .args(["update", "--yes", "--project"])
        .env("NO_COLOR", "1")
        .assert()
        .success();
    let stdout = String::from_utf8_lossy(&out.get_output().stdout).to_string();
    assert!(stdout.contains("updated"), "{stdout}");
    assert!(!stdout.contains("completed"), "{stdout}");
}
