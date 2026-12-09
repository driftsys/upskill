//! Issue #570: `add` and `update` apply the `--exclude` names that the
//! lockfile records for its install scope. All commands use the project scope in a
//! tempdir with a fake `$HOME`.

mod common;

use std::fs;
use std::path::{Path, PathBuf};

use assert_cmd::assert::Assert;

struct Env {
    tmp: tempfile::TempDir,
}

impl Env {
    fn new() -> Self {
        let tmp = tempfile::tempdir().unwrap();
        fs::create_dir_all(tmp.path().join("home")).unwrap();
        fs::create_dir_all(tmp.path().join("consumer")).unwrap();
        Env { tmp }
    }

    fn consumer(&self) -> PathBuf {
        self.tmp.path().join("consumer")
    }

    fn registry(&self, name: &str) -> PathBuf {
        let path = self.tmp.path().join(name);
        fs::create_dir_all(&path).unwrap();
        path
    }

    fn command(&self, args: &[&str]) -> assert_cmd::Command {
        let mut cmd = common::upskill_cmd(&self.tmp.path().join("home"));
        cmd.current_dir(self.consumer())
            .args(args)
            .args(["--project", "--claude"]);
        cmd
    }

    fn run(&self, args: &[&str]) -> Assert {
        self.command(args).assert().success()
    }

    fn lock(&self) -> serde_json::Value {
        let text = fs::read_to_string(self.consumer().join(".upskill-lock.json")).unwrap();
        serde_json::from_str(&text).unwrap()
    }

    fn installed(&self, name: &str) -> bool {
        self.consumer().join(".claude/skills").join(name).exists()
    }
}

fn write_skill(root: &Path, name: &str, requires: &str, text: &str) {
    let dir = root.join(name);
    fs::create_dir_all(&dir).unwrap();
    let body = format!(
        "---\nschema: 1\nname: {name}\ndescription: test skill {name}.\n{requires}---\n\n# {name}\n\n{text}\n"
    );
    fs::write(dir.join("SKILL.md"), body).unwrap();
}

fn write_foo_rule(root: &Path) {
    let dir = root.join("foo-rule");
    fs::create_dir_all(&dir).unwrap();
    fs::write(
        dir.join("RULE.md"),
        "---\nschema: 1\nname: foo\ndescription: rule foo.\n---\n\n# foo\n",
    )
    .unwrap();
}

fn write_bundle(root: &Path, file: &str, members: &[&str]) {
    let items: String = members.iter().map(|m| format!("    - {m}\n")).collect();
    let name = file.trim_end_matches(".bundle.yaml");
    fs::write(
        root.join(file),
        format!(
            "schema: 1\nname: {name}\ndescription: bundle {name} for issue 570.\nitems:\n  skills:\n{items}"
        ),
    )
    .unwrap();
}

fn has_lock_item(lock: &serde_json::Value, name: &str) -> bool {
    lock["items"]
        .as_array()
        .unwrap()
        .iter()
        .any(|i| i["name"] == name)
}

fn s(path: &Path) -> &str {
    path.to_str().unwrap()
}

fn cross_requires(dep: &Path) -> String {
    format!("requires:\n  skills: [{{ name: d, source: {} }}]\n", s(dep))
}

/// Registry `reg` where skill `r` requires `d` from a second registry.
fn cross_source_setup(env: &Env) -> (PathBuf, PathBuf) {
    let reg = env.registry("reg");
    let dep = env.registry("dep");
    write_skill(&dep, "d", "", "dependency");
    write_skill(&reg, "r", &cross_requires(&dep), "first");
    (reg, dep)
}

#[test]
fn update_keeps_an_excluded_bundle_member_out_for_a_bundle_file_source() {
    let env = Env::new();
    let reg = env.registry("reg");
    write_skill(&reg, "m", "", "first");
    write_skill(&reg, "n", "", "first");
    write_bundle(&reg, "b.bundle.yaml", &["m", "n"]);
    let bundle = reg.join("b.bundle.yaml");
    env.run(&["add", s(&bundle), "--exclude", "m"]);
    assert!(env.installed("n") && !env.installed("m"));

    write_skill(&reg, "n", "", "second");
    env.run(&["update", "--yes"]);

    assert!(!env.installed("m"));
    assert!(!has_lock_item(&env.lock(), "m"), "{}", env.lock());
    assert!(env.installed("n"));
}

#[test]
fn update_keeps_an_excluded_bundle_member_out_for_a_directory_source_with_a_recorded_bundle() {
    let env = Env::new();
    let reg = env.registry("reg");
    write_skill(&reg, "m", "", "first");
    write_skill(&reg, "n", "", "first");
    write_bundle(&reg, "b.bundle.yaml", &["m", "n"]);
    env.run(&["add", s(&reg), "b", "--exclude", "m"]);
    assert!(env.installed("n") && !env.installed("m"));

    write_skill(&reg, "n", "", "second");
    env.run(&["update", "--yes"]);

    assert!(!env.installed("m"));
    assert!(!has_lock_item(&env.lock(), "m"), "{}", env.lock());
    assert!(env.installed("n"));
}

#[test]
fn update_keeps_an_excluded_dependency_out_for_a_plain_directory_source() {
    let env = Env::new();
    let (reg, dep) = cross_source_setup(&env);
    env.run(&["add", s(&reg), "r", "--exclude", "d"]);
    assert!(env.installed("r") && !env.installed("d"));

    write_skill(&reg, "r", &cross_requires(&dep), "second");
    env.run(&["update", "--yes"]);

    assert!(!env.installed("d"));
    assert!(!has_lock_item(&env.lock(), "d"), "{}", env.lock());
}

#[test]
fn update_dry_run_plans_no_excluded_item() {
    let env = Env::new();
    let (reg, _dep) = cross_source_setup(&env);
    env.run(&["add", s(&reg), "r", "--exclude", "d"]);

    let out = env.run(&["update", "--dry-run"]);
    let stdout = String::from_utf8(out.get_output().stdout.clone()).unwrap();
    assert!(
        !stdout
            .lines()
            .any(|l| l.split_whitespace().any(|w| w == "d")),
        "{stdout}"
    );
}

#[test]
fn an_unrelated_add_from_the_same_source_keeps_the_exclude() {
    let env = Env::new();
    let (reg, _dep) = cross_source_setup(&env);
    write_skill(&reg, "other", "", "first");
    env.run(&["add", s(&reg), "r", "--exclude", "d"]);
    env.run(&["add", s(&reg), "other"]);

    let lock = env.lock();
    assert_eq!(lock["excludes"], serde_json::json!(["d"]), "{lock}");

    env.run(&["update", "--yes"]);
    assert!(!env.installed("d"));
}

#[test]
fn naming_an_excluded_item_undoes_the_exclude() {
    let env = Env::new();
    let reg = env.registry("reg");
    write_skill(&reg, "d", "", "dependency");
    write_skill(&reg, "r", "requires:\n  skills: [d]\n", "first");
    env.run(&["add", s(&reg), "r", "--exclude", "d"]);
    assert!(!env.installed("d"));
    env.run(&["add", s(&reg), "d"]);

    let lock = env.lock();
    assert!(lock.get("excludes").is_none(), "{lock}");
    assert!(env.installed("d"));

    env.run(&["update", "--yes"]);
    assert!(env.installed("d"));
}

#[test]
fn update_does_not_touch_an_excluded_name_installed_from_another_source() {
    let env = Env::new();
    let x = env.registry("x");
    let reg = env.registry("reg");
    write_skill(&x, "d", "", "from x");
    write_skill(&reg, "r", &cross_requires(&x), "first");
    env.run(&["add", s(&x), "d"]);
    let file = env.consumer().join(".claude/skills/d/SKILL.md");
    let before = fs::read(&file).unwrap();
    env.run(&["add", s(&reg), "r", "--exclude", "d"]);
    assert_eq!(env.lock()["excludes"], serde_json::json!(["d"]));

    write_skill(&reg, "r", &cross_requires(&x), "second");
    env.run(&["update", "--yes"]);

    let lock = env.lock();
    let d = lock["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|i| i["name"] == "d")
        .unwrap();
    assert_eq!(
        d["source"].as_str().unwrap(),
        format!("local:{}", x.display()),
        "{lock}"
    );
    assert_eq!(fs::read(&file).unwrap(), before);
    assert_eq!(lock["excludes"], serde_json::json!(["d"]), "{lock}");
}

#[test]
fn the_source_label_of_a_local_item_is_local_and_the_path() {
    let env = Env::new();
    let x = env.registry("x");
    write_skill(&x, "d", "", "from x");
    env.run(&["add", s(&x), "d"]);

    let lock = env.lock();
    let d = lock["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|i| i["name"] == "d")
        .unwrap();
    let expected = format!("local:{}", x.display());
    assert_eq!(d["source"].as_str().unwrap(), expected, "{lock}");
}

fn excluded_names(lock: &serde_json::Value) -> Vec<String> {
    lock["excludes"]
        .as_array()
        .map(|a| a.iter().map(|n| n.as_str().unwrap().to_string()).collect())
        .unwrap_or_default()
}

#[test]
fn the_lockfile_records_one_sorted_excludes_list() {
    let env = Env::new();
    let reg = env.registry("reg");
    write_skill(&reg, "d", "", "dependency");
    write_skill(&reg, "e", "", "dependency");
    write_skill(&reg, "r", "requires:\n  skills: [d, e]\n", "first");
    env.run(&["add", s(&reg), "r", "--exclude", "e", "--exclude", "d"]);
    assert_eq!(env.lock()["excludes"], serde_json::json!(["d", "e"]));
}

#[cfg(unix)]
#[test]
fn an_exclude_holds_across_a_symlinked_source_path() {
    let env = Env::new();
    let reg = env.registry("reg");
    write_skill(&reg, "d", "", "dependency");
    write_skill(&reg, "r", "requires:\n  skills: [d]\n", "first");
    let link = env.tmp.path().join("link");
    std::os::unix::fs::symlink(&reg, &link).unwrap();
    env.run(&["add", s(&link), "r", "--exclude", "d"]);
    assert!(!env.installed("d"));

    write_skill(&reg, "r", "requires:\n  skills: [d]\n", "second");
    env.run(&["update", "--yes"]);
    assert!(!env.installed("d"));
    assert_eq!(env.lock()["excludes"], serde_json::json!(["d"]));
}

#[test]
fn update_keeps_the_exclude_of_an_item_installed_before_the_exclude() {
    let env = Env::new();
    let reg = env.registry("reg");
    write_skill(&reg, "a", "", "first");
    write_skill(&reg, "d", "", "first");
    env.run(&["add", s(&reg)]);
    assert!(env.installed("a") && env.installed("d"));
    env.run(&["add", s(&reg), "--exclude", "d"]);
    assert_eq!(excluded_names(&env.lock()), ["d"]);
    // The add removes the installed d, files and lock entry.
    assert!(!env.installed("d"));
    assert!(!has_lock_item(&env.lock(), "d"), "{}", env.lock());

    env.run(&["update", "--yes"]);
    let lock = env.lock();
    assert_eq!(excluded_names(&lock), ["d"], "{lock}");
    assert!(!env.installed("d"));
    assert!(env.installed("a"));
}

#[test]
fn update_keeps_the_exclude_of_a_dependency_installed_before_the_exclude() {
    let env = Env::new();
    let reg = env.registry("reg");
    write_skill(&reg, "d", "", "dependency");
    write_skill(&reg, "r", "requires:\n  skills: [d]\n", "first");
    write_skill(&reg, "x", "", "other");
    env.run(&["add", s(&reg), "r"]);
    assert!(env.installed("d"));
    env.run(&["add", s(&reg), "x", "--exclude", "d"]);
    assert_eq!(excluded_names(&env.lock()), ["d"]);

    env.run(&["update", "--yes"]);
    let lock = env.lock();
    assert_eq!(excluded_names(&lock), ["d"], "{lock}");
    assert!(!env.installed("d"));
    assert!(!has_lock_item(&lock, "d"), "{lock}");
    env.run(&["update", "--yes"]);
    assert_eq!(excluded_names(&env.lock()), ["d"], "{}", env.lock());
}

fn stdout_of(out: &Assert) -> String {
    String::from_utf8(out.get_output().stdout.clone()).unwrap()
}

#[test]
fn add_of_a_requiring_item_keeps_an_excluded_dependency_out() {
    let env = Env::new();
    let reg = env.registry("reg");
    write_skill(&reg, "d", "", "dependency");
    write_skill(&reg, "r", "requires:\n  skills: [d]\n", "first");
    write_skill(&reg, "x", "", "other");
    env.run(&["add", s(&reg), "x", "--exclude", "d"]);
    env.run(&["add", s(&reg), "r"]);

    assert!(env.installed("r"));
    assert!(!env.installed("d"));
    let lock = env.lock();
    assert!(!has_lock_item(&lock, "d"), "{lock}");
    assert_eq!(excluded_names(&lock), ["d"], "{lock}");

    let stdout = stdout_of(&env.run(&["update", "--yes"]));
    assert!(!stdout.contains("removed"), "{stdout}");
}

#[test]
fn a_whole_source_add_keeps_excluded_items_out() {
    let env = Env::new();
    let reg = env.registry("reg");
    write_skill(&reg, "a", "", "first");
    write_skill(&reg, "d", "", "first");
    env.run(&["add", s(&reg), "a", "--exclude", "d"]);
    env.run(&["add", s(&reg)]);

    assert!(env.installed("a"));
    assert!(!env.installed("d"));
    assert_eq!(excluded_names(&env.lock()), ["d"], "{}", env.lock());
}

#[test]
fn naming_and_excluding_the_same_item_keeps_it_excluded() {
    let env = Env::new();
    let reg = env.registry("reg");
    write_skill(&reg, "a", "", "first");
    write_skill(&reg, "d", "", "first");
    env.run(&["add", s(&reg), "a", "--exclude", "d"]);
    env.run(&["add", s(&reg), "d", "--exclude", "d"]);

    assert!(!env.installed("d"));
    assert_eq!(excluded_names(&env.lock()), ["d"], "{}", env.lock());

    env.run(&["update", "--yes"]);
    assert!(!env.installed("d"));
    assert_eq!(excluded_names(&env.lock()), ["d"], "{}", env.lock());
}

#[test]
fn add_removes_the_only_installed_item_that_it_excludes() {
    let env = Env::new();
    let reg = env.registry("reg");
    write_skill(&reg, "b", "", "first");
    env.run(&["add", s(&reg), "b"]);
    assert!(env.installed("b"));
    env.run(&["add", s(&reg), "--exclude", "b"]);
    assert!(!env.installed("b"));
    assert!(!has_lock_item(&env.lock(), "b"), "{}", env.lock());
    assert_eq!(excluded_names(&env.lock()), ["b"]);

    env.run(&["update", "--yes"]);
    assert!(!env.installed("b"));
}

#[cfg(unix)]
#[test]
fn failed_exclude_removal_keeps_the_lock_entry() {
    use std::os::unix::fs::PermissionsExt;

    for schema in [3, 1] {
        let env = Env::new();
        let reg = env.registry("reg");
        write_skill(&reg, "d", "", "excluded");
        env.run(&["add", s(&reg), "d"]);
        let lock_path = env.consumer().join(".upskill-lock.json");
        let backup_path = env.consumer().join(".upskill-lock.json.v1");
        if schema == 1 {
            let mut legacy = env.lock();
            legacy["schema"] = serde_json::json!(1);
            legacy["items"][0].as_object_mut().unwrap().remove("files");
            fs::write(&lock_path, serde_json::to_string(&legacy).unwrap()).unwrap();
        }
        let before = fs::read_to_string(&lock_path).unwrap();
        let dir = env.consumer().join(".claude/skills/d");
        let original = fs::metadata(&dir).unwrap().permissions();
        fs::set_permissions(&dir, fs::Permissions::from_mode(0o555)).unwrap();
        // A privileged runner may still be able to delete a file here.
        if fs::write(dir.join("write-probe"), "").is_ok() {
            fs::set_permissions(&dir, original).unwrap();
            return;
        }
        let result = env.command(&["add", s(&reg), "--exclude", "d"]).output();
        fs::set_permissions(&dir, original).unwrap();
        let result = result.unwrap();

        assert_eq!(result.status.code(), Some(1), "{result:?}");
        assert!(
            String::from_utf8_lossy(&result.stderr).contains(".claude/skills/d/SKILL.md"),
            "{result:?}"
        );
        assert!(result.stdout.is_empty(), "{result:?}");
        if schema == 1 {
            // The adoption is saved before the first move, without the
            // exclude of the failed run.
            assert_eq!(env.lock()["schema"], 3);
            assert!(env.lock()["excludes"].is_null());
            assert_eq!(fs::read_to_string(&backup_path).unwrap(), before);
        } else {
            assert_eq!(fs::read_to_string(&lock_path).unwrap(), before);
            assert!(!backup_path.exists());
        }
        assert!(has_lock_item(&env.lock(), "d"));
        assert!(env.installed("d") && !env.installed("a"));

        write_skill(&reg, "a", "", "installed");
        env.run(&["add", s(&reg), "a", "--exclude", "d"]);
        assert!(!env.installed("d") && env.installed("a"));
        let after = env.lock();
        assert!(!has_lock_item(&after, "d"));
        assert_eq!(excluded_names(&after), ["d"]);
        assert_eq!(after["schema"], 3);
        if schema == 1 {
            assert_eq!(fs::read_to_string(&backup_path).unwrap(), before);
        }
    }
}

#[cfg(unix)]
#[test]
fn failed_exclude_removal_restores_files_already_moved() {
    use std::os::unix::fs::PermissionsExt;

    let env = Env::new();
    let reg = env.registry("reg");
    write_skill(&reg, "d", "", "excluded");
    let source_refs = reg.join("d/references");
    fs::create_dir(&source_refs).unwrap();
    fs::write(source_refs.join("note.md"), "reference\n").unwrap();
    env.run(&["add", s(&reg), "d"]);

    let lock_path = env.consumer().join(".upskill-lock.json");
    let before = fs::read(&lock_path).unwrap();
    let dir = env.consumer().join(".claude/skills/d");
    let entry = dir.join("SKILL.md");
    let entry_before = fs::read(&entry).unwrap();
    let refs = dir.join("references");
    let original = fs::metadata(&refs).unwrap().permissions();
    fs::set_permissions(&refs, fs::Permissions::from_mode(0o555)).unwrap();
    if fs::write(refs.join("write-probe"), "").is_ok() {
        fs::set_permissions(&refs, original).unwrap();
        return;
    }
    let result = env.command(&["add", s(&reg), "--exclude", "d"]).output();
    fs::set_permissions(&refs, original).unwrap();
    let result = result.unwrap();

    assert_eq!(result.status.code(), Some(1), "{result:?}");
    assert!(result.stdout.is_empty(), "{result:?}");
    assert!(
        String::from_utf8_lossy(&result.stderr).contains("d/references/note.md"),
        "{result:?}"
    );
    assert_eq!(fs::read(&lock_path).unwrap(), before);
    assert_eq!(
        fs::read(entry).expect("restore the skill entry"),
        entry_before
    );
    assert_eq!(
        fs::read(dir.join("references/note.md")).unwrap(),
        b"reference\n"
    );
    assert_eq!(fs::read_dir(dir).unwrap().count(), 2);
}

#[test]
fn failed_pending_journal_save_leaves_the_excluded_item_in_place() {
    let env = Env::new();
    let reg = env.registry("reg");
    write_skill(&reg, "a", "", "new");
    write_skill(&reg, "d", "", "excluded");
    env.run(&["add", s(&reg), "d"]);
    let lock_path = env.consumer().join(".upskill-lock.json");
    let before = fs::read(&lock_path).unwrap();
    fs::create_dir(lock_path.with_extension("json.tmp")).unwrap();

    let result = env
        .command(&["add", s(&reg), "a", "--exclude", "d"])
        .assert()
        .failure()
        .stderr(predicates::str::contains(".upskill-lock.json.tmp"));

    assert!(result.get_output().stdout.is_empty());
    assert_eq!(fs::read(&lock_path).unwrap(), before);
    assert!(env.installed("d") && !env.installed("a"));
}

#[test]
fn failed_final_save_restores_an_excluded_item() {
    let env = Env::new();
    let reg = env.registry("reg");
    write_skill(&reg, "d", "", "excluded");
    env.run(&["add", s(&reg), "d"]);
    let lock_path = env.consumer().join(".upskill-lock.json");
    let before = fs::read(&lock_path).unwrap();
    let stage = lock_path.with_extension("json.tmp");
    fs::create_dir(&stage).unwrap();

    env.command(&["add", s(&reg), "--exclude", "d"])
        .assert()
        .failure()
        .stderr(predicates::str::contains(".upskill-lock.json.tmp"));
    assert_eq!(fs::read(&lock_path).unwrap(), before);
    assert_skill_body(&env, "d", "excluded");

    fs::remove_dir(stage).unwrap();
    env.run(&["add", s(&reg), "--exclude", "d"]);
    assert!(!env.installed("d"));
    assert_eq!(excluded_names(&env.lock()), ["d"]);
}

#[test]
fn interruption_before_the_final_save_restores_an_excluded_item() {
    use upskill::pipeline::{AddOptions, install_with_lockfile_cancellable};
    use upskill::plugin::PluginScope;
    use upskill::select::{ClientSelection, SelectedClient};
    use upskill::source::InstallSource;

    let env = Env::new();
    let reg = env.registry("reg");
    write_skill(&reg, "a", "", "new");
    write_skill(&reg, "d", "", "excluded");
    env.run(&["add", s(&reg), "d"]);
    let target = env.consumer();
    let entry = target.join(".claude/skills/d/SKILL.md");
    let error = install_with_lockfile_cancellable(
        &InstallSource::LocalPath(reg.clone()),
        &target,
        &["a".into()],
        PluginScope::Project,
        &AddOptions {
            excludes: vec!["d".into()],
            selection: ClientSelection::restrict(&[SelectedClient::Claude]),
            ..Default::default()
        },
        || !entry.exists(),
    )
    .unwrap_err();
    assert!(error.to_string().contains("interrupted"), "{error:#}");
    assert_skill_body(&env, "d", "excluded");
    let lock = env.lock();
    assert!(has_lock_item(&lock, "d"));
    let a = lock["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|item| item["name"] == "a")
        .unwrap();
    assert!(!a["pending"].as_array().unwrap().is_empty());

    env.run(&["add", s(&reg), "a", "--exclude", "d"]);
    assert!(!env.installed("d") && env.installed("a"));
    assert_eq!(excluded_names(&env.lock()), ["d"]);
}

#[cfg(unix)]
#[test]
fn failed_exclusion_cleanup_warns_and_leaves_an_unowned_temporary_file() {
    use std::os::unix::fs::PermissionsExt;
    use upskill::pipeline::{AddOptions, install_with_lockfile_cancellable};
    use upskill::plugin::PluginScope;
    use upskill::source::InstallSource;

    let env = Env::new();
    let reg = env.registry("reg");
    write_skill(&reg, "d", "", "excluded");
    env.run(&["add", s(&reg), "d"]);
    let target = env.consumer();
    let dir = target.join(".claude/skills/d");
    let entry = dir.join("SKILL.md");
    let before = fs::read(&entry).unwrap();
    let original = fs::metadata(&dir).unwrap().permissions();
    let read_only = fs::Permissions::from_mode(0o555);
    fs::set_permissions(&dir, read_only.clone()).unwrap();
    let may_write = fs::write(dir.join("write-probe"), "").is_ok();
    fs::set_permissions(&dir, original.clone()).unwrap();
    if may_write {
        return;
    }

    let result = install_with_lockfile_cancellable(
        &InstallSource::LocalPath(reg.clone()),
        &target,
        &[],
        PluginScope::Project,
        &AddOptions {
            excludes: vec!["d".into()],
            ..Default::default()
        },
        || {
            if !entry.exists() {
                fs::set_permissions(&dir, read_only.clone()).unwrap();
            }
            false
        },
    );
    fs::set_permissions(&dir, original).unwrap();
    let report = result.unwrap();
    let files: Vec<_> = fs::read_dir(&dir)
        .unwrap()
        .map(|file| file.unwrap().path())
        .collect();
    let [temporary] = files.as_slice() else {
        panic!("expected one temporary file, found {files:?}");
    };
    assert_eq!(fs::read(temporary).unwrap(), before);
    let [warning] = report.exclusion_cleanup_warnings.as_slice() else {
        panic!(
            "expected one cleanup warning, found {:?}",
            report.exclusion_cleanup_warnings
        );
    };
    assert!(warning.contains(s(temporary)), "{warning}");
    assert!(!has_lock_item(&env.lock(), "d"));
    let doctor = || {
        common::upskill_cmd(&env.tmp.path().join("home"))
            .current_dir(&target)
            .args(["doctor", "--project"])
            .assert()
            .success();
    };
    doctor();
    env.run(&["add", s(&reg), "d"]);
    doctor();
    assert!(entry.is_file() && temporary.is_file());
}

/// Stops `add --exclude d` after the move and before the final save, without
/// any of its error handling: the unwinding skips the restore, as a kill does.
fn kill_exclusion_after_the_move(env: &Env, reg: &Path) {
    use upskill::pipeline::{AddOptions, install_with_lockfile_cancellable};
    use upskill::plugin::PluginScope;
    use upskill::source::InstallSource;

    let target = env.consumer();
    let entry = target.join(".claude/skills/d/SKILL.md");
    let killed = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let _ = install_with_lockfile_cancellable(
            &InstallSource::LocalPath(reg.to_path_buf()),
            &target,
            &[],
            PluginScope::Project,
            &AddOptions {
                excludes: vec!["d".into()],
                ..Default::default()
            },
            || {
                assert!(entry.exists(), "killed");
                false
            },
        );
    }));
    assert!(killed.is_err());
    assert!(!entry.exists());
    assert!(has_lock_item(&env.lock(), "d"));
}

fn setup_killed_exclusion(schema: u32) -> (Env, PathBuf) {
    let env = Env::new();
    let reg = env.registry("reg");
    write_skill(&reg, "d", "", "excluded");
    fs::create_dir(reg.join("d/references")).unwrap();
    fs::write(reg.join("d/references/note.md"), "reference\n").unwrap();
    env.run(&["add", s(&reg), "d"]);
    if schema == 1 {
        let mut legacy = env.lock();
        legacy["schema"] = serde_json::json!(1);
        legacy["items"][0].as_object_mut().unwrap().remove("files");
        fs::write(
            env.consumer().join(".upskill-lock.json"),
            legacy.to_string(),
        )
        .unwrap();
    }
    kill_exclusion_after_the_move(&env, &reg);
    (env, reg)
}

#[test]
fn a_killed_exclusion_is_completed_by_the_same_command() {
    for schema in [3, 1] {
        let (env, reg) = setup_killed_exclusion(schema);
        env.run(&["add", s(&reg), "--exclude", "d"]);
        assert!(!env.installed("d"));
        assert!(!has_lock_item(&env.lock(), "d"));
        assert_eq!(excluded_names(&env.lock()), ["d"]);
    }
}

#[test]
fn a_killed_exclusion_is_undone_by_another_add() {
    let (env, reg) = setup_killed_exclusion(3);
    write_skill(&reg, "a", "", "other");
    env.run(&["add", s(&reg), "a"]);
    assert_skill_body(&env, "d", "excluded");
    let dir = env.consumer().join(".claude/skills/d");
    assert_eq!(
        fs::read(dir.join("references/note.md")).unwrap(),
        b"reference\n"
    );
    assert_eq!(fs::read_dir(&dir).unwrap().count(), 2);
    assert_eq!(fs::read_dir(dir.join("references")).unwrap().count(), 1);
}

/// A rule is a file in a kind directory, whose temporary files `remove` does
/// not clean up: only the recovery finds it.
#[test]
fn remove_after_a_killed_exclusion_leaves_no_file() {
    use sha2::{Digest, Sha256};

    let env = Env::new();
    let reg = env.registry("reg");
    write_foo_rule(&reg);
    env.run(&["add", s(&reg), "foo"]);
    let rules = env.consumer().join(".claude/rules");
    let [entry] = &fs::read_dir(&rules)
        .unwrap()
        .map(|file| file.unwrap())
        .collect::<Vec<_>>()[..]
    else {
        panic!("expected one rule file");
    };
    let hash: String = Sha256::digest(entry.file_name().as_encoded_bytes())
        .iter()
        .take(8)
        .map(|byte| format!("{byte:02x}"))
        .collect();
    let temporary = rules.join(format!(".upskill-excluded-{hash}.tmp"));
    fs::rename(entry.path(), &temporary).unwrap();

    common::upskill_cmd(&env.tmp.path().join("home"))
        .current_dir(env.consumer())
        .args(["remove", "foo", "--project"])
        .assert()
        .success();
    assert!(!temporary.exists() && !entry.path().exists());
}

#[test]
fn recovery_keeps_a_recreated_file_and_a_changed_temporary_file() {
    let (env, reg) = setup_killed_exclusion(3);
    let dir = env.consumer().join(".claude/skills/d");
    fs::write(dir.join("SKILL.md"), "mine\n").unwrap();
    let temporary = fs::read_dir(dir.join("references"))
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    fs::write(&temporary, "changed\n").unwrap();
    write_skill(&reg, "a", "", "other");
    env.run(&["add", s(&reg), "a"]);
    assert_eq!(fs::read(dir.join("SKILL.md")).unwrap(), b"mine\n");
    assert_eq!(fs::read(temporary).unwrap(), b"changed\n");
}

#[test]
fn an_exclusion_leftover_does_not_block_a_file_at_its_directory() {
    let env = Env::new();
    let reg = env.registry("reg");
    write_skill(&reg, "d", "", "excluded");
    let refs = reg.join("d/references");
    fs::create_dir(&refs).unwrap();
    fs::write(refs.join("note.md"), "reference\n").unwrap();
    env.run(&["add", s(&reg), "d"]);
    env.run(&["add", s(&reg), "--exclude", "d"]);
    let installed = env.consumer().join(".claude/skills/d/references");
    fs::create_dir_all(&installed).unwrap();
    let leftover = installed.join(".upskill-excluded-0123456789abcdef.tmp");
    fs::write(&leftover, "old\n").unwrap();

    let doctor = common::upskill_cmd(&env.tmp.path().join("home"))
        .current_dir(env.consumer())
        .args(["doctor", "--project"])
        .assert()
        .success();
    assert!(stdout_of(&doctor).contains(".upskill-excluded-0123456789abcdef.tmp"));

    fs::remove_dir_all(&refs).unwrap();
    fs::write(&refs, "a file now\n").unwrap();
    // A file of the user still blocks the install, and nothing is deleted.
    fs::write(installed.join("mine.md"), "mine\n").unwrap();
    env.command(&["add", s(&reg), "d"]).assert().failure();
    assert!(leftover.is_file());
    fs::remove_file(installed.join("mine.md")).unwrap();

    env.run(&["add", s(&reg), "d"]);
    assert_eq!(fs::read(&installed).unwrap(), b"a file now\n");
}

#[test]
fn a_failed_hand_shake_write_restores_the_excluded_item() {
    let env = Env::new();
    let reg = env.registry("reg");
    write_skill(&reg, "d", "", "excluded");
    env.run(&["add", s(&reg), "d"]);
    let lock_path = env.consumer().join(".upskill-lock.json");
    let before = fs::read(&lock_path).unwrap();
    let rules = env.registry("rules");
    write_foo_rule(&rules);
    write_skill(&rules, "x", "", "from the rule source");
    env.run(&["add", s(&rules)]);
    let with_rule = fs::read(&lock_path).unwrap();
    assert_ne!(before, with_rule);
    fs::write(env.consumer().join("opencode.json"), "not json").unwrap();

    env.command(&["add", s(&rules), "--exclude", "x"])
        .assert()
        .failure()
        .stderr(predicates::str::contains("opencode.json"));
    assert_eq!(fs::read(&lock_path).unwrap(), with_rule);
    assert_skill_body(&env, "x", "from the rule source");
}

#[cfg(unix)]
#[test]
fn a_failed_exclusion_configures_no_mcp_server() {
    use std::os::unix::fs::PermissionsExt;

    let env = Env::new();
    let reg = env.registry("reg");
    write_skill(&reg, "a", "", "first");
    write_skill(&reg, "d", "", "excluded");
    write_bundle(&reg, "b.bundle.yaml", &["a", "d"]);
    let bundle = reg.join("b.bundle.yaml");
    env.run(&["add", s(&bundle)]);
    let yaml = fs::read_to_string(&bundle).unwrap();
    fs::write(
        &bundle,
        format!("{yaml}mcps:\n  srv:\n    local:\n      command: npx\n"),
    )
    .unwrap();

    // Without the `claude` CLI, the server goes to `.mcp.json`.
    let bin = env.registry("empty-bin");
    let args = ["add", s(&bundle), "--exclude", "d"];
    let dir = env.consumer().join(".claude/skills/d");
    let original = fs::metadata(&dir).unwrap().permissions();
    fs::set_permissions(&dir, fs::Permissions::from_mode(0o555)).unwrap();
    if fs::write(dir.join("write-probe"), "").is_ok() {
        fs::set_permissions(&dir, original).unwrap();
        return;
    }
    let result = env.command(&args).env("PATH", &bin).output();
    fs::set_permissions(&dir, original).unwrap();
    assert_eq!(result.unwrap().status.code(), Some(1));
    let mcp = env.consumer().join(".mcp.json");
    assert!(!mcp.exists());

    env.command(&args).env("PATH", &bin).assert().success();
    assert!(mcp.is_file() && !env.installed("d"));
    assert_eq!(env.lock()["mcps"][0]["name"], "srv");
}

#[test]
fn recording_an_exclude_keeps_schema_three() {
    let env = Env::new();
    let reg = env.registry("reg");
    write_skill(&reg, "d", "", "first");
    env.run(&["add", s(&reg), "d"]);
    let before = env.lock();
    assert_eq!(before["schema"], 3);
    assert!(before.get("excludes").is_none());

    env.run(&["add", s(&reg), "--exclude", "d"]);

    let after = env.lock();
    assert_eq!(after["schema"], 3);
    assert_eq!(excluded_names(&after), ["d"]);
}

#[test]
fn an_exclude_keeps_the_replacement_installed_under_the_same_alias() {
    let env = Env::new();
    let reg = env.registry("reg");
    write_skill(&reg, "a", "", "replacement");
    write_skill(&reg, "d", "", "excluded");
    env.run(&["add", s(&reg), "d", "--as", "d=tool"]);

    let out = env.run(&["add", s(&reg), "a", "--as", "a=tool", "--exclude", "d"]);

    assert_skill_body(&env, "tool", "replacement");
    let lock = env.lock();
    assert_eq!(lock_item(&lock, "tool")["source_name"], "a");
    assert!(!stdout_of(&out).contains("removed — excluded"));
    assert_eq!(excluded_names(&lock), ["d"]);
}

#[test]
fn add_removes_only_the_excluded_member_of_a_group() {
    let env = Env::new();
    let reg = env.registry("reg");
    let dir = reg.join("g");
    fs::create_dir_all(&dir).unwrap();
    fs::write(
        dir.join("SKILL.md"),
        "---\nschema: 1\nname: g\ndescription: group skill.\n---\n\n# g\n",
    )
    .unwrap();
    fs::write(
        dir.join("RULE.md"),
        "---\nschema: 1\nname: g-rule\ndescription: group rule.\n---\n\n# g\n",
    )
    .unwrap();
    env.run(&["add", s(&reg)]);
    assert!(env.installed("g"));
    let rule = env.consumer().join(".claude/rules/g-rule.md");
    assert!(rule.exists());

    env.run(&["add", s(&reg), "--exclude", "g"]);

    assert!(!env.installed("g"));
    assert!(rule.exists(), "the member that is not excluded stays");
    assert!(has_lock_item(&env.lock(), "g-rule"), "{}", env.lock());
    assert!(!has_lock_item(&env.lock(), "g"), "{}", env.lock());
}

#[test]
fn add_that_removes_an_excluded_bundle_member_keeps_the_bundle_record() {
    let env = Env::new();
    let reg = env.registry("reg");
    write_skill(&reg, "a", "", "first");
    write_skill(&reg, "d", "", "first");
    write_bundle(&reg, "b.bundle.yaml", &["a", "d"]);
    let bundle = reg.join("b.bundle.yaml");
    env.run(&["add", s(&bundle)]);
    assert!(env.installed("a") && env.installed("d"));

    env.run(&["add", s(&bundle), "--exclude", "d"]);
    let lock = env.lock();
    assert!(env.installed("a") && !env.installed("d"));
    assert_eq!(lock["bundles"].as_array().unwrap().len(), 1, "{lock}");
    assert!(!has_lock_item(&lock, "d"), "{lock}");

    write_skill(&reg, "a", "", "second");
    env.run(&["update", "--yes"]);
    let lock = env.lock();
    assert!(env.installed("a") && !env.installed("d"));
    assert_eq!(lock["bundles"].as_array().unwrap().len(), 1, "{lock}");
}

#[test]
fn add_reports_each_installed_item_that_it_removes_as_excluded() {
    let env = Env::new();
    let reg = env.registry("reg");
    write_skill(&reg, "a", "", "first");
    write_skill(&reg, "d", "", "first");
    env.run(&["add", s(&reg)]);

    let stdout = stdout_of(&env.run(&["add", s(&reg), "--exclude", "d"]));
    let lines: Vec<&str> = stdout
        .lines()
        .filter(|l| l.contains("removed — excluded"))
        .collect();
    assert_eq!(lines, ["removed — excluded skill d"], "{stdout}");
}

#[test]
fn an_add_that_installs_nothing_still_records_the_exclude() {
    let env = Env::new();
    let reg = env.registry("reg");
    write_skill(&reg, "b", "", "first");
    env.run(&["add", s(&reg), "--exclude", "b"]);

    assert!(!env.installed("b"));
    assert_eq!(env.lock()["excludes"], serde_json::json!(["b"]));
    common::upskill_cmd(&env.tmp.path().join("home"))
        .current_dir(env.consumer())
        .args(["doctor", "--project"])
        .assert()
        .success();
}

fn lock_item<'a>(lock: &'a serde_json::Value, name: &str) -> &'a serde_json::Value {
    lock["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|i| i["name"] == name)
        .unwrap()
}

fn required_by_is_empty(item: &serde_json::Value) -> bool {
    item.get("required_by")
        .and_then(|r| r.as_array())
        .is_none_or(|a| a.is_empty())
}

#[test]
fn an_excluded_dependency_gets_no_required_by_link_on_a_direct_install() {
    let env = Env::new();
    let (reg, dep) = cross_source_setup(&env);
    env.run(&["add", s(&dep), "d"]);
    env.run(&["add", s(&reg), "r", "--exclude", "d"]);

    let lock = env.lock();
    let d = lock_item(&lock, "d");
    assert_eq!(
        d["source"].as_str().unwrap(),
        format!("local:{}", dep.display()),
        "{lock}"
    );
    assert!(required_by_is_empty(d), "{lock}");

    env.run(&["update", "--yes"]);
    let lock = env.lock();
    assert!(env.installed("d"));
    assert!(required_by_is_empty(lock_item(&lock, "d")), "{lock}");
}

#[test]
fn an_excluded_dependency_required_by_another_source_stays_out() {
    let env = Env::new();
    let (reg, dep) = cross_source_setup(&env);
    env.run(&["add", s(&reg), "r", "--exclude", "d"]);

    write_skill(&reg, "r", &cross_requires(&dep), "second");
    env.run(&["update", "--yes"]);
    assert!(!env.installed("d"));
    assert!(!has_lock_item(&env.lock(), "d"), "{}", env.lock());

    let stdout = stdout_of(&env.run(&["update", "--yes"]));
    assert!(!env.installed("d"));
    assert!(!stdout.contains("removed"), "{stdout}");
}

#[test]
fn an_excluded_cross_source_transitive_dependency_stays_out() {
    let env = Env::new();
    let reg = env.registry("reg");
    let dep = env.registry("dep");
    write_skill(&dep, "d", "", "dependency");
    write_skill(&dep, "m", "requires:\n  skills: [d]\n", "middle");
    write_skill(
        &reg,
        "r",
        &format!(
            "requires:\n  skills: [{{ name: m, source: {} }}]\n",
            s(&dep)
        ),
        "first",
    );
    env.run(&["add", s(&reg), "r", "--exclude", "d"]);

    assert!(env.installed("r") && env.installed("m"));
    assert!(!env.installed("d"));
    assert!(!has_lock_item(&env.lock(), "d"), "{}", env.lock());
}

#[test]
fn an_excluded_member_of_a_required_bundle_stays_out() {
    let env = Env::new();
    let reg = env.registry("reg");
    write_skill(&reg, "a", "", "first");
    write_skill(&reg, "d", "", "first");
    write_skill(&reg, "e", "", "first");
    write_bundle(&reg, "inner.bundle.yaml", &["d", "e"]);
    write_bundle(&reg, "outer.bundle.yaml", &["a"]);
    let outer = reg.join("outer.bundle.yaml");
    let text = fs::read_to_string(&outer).unwrap();
    fs::write(&outer, format!("{text}requires:\n  - name: inner\n")).unwrap();

    env.run(&["add", s(&outer), "--exclude", "d"]);
    assert!(env.installed("a") && env.installed("e"));
    assert!(!env.installed("d"));
    assert!(!has_lock_item(&env.lock(), "d"), "{}", env.lock());
}

/// Runs `doctor --project --json` and returns the names in
/// `orphaned_dependencies`, sorted.
fn orphaned_dependencies(env: &Env) -> Vec<String> {
    let out = common::upskill_cmd(&env.tmp.path().join("home"))
        .current_dir(env.consumer())
        .args(["doctor", "--project", "--json"])
        .assert()
        .success();
    let stdout = String::from_utf8(out.get_output().stdout.clone()).unwrap();
    let document: serde_json::Value = serde_json::from_str(&stdout)
        .unwrap_or_else(|e| panic!("invalid JSON: {e}\nstdout was:\n{stdout}"));
    let mut names: Vec<String> = document["scopes"][0]["orphaned_dependencies"]
        .as_array()
        .unwrap_or_else(|| panic!("no orphaned_dependencies array: {document}"))
        .iter()
        .map(|d| d["name"].as_str().unwrap().to_string())
        .collect();
    names.sort();
    names
}

fn required_by(env: &Env, name: &str) -> serde_json::Value {
    lock_item(&env.lock(), name)["required_by"].clone()
}

fn remove_item(env: &Env, name: &str) {
    common::upskill_cmd(&env.tmp.path().join("home"))
        .current_dir(env.consumer())
        .args(["remove", name, "--project"])
        .assert()
        .success();
}

#[test]
fn add_that_removes_an_excluded_item_keeps_the_link_and_doctor_reports_the_orphan() {
    let env = Env::new();
    let reg = env.registry("reg");
    write_skill(&reg, "e", "", "dependency");
    write_skill(&reg, "d", "requires:\n  skills: [e]\n", "first");
    write_skill(&reg, "x", "", "other");
    env.run(&["add", s(&reg), "d"]);
    assert_eq!(required_by(&env, "e"), serde_json::json!(["skill:d"]));

    env.run(&["add", s(&reg), "x", "--exclude", "d"]);

    let lock = env.lock();
    assert!(!has_lock_item(&lock, "d"), "{lock}");
    assert!(env.installed("e") && !env.installed("d"));
    assert_eq!(required_by(&env, "e"), serde_json::json!(["skill:d"]));
    assert_eq!(orphaned_dependencies(&env), ["e"]);

    env.run(&["update", "--yes"]);
    assert!(env.installed("e"), "{}", env.lock());
    assert_eq!(required_by(&env, "e"), serde_json::json!(["skill:d"]));
    assert_eq!(orphaned_dependencies(&env), ["e"]);
}

#[test]
fn a_dependency_that_a_remaining_item_also_requires_is_no_orphan_after_an_exclude() {
    let env = Env::new();
    let reg = env.registry("reg");
    write_skill(&reg, "e", "", "dependency");
    write_skill(&reg, "d", "requires:\n  skills: [e]\n", "first");
    write_skill(&reg, "y", "requires:\n  skills: [e]\n", "first");
    write_skill(&reg, "x", "", "other");
    env.run(&["add", s(&reg), "d", "y"]);
    env.run(&["add", s(&reg), "x", "--exclude", "d"]);

    assert!(!env.installed("d"));
    assert_eq!(
        required_by(&env, "e"),
        serde_json::json!(["skill:d", "skill:y"])
    );
    assert!(orphaned_dependencies(&env).is_empty());
}

#[test]
fn an_exclude_reports_only_the_direct_dependency_of_the_removed_item() {
    let env = Env::new();
    let reg = env.registry("reg");
    write_skill(&reg, "f", "", "dependency");
    write_skill(&reg, "e", "requires:\n  skills: [f]\n", "dependency");
    write_skill(&reg, "d", "requires:\n  skills: [e]\n", "first");
    write_skill(&reg, "x", "", "other");
    env.run(&["add", s(&reg), "d"]);
    env.run(&["add", s(&reg), "x", "--exclude", "d"]);

    assert!(env.installed("e") && env.installed("f"));
    assert_eq!(required_by(&env, "e"), serde_json::json!(["skill:d"]));
    assert_eq!(required_by(&env, "f"), serde_json::json!(["skill:e"]));
    assert_eq!(orphaned_dependencies(&env), ["e"]);
}

#[test]
fn a_cross_source_dependency_keeps_its_link_after_an_exclude() {
    let env = Env::new();
    let reg = env.registry("reg");
    let dep = env.registry("dep");
    write_skill(&dep, "e", "", "dependency");
    write_skill(
        &reg,
        "d",
        &format!(
            "requires:\n  skills: [{{ name: e, source: {} }}]\n",
            s(&dep)
        ),
        "first",
    );
    write_skill(&reg, "x", "", "other");
    env.run(&["add", s(&reg), "d"]);
    assert_eq!(required_by(&env, "e"), serde_json::json!(["skill:d"]));

    env.run(&["add", s(&reg), "x", "--exclude", "d"]);
    assert!(!env.installed("d") && env.installed("e"));
    assert_eq!(required_by(&env, "e"), serde_json::json!(["skill:d"]));
    assert_eq!(orphaned_dependencies(&env), ["e"]);

    env.run(&["update", "--yes"]);
    assert!(env.installed("e"), "{}", env.lock());
    assert_eq!(required_by(&env, "e"), serde_json::json!(["skill:d"]));
    assert_eq!(orphaned_dependencies(&env), ["e"]);
}

#[test]
fn an_exclude_and_remove_do_not_make_a_direct_item_an_orphan() {
    let setup = |env: &Env| {
        let reg = env.registry("reg");
        write_skill(&reg, "e", "", "dependency");
        write_skill(&reg, "d", "requires:\n  skills: [e]\n", "first");
        write_skill(&reg, "x", "", "other");
        write_bundle(&reg, "b.bundle.yaml", &["x"]);
        env.run(&["add", s(&reg), "e"]);
        let after_e = required_by_is_empty(lock_item(&env.lock(), "e"));
        assert!(after_e, "installed by name has no requirer");
        env.run(&["add", s(&reg), "d"]);
        assert_eq!(required_by(env, "e"), serde_json::json!(["skill:d"]));
        env.run(&["add", s(&reg), "b"]);
        reg
    };

    let excluded = Env::new();
    let reg = setup(&excluded);
    excluded.run(&["add", s(&reg), "x", "--exclude", "d"]);

    let removed = Env::new();
    let removed_reg = setup(&removed);
    remove_item(&removed, "d");

    for (env, reg) in [(&excluded, reg), (&removed, removed_reg)] {
        assert_eq!(lock_item(&env.lock(), "e")["direct"], true);
        assert!(orphaned_dependencies(env).is_empty());
        write_skill(&reg, "e", "", "refreshed direct skill");
        env.run(&["update", "--yes"]);
        assert_skill_body(env, "e", "refreshed direct skill");
        assert_eq!(required_by(env, "e"), serde_json::json!(["skill:d"]));
        assert!(orphaned_dependencies(env).is_empty());
    }
}

#[test]
fn an_exclude_of_an_item_that_is_not_installed_leaves_the_links_unchanged() {
    let env = Env::new();
    let reg = env.registry("reg");
    write_skill(&reg, "e", "", "dependency");
    for name in ["d", "y"] {
        write_skill(&reg, name, "requires:\n  skills: [e]\n", "requirer");
    }
    write_skill(&reg, "x", "", "other");
    env.run(&["add", s(&reg), "d", "y"]);
    remove_item(&env, "d");
    let before = required_by(&env, "e");
    assert_eq!(before, serde_json::json!(["skill:d", "skill:y"]));

    let stdout = stdout_of(&env.run(&["add", s(&reg), "x", "--exclude", "d"]));
    assert!(!stdout.contains("removed — excluded"), "{stdout}");
    assert_eq!(required_by(&env, "e"), before);

    // Check both paths in one call: d is absent and y is removed by this add.
    let stdout = stdout_of(&env.run(&["add", s(&reg), "x", "--exclude", "d", "--exclude", "y"]));
    assert!(stdout.contains("removed — excluded skill y"), "{stdout}");
    assert!(!stdout.contains("removed — excluded skill d"), "{stdout}");
    assert_eq!(required_by(&env, "e"), before);
    assert_eq!(orphaned_dependencies(&env), ["e"]);
}

#[test]
fn a_directory_source_with_recorded_bundles_treats_exclude_and_remove_alike() {
    let run = |use_exclude: bool| -> (bool, serde_json::Value, Vec<String>, String) {
        let env = Env::new();
        let reg = env.registry("reg");
        write_skill(&reg, "e", "", "dependency");
        write_skill(&reg, "d", "requires:\n  skills: [e]\n", "first");
        write_skill(&reg, "a", "", "first");
        write_bundle(&reg, "b.bundle.yaml", &["a", "d"]);
        // A bundle install does not pull the dependencies of its members, so
        // `d` is installed first with its dependency `e`, then the bundle.
        env.run(&["add", s(&reg), "d"]);
        env.run(&["add", s(&reg), "b"]);
        assert!(env.installed("d") && env.installed("e"), "{}", env.lock());
        if use_exclude {
            env.run(&["add", s(&reg), "b", "--exclude", "d"]);
        } else {
            remove_item(&env, "d");
        }
        write_skill(&reg, "a", "", "second");
        write_skill(&reg, "e", "", "refreshed dependency");
        let out = stdout_of(&env.run(&["update", "--yes"]));
        // `update` reinstalls `e`, so the installed file holds the new text.
        let installed_e =
            fs::read_to_string(env.consumer().join(".claude/skills/e/SKILL.md")).unwrap();
        assert!(
            installed_e.contains("refreshed dependency"),
            "{installed_e}"
        );
        let lock = env.lock();
        let e_item = if has_lock_item(&lock, "e") {
            lock_item(&lock, "e")["required_by"].clone()
        } else {
            serde_json::Value::Null
        };
        (env.installed("e"), e_item, orphaned_dependencies(&env), out)
    };
    let exclude = run(true);
    let remove = run(false);
    for (label, result) in [("exclude", &exclude), ("remove", &remove)] {
        assert!(
            !result.3.contains("no longer in source"),
            "{label}: {}",
            result.3
        );
        assert!(result.0, "{label}: e must stay installed");
        assert_eq!(result.1, serde_json::json!(["skill:d"]), "{label}");
        assert_eq!(result.2, ["e"], "{label}");
    }
    assert_eq!(
        exclude.0, remove.0,
        "e kept differs: {exclude:?} {remove:?}"
    );
    assert_eq!(exclude.1, remove.1, "{exclude:?} {remove:?}");
    assert_eq!(exclude.2, remove.2, "{exclude:?} {remove:?}");
}

fn stderr_of(out: &Assert) -> String {
    String::from_utf8(out.get_output().stderr.clone()).unwrap()
}

#[test]
fn an_exclude_that_matches_nothing_is_refused() {
    let env = Env::new();
    let reg = env.registry("reg");
    write_skill(&reg, "a", "", "first");
    env.run(&["add", s(&reg), "a"]);
    let lock_path = env.consumer().join(".upskill-lock.json");
    let before = fs::read(&lock_path).unwrap();

    let out = common::upskill_cmd(&env.tmp.path().join("home"))
        .current_dir(env.consumer())
        .args(["add", s(&reg), "--exclude", "nothing-by-this-name"])
        .args(["--project", "--claude"])
        .assert()
        .code(2);

    let stderr = stderr_of(&out);
    assert!(stderr.contains("typo"), "{stderr}");
    assert!(stderr.contains("nothing-by-this-name"), "{stderr}");
    assert_eq!(fs::read(&lock_path).unwrap(), before);
    assert!(env.installed("a"));
}

#[test]
fn add_prints_each_excluded_item_once() {
    let env = Env::new();
    let reg = env.registry("reg");
    write_skill(&reg, "d", "", "dependency");
    write_skill(&reg, "r", "requires:\n  skills: [d]\n", "first");
    write_skill(&reg, "r2", "requires:\n  skills: [d]\n", "second");
    write_skill(&reg, "w", "", "whole source skip");
    let out = env.run(&["add", s(&reg), "--exclude", "d", "--exclude", "w"]);

    let stderr = stderr_of(&out);
    let lines: Vec<_> = stderr
        .lines()
        .filter(|l| l.starts_with("excluded "))
        .collect();
    assert_eq!(lines, ["excluded skill d", "excluded skill w"], "{stderr}");
    assert!(!env.installed("d"));
}

#[test]
fn an_item_removed_by_this_run_is_not_also_listed_as_excluded() {
    let env = Env::new();
    let reg = env.registry("reg");
    write_skill(&reg, "b", "", "first");
    write_skill(&reg, "c", "", "second");
    env.run(&["add", s(&reg), "b"]);
    let out = env.run(&["add", s(&reg), "--exclude", "b"]);

    let stderr = stderr_of(&out);
    let stdout = stdout_of(&out);
    assert!(stdout.contains("removed"), "{stdout}");
    assert!(!stderr.contains("excluded skill b"), "{stderr}");
}

#[test]
fn quiet_hides_the_excluded_lines() {
    let env = Env::new();
    let reg = env.registry("reg");
    write_skill(&reg, "a", "", "first");
    write_skill(&reg, "d", "", "first");
    let out = env.run(&["add", s(&reg), "--exclude", "d", "--quiet"]);

    let stderr = stderr_of(&out);
    assert!(!stderr.contains("excluded"), "{stderr}");
}

#[test]
fn quiet_keeps_the_modified_file_warning_and_hides_the_excluded_lines() {
    let env = Env::new();
    let reg = env.registry("reg");
    write_skill(&reg, "b", "", "first");
    write_skill(&reg, "d", "", "second");
    env.run(&["add", s(&reg), "b"]);
    fs::write(env.consumer().join(".claude/skills/b/SKILL.md"), "edited").unwrap();

    let out = env.run(&[
        "add",
        s(&reg),
        "--exclude",
        "b",
        "--exclude",
        "d",
        "--quiet",
    ]);

    let stderr = stderr_of(&out);
    assert!(
        stderr
            .lines()
            .any(|line| line == "kept — excluded skill b: .claude/skills/b/SKILL.md was modified"),
        "{stderr}"
    );
    assert!(
        !stderr.lines().any(|line| line.starts_with("excluded ")),
        "{stderr}"
    );
    assert!(env.installed("b") && !env.installed("d"));
}

#[test]
fn update_prints_the_items_that_an_exclude_keeps_out() {
    let env = Env::new();
    let reg = env.registry("reg");
    write_skill(&reg, "d", "", "dependency");
    write_skill(&reg, "r", "requires:\n  skills: [d]\n", "first");
    write_skill(&reg, "x", "", "other");
    env.run(&["add", s(&reg), "r", "x", "--exclude", "d"]);

    let stderr = stderr_of(&env.run(&["update", "--yes"]));
    assert_eq!(stderr.matches("excluded skill d").count(), 1, "{stderr}");
    let stderr = stderr_of(&env.run(&["update", "--dry-run"]));
    assert!(stderr.contains("excluded skill d"), "{stderr}");
    let stderr = stderr_of(&env.run(&["update", "--yes", "--quiet"]));
    assert!(!stderr.contains("excluded"), "{stderr}");
}

#[test]
fn update_prints_an_excluded_dependency_once_across_sources() {
    let env = Env::new();
    let (reg, dep) = cross_source_setup(&env);
    let second = env.registry("second");
    write_skill(&second, "r2", &cross_requires(&dep), "second");
    env.run(&["add", s(&reg), "r", "--exclude", "d"]);
    env.run(&["add", s(&second), "r2"]);

    let stderr = stderr_of(&env.run(&["update", "--yes"]));
    let lines: Vec<_> = stderr
        .lines()
        .filter(|l| l.starts_with("excluded "))
        .collect();
    assert_eq!(lines, ["excluded skill d"], "{stderr}");
}

#[test]
fn add_warns_for_each_modified_file_of_a_kept_item() {
    let env = Env::new();
    let reg = env.registry("reg");
    write_skill(&reg, "b", "", "first");
    fs::create_dir_all(reg.join("b/references")).unwrap();
    fs::write(reg.join("b/references/note.md"), "source note\n").unwrap();
    env.run(&["add", s(&reg), "b"]);
    let file = env.consumer().join(".claude/skills/b/SKILL.md");
    let note = env.consumer().join(".claude/skills/b/references/note.md");
    fs::write(&file, "local edit\n").unwrap();
    fs::write(&note, "local note\n").unwrap();

    let out = env.run(&["add", s(&reg), "--exclude", "b"]);
    let stdout = stdout_of(&out);
    let stderr = stderr_of(&out);
    assert!(!stdout.contains("removed — excluded"), "{stdout}");
    let lines: Vec<_> = stderr
        .lines()
        .filter(|l| l.contains("excluded skill b"))
        .collect();
    assert_eq!(
        lines,
        [
            "kept — excluded skill b: .claude/skills/b/SKILL.md was modified",
            "kept — excluded skill b: .claude/skills/b/references/note.md was modified",
        ],
        "{stderr}"
    );
    assert_eq!(fs::read_to_string(&file).unwrap(), "local edit\n");
    assert_eq!(fs::read_to_string(&note).unwrap(), "local note\n");
    assert!(has_lock_item(&env.lock(), "b"), "{}", env.lock());
    assert_eq!(excluded_names(&env.lock()), ["b"]);
}

#[test]
fn a_kept_alias_has_no_separate_excluded_line_under_its_source_name() {
    let env = Env::new();
    let reg = env.registry("reg");
    write_skill(&reg, "b", "", "first");
    env.run(&["add", s(&reg), "b", "--as", "b=alias"]);
    fs::write(
        env.consumer().join(".claude/skills/alias/SKILL.md"),
        "edited",
    )
    .unwrap();

    let stderr = stderr_of(&env.run(&["add", s(&reg), "--exclude", "b"]));

    let lines: Vec<_> = stderr.lines().filter(|l| l.contains("excluded ")).collect();
    assert_eq!(
        lines,
        ["kept — excluded skill alias: .claude/skills/alias/SKILL.md was modified"],
        "{stderr}"
    );
    assert!(env.installed("alias"));
}

#[test]
fn add_with_a_kind_removes_only_the_excluded_item_of_that_kind() {
    for (kind, remaining) in [("skill", "rule"), ("rule", "skill")] {
        let env = Env::new();
        let reg = env.registry("reg");
        write_skill(&reg, "foo", "", "skill");
        write_foo_rule(&reg);
        env.run(&["add", s(&reg)]);
        let rule = env.consumer().join(".claude/rules/foo.md");
        assert!(env.installed("foo") && rule.exists());

        let stdout = stdout_of(&env.run(&["add", s(&reg), "--kind", kind, "--exclude", "foo"]));
        let lines: Vec<_> = stdout
            .lines()
            .filter(|l| l.starts_with("removed — excluded "))
            .collect();
        assert_eq!(
            lines,
            [format!("removed — excluded {kind} foo")],
            "{stdout}"
        );
        assert_eq!(env.installed("foo"), remaining == "skill");
        assert_eq!(rule.exists(), remaining == "rule");
        let lock = env.lock();
        let items = lock["items"].as_array().unwrap();
        assert_eq!(items.len(), 1, "{lock}");
        assert_eq!(items[0]["kind"], remaining, "{lock}");
        assert_eq!(items[0]["name"], "foo", "{lock}");
    }
}

#[test]
fn whole_source_exclude_report_respects_kind() {
    let env = Env::new();
    let reg = env.registry("reg");
    write_skill(&reg, "foo", "", "skill");
    write_foo_rule(&reg);

    for kind in ["skill", "rule"] {
        let stderr = stderr_of(&env.run(&["add", s(&reg), "--kind", kind, "--exclude", "foo"]));
        let lines: Vec<_> = stderr
            .lines()
            .filter(|l| l.starts_with("excluded "))
            .collect();
        assert_eq!(lines, [format!("excluded {kind} foo")], "{stderr}");
    }
}

#[test]
fn an_excluded_dependency_of_another_source_is_not_fetched() {
    let env = Env::new();
    let (reg, dep) = cross_source_setup(&env);
    fs::remove_dir_all(&dep).unwrap();
    env.run(&["add", s(&reg), "r", "--exclude", "d"]);
    assert!(env.installed("r") && !env.installed("d"));
}

#[test]
fn an_excluded_dependency_does_not_pull_its_own_requires() {
    let env = Env::new();
    let reg = env.registry("reg");
    write_skill(&reg, "r", "requires:\n  skills: [d]\n", "root");
    write_skill(&reg, "d", "requires:\n  skills: [leaf]\n", "dependency");
    write_skill(&reg, "leaf", "", "transitive dependency");

    let stderr = stderr_of(&env.run(&["add", s(&reg), "r", "--exclude", "d"]));
    let lock = env.lock();
    assert!(env.installed("r"));
    for name in ["d", "leaf"] {
        assert!(
            !env.installed(name) && !has_lock_item(&lock, name),
            "{lock}"
        );
    }
    let lines: Vec<_> = stderr
        .lines()
        .filter(|l| l.starts_with("excluded "))
        .collect();
    assert_eq!(lines, ["excluded skill d"], "{stderr}");
}

#[test]
fn update_keeps_a_bundle_member_installed_by_name_that_another_add_excludes() {
    let env = Env::new();
    let reg = env.registry("reg");
    write_skill(&reg, "a", "", "first");
    write_skill(&reg, "d", "", "first");
    write_bundle(&reg, "b.bundle.yaml", &["a", "d"]);
    env.run(&["add", s(&reg), "b"]);
    env.run(&["add", s(&reg), "d"]);
    let other = env.registry("other");
    write_skill(
        &other,
        "o",
        &format!(
            "requires:\n  skills: [{{ name: d, source: {} }}]\n",
            s(&reg)
        ),
        "other",
    );
    env.run(&["add", s(&other), "o", "--exclude", "d"]);
    assert_eq!(excluded_names(&env.lock()), ["d"]);
    assert!(env.installed("d"));

    write_skill(&reg, "a", "", "second");
    env.run(&["update", "--yes"]);
    assert!(env.installed("d"));
    assert!(has_lock_item(&env.lock(), "d"), "{}", env.lock());
}

#[test]
fn update_keeps_an_aliased_bundle_member_that_another_add_excludes() {
    let env = Env::new();
    let reg = env.registry("reg");
    write_skill(&reg, "a", "", "first");
    write_skill(&reg, "d", "", "first");
    write_bundle(&reg, "b.bundle.yaml", &["a", "d"]);
    env.run(&["add", s(&reg), "b", "--as", "d=dd"]);
    assert!(env.installed("dd"));
    let other = env.registry("other");
    write_skill(
        &other,
        "o",
        &format!(
            "requires:\n  skills: [{{ name: d, source: {} }}]\n",
            s(&reg)
        ),
        "other",
    );
    env.run(&["add", s(&other), "o", "--exclude", "d"]);
    assert_eq!(excluded_names(&env.lock()), ["d"]);
    assert!(env.installed("dd"));

    write_skill(&reg, "a", "", "second");
    env.run(&["update", "--yes"]);
    assert!(env.installed("dd"));
    assert!(has_lock_item(&env.lock(), "dd"), "{}", env.lock());
}

#[test]
fn add_keeps_the_required_by_link_to_an_excluded_item_with_a_modified_file() {
    let env = Env::new();
    let reg = env.registry("reg");
    write_skill(&reg, "d", "", "dependency");
    write_skill(&reg, "e", "requires:\n  skills: [d]\n", "first");
    write_skill(&reg, "x", "", "unrelated");
    env.run(&["add", s(&reg), "e"]);
    assert!(!required_by_is_empty(lock_item(&env.lock(), "d")));
    let file = env.consumer().join(".claude/skills/e/SKILL.md");
    fs::write(&file, "local edit\n").unwrap();

    env.run(&["add", s(&reg), "x", "--exclude", "e"]);

    let lock = env.lock();
    assert_eq!(fs::read_to_string(&file).unwrap(), "local edit\n");
    assert!(has_lock_item(&lock, "e"), "{lock}");
    assert!(!required_by_is_empty(lock_item(&lock, "d")), "{lock}");
}

#[test]
fn add_that_names_and_excludes_an_installed_item_keeps_it_installed() {
    let env = Env::new();
    let reg = env.registry("reg");
    write_skill(&reg, "d", "", "first");
    env.run(&["add", s(&reg), "d"]);
    assert!(env.installed("d"));

    env.run(&["add", s(&reg), "d", "--exclude", "d"]);

    assert!(env.installed("d"));
    assert!(has_lock_item(&env.lock(), "d"), "{}", env.lock());
    assert_eq!(excluded_names(&env.lock()), ["d"]);
}

#[test]
fn add_removes_an_aliased_excluded_item_by_its_source_name() {
    let env = Env::new();
    let reg = env.registry("reg");
    write_skill(&reg, "b", "", "first");
    env.run(&["add", s(&reg), "b", "--as", "bb"]);
    assert!(env.installed("bb"));
    let stdout = stdout_of(&env.run(&["add", s(&reg), "--exclude", "b"]));
    assert!(!env.installed("bb"));
    assert!(!has_lock_item(&env.lock(), "bb"), "{}", env.lock());
    assert!(stdout.contains("removed — excluded skill bb"), "{stdout}");
}

#[test]
fn remove_keeps_the_recorded_excludes() {
    let env = Env::new();
    let reg = env.registry("reg");
    write_skill(&reg, "d", "", "dependency");
    write_skill(&reg, "r", "requires:\n  skills: [d]\n", "first");
    env.run(&["add", s(&reg), "r", "--exclude", "d"]);
    common::upskill_cmd(&env.tmp.path().join("home"))
        .current_dir(env.consumer())
        .args(["remove", "r", "--project"])
        .assert()
        .success();
    assert!(!has_lock_item(&env.lock(), "r"), "{}", env.lock());
    assert_eq!(excluded_names(&env.lock()), ["d"], "{}", env.lock());
}

#[test]
fn update_removes_a_dependency_no_longer_required_in_a_directory_source_with_recorded_bundles() {
    let env = Env::new();
    let reg = env.registry("reg");
    write_skill(&reg, "e", "", "dependency");
    write_skill(&reg, "m", "requires:\n  skills: [e]\n", "first");
    write_skill(&reg, "a", "", "first");
    write_bundle(&reg, "b.bundle.yaml", &["a", "m"]);
    env.run(&["add", s(&reg), "m"]);
    env.run(&["add", s(&reg), "b"]);
    assert_eq!(required_by(&env, "e"), serde_json::json!(["skill:m"]));

    // `m` stays installed, and the source no longer says that it requires `e`.
    write_skill(&reg, "m", "", "second");
    let out = stdout_of(&env.run(&["update", "--yes"]));
    // `update` removes `e` because its installed requirer `m` no longer
    // requires it in the source. The filter change of #613 does not alter
    // this, because `m` is still installed.
    assert_eq!(
        (env.installed("e"), out.contains("no longer in source")),
        (false, true)
    );
}

#[test]
fn update_refreshes_an_orphaned_dependency_chain_in_a_directory_source_with_recorded_bundles() {
    let env = Env::new();
    let reg = env.registry("reg");
    write_skill(&reg, "f", "", "dependency");
    write_skill(&reg, "e", "requires:\n  skills: [f]\n", "dependency");
    write_skill(&reg, "d", "requires:\n  skills: [e]\n", "first");
    write_skill(&reg, "a", "", "first");
    write_bundle(&reg, "b.bundle.yaml", &["a", "d"]);
    env.run(&["add", s(&reg), "d"]);
    env.run(&["add", s(&reg), "b"]);
    env.run(&["add", s(&reg), "b", "--exclude", "d"]);
    assert!(env.installed("e") && env.installed("f"));

    write_skill(&reg, "f", "", "refreshed f");
    write_skill(&reg, "e", "requires:\n  skills: [f]\n", "refreshed e");
    let out = stdout_of(&env.run(&["update", "--yes"]));
    assert!(!out.contains("no longer in source"), "{out}");
    assert!(env.installed("e") && env.installed("f"), "{out}");
    let e = fs::read_to_string(env.consumer().join(".claude/skills/e/SKILL.md")).unwrap();
    assert!(e.contains("refreshed e"), "{e}");
    assert_eq!(required_by(&env, "e"), serde_json::json!(["skill:d"]));
    assert_eq!(orphaned_dependencies(&env), ["e"]);
    let f = fs::read_to_string(env.consumer().join(".claude/skills/f/SKILL.md")).unwrap();
    assert!(f.contains("refreshed f"), "{f}");
}

#[test]
fn update_removes_an_orphaned_dependency_that_a_recorded_bundle_no_longer_lists() {
    let env = Env::new();
    let reg = env.registry("reg");
    write_skill(&reg, "e", "", "dependency");
    write_skill(&reg, "d", "requires:\n  skills: [e]\n", "first");
    write_skill(&reg, "a", "", "first");
    write_skill(&reg, "x", "", "other");
    write_bundle(&reg, "b.bundle.yaml", &["a", "e"]);
    env.run(&["add", s(&reg), "d"]);
    env.run(&["add", s(&reg), "b"]);
    env.run(&["add", s(&reg), "x", "--exclude", "d"]);
    assert_eq!(orphaned_dependencies(&env), ["e"]);

    // The bundle no longer lists `e`: a bundle member follows its bundle.
    write_bundle(&reg, "b.bundle.yaml", &["a"]);
    let out = stdout_of(&env.run(&["update", "--yes"]));
    assert!(
        out.lines()
            .any(|l| l.contains("skill e") && l.contains("removed — no longer in source")),
        "{out}"
    );
    assert!(!env.installed("e"));
}

#[test]
fn update_removes_an_item_of_the_filter_that_the_source_no_longer_holds_without_failing() {
    // A name in the item filter that the source no longer holds does not stop
    // `update`; the item is removed as `no longer in source`.
    let env = Env::new();
    let reg = env.registry("reg");
    write_skill(&reg, "e", "", "dependency");
    write_skill(&reg, "d", "requires:\n  skills: [e]\n", "first");
    write_skill(&reg, "a", "", "first");
    write_bundle(&reg, "b.bundle.yaml", &["a", "d"]);
    env.run(&["add", s(&reg), "d"]);
    env.run(&["add", s(&reg), "b"]);
    env.run(&["add", s(&reg), "b", "--exclude", "d"]);
    assert_eq!(orphaned_dependencies(&env), ["e"]);

    // A second orphan still exists and must use the same filter as e.
    write_skill(&reg, "f", "", "original f");
    write_skill(&reg, "r", "requires:\n  skills: [f]\n", "requirer");
    env.run(&["add", s(&reg), "r"]);
    remove_item(&env, "r");
    write_skill(&reg, "f", "", "refreshed f");
    fs::remove_dir_all(reg.join("e")).unwrap();
    let out = stdout_of(&env.run(&["update", "--yes"]));
    assert!(
        out.lines()
            .any(|l| l.contains("skill e") && l.contains("removed — no longer in source")),
        "{out}"
    );
    assert!(!env.installed("e"));
    assert_skill_body(&env, "f", "refreshed f");
}

#[test]
fn update_refreshes_a_dependency_after_both_requirers_are_removed_from_a_directory_source_with_recorded_bundles()
 {
    let env = Env::new();
    let reg = env.registry("reg");
    write_skill(&reg, "e", "", "dependency");
    write_skill(&reg, "d1", "requires:\n  skills: [e]\n", "first");
    write_skill(&reg, "d2", "requires:\n  skills: [e]\n", "first");
    write_skill(&reg, "a", "", "first");
    write_bundle(&reg, "b.bundle.yaml", &["a"]);
    env.run(&["add", s(&reg), "d1", "d2"]);
    env.run(&["add", s(&reg), "b"]);
    assert_eq!(
        required_by(&env, "e"),
        serde_json::json!(["skill:d1", "skill:d2"])
    );
    env.run(&["add", s(&reg), "b", "--exclude", "d1", "--exclude", "d2"]);
    assert!(!env.installed("d1") && !env.installed("d2"));
    assert_eq!(orphaned_dependencies(&env), ["e"]);

    write_skill(&reg, "e", "", "refreshed e");
    let out = stdout_of(&env.run(&["update", "--yes"]));
    assert!(!out.contains("no longer in source"), "{out}");
    assert_skill_body(&env, "e", "refreshed e");
    assert_eq!(orphaned_dependencies(&env), ["e"]);
}

fn assert_skill_body(env: &Env, name: &str, body: &str) {
    let path = env
        .consumer()
        .join(".claude/skills")
        .join(name)
        .join("SKILL.md");
    let installed = fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    assert!(installed.contains(body), "{installed}");
}

#[test]
fn update_keeps_a_skill_when_only_a_rule_of_the_same_name_belongs_to_a_bundle() {
    let env = Env::new();
    let reg = env.registry("reg");
    write_skill(&reg, "e", "", "original skill");
    write_skill(&reg, "anchor", "", "other");
    write_bundle(&reg, "other.bundle.yaml", &["anchor"]);
    fs::write(
        reg.join("e/RULE.md"),
        "---\nname: e\ndescription: Test rule.\n---\nRule body.\n",
    )
    .unwrap();
    fs::write(
        reg.join("ruleset.bundle.yaml"),
        "schema: 1\nname: ruleset\ndescription: Test bundle.\nitems:\n  rules: [e]\n",
    )
    .unwrap();
    env.run(&["add", s(&reg), "e", "--kind", "skill"]);
    env.run(&["add", s(&reg), "ruleset", "--kind", "rule"]);
    // The unrestricted bundle prevents a source-wide kind restriction from
    // masking the item filter's behavior.
    env.run(&["add", s(&reg), "other"]);
    write_skill(&reg, "e", "", "refreshed skill");

    env.run(&["update", "--yes"]);

    assert_skill_body(&env, "e", "refreshed skill");

    // The recorded restriction must still distinguish the rule on later runs.
    fs::create_dir(reg.join("replacement")).unwrap();
    fs::write(
        reg.join("replacement/RULE.md"),
        "---\nname: replacement\ndescription: Test rule.\n---\nReplacement.\n",
    )
    .unwrap();
    fs::write(
        reg.join("ruleset.bundle.yaml"),
        "schema: 1\nname: ruleset\ndescription: Test bundle.\nitems:\n  rules: [replacement]\n",
    )
    .unwrap();
    write_skill(&reg, "e", "", "refreshed again");
    env.run(&["update", "--yes"]);

    assert_skill_body(&env, "e", "refreshed again");
    assert!(!env.consumer().join(".claude/rules/e.md").exists());
}

#[test]
fn update_keeps_an_orphan_created_by_removing_a_requirer_in_either_source_order() {
    for (dep_name, req_name) in [("a-dep", "z-req"), ("z-dep", "a-req")] {
        let env = Env::new();
        let dep = env.registry(dep_name);
        let req = env.registry(req_name);
        write_skill(&dep, "d", "", "dependency");
        write_skill(&dep, "anchor", "", "bundle member");
        write_bundle(&dep, "b.bundle.yaml", &["anchor"]);
        write_skill(&req, "r", &cross_requires(&dep), "requirer");
        write_skill(&req, "s", &cross_requires(&dep), "second requirer");
        env.run(&["add", s(&req), "r", "s"]);
        env.run(&["add", s(&dep), "b"]);
        assert_eq!(
            required_by(&env, "d"),
            serde_json::json!(["skill:r", "skill:s"])
        );
        assert!(orphaned_dependencies(&env).is_empty());

        fs::remove_dir_all(req.join("r")).unwrap();
        write_skill(&req, "s", "", "no longer requires d");
        let dry = stdout_of(&env.run(&["update", "--dry-run"]));
        assert!(
            !dry.lines()
                .any(|line| line.split_whitespace().take(3).eq(["remove", "skill", "d"])),
            "{dry}"
        );
        env.run(&["update", "--yes"]);

        assert!(!env.installed("r"));
        assert_skill_body(&env, "s", "no longer requires d");
        assert_skill_body(&env, "d", "dependency");
        assert_eq!(required_by(&env, "d"), serde_json::json!(["skill:r"]));
        assert_eq!(orphaned_dependencies(&env), ["d"]);
    }
}

#[test]
fn update_keeps_a_hidden_dependency_that_becomes_orphaned() {
    let env = Env::new();
    let dep = env.registry("a-dep");
    let req = env.registry("z-req");
    let category = dep.join("category");
    write_skill(&category, ".d", "", "hidden dependency");
    write_skill(&dep, "anchor", "", "bundle member");
    write_bundle(&dep, "b.bundle.yaml", &["anchor"]);
    let requires = format!(
        "requires:\n  skills: [{{ name: .d, source: {} }}]\n",
        s(&dep)
    );
    write_skill(&req, "r", &requires, "requirer");
    write_skill(&req, "other", "", "keeps source nonempty");
    env.run(&["add", s(&req), "r", "other"]);
    env.run(&["add", s(&dep), "b"]);
    assert_skill_body(&env, ".d", "hidden dependency");
    assert_eq!(required_by(&env, ".d"), serde_json::json!(["skill:r"]));

    fs::remove_dir_all(req.join("r")).unwrap();
    env.run(&["update", "--yes"]);

    assert!(!env.installed("r"));
    assert_skill_body(&env, ".d", "hidden dependency");
    assert_eq!(orphaned_dependencies(&env), [".d"]);

    write_skill(&category, ".d", "", "refreshed hidden dependency");
    env.run(&["update", "--yes"]);
    assert_skill_body(&env, ".d", "refreshed hidden dependency");
    assert_eq!(orphaned_dependencies(&env), [".d"]);
}

#[test]
fn update_drops_a_vanished_rule_bundle_beside_a_same_named_orphaned_skill() {
    let env = Env::new();
    let reg = env.registry("reg");
    write_skill(&reg, "shared", "", "skill outside the bundle");
    write_skill(&reg, "r", "requires:\n  skills: [shared]\n", "requirer");
    fs::write(
        reg.join("shared/RULE.md"),
        "---\nname: shared\ndescription: Test rule.\n---\nRule body.\n",
    )
    .unwrap();
    let bundle = reg.join("ruleset.bundle.yaml");
    fs::write(
        &bundle,
        "schema: 1\nname: ruleset\ndescription: Test bundle.\nitems:\n  rules: [shared]\n",
    )
    .unwrap();
    write_skill(&reg, "anchor", "", "unrestricted bundle member");
    write_bundle(&reg, "other.bundle.yaml", &["anchor"]);
    env.run(&["add", s(&reg), "r"]);
    env.run(&["add", s(&reg), "ruleset", "--kind", "rule"]);
    env.run(&["add", s(&reg), "other"]);
    remove_item(&env, "r");
    assert_eq!(orphaned_dependencies(&env), ["shared"]);
    assert!(env.consumer().join(".claude/rules/shared.md").is_file());

    fs::remove_file(bundle).unwrap();
    env.run(&["update", "--yes"]);

    assert_skill_body(&env, "shared", "skill outside the bundle");
    assert!(!env.consumer().join(".claude/rules/shared.md").exists());
    let lock = env.lock();
    let bundles = lock["bundles"].as_array().unwrap();
    assert_eq!(bundles.len(), 1, "{lock}");
    assert_eq!(bundles[0]["name"], "other", "{lock}");
}

#[test]
fn update_keeps_a_vanished_skill_bundle_when_a_rule_bundle_lists_the_same_name() {
    let env = Env::new();
    let reg = env.registry("reg");
    write_skill(&reg, "shared", "", "member of the vanished bundle");
    write_skill(&reg, "anchor", "", "selected item");
    write_bundle(&reg, "skills.bundle.yaml", &["shared"]);
    fs::write(
        reg.join("shared/RULE.md"),
        "---\nname: shared\ndescription: Test rule.\n---\nRule body.\n",
    )
    .unwrap();
    fs::write(
        reg.join("ruleset.bundle.yaml"),
        "schema: 1\nname: ruleset\ndescription: Test bundle.\nitems:\n  rules: [shared]\n",
    )
    .unwrap();
    env.run(&["add", s(&reg), "skills", "--kind", "skill"]);
    env.run(&["add", s(&reg), "ruleset", "--kind", "rule"]);
    env.run(&["add", s(&reg), "anchor"]);
    fs::remove_file(reg.join("skills.bundle.yaml")).unwrap();
    write_skill(&reg, "anchor", "", "refreshed selected item");

    env.run(&["update", "anchor", "--yes"]);

    assert_skill_body(&env, "anchor", "refreshed selected item");
    assert_skill_body(&env, "shared", "member of the vanished bundle");
    let lock = env.lock();
    assert!(
        lock["bundles"]
            .as_array()
            .unwrap()
            .iter()
            .any(|bundle| bundle["name"] == "skills"),
        "{lock}"
    );
}

#[test]
fn update_refreshes_an_orphaned_dependency_provided_by_a_bundle_file_source() {
    let env = Env::new();
    let reg = env.registry("reg");
    write_skill(&reg, "e", "", "original dependency");
    write_bundle(&reg, "b.bundle.yaml", &["e"]);
    let bundle = reg.join("b.bundle.yaml");
    env.run(&["add", s(&bundle)]);
    // Bundle-file installs do not evaluate item-level requires. Model an
    // existing lockfile whose bundle member also has a former item requirer.
    let mut lock = env.lock();
    lock["items"][0]["required_by"] = serde_json::json!(["skill:former"]);
    fs::write(
        env.consumer().join(".upskill-lock.json"),
        serde_json::to_vec_pretty(&lock).unwrap(),
    )
    .unwrap();
    assert_eq!(orphaned_dependencies(&env), ["e"]);

    write_skill(&reg, "e", "", "refreshed dependency");
    env.run(&["update", "--yes"]);

    assert_skill_body(&env, "e", "refreshed dependency");
    assert_eq!(orphaned_dependencies(&env), ["e"]);
}

fn orphan_with_recorded_bundle(env: &Env, extra_add_args: &[&str]) -> PathBuf {
    let reg = env.registry("reg");
    write_skill(&reg, "e", "", "original dependency");
    write_skill(&reg, "d", "requires:\n  skills: [e]\n", "requirer");
    write_skill(&reg, "anchor", "", "bundle member");
    write_bundle(&reg, "b.bundle.yaml", &["anchor"]);
    let mut args = vec!["add", s(&reg), "d"];
    args.extend_from_slice(extra_add_args);
    env.run(&args);
    env.run(&["add", s(&reg), "b"]);
    remove_item(env, "d");
    reg
}

#[test]
fn update_dry_run_previews_an_orphaned_dependency_without_writing() {
    let env = Env::new();
    let reg = orphan_with_recorded_bundle(&env, &[]);
    assert_eq!(orphaned_dependencies(&env), ["e"]);
    write_skill(&reg, "e", "", "refreshed dependency");

    let before = env.lock();
    let out = stdout_of(&env.run(&["update", "--dry-run"]));

    assert!(
        out.lines()
            .any(|line| line.split_whitespace().take(3).eq(["update", "skill", "e"])),
        "{out}"
    );
    assert_eq!(env.lock(), before);
    assert_skill_body(&env, "e", "original dependency");
}

#[test]
fn update_refreshes_an_aliased_orphaned_dependency() {
    let env = Env::new();
    let reg = orphan_with_recorded_bundle(&env, &["--as", "e=alias"]);
    assert_eq!(lock_item(&env.lock(), "alias")["source_name"], "e");
    assert_eq!(orphaned_dependencies(&env), ["alias"]);
    write_skill(&reg, "e", "", "refreshed dependency");

    env.run(&["update", "--yes"]);

    assert_skill_body(&env, "alias", "refreshed dependency");
    assert!(!env.installed("e"));
    assert_eq!(orphaned_dependencies(&env), ["alias"]);
}

#[test]
fn update_does_not_request_a_dependency_bundle_member_from_another_sources_alias() {
    let env = Env::new();
    let reg = env.registry("reg");
    let other = env.registry("other");
    write_skill(&other, "a", "", "aliased direct skill");
    env.run(&["add", s(&other), "a", "--as", "other-a"]);

    write_skill(&reg, "a", "", "dependency bundle member");
    write_skill(&reg, "anchor", "", "root bundle member");
    write_bundle(&reg, "dep.bundle.yaml", &["a"]);
    let top = reg.join("top.bundle.yaml");
    let root = "schema: 1\nname: top\ndescription: Root bundle.\nitems:\n  skills: [anchor]\n";
    fs::write(&top, format!("{root}requires:\n  - {{ name: dep }}\n")).unwrap();
    env.run(&["add", s(&reg), "top"]);
    assert!(env.installed("a"));

    fs::write(&top, root).unwrap();
    env.run(&["update", "--yes"]);

    assert!(!env.installed("a"));
    assert!(!has_lock_item(&env.lock(), "a"));
    assert_skill_body(&env, "other-a", "aliased direct skill");
}

#[test]
fn update_tracks_a_dependency_bundles_members_across_root_kind_restrictions() {
    let env = Env::new();
    let dep = env.registry("dep");
    let first = env.registry("first");
    let second = env.registry("second");
    write_skill(&dep, "member", "", "dependency bundle member");
    write_bundle(&dep, "dep.bundle.yaml", &["member"]);
    write_skill(&first, "anchor", "", "unrestricted root member");
    fs::create_dir(second.join("rule")).unwrap();
    fs::write(
        second.join("rule/RULE.md"),
        "---\nname: rule\ndescription: Restricted root member.\n---\nRule body.\n",
    )
    .unwrap();

    let requires = format!("requires: [{{ name: dep, source: '{}' }}]\n", dep.display());
    let first_root =
        "schema: 1\nname: first\ndescription: First bundle.\nitems:\n  skills: [anchor]\n";
    let second_root =
        "schema: 1\nname: second\ndescription: Second bundle.\nitems:\n  rules: [rule]\n";
    let first_manifest = first.join("first.bundle.yaml");
    let second_manifest = second.join("second.bundle.yaml");
    fs::write(&first_manifest, format!("{first_root}{requires}")).unwrap();
    fs::write(&second_manifest, format!("{second_root}{requires}")).unwrap();
    env.run(&["add", s(&first), "first"]);
    env.run(&["add", s(&second), "second", "--kind", "rule"]);
    assert!(env.installed("member"));
    let lock = env.lock();
    let bundle = lock["bundles"]
        .as_array()
        .unwrap()
        .iter()
        .find(|bundle| bundle["name"] == "dep")
        .unwrap();
    assert_eq!(bundle["kinds"], serde_json::json!(["rule"]));

    fs::write(&first_manifest, first_root).unwrap();
    fs::write(&second_manifest, second_root).unwrap();
    env.run(&["update", "--yes"]);

    assert!(!has_lock_item(&env.lock(), "member"));
    assert!(!env.installed("member"));
}

/// A root bundle of `dep` lists `d`; `req` has a root bundle that requires
/// it, and two skills that require `d`.
#[test]
fn update_removes_a_dropped_bundle_member_in_either_source_order() {
    for (dep_name, req_name) in [("a-dep", "z-req"), ("z-dep", "a-req")] {
        let env = Env::new();
        let dep = env.registry(dep_name);
        let req = env.registry(req_name);
        write_skill(&dep, "d", "", "dependency");
        write_skill(&dep, "anchor", "", "bundle member");
        write_bundle(&dep, "b.bundle.yaml", &["anchor", "d"]);
        write_skill(&req, "r", &cross_requires(&dep), "requirer");
        write_skill(&req, "s", &cross_requires(&dep), "second requirer");
        write_skill(&req, "t", "", "member of the requiring bundle");
        write_bundle(&req, "top.bundle.yaml", &["t"]);
        let top = req.join("top.bundle.yaml");
        let yaml = fs::read_to_string(&top).unwrap();
        fs::write(
            &top,
            format!("{yaml}requires:\n  - name: b\n    source: {}\n", s(&dep)),
        )
        .unwrap();
        env.run(&["add", s(&req), "r", "s"]);
        env.run(&["add", s(&dep), "b"]);
        env.run(&["add", s(&req), "top"]);

        write_bundle(&dep, "b.bundle.yaml", &["anchor"]);
        fs::remove_dir_all(req.join("r")).unwrap();
        write_skill(&req, "s", "", "no longer requires d");
        let dry = stdout_of(&env.run(&["update", "--dry-run"]));
        assert!(
            dry.lines()
                .any(|line| line.split_whitespace().take(3).eq(["remove", "skill", "d"])),
            "{dep_name}: {dry}"
        );
        env.run(&["update", "--yes"]);

        assert!(!env.installed("d"), "{dep_name}");
        assert!(!has_lock_item(&env.lock(), "d"), "{dep_name}");
        assert!(env.installed("anchor") && env.installed("s"), "{dep_name}");
    }
}

#[test]
fn update_treats_a_hidden_and_a_visible_dropped_dependency_alike() {
    for name in [".d", "d"] {
        let env = Env::new();
        let dep = env.registry("a-dep");
        let req = env.registry("z-req");
        write_skill(&dep, name, "", "dependency");
        write_skill(&dep, "x", "", "member of the dependency bundle");
        write_skill(&dep, "unrelated", "", "never requested");
        write_bundle(&dep, "b.bundle.yaml", &["x"]);
        write_skill(
            &req,
            "r",
            &format!(
                "requires:\n  skills: [{{ name: {name}, source: {} }}]\n",
                s(&dep)
            ),
            "requirer",
        );
        write_skill(&req, "t", "", "member of the requiring bundle");
        write_bundle(&req, "top.bundle.yaml", &["t"]);
        let top = req.join("top.bundle.yaml");
        let yaml = fs::read_to_string(&top).unwrap();
        fs::write(
            &top,
            format!("{yaml}requires:\n  - name: b\n    source: {}\n", s(&dep)),
        )
        .unwrap();
        env.run(&["add", s(&req), "top"]);
        env.run(&["add", s(&req), "r"]);
        assert!(env.installed(name) && env.installed("x"));

        write_skill(&req, "r", "", "no longer requires it");
        env.run(&["update", "--yes"]);

        let lock = env.lock();
        assert!(!env.installed(name), "{name}");
        assert!(!has_lock_item(&lock, name), "{name}");
        assert!(!env.installed("unrelated"), "{name}");
        assert!(env.installed("x"), "{name}");
    }
}

#[test]
fn update_previews_a_vanished_bundle_with_the_new_membership() {
    let env = Env::new();
    let reg = env.registry("reg");
    write_skill(&reg, "shared", "", "member of two bundles");
    write_skill(&reg, "anchor", "", "selected item");
    fs::write(
        reg.join("shared/RULE.md"),
        "---\nname: shared\ndescription: Test rule.\n---\nRule body.\n",
    )
    .unwrap();
    write_bundle(&reg, "skills.bundle.yaml", &["shared"]);
    fs::write(
        reg.join("ruleset.bundle.yaml"),
        "schema: 1\nname: ruleset\ndescription: Test bundle.\nitems:\n  rules: [shared]\n",
    )
    .unwrap();
    write_bundle(&reg, "third.bundle.yaml", &["anchor"]);
    env.run(&["add", s(&reg), "skills", "--kind", "skill"]);
    env.run(&["add", s(&reg), "ruleset", "--kind", "rule"]);
    env.run(&["add", s(&reg), "third", "--kind", "skill"]);
    fs::remove_file(reg.join("skills.bundle.yaml")).unwrap();
    write_bundle(&reg, "third.bundle.yaml", &["anchor", "shared"]);

    let dry = stdout_of(&env.run(&["update", "anchor", "--dry-run"]));
    env.run(&["update", "anchor", "--yes"]);
    let lock = env.lock();
    let kept = lock["bundles"]
        .as_array()
        .unwrap()
        .iter()
        .any(|bundle| bundle["name"] == "skills");
    assert!(!kept, "{lock:#}");
    assert!(announces_bundle_drop(&dry, "skills"), "{dry}");
}

/// `dep` has a dependency bundle `b` and the skill `d` outside it; `req` has a
/// bundle `top` that requires `b`, and the skill `r` that requires `d`.
fn dependency_bundle_setup(env: &Env, dep: &Path, req: &Path) {
    write_skill(dep, "d", "", "dependency");
    write_skill(dep, "x", "", "member of the dependency bundle");
    write_bundle(dep, "b.bundle.yaml", &["x"]);
    write_skill(req, "r", &cross_requires(dep), "requirer");
    write_skill(req, "t", "", "member of the requiring bundle");
    write_bundle(req, "top.bundle.yaml", &["t"]);
    let top = req.join("top.bundle.yaml");
    let yaml = fs::read_to_string(&top).unwrap();
    fs::write(
        &top,
        format!("{yaml}requires:\n  - name: b\n    source: {}\n", s(dep)),
    )
    .unwrap();
    env.run(&["add", s(req), "top"]);
    env.run(&["add", s(req), "r"]);
}

#[test]
fn update_of_a_named_dependency_refreshes_it() {
    let env = Env::new();
    let dep = env.registry("a-dep");
    let req = env.registry("z-req");
    dependency_bundle_setup(&env, &dep, &req);
    write_skill(&dep, "d", "", "refreshed");
    env.run(&["update", "d", "--yes"]);
    assert_skill_body(&env, "d", "refreshed");
    assert_eq!(required_by(&env, "d"), serde_json::json!(["skill:r"]));
}

#[test]
fn update_keeps_a_dependency_whose_requirer_is_not_reachable() {
    let env = Env::new();
    let dep = env.registry("a-dep");
    let req = env.registry("z-req");
    dependency_bundle_setup(&env, &dep, &req);
    make_unreachable(&env, &req);

    let out = env.command(&["update", "--yes"]).output().unwrap();
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(text.contains("source not reachable"), "{text}");
    assert!(
        text.lines()
            .any(|line| line.contains("skill d ") && line.contains("up to date")),
        "{text}"
    );
    assert!(env.installed("d") && env.installed("r"));
    assert!(has_lock_item(&env.lock(), "d"));
    assert_eq!(required_by(&env, "d"), serde_json::json!(["skill:r"]));
}

/// Whether a preview lists the removal of the record of bundle `name`.
fn announces_bundle_drop(dry: &str, name: &str) -> bool {
    dry.lines().any(|line| {
        line.split_whitespace()
            .take(3)
            .eq(["remove", "bundle", name])
    })
}

#[test]
fn update_keeps_a_dependency_whose_requirer_is_outside_the_kind_restriction() {
    let env = Env::new();
    let dep = env.registry("a-dep");
    let req = env.registry("z-req");
    write_skill(&dep, "d", "", "dependency");
    write_skill(&dep, "x", "", "bundle member");
    write_bundle(&dep, "b.bundle.yaml", &["x"]);
    write_skill(&req, "r", &cross_requires(&dep), "requirer");
    write_foo_rule(&req);
    fs::write(
        req.join("rb.bundle.yaml"),
        "schema: 1\nname: rb\ndescription: Test bundle.\nitems:\n  rules: [foo]\n",
    )
    .unwrap();
    env.run(&["add", s(&req), "r"]);
    env.run(&["add", s(&req), "rb", "--kind", "rule"]);
    env.run(&["add", s(&dep), "b"]);
    // The restricted run does not evaluate `r`.
    write_skill(&req, "r", "", "requires nothing");

    env.run(&["update", "--yes"]);
    assert_skill_body(&env, "d", "dependency");
    assert_eq!(required_by(&env, "d"), serde_json::json!(["skill:r"]));
}

#[test]
fn update_previews_a_vanished_bundle_that_stays_recorded() {
    // The surviving bundle loses the member in the same run.
    let env = Env::new();
    let reg = env.registry("reg");
    write_skill(&reg, "shared", "", "member of two bundles");
    write_skill(&reg, "anchor", "", "selected item");
    write_bundle(&reg, "old.bundle.yaml", &["shared"]);
    write_bundle(&reg, "third.bundle.yaml", &["anchor", "shared"]);
    env.run(&["add", s(&reg), "old"]);
    env.run(&["add", s(&reg), "third"]);
    fs::remove_file(reg.join("old.bundle.yaml")).unwrap();
    write_bundle(&reg, "third.bundle.yaml", &["anchor"]);
    assert_vanished_bundle_stays(&env, "anchor");

    // The member loses its only requirer in the same run.
    let env = Env::new();
    let reg = env.registry("reg");
    write_skill(&reg, "shared", "", "member of the vanished bundle");
    write_skill(&reg, "r", "requires:\n  skills: [shared]\n", "requirer");
    write_bundle(&reg, "old.bundle.yaml", &["shared"]);
    env.run(&["add", s(&reg), "old"]);
    env.run(&["add", s(&reg), "r"]);
    fs::remove_file(reg.join("old.bundle.yaml")).unwrap();
    write_skill(&reg, "r", "", "requires nothing");
    assert_vanished_bundle_stays(&env, "r");
}

fn assert_vanished_bundle_stays(env: &Env, name: &str) {
    let dry = stdout_of(&env.run(&["update", name, "--dry-run"]));
    assert!(!announces_bundle_drop(&dry, "old"), "{dry}");
    env.run(&["update", name, "--yes"]);
    let lock = env.lock();
    assert!(
        lock["bundles"]
            .as_array()
            .unwrap()
            .iter()
            .any(|bundle| bundle["name"] == "old"),
        "{lock:#}"
    );
}

fn make_unreachable(env: &Env, req: &Path) {
    // Record the requiring source as a git source that cannot be fetched.
    let lock_path = env.consumer().join(".upskill-lock.json");
    let mut lock = env.lock();
    let local = format!("local:{}", s(req));
    for list in ["items", "bundles"] {
        for record in lock[list].as_array_mut().unwrap() {
            if record["source"] == local.as_str() {
                record["source"] = serde_json::json!("https://127.0.0.1:1/none.git");
            }
        }
    }
    fs::write(&lock_path, lock.to_string()).unwrap();
}

/// Updates twice while `req` cannot be fetched: `d` and its requirer `r` stay,
/// and each run reports the source as not reachable.
fn assert_unreachable_requirer_keeps_d(env: &Env, req: &Path) {
    make_unreachable(env, req);
    for run in ["first", "second"] {
        let dry = env.command(&["update", "--dry-run"]).output().unwrap();
        let dry = String::from_utf8_lossy(&dry.stdout).into_owned();
        let removes_d = dry.lines().any(|line| {
            let words = line.split_whitespace().take(3);
            words.eq(["remove", "skill", "d"])
        });
        assert!(!removes_d, "{run}: {dry}");
        assert_unreachable_run_keeps_d(env);
        assert!(env.installed("r"), "{run}");
        assert!(env.installed("d"), "{run}");
        assert!(has_lock_item(&env.lock(), "d"), "{run}");
    }
}

/// Runs `update --yes` with a source that cannot be fetched: exit code 1
/// reports the skipped source, and the run still reports `d` as up to date.
fn assert_unreachable_run_keeps_d(env: &Env) {
    let out = env.command(&["update", "--yes"]).output().unwrap();
    let text =
        String::from_utf8_lossy(&out.stdout).into_owned() + &String::from_utf8_lossy(&out.stderr);
    assert_eq!(out.status.code(), Some(1), "{text}");
    assert!(text.contains("source not reachable"), "{text}");
    let d_kept = text
        .lines()
        .any(|line| line.contains("skill d ") && line.contains("up to date"));
    assert!(d_kept, "{text}");
}

/// `dep` has a bundle `b` with the skills `x` and `d`.
fn write_dep_bundle(dep: &Path) {
    write_skill(dep, "d", "", "dependency");
    write_skill(dep, "x", "", "bundle member");
    write_bundle(dep, "b.bundle.yaml", &["x", "d"]);
}

#[test]
fn update_keeps_a_dropped_bundle_member_whose_requirer_is_not_reachable() {
    for (dep, req) in [("a-dep", "z-req"), ("z-dep", "a-req")] {
        let env = Env::new();
        let dep = env.registry(dep);
        let req = env.registry(req);
        write_dep_bundle(&dep);
        write_skill(&req, "r", &cross_requires(&dep), "requirer");
        env.run(&["add", s(&req), "r"]);
        env.run(&["add", s(&dep), "b"]);
        write_bundle(&dep, "b.bundle.yaml", &["x"]);
        assert_unreachable_requirer_keeps_d(&env, &req);
        let lock = env.lock();
        assert_eq!(lock["bundles"][0]["items"], serde_json::json!(["x"]));
    }
}

#[test]
fn update_keeps_a_member_of_a_vanished_bundle_whose_requirer_is_not_reachable() {
    let env = Env::new();
    let dep = env.registry("a-dep");
    let req = env.registry("z-req");
    write_dep_bundle(&dep);
    write_skill(&req, "r", &cross_requires(&dep), "requirer");
    env.run(&["add", s(&req), "r"]);
    env.run(&["add", s(&dep), "b"]);
    fs::remove_file(dep.join("b.bundle.yaml")).unwrap();
    assert_unreachable_requirer_keeps_d(&env, &req);
}

#[test]
fn update_keeps_a_dropped_dependency_bundle_member_whose_requirer_is_not_reachable() {
    for drop_requires in [false, true] {
        let env = Env::new();
        let dep = env.registry("a-dep");
        let req = env.registry("z-req");
        let root = env.registry("root");
        write_dep_bundle(&dep);
        write_skill(&req, "r", &cross_requires(&dep), "requirer");
        write_skill(&root, "t", "", "member of the root bundle");
        write_bundle(&root, "top.bundle.yaml", &["t"]);
        let top = root.join("top.bundle.yaml");
        let yaml = fs::read_to_string(&top).unwrap();
        let requires = format!("{yaml}requires:\n  - name: b\n    source: {}\n", s(&dep));
        fs::write(&top, requires).unwrap();
        // `d` is installed through `r`, so it is not direct.
        env.run(&["add", s(&req), "r"]);
        env.run(&["add", s(&root), "top"]);
        if drop_requires {
            fs::write(&top, yaml).unwrap();
        } else {
            write_bundle(&dep, "b.bundle.yaml", &["x"]);
        }
        assert_unreachable_requirer_keeps_d(&env, &req);
        assert_eq!(env.installed("x"), !drop_requires);
    }
}

#[test]
fn update_keeps_a_dropped_bundle_member_whose_retained_requirer_is_not_evaluated() {
    // `q` (not reachable) requires `r`, and `r` requires the dropped member
    // `d`. The bundle drops `r` too, or never listed it.
    for members in [&["x", "d"][..], &["x", "d", "r"]] {
        let env = Env::new();
        let dep = env.registry("a-dep");
        let req = env.registry("z-req");
        write_dep_bundle(&dep);
        write_bundle(&dep, "b.bundle.yaml", members);
        write_skill(&dep, "r", "requires:\n  skills: [d]\n", "middle");
        let requires_r = cross_requires(&dep).replace("name: d", "name: r");
        write_skill(&req, "q", &requires_r, "requirer");
        env.run(&["add", s(&req), "q"]);
        env.run(&["add", s(&dep), "b"]);
        assert_eq!(required_by(&env, "r"), serde_json::json!(["skill:q"]));
        write_bundle(&dep, "b.bundle.yaml", &["x"]);
        assert_unreachable_requirer_keeps_d(&env, &req);
    }
}

#[test]
fn update_removes_a_dropped_bundle_member_without_a_requirer_to_keep_it() {
    // The source no longer holds the member.
    let env = Env::new();
    let dep = env.registry("a-dep");
    let req = env.registry("z-req");
    write_dep_bundle(&dep);
    write_skill(&req, "r", &cross_requires(&dep), "requirer");
    env.run(&["add", s(&req), "r"]);
    env.run(&["add", s(&dep), "b"]);
    write_bundle(&dep, "b.bundle.yaml", &["x"]);
    fs::remove_dir_all(dep.join("d")).unwrap();
    make_unreachable(&env, &req);
    let _ = env.command(&["update", "--yes"]).output().unwrap();
    assert!(!env.installed("d") && env.installed("r"));

    // The run removes the requirer too.
    let env = Env::new();
    let reg = env.registry("reg");
    write_skill(&reg, "d", "", "dependency");
    write_skill(&reg, "x", "", "bundle member");
    write_skill(&reg, "r", "requires:\n  skills: [d]\n", "requirer");
    write_bundle(&reg, "b.bundle.yaml", &["x", "d", "r"]);
    env.run(&["add", s(&reg), "r"]);
    env.run(&["add", s(&reg), "b"]);
    assert_eq!(required_by(&env, "d"), serde_json::json!(["skill:r"]));
    write_bundle(&reg, "b.bundle.yaml", &["x"]);
    env.run(&["update", "--yes"]);
    assert!(!env.installed("d") && !env.installed("r") && env.installed("x"));

    // The run reads the requirer, which requires nothing now. With `--kind`
    // the recorded requirers of an item outside the plan are not refreshed.
    for kind in [&[][..], &["--kind", "skill"]] {
        let env = Env::new();
        let reg = env.registry("reg");
        write_skill(&reg, "d", "", "dependency");
        write_skill(&reg, "r", "requires:\n  skills: [d]\n", "requirer");
        write_bundle(&reg, "b.bundle.yaml", &["r", "d"]);
        env.run(&["add", s(&reg), "r"]);
        env.run(&[&["add", s(&reg), "b"], kind].concat());
        write_skill(&reg, "r", "", "requires nothing");
        write_bundle(&reg, "b.bundle.yaml", &["r"]);
        env.run(&["update", "--yes"]);
        assert!(!env.installed("d") && env.installed("r"), "{kind:?}");
    }
}

/// A bundle of another source with the same member name does not decide the
/// membership of the item.
#[test]
fn update_keeps_a_required_dependency_that_a_bundle_of_another_source_lists() {
    let env = Env::new();
    let dep = env.registry("a-dep");
    let req = env.registry("z-req");
    let other = env.registry("other");
    dependency_bundle_setup(&env, &dep, &req);
    write_skill(&other, "y", "", "only member now");
    // The record lists `d`; the bundle file no longer does.
    write_bundle(&other, "o.bundle.yaml", &["y"]);
    // The requirer disappears in this run, so `d` becomes an orphan.
    fs::remove_dir_all(req.join("r")).unwrap();
    let mut lock = env.lock();
    let mut record = lock["bundles"][0].clone();
    record["name"] = "o".into();
    record["source"] = format!("local:{}", s(&other)).into();
    record["items"] = serde_json::json!(["d"]);
    record.as_object_mut().unwrap().remove("required_by");
    lock["bundles"].as_array_mut().unwrap().push(record);
    fs::write(env.consumer().join(".upskill-lock.json"), lock.to_string()).unwrap();

    env.run(&["update", "--yes"]);
    assert!(env.installed("d") && !env.installed("r"));
}

#[test]
fn update_previews_a_vanished_bundle_whose_member_gets_a_new_requirer() {
    let env = Env::new();
    let reg = env.registry("reg");
    write_skill(&reg, "shared", "", "member of the vanished bundle");
    write_skill(&reg, "anchor", "", "selected item");
    write_bundle(&reg, "old.bundle.yaml", &["shared"]);
    env.run(&["add", s(&reg), "old"]);
    env.run(&["add", s(&reg), "anchor"]);
    fs::remove_file(reg.join("old.bundle.yaml")).unwrap();
    write_skill(&reg, "new", "requires:\n  skills: [shared]\n", "requirer");
    write_skill(&reg, "anchor", "requires:\n  skills: [new]\n", "selected");

    let dry = stdout_of(&env.run(&["update", "anchor", "--dry-run"]));
    env.run(&["update", "anchor", "--yes"]);
    let lock = env.lock();
    assert!(
        !lock["bundles"]
            .as_array()
            .is_some_and(|bundles| bundles.iter().any(|b| b["name"] == "old")),
        "{lock:#}"
    );
    assert!(announces_bundle_drop(&dry, "old"), "{dry}");
}

/// `dep` has the bundle `b` with `x` and `d`, `req` has `r` that requires `d`.
/// Both are installed, and `b` no longer lists `d`.
fn dropped_member_setup(env: &Env) -> (PathBuf, PathBuf) {
    let dep = env.registry("a-dep");
    let req = env.registry("z-req");
    write_dep_bundle(&dep);
    write_skill(&req, "r", &cross_requires(&dep), "requirer");
    env.run(&["add", s(&req), "r"]);
    env.run(&["add", s(&dep), "b"]);
    write_bundle(&dep, "b.bundle.yaml", &["x"]);
    (dep, req)
}

#[test]
fn update_keeps_a_dropped_bundle_member_whose_requirer_is_outside_the_kind_restriction() {
    let env = Env::new();
    let (_, req) = dropped_member_setup(&env);
    write_foo_rule(&req);
    fs::write(
        req.join("rb.bundle.yaml"),
        "schema: 1\nname: rb\ndescription: Test bundle.\nitems:\n  rules: [foo]\n",
    )
    .unwrap();
    env.run(&["add", s(&req), "rb", "--kind", "rule"]);
    // The restricted run does not read `r`.
    write_skill(&req, "r", "", "requires nothing");
    env.run(&["update", "--yes"]);
    assert!(env.installed("r") && env.installed("d"), "{:#}", env.lock());
}

#[test]
fn update_of_a_name_keeps_a_dropped_bundle_member_whose_requirer_is_not_selected() {
    // `update d` does not read `r`, which now requires nothing.
    let env = Env::new();
    let (_, req) = dropped_member_setup(&env);
    write_skill(&req, "r", "", "requires nothing");
    env.run(&["update", "d", "--yes"]);
    assert!(env.installed("r") && env.installed("d"), "{:#}", env.lock());
}

#[test]
fn update_keeps_a_dropped_member_of_a_bundle_file_source_while_it_holds_it() {
    for remove_dir in [false, true] {
        let env = Env::new();
        let dep = env.registry("a-dep");
        let req = env.registry("z-req");
        write_dep_bundle(&dep);
        write_skill(&req, "r", &cross_requires(&dep), "requirer");
        let bundle = dep.join("b.bundle.yaml");
        env.run(&["add", s(&req), "r"]);
        env.run(&["add", s(&bundle), "--force"]);
        assert_eq!(required_by(&env, "d"), serde_json::json!(["skill:r"]));
        let lock = env.lock();
        assert!(
            lock_item(&lock, "d")["source"]
                .as_str()
                .unwrap()
                .ends_with(".bundle.yaml")
        );
        write_bundle(&dep, "b.bundle.yaml", &["x"]);
        if remove_dir {
            fs::remove_dir_all(dep.join("d")).unwrap();
        }
        make_unreachable(&env, &req);
        let out = env.command(&["update", "--yes"]).output().unwrap();
        assert_eq!(out.status.code(), Some(1), "{remove_dir}");
        assert_eq!(env.installed("d"), !remove_dir, "{remove_dir}");
        assert_eq!(env.lock()["bundles"][0]["items"], serde_json::json!(["x"]));
    }
}

#[test]
fn update_keeps_a_dropped_bundle_member_when_one_of_two_requirers_is_not_evaluated() {
    let env = Env::new();
    let (dep, req) = dropped_member_setup(&env);
    write_bundle(&dep, "b.bundle.yaml", &["x", "d"]);
    write_skill(
        &dep,
        "s",
        "requires:\n  skills: [d]\n",
        "same-source requirer",
    );
    env.run(&["add", s(&dep), "s"]);
    assert_eq!(
        required_by(&env, "d"),
        serde_json::json!(["skill:r", "skill:s"])
    );
    write_bundle(&dep, "b.bundle.yaml", &["x"]);
    write_skill(&dep, "s", "", "requires nothing");
    make_unreachable(&env, &req);
    assert_unreachable_run_keeps_d(&env);
    assert!(env.installed("d") && env.installed("s"), "{:#}", env.lock());
}

#[test]
fn update_removes_a_dropped_bundle_member_whose_requirer_is_replaced() {
    // The rename rule replaces `Guard` with `Warden`, which requires nothing.
    // A blocked replacement keeps `Guard` installed, but the run read
    // `Warden`, so `d` is removed in both cases.
    for blocked in [false, true] {
        let env = Env::new();
        let dep = env.registry("a-dep");
        let req = env.registry("z-req");
        write_dep_bundle(&dep);
        let folder = req.join("guard");
        fs::create_dir_all(&folder).unwrap();
        let rule = |name: &str, requires: &str| {
            format!(
                "---\nschema: 1\nname: {name}\ndescription: Requirer.\n{requires}---\n\nBody.\n"
            )
        };
        fs::write(folder.join("RULE.md"), rule("Guard", &cross_requires(&dep))).unwrap();
        env.run(&["add", s(&req), "Guard"]);
        env.run(&["add", s(&dep), "b"]);
        assert_eq!(required_by(&env, "d"), serde_json::json!(["rule:Guard"]));
        write_bundle(&dep, "b.bundle.yaml", &["x"]);
        fs::write(folder.join("RULE.md"), rule("Warden", "")).unwrap();
        if blocked {
            let dest = env.consumer().join(".claude/rules/Warden.md");
            fs::create_dir_all(dest.parent().unwrap()).unwrap();
            fs::write(dest, "Unmanaged file.\n").unwrap();
        }
        let out = env.command(&["update", "--yes"]).output().unwrap();
        let text = String::from_utf8_lossy(&out.stdout).into_owned()
            + &String::from_utf8_lossy(&out.stderr);
        assert!(!env.installed("d"), "{blocked}: {text}");
        assert_eq!(has_lock_item(&env.lock(), "Guard"), blocked, "{text}");
        assert_eq!(has_lock_item(&env.lock(), "Warden"), !blocked, "{text}");
    }
}

/// `shared` keeps its recorded requirer of another source when a skipped new
/// item of the run also requires it, so the preview and the run both drop the
/// vanished bundle.
#[test]
fn update_previews_a_vanished_bundle_whose_member_keeps_a_recorded_requirer() {
    let env = Env::new();
    let reg = env.registry("reg");
    let other = env.registry("z-other");
    write_skill(&reg, "shared", "", "member of the vanished bundle");
    write_skill(&reg, "anchor", "", "selected item");
    write_bundle(&reg, "old.bundle.yaml", &["shared"]);
    let requires = format!(
        "requires:\n  skills: [{{ name: shared, source: {} }}]\n",
        s(&reg)
    );
    write_skill(&other, "r", &requires, "requirer of another source");
    env.run(&["add", s(&other), "r"]);
    env.run(&["add", s(&reg), "old"]);
    env.run(&["add", s(&reg), "anchor"]);
    fs::remove_file(reg.join("old.bundle.yaml")).unwrap();
    write_skill(&reg, "new", "requires:\n  skills: [shared]\n", "requirer");
    write_skill(&reg, "anchor", "requires:\n  skills: [new]\n", "selected");
    let block = env.consumer().join(".claude/skills/new");
    fs::create_dir_all(&block).unwrap();
    fs::write(block.join("SKILL.md"), "user file\n").unwrap();

    let dry = env
        .command(&["update", "anchor", "--dry-run"])
        .output()
        .unwrap();
    let dry = String::from_utf8_lossy(&dry.stdout).into_owned();
    let _ = env
        .command(&["update", "anchor", "--yes"])
        .output()
        .unwrap();
    let lock = env.lock();
    let kept = lock["bundles"]
        .as_array()
        .is_some_and(|bundles| bundles.iter().any(|b| b["name"] == "old"));
    assert!(!kept, "{lock:#}");
    assert!(announces_bundle_drop(&dry, "old"), "{dry}");
}

#[test]
fn update_previews_a_vanished_bundle_whose_new_requirer_is_skipped() {
    let env = Env::new();
    let reg = env.registry("reg");
    write_skill(&reg, "shared", "", "member of the vanished bundle");
    write_skill(&reg, "anchor", "", "selected item");
    write_bundle(&reg, "old.bundle.yaml", &["shared"]);
    env.run(&["add", s(&reg), "old"]);
    env.run(&["add", s(&reg), "anchor"]);
    fs::remove_file(reg.join("old.bundle.yaml")).unwrap();
    write_skill(&reg, "new", "requires:\n  skills: [shared]\n", "requirer");
    write_skill(&reg, "anchor", "requires:\n  skills: [new]\n", "selected");
    // An unmanaged file blocks `new`, so nothing requires `shared`.
    let block = env.consumer().join(".claude/skills/new");
    fs::create_dir_all(&block).unwrap();
    fs::write(block.join("SKILL.md"), "user file\n").unwrap();

    let dry = env
        .command(&["update", "anchor", "--dry-run"])
        .output()
        .unwrap();
    let dry = String::from_utf8_lossy(&dry.stdout).into_owned();
    let _ = env
        .command(&["update", "anchor", "--yes"])
        .output()
        .unwrap();
    let lock = env.lock();
    let kept = lock["bundles"]
        .as_array()
        .is_some_and(|bundles| bundles.iter().any(|b| b["name"] == "old"));
    assert!(kept, "{lock:#}");
    assert!(!announces_bundle_drop(&dry, "old"), "{dry}");
}

#[test]
fn update_recovers_a_killed_exclusion() {
    let (env, reg) = setup_killed_exclusion(3);
    write_skill(&reg, "d", "", "second");
    env.run(&["update", "--yes"]);
    assert_skill_body(&env, "d", "second");
    let dir = env.consumer().join(".claude/skills/d");
    assert_eq!(fs::read_dir(&dir).unwrap().count(), 2);
    assert_eq!(fs::read_dir(dir.join("references")).unwrap().count(), 1);
}

#[test]
fn a_plugin_waits_for_the_save_of_the_exclusion() {
    let env = Env::new();
    let reg = env.registry("reg");
    write_skill(&reg, "a", "", "first");
    write_skill(&reg, "d", "", "excluded");
    write_bundle(&reg, "b.bundle.yaml", &["a", "d"]);
    let bundle = reg.join("b.bundle.yaml");
    env.run(&["add", s(&bundle)]);
    let yaml = fs::read_to_string(&bundle).unwrap();
    let with_plugin = format!(
        "{yaml}plugins:\n  p:\n    claude:\n      source: example/plugins\n      marketplace: m\n      plugin: p\n"
    );
    let bin = env.registry("empty-bin");
    let args = ["add", s(&bundle), "--exclude", "d"];
    let stage = env.consumer().join(".upskill-lock.json.tmp");

    // The final save fails after the files were moved.
    fs::write(
        &bundle,
        format!("{with_plugin}mcps:\n  srv:\n    local:\n      command: npx\n"),
    )
    .unwrap();
    fs::create_dir(&stage).unwrap();
    // A `claude` CLI that leaves a marker when it runs.
    let fake = env.registry("fake-bin");
    let marker = env.tmp.path().join("claude-ran");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let claude = fake.join("claude");
        fs::write(&claude, format!("#!/bin/sh\n: > '{}'\n", s(&marker))).unwrap();
        fs::set_permissions(&claude, fs::Permissions::from_mode(0o755)).unwrap();
    }
    env.command(&args).env("PATH", &fake).assert().failure();
    assert!(!marker.exists());
    assert!(!env.consumer().join(".mcp.json").exists());
    assert_skill_body(&env, "d", "excluded");
    fs::remove_dir(&stage).unwrap();

    // A bundle with a plugin and no MCP server. Without the `claude` CLI the
    // plugin is recorded as skipped.
    fs::write(&bundle, with_plugin).unwrap();
    env.command(&args).env("PATH", &bin).assert().success();
    assert!(!env.installed("d"));
    assert_eq!(env.lock()["plugins"][0]["name"], "p", "{:#}", env.lock());
}
