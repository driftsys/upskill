//! Rename recovery and removal remedies for `upskill update` (#699).

mod common;

use std::fs;
use std::path::{Path, PathBuf};

struct Project {
    _tmp: tempfile::TempDir,
    home: PathBuf,
    source: PathBuf,
    target: PathBuf,
}

impl Project {
    fn new() -> Self {
        let tmp = tempfile::tempdir().unwrap();
        let home = tmp.path().join("home");
        let source = tmp.path().join("source");
        let target = tmp.path().join("target");
        for dir in [&home, &source, &target] {
            fs::create_dir_all(dir).unwrap();
        }
        Self {
            _tmp: tmp,
            home,
            source,
            target,
        }
    }

    fn item(&self, folder: &str, kind: &str, name: &str) {
        let dir = self.source.join(folder);
        fs::create_dir_all(&dir).unwrap();
        fs::write(
            dir.join(format!("{kind}.md")),
            format!(
                "---\nschema: 1\nname: {name}\ndescription: Use for rename tests.\n---\n\nBody.\n"
            ),
        )
        .unwrap();
    }

    fn add(&self, args: &[&str]) {
        common::upskill_cmd(&self.home)
            .current_dir(&self.target)
            .env("UPSKILL_NO_UPDATE_CHECK", "1")
            .args(["add", self.source.to_str().unwrap(), "--project"])
            .args(args)
            .assert()
            .success();
    }

    fn update(&self, args: &[&str]) -> String {
        let out = common::upskill_cmd(&self.home)
            .current_dir(&self.target)
            .env("UPSKILL_NO_UPDATE_CHECK", "1")
            .args(["update", "--project"])
            .args(args)
            .assert()
            .success();
        String::from_utf8(out.get_output().stdout.clone()).unwrap()
    }

    fn lock(&self) -> serde_json::Value {
        serde_json::from_slice(&fs::read(self.target.join(".upskill-lock.json")).unwrap()).unwrap()
    }

    fn assert_renamed(&self, old: &str, new: &str, output: &str) {
        assert!(
            output
                .lines()
                .any(|l| l.contains(new) && l.contains(&format!("installed — renamed from {old}"))),
            "{output}"
        );
        assert!(
            !output.contains("removed — no longer in source"),
            "{output}"
        );
        let lock = self.lock();
        let items = lock["items"].as_array().unwrap();
        assert_eq!(items.len(), 1, "{lock}");
        assert_eq!(items[0]["name"], new);
        assert_eq!(items[0]["clients"], serde_json::json!(["claude"]));
        assert_eq!(items[0]["direct"], true);
    }

    fn hint(&self, kind: &str, name: &str) -> String {
        format!(
            "hint: {kind} {name} is in the source and not installed: upskill add {} {name} --project",
            self.source.display()
        )
    }
}

fn disk_names(path: &Path) -> Vec<String> {
    fs::read_dir(path)
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect()
}

#[test]
fn update_recovers_rule_rename_with_clients_and_direct() {
    let p = Project::new();
    p.item("guard", "RULE", "Guard");
    p.add(&["--claude"]);
    p.item("guard", "RULE", "Warden");
    let out = p.update(&["--yes"]);
    p.assert_renamed("Guard", "Warden", &out);
    assert!(!p.target.join(".claude/rules/Guard.md").exists());
    assert!(p.target.join(".claude/rules/Warden.md").is_file());
}

#[test]
fn update_recovers_case_only_rule_rename_with_new_disk_spelling() {
    let p = Project::new();
    p.item("guard", "RULE", "Guard");
    p.add(&["--claude"]);
    p.item("guard", "RULE", "guard");
    let out = p.update(&["--yes"]);
    p.assert_renamed("Guard", "guard", &out);
    assert_eq!(disk_names(&p.target.join(".claude/rules")), ["guard.md"]);
}

#[cfg(unix)]
#[test]
fn update_preserves_permissions_on_a_case_only_rule_rename() {
    use std::os::unix::fs::PermissionsExt;

    let p = Project::new();
    p.item("guard", "RULE", "Guard");
    p.add(&["--claude"]);
    let rules = p.target.join(".claude/rules");
    let renamed = rules.join("guard.md");
    if !renamed.exists() {
        return;
    }
    fs::set_permissions(rules.join("Guard.md"), fs::Permissions::from_mode(0o440)).unwrap();

    p.item("guard", "RULE", "guard");
    let out = p.update(&["--yes"]);

    p.assert_renamed("Guard", "guard", &out);
    assert_eq!(disk_names(&rules), ["guard.md"]);
    assert_eq!(
        fs::metadata(renamed).unwrap().permissions().mode() & 0o7777,
        0o440
    );
}

/// On Windows, deleting a read-only file can fail (#722).
#[cfg(windows)]
#[test]
fn update_recovers_a_case_only_rename_of_a_read_only_rule() {
    let p = Project::new();
    p.item("guard", "RULE", "Guard");
    p.add(&["--claude"]);
    let rules = p.target.join(".claude/rules");
    let mut permissions = fs::metadata(rules.join("Guard.md")).unwrap().permissions();
    permissions.set_readonly(true);
    fs::set_permissions(rules.join("Guard.md"), permissions).unwrap();

    p.item("guard", "RULE", "guard");
    let out = p.update(&["--yes"]);

    p.assert_renamed("Guard", "guard", &out);
    assert_eq!(disk_names(&rules), ["guard.md"]);
    let renamed = rules.join("guard.md");
    let mut permissions = fs::metadata(&renamed).unwrap().permissions();
    assert!(permissions.readonly());
    // Writable again, so that the temporary directory can be deleted.
    #[allow(clippy::permissions_set_readonly_false)]
    permissions.set_readonly(false);
    fs::set_permissions(&renamed, permissions).unwrap();
}

#[test]
fn update_recovers_case_only_skill_folder_rename() {
    let p = Project::new();
    p.item("Tool", "SKILL", "Tool");
    p.add(&["--claude"]);
    let case_sensitive = !p.source.join("tool").exists();
    // Two steps work on both case-sensitive and case-insensitive filesystems.
    fs::rename(p.source.join("Tool"), p.source.join("temporary")).unwrap();
    fs::rename(p.source.join("temporary"), p.source.join("tool")).unwrap();
    if case_sensitive {
        assert!(!p.source.join("Tool").exists());
    }
    let out = p.update(&["--yes"]);
    p.assert_renamed("Tool", "tool", &out);
    assert!(p.target.join(".claude/skills/tool/SKILL.md").is_file());
    assert_eq!(disk_names(&p.target.join(".claude/skills")), ["tool"]);
}

#[test]
fn update_hints_for_skill_with_different_folder() {
    let p = Project::new();
    p.item("tool", "SKILL", "tool");
    p.add(&["--claude"]);
    fs::rename(p.source.join("tool"), p.source.join("hammer")).unwrap();
    let out = p.update(&["--yes"]);
    assert!(out.contains("removed — no longer in source"), "{out}");
    assert!(out.contains(&p.hint("skill", "hammer")), "{out}");
    assert!(!p.target.join(".claude/skills/tool").exists());
    assert!(!p.target.join(".claude/skills/hammer").exists());
    assert!(p.lock()["items"].as_array().unwrap().is_empty());
}

#[test]
fn update_hints_for_both_ambiguous_rules_in_recorded_group() {
    let p = Project::new();
    p.item("rules/guard", "RULE", "Guard");
    p.add(&["--claude"]);
    p.item("rules/guard", "RULE", "Warden");
    p.item("other/guard", "RULE", "Sentinel");
    let out = p.update(&["--yes"]);
    assert!(out.contains("removed — no longer in source"), "{out}");
    for name in ["Warden", "Sentinel"] {
        assert!(out.contains(&p.hint("rule", name)), "{out}");
        assert!(!p.target.join(format!(".claude/rules/{name}.md")).exists());
    }
    assert!(p.lock()["items"].as_array().unwrap().is_empty());
}

#[test]
fn update_dry_run_previews_rename_without_writes() {
    let p = Project::new();
    p.item("guard", "RULE", "Guard");
    p.add(&["--claude"]);
    let lock = fs::read(p.target.join(".upskill-lock.json")).unwrap();
    let file = fs::read(p.target.join(".claude/rules/Guard.md")).unwrap();
    p.item("guard", "RULE", "Warden");
    let out = p.update(&["--dry-run"]);
    assert!(
        out.lines()
            .any(|l| l.contains("Warden") && l.contains("renamed from Guard")),
        "{out}"
    );
    assert!(
        !out.lines()
            .any(|l| l.contains("remove") && l.contains("Guard")),
        "{out}"
    );
    assert_eq!(fs::read(p.target.join(".upskill-lock.json")).unwrap(), lock);
    assert_eq!(
        fs::read(p.target.join(".claude/rules/Guard.md")).unwrap(),
        file
    );
    assert!(!p.target.join(".claude/rules/Warden.md").exists());
}

#[test]
fn update_check_names_local_rename_without_writes() {
    let p = Project::new();
    p.item("guard", "RULE", "Guard");
    p.add(&["--claude"]);
    let lock = fs::read(p.target.join(".upskill-lock.json")).unwrap();
    p.item("guard", "RULE", "Warden");
    let out = p.update(&["--check"]);
    assert!(
        out.lines()
            .any(|l| l.contains("Warden") && l.contains("renamed from Guard")),
        "{out}"
    );
    assert_eq!(fs::read(p.target.join(".upskill-lock.json")).unwrap(), lock);
    assert!(p.target.join(".claude/rules/Guard.md").is_file());
}

#[test]
fn update_keeps_alias_out_of_rename_and_prints_hint() {
    let p = Project::new();
    p.item("guard", "RULE", "Guard");
    p.add(&["--claude", "--as", "local-guard"]);
    p.item("guard", "RULE", "Warden");
    let out = p.update(&["--yes"]);
    assert!(out.contains(&p.hint("rule", "Warden")), "{out}");
    assert!(!out.contains("renamed from"), "{out}");
    assert!(p.lock()["items"].as_array().unwrap().is_empty());
}

#[test]
fn update_never_renames_to_or_hints_for_excluded_item() {
    let p = Project::new();
    p.item("guard", "RULE", "Guard");
    p.item("excluded", "RULE", "Warden");
    p.add(&["--claude", "--exclude", "Warden"]);
    fs::remove_dir_all(p.source.join("excluded")).unwrap();
    p.item("guard", "RULE", "Warden");
    p.item("other", "RULE", "Sentinel");
    let out = p.update(&["--yes"]);
    assert!(out.contains(&p.hint("rule", "Sentinel")), "{out}");
    assert!(!out.contains("Warden"), "{out}");
    assert!(p.lock()["items"].as_array().unwrap().is_empty());
}

#[test]
fn update_does_not_hint_when_no_item_was_removed() {
    let p = Project::new();
    p.item("guard", "RULE", "Guard");
    p.add(&["--claude"]);
    p.item("other", "RULE", "Warden");
    let out = p.update(&["--yes"]);
    assert!(!out.contains("hint:"), "{out}");
    assert!(!p.target.join(".claude/rules/Warden.md").exists());
}

#[test]
fn update_recovers_agent_rename() {
    let p = Project::new();
    p.item("guard", "AGENT", "Guard");
    p.add(&["--claude"]);
    p.item("guard", "AGENT", "Warden");
    let out = p.update(&["--yes"]);
    p.assert_renamed("Guard", "Warden", &out);
    assert!(!p.target.join(".claude/agents/Guard.md").exists());
    assert!(p.target.join(".claude/agents/Warden.md").is_file());
}

#[test]
fn update_hint_uses_global_scope() {
    let p = Project::new();
    p.item("tool", "SKILL", "tool");
    common::upskill_cmd(&p.home)
        .current_dir(&p.target)
        .args(["add", p.source.to_str().unwrap(), "--global", "--claude"])
        .assert()
        .success();
    fs::rename(p.source.join("tool"), p.source.join("hammer")).unwrap();
    let out = common::upskill_cmd(&p.home)
        .current_dir(&p.target)
        .args(["update", "--global", "--yes"])
        .assert()
        .success();
    let stdout = String::from_utf8_lossy(&out.get_output().stdout);
    assert!(
        stdout.contains(&format!(
            "upskill add {} hammer --global",
            p.source.display()
        )),
        "{stdout}"
    );
}

#[test]
fn update_rename_preserves_indirect_flag_and_each_items_clients() {
    let p = Project::new();
    p.item("guard", "RULE", "Guard");
    p.item("other", "RULE", "Other");
    p.add(&["Guard", "--claude"]);
    p.add(&["Other", "--copilot"]);
    // Older and dependency entries can have direct=false; update must keep it.
    let mut lock = p.lock();
    let guard = lock["items"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|i| i["name"] == "Guard")
        .unwrap();
    guard["direct"] = false.into();
    fs::write(
        p.target.join(".upskill-lock.json"),
        serde_json::to_vec_pretty(&lock).unwrap(),
    )
    .unwrap();
    p.item("guard", "RULE", "Warden");
    let out = p.update(&["--yes"]);
    assert!(out.contains("renamed from Guard"), "{out}");
    let lock = p.lock();
    let warden = lock["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|i| i["name"] == "Warden")
        .unwrap();
    assert_ne!(warden["direct"], true);
    assert_eq!(warden["clients"], serde_json::json!(["claude"]));
    assert!(
        !p.target
            .join(".github/instructions/Warden.instructions.md")
            .exists()
    );
}

#[test]
fn update_removal_hints_follow_removal_and_ignore_other_kinds() {
    let p = Project::new();
    p.item("guard", "RULE", "Guard");
    p.add(&["--claude"]);
    fs::remove_dir_all(p.source.join("guard")).unwrap();
    p.item("other", "RULE", "Warden");
    p.item("agent", "AGENT", "NewAgent");
    let out = p.update(&["--yes"]);
    let remove = out.find("removed — no longer in source").unwrap();
    let hint = out.find(&p.hint("rule", "Warden")).unwrap();
    assert!(remove < hint, "{out}");
    assert!(!out.contains("NewAgent"), "{out}");
}

#[test]
fn update_rename_does_not_install_an_unrequested_kind_with_the_new_name() {
    let p = Project::new();
    p.item("guard", "RULE", "Guard");
    p.add(&["--claude"]);
    p.item("guard", "RULE", "Warden");
    p.item("other", "AGENT", "Warden");
    let out = p.update(&["--yes"]);
    p.assert_renamed("Guard", "Warden", &out);
    assert!(!p.target.join(".claude/agents/Warden.md").exists());
}

#[test]
fn update_rename_keeps_old_clients_with_an_explicit_selection() {
    let p = Project::new();
    p.item("guard", "RULE", "Guard");
    p.add(&["--claude"]);
    p.item("guard", "RULE", "Warden");
    let out = p.update(&["--yes", "--copilot"]);
    p.assert_renamed("Guard", "Warden", &out);
    assert!(p.target.join(".claude/rules/Warden.md").is_file());
}

#[test]
fn update_rename_keeps_old_entry_when_new_destination_is_unmanaged() {
    let p = Project::new();
    p.item("guard", "RULE", "Guard");
    p.add(&["--claude"]);
    p.item("guard", "RULE", "Warden");
    let old = fs::read(p.target.join(".claude/rules/Guard.md")).unwrap();
    fs::write(p.target.join(".claude/rules/Warden.md"), "User content.\n").unwrap();
    let out = common::upskill_cmd(&p.home)
        .current_dir(&p.target)
        .args(["update", "--project", "--yes"])
        .assert()
        .code(1);
    let stdout = String::from_utf8_lossy(&out.get_output().stdout);
    assert!(!stdout.contains("installed — renamed"), "{stdout}");
    assert!(!stdout.contains("up to date"), "{stdout}");
    assert_eq!(
        fs::read(p.target.join(".claude/rules/Guard.md")).unwrap(),
        old
    );
    let lock = p.lock();
    assert_eq!(lock["items"][0]["name"], "Guard");
    assert_eq!(
        fs::read_to_string(p.target.join(".claude/rules/Warden.md")).unwrap(),
        "User content.\n"
    );
}

#[test]
fn update_rename_keeps_an_installed_kind_that_still_uses_the_old_name() {
    let p = Project::new();
    p.item("Guard", "SKILL", "Guard");
    p.item("guard-rule", "RULE", "Guard");
    p.add(&["--claude"]);
    p.item("guard-rule", "RULE", "Warden");
    let out = p.update(&["--yes"]);
    assert!(out.contains("renamed from Guard"), "{out}");
    assert!(
        p.target.join(".claude/skills/Guard/SKILL.md").is_file(),
        "{out}"
    );
    assert!(p.target.join(".claude/rules/Warden.md").is_file());
    assert_eq!(p.lock()["items"].as_array().unwrap().len(), 2);
}

#[test]
fn update_rename_keeps_old_entry_when_audience_skips_replacement() {
    let p = Project::new();
    p.item("guard", "RULE", "Guard");
    p.add(&["--claude"]);
    let old = fs::read(p.target.join(".claude/rules/Guard.md")).unwrap();
    let before = p.lock()["items"].clone();
    fs::write(
        p.source.join("guard/RULE.md"),
        "---\nschema: 1\nname: Warden\ndescription: Use for rename tests.\naudience: [copilot]\n---\n\nBody.\n",
    ).unwrap();
    for _ in 0..2 {
        let out = common::upskill_cmd(&p.home)
            .current_dir(&p.target)
            .args(["update", "--project", "--yes"])
            .assert()
            .success();
        let stdout = String::from_utf8_lossy(&out.get_output().stdout);
        let stderr = String::from_utf8_lossy(&out.get_output().stderr);
        assert_eq!(p.lock()["items"], before, "{stdout}\n{stderr}");
        assert_eq!(
            fs::read(p.target.join(".claude/rules/Guard.md")).unwrap(),
            old
        );
        assert!(!p.target.join(".claude/rules/Warden.md").exists());
        assert!(
            !stdout.contains("renamed from") && !stdout.contains("removed —"),
            "{stdout}"
        );
        assert!(
            stderr.contains(
                "skipped Warden — its audience shares no client with the selected client(s)"
            ),
            "{stderr}"
        );
    }
    p.item("guard", "RULE", "Warden");
    let out = p.update(&["--yes"]);
    p.assert_renamed("Guard", "Warden", &out);
}

#[test]
fn update_rename_keeps_legacy_entry_when_replacement_has_no_files() {
    for clients in [None, Some(serde_json::json!([]))] {
        let p = Project::new();
        p.item("guard", "RULE", "Warden");
        fs::write(
            p.source.join("guard/RULE.md"),
            "---\nschema: 1\nname: Warden\ndescription: Use for rename tests.\naudience: [codex]\n---\n\nBody.\n",
        ).unwrap();
        let old = b"Old rule.\n";
        fs::create_dir_all(p.target.join(".claude/rules")).unwrap();
        fs::write(p.target.join(".claude/rules/Guard.md"), old).unwrap();
        let mut lock = serde_json::json!({
            "schema": 2,
            "items": [{
                "kind": "rule",
                "name": "Guard",
                "source": format!("local:{}", p.source.canonicalize().unwrap().display()),
                "group": "guard",
                "files": [{
                    "client": "claude",
                    "path": ".claude/rules/Guard.md",
                    "sha256": "e39888c3409eba0a945ecc5fccd92e96fb6f705676203a2281df4111c191ae98"
                }]
            }]
        });
        if let Some(clients) = clients {
            lock["items"][0]["clients"] = clients;
        }
        fs::write(
            p.target.join(".upskill-lock.json"),
            serde_json::to_vec_pretty(&lock).unwrap(),
        )
        .unwrap();
        let before = upskill::lockfile::Lockfile::load(&p.target).unwrap();

        for _ in 0..2 {
            let out = p.update(&["--yes"]);
            let after = upskill::lockfile::Lockfile::load(&p.target).unwrap();
            assert_eq!(after.items, before.items, "{out}");
            assert_eq!(
                fs::read(p.target.join(".claude/rules/Guard.md")).unwrap(),
                old
            );
            assert!(!p.target.join(".claude/rules/Warden.md").exists());
            assert!(
                !out.contains("renamed from") && !out.contains("removed —"),
                "{out}"
            );
        }
    }
}

#[test]
fn update_check_does_not_announce_rename_for_bundle_file_source() {
    let p = Project::new();
    p.item("guard", "RULE", "Guard");
    let bundle = p.source.join("guards.bundle.yaml");
    fs::write(
        &bundle,
        "schema: 1\nname: guards\ndescription: Rules.\nitems:\n  rules: [Guard]\n",
    )
    .unwrap();
    common::upskill_cmd(&p.home)
        .current_dir(&p.target)
        .args(["add", bundle.to_str().unwrap(), "--project", "--claude"])
        .assert()
        .success();
    p.item("guard", "RULE", "Warden");
    let before = fs::read(p.target.join(".upskill-lock.json")).unwrap();
    let out = p.update(&["--check"]);
    assert!(!out.contains("renamed from"), "{out}");
    assert!(out.contains("rule Guard"), "{out}");
    assert_eq!(
        fs::read(p.target.join(".upskill-lock.json")).unwrap(),
        before
    );
}

#[test]
fn update_prints_each_removal_hint_once_after_first_removal() {
    for args in [&["--yes"][..], &["--dry-run"][..]] {
        let p = Project::new();
        p.item("guard", "RULE", "Guard");
        p.item("sentinel", "RULE", "Sentinel");
        p.item("agent", "AGENT", "OldAgent");
        p.add(&["--claude"]);
        fs::remove_dir_all(p.source.join("guard")).unwrap();
        fs::remove_dir_all(p.source.join("sentinel")).unwrap();
        fs::remove_dir_all(p.source.join("agent")).unwrap();
        p.item("other", "RULE", "Warden");
        p.item("new-agent", "AGENT", "NewAgent");
        let out = p.update(args);
        assert_eq!(out.matches(&p.hint("rule", "Warden")).count(), 1, "{out}");
        let lines: Vec<_> = out.lines().collect();
        let removal = lines
            .iter()
            .position(|line| line.contains("no longer in source"))
            .unwrap();
        let hints = &lines[removal + 1..removal + 3];
        for (kind, name) in [("rule", "Warden"), ("agent", "NewAgent")] {
            let hint = p.hint(kind, name);
            assert_eq!(out.matches(&hint).count(), 1, "{out}");
            assert!(hints.iter().any(|line| line.contains(&hint)), "{out}");
        }
    }
}
