//! Case-only renames must transfer ownership and change the spelling on disk.

mod common;

use std::fs;
use std::path::Path;

fn case_insensitive(root: &Path) -> bool {
    let probe = root.join("CaseProbe");
    fs::write(&probe, b"probe").unwrap();
    let insensitive = root.join("caseprobe").exists();
    fs::remove_file(probe).unwrap();
    insensitive
}

fn write_item(root: &Path, folder: &str, entry: &str, name: &str) {
    let dir = root.join(folder);
    fs::create_dir_all(&dir).unwrap();
    fs::write(
        dir.join(entry),
        format!("---\nschema: 1\nname: {name}\ndescription: Case rename fixture.\n---\n\nUse the fixture.\n"),
    )
    .unwrap();
}

fn names(dir: &Path) -> Vec<String> {
    let mut names: Vec<_> = fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    names
}

fn lock(root: &Path) -> serde_json::Value {
    serde_json::from_slice(&fs::read(root.join(".upskill-lock.json")).unwrap()).unwrap()
}

fn rename_case(skill: bool, force: bool, old: &str, new: &str) {
    let tmp = tempfile::tempdir().unwrap();
    if !case_insensitive(tmp.path()) {
        return;
    }
    let home = tmp.path().join("home");
    fs::create_dir(&home).unwrap();
    let source = tmp.path().join("source");
    let (entry, output) = if skill {
        ("SKILL.md", ".claude/skills")
    } else {
        ("RULE.md", ".claude/rules")
    };
    let folder = if skill { old } else { "rule-folder" };
    write_item(&source, folder, entry, old);
    if skill {
        fs::create_dir_all(source.join(folder).join("scripts")).unwrap();
        fs::write(
            source.join(folder).join("scripts/run.sh"),
            b"echo fixture\n",
        )
        .unwrap();
    }
    common::upskill_cmd(&home)
        .current_dir(tmp.path())
        .args(["add", "./source", old, "--claude", "--project"])
        .assert()
        .success();
    if skill {
        // Use an intermediate spelling so this also works on Windows.
        fs::rename(source.join(old), source.join("intermediate")).unwrap();
        fs::rename(source.join("intermediate"), source.join(new)).unwrap();
    }
    write_item(&source, if skill { new } else { folder }, entry, new);
    let mut cmd = common::upskill_cmd(&home);
    cmd.current_dir(tmp.path())
        .args(["add", "./source", new, "--claude", "--project"]);
    if force {
        cmd.arg("--force");
    }
    let result = cmd.assert().success();
    assert!(
        !String::from_utf8_lossy(&result.get_output().stderr).contains("skipped"),
        "{result:?}"
    );
    let wanted = if skill {
        new.to_string()
    } else {
        format!("{new}.md")
    };
    assert_eq!(names(&tmp.path().join(output)), vec![wanted]);
    if skill {
        assert_eq!(
            fs::read(tmp.path().join(output).join(new).join("scripts/run.sh")).unwrap(),
            b"echo fixture\n"
        );
    }
    let recorded = lock(tmp.path());
    let items = recorded["items"].as_array().unwrap();
    assert_eq!(items.len(), 1, "{recorded}");
    assert_eq!(items[0]["name"], new);
    common::upskill_cmd(&home)
        .current_dir(tmp.path())
        .args(["remove", new, "--project"])
        .assert()
        .success();
    assert!(lock(tmp.path())["items"].as_array().unwrap().is_empty());
    assert!(names(&tmp.path().join(output)).is_empty());
}

#[test]
fn rule_case_rename_transfers_ownership() {
    rename_case(false, false, "Guard", "guard");
}

#[test]
fn skill_case_rename_changes_directory_spelling() {
    rename_case(true, false, "Tool", "tool");
}

#[test]
fn forced_case_rename_does_not_leave_duplicate_owners() {
    rename_case(true, true, "Tool", "tool");
}

#[test]
fn different_source_case_conflict_names_owner() {
    let tmp = tempfile::tempdir().unwrap();
    if !case_insensitive(tmp.path()) {
        return;
    }
    let home = tmp.path().join("home");
    fs::create_dir(&home).unwrap();
    write_item(&tmp.path().join("first"), "rule", "RULE.md", "Guard");
    write_item(&tmp.path().join("second"), "rule", "RULE.md", "guard");
    common::upskill_cmd(&home)
        .current_dir(tmp.path())
        .args(["add", "./first", "Guard", "--claude", "--project"])
        .assert()
        .success();
    let before = fs::read(tmp.path().join(".claude/rules/Guard.md")).unwrap();
    let result = common::upskill_cmd(&home)
        .current_dir(tmp.path())
        .args(["add", "./second", "guard", "--claude", "--project"])
        .assert()
        .failure();
    let stderr = String::from_utf8_lossy(&result.get_output().stderr);
    assert!(stderr.contains("skipped rule guard"), "{stderr}");
    assert!(stderr.contains("owned by rule Guard"), "{stderr}");
    assert!(!stderr.contains("not managed by upskill"), "{stderr}");
    assert_eq!(
        fs::read(tmp.path().join(".claude/rules/Guard.md")).unwrap(),
        before
    );
    let recorded = lock(tmp.path());
    assert_eq!(recorded["items"].as_array().unwrap().len(), 1);
    assert_eq!(recorded["items"][0]["name"], "Guard");
}

#[cfg(unix)]
#[test]
fn interrupted_case_takeover_recovers_without_duplicate_owners() {
    use std::os::unix::fs::PermissionsExt;

    struct Restore(std::path::PathBuf);
    impl Drop for Restore {
        fn drop(&mut self) {
            let _ = fs::set_permissions(&self.0, fs::Permissions::from_mode(0o755));
        }
    }

    let tmp = tempfile::tempdir().unwrap();
    if !case_insensitive(tmp.path()) {
        return;
    }
    let home = tmp.path().join("home");
    fs::create_dir(&home).unwrap();
    let source = tmp.path().join("source");
    write_item(&source, "rule", "RULE.md", "Guard");
    common::upskill_cmd(&home)
        .current_dir(tmp.path())
        .args(["add", "./source", "Guard", "--claude", "--project"])
        .assert()
        .success();
    write_item(&source, "rule", "RULE.md", "guard");
    let rules = tmp.path().join(".claude/rules");
    fs::set_permissions(&rules, fs::Permissions::from_mode(0o555)).unwrap();
    let restore = Restore(rules.clone());
    if fs::write(rules.join("probe"), b"probe").is_ok() {
        return; // Privileged users cannot exercise the permission failure.
    }
    common::upskill_cmd(&home)
        .current_dir(tmp.path())
        .args(["add", "./source", "guard", "--claude", "--project"])
        .assert()
        .failure();
    let saved = lock(tmp.path());
    let items = saved["items"].as_array().unwrap();
    assert_eq!(items.len(), 1, "{saved}");
    assert_eq!(items[0]["name"], "guard");
    let pending = items[0]["pending"].as_array().unwrap();
    assert_eq!(pending.len(), 2, "{saved}");
    assert!(
        pending
            .iter()
            .all(|f| f["path"] == ".claude/rules/guard.md")
    );
    drop(restore);
    // Exercise recovery on both sides of the delete/write boundary.
    // First retry while the old file remains, then repeat from the saved
    // pre-write record after the old file has been deleted.
    for deleted in [false, true] {
        fs::write(
            tmp.path().join(".upskill-lock.json"),
            serde_json::to_vec(&saved).unwrap(),
        )
        .unwrap();
        if deleted {
            fs::remove_file(rules.join("guard.md")).unwrap();
        }
        common::upskill_cmd(&home)
            .current_dir(tmp.path())
            .args(["add", "./source", "guard", "--claude", "--project"])
            .assert()
            .success();
        assert_eq!(names(&rules), vec!["guard.md"]);
        let completed = lock(tmp.path());
        assert_eq!(
            completed["items"].as_array().unwrap().len(),
            1,
            "{completed}"
        );
        assert_eq!(completed["items"][0]["name"], "guard");
        assert!(completed["items"][0].get("pending").is_none());
    }
}

#[test]
fn unicode_rule_case_rename_transfers_ownership() {
    rename_case(false, false, "Übung", "übung");
}
