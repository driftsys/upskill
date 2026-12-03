//! ATDD tests for `upskill remove`.
//!
//! Drives `add` then `remove` end-to-end via the CLI: verifies the
//! per-client output files come back gone and the lockfile drops the
//! entries. Ancillary files (`CLAUDE.md`, `opencode.json`,
//! `.vscode/settings.json`) must remain — they are user-owned after
//! creation per ADR-0003.

mod common;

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

fn install(target: &Path, source: &Path, home: &Path) {
    common::upskill_cmd(home)
        .current_dir(target)
        .args(["add", source.to_str().unwrap()])
        .assert()
        .success();
}

#[test]
fn remove_uses_the_canonical_hash_for_a_run_of_carriage_returns() {
    use sha2::Digest;

    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home");
    fs::create_dir(&home).unwrap();
    let skill = tmp.path().join("source/x");
    write_skill(&skill, "---\nname: x\ndescription: Skill x\n---\nBody.\n");
    fs::write(skill.join("run.txt"), b"a\r\r\n").unwrap();
    fs::write(skill.join("standalone.txt"), b"a\rb\r\r\n").unwrap();
    common::upskill_cmd(&home)
        .current_dir(tmp.path())
        .args(["add", "./source", "x", "--claude", "--project"])
        .assert()
        .success();

    let lock: serde_json::Value =
        serde_json::from_slice(&fs::read(tmp.path().join(".upskill-lock.json")).unwrap()).unwrap();
    let run = ".claude/skills/x/run.txt";
    let record = lock["items"][0]["files"]
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["path"] == run)
        .unwrap();
    let standalone = tmp.path().join(".claude/skills/x/standalone.txt");
    fs::write(tmp.path().join(run), b"a\r\n").unwrap();
    fs::write(&standalone, b"ab\r\n").unwrap();

    common::upskill_cmd(&home)
        .current_dir(tmp.path())
        .args(["remove", "x", "--project"])
        .assert()
        .success()
        .stderr(predicates::str::contains("kept modified file:"));

    assert!(!tmp.path().join(run).exists());
    assert_eq!(fs::read(standalone).unwrap(), b"ab\r\n");
    let canonical_hash: String = sha2::Sha256::digest(b"a\n")
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    assert_eq!(record["sha256"], canonical_hash);
}

fn write_skill(dir: &Path, text: &str) {
    fs::create_dir_all(dir).unwrap();
    fs::write(dir.join("SKILL.md"), text).unwrap();
}

fn schema1_remove_project(
    project: &Path,
    kind: &str,
    source: &str,
    group: Option<&str>,
) -> std::path::PathBuf {
    let home = project.join("home");
    fs::create_dir(&home).unwrap();
    let mut item = serde_json::json!({
        "kind": kind, "name": "x", "source": source, "clients": ["claude"],
    });
    if let Some(group) = group {
        item["group"] = group.into();
    }
    let lock = serde_json::json!({"schema": 1, "items": [item]});
    fs::write(project.join(".upskill-lock.json"), lock.to_string()).unwrap();
    home
}

#[test]
fn schema1_remove_adopts_resources_from_the_recorded_folder() {
    let tmp = tempfile::tempdir().unwrap();
    let source = tmp.path().join("source");
    let label = format!("local:{}", source.display());
    let home = schema1_remove_project(tmp.path(), "rule", &label, Some("z"));
    let rules = tmp.path().join(".claude/rules");
    let installed = rules.join("x");
    fs::create_dir_all(&installed).unwrap();
    fs::write(rules.join("x.md"), b"installed rule").unwrap();
    for (folder, file) in [("a", "notes.txt"), ("z", "owned.txt")] {
        let dir = source.join(folder);
        fs::create_dir_all(&dir).unwrap();
        fs::write(
            dir.join("RULE.md"),
            "---\nname: x\ndescription: Rule x\n---\nBody.\n",
        )
        .unwrap();
        fs::write(dir.join(file), b"resource").unwrap();
        fs::write(installed.join(file), b"resource").unwrap();
    }

    common::upskill_cmd(&home)
        .current_dir(tmp.path())
        .args(["remove", "x", "--project"])
        .assert()
        .success();

    assert_eq!(fs::read(installed.join("notes.txt")).unwrap(), b"resource");
    assert!(!installed.join("owned.txt").exists());
    assert!(!rules.join("x.md").exists());
}

#[test]
fn schema1_remove_keeps_resources_when_the_source_name_is_ambiguous() {
    let tmp = tempfile::tempdir().unwrap();
    let source = tmp.path().join("source");
    let label = format!("local:{}", source.display());
    let home = schema1_remove_project(tmp.path(), "skill", &label, None);
    for category in ["first", "second"] {
        let skill = source.join(category).join("x");
        write_skill(&skill, "---\nname: x\ndescription: Skill x\n---\nBody.\n");
        fs::write(skill.join("notes.txt"), b"notes").unwrap();
    }
    let installed = tmp.path().join(".claude/skills/x");
    write_skill(&installed, "installed skill");
    fs::write(installed.join("notes.txt"), b"notes").unwrap();

    common::upskill_cmd(&home)
        .current_dir(tmp.path())
        .args(["remove", "x", "--project"])
        .assert()
        .success();

    assert_eq!(fs::read(installed.join("notes.txt")).unwrap(), b"notes");
    assert!(!installed.join("SKILL.md").exists());
}

#[test]
fn schema1_remove_reports_unrecorded_resources_when_the_source_is_not_fetched() {
    let tmp = tempfile::tempdir().unwrap();
    let home = schema1_remove_project(tmp.path(), "skill", "github:owner/repo", None);
    let skill = tmp.path().join(".claude/skills/x");
    write_skill(&skill, "installed skill");
    let resource = ".claude/skills/x/scripts/kept.sh";
    fs::create_dir(skill.join("scripts")).unwrap();
    fs::write(tmp.path().join(resource), b"resource").unwrap();
    fs::write(skill.join("notes.txt"), b"notes").unwrap();

    let git_trace = tmp.path().join("git-trace.log");
    let out = common::upskill_cmd(&home)
        .current_dir(tmp.path())
        .env("GIT_TRACE", &git_trace)
        .env("GIT_ALLOW_PROTOCOL", "file")
        .args(["remove", "x", "--project", "--force", "--quiet"])
        .assert()
        .success();
    assert_kept_unrecorded(&out, &[".claude/skills/x/notes.txt", resource]);

    assert!(!git_trace.exists());
    assert!(!skill.join("SKILL.md").exists());
    assert_eq!(fs::read(tmp.path().join(resource)).unwrap(), b"resource");
    assert_eq!(fs::read(skill.join("notes.txt")).unwrap(), b"notes");
}

#[test]
fn schema1_remove_plans_the_selected_skill_despite_a_malformed_sibling() {
    let tmp = tempfile::tempdir().unwrap();
    let source = tmp.path().join("source");
    let label = format!("local:{}", source.display());
    let home = schema1_remove_project(tmp.path(), "skill", &label, None);
    write_skill(
        &source.join("x"),
        "---\nname: x\ndescription: Skill x\n---\nBody.\n",
    );
    fs::write(source.join("x/owned.txt"), b"resource").unwrap();
    write_skill(&source.join("broken"), "---\nname: [\n---\n");
    let installed = tmp.path().join(".claude/skills/x");
    write_skill(&installed, "installed skill");
    fs::write(installed.join("owned.txt"), b"resource").unwrap();

    common::upskill_cmd(&home)
        .current_dir(tmp.path())
        .args(["remove", "x", "--project"])
        .assert()
        .success();

    assert!(!installed.exists());
}

#[test]
fn schema1_remove_reports_unrecorded_files_when_the_selected_item_cannot_be_planned() {
    let tmp = tempfile::tempdir().unwrap();
    let source = tmp.path().join("source");
    let label = format!("local:{}", source.display());
    let home = schema1_remove_project(tmp.path(), "skill", &label, Some("x"));
    write_skill(&source.join("x"), "---\nname: [\n---\n");
    let installed = tmp.path().join(".claude/skills/x");
    write_skill(&installed, "installed skill");
    fs::write(installed.join("notes.txt"), b"notes").unwrap();

    let out = common::upskill_cmd(&home)
        .current_dir(tmp.path())
        .args(["remove", "x", "--project"])
        .assert()
        .success();
    assert_kept_unrecorded(&out, &[".claude/skills/x/notes.txt"]);

    assert_eq!(fs::read(installed.join("notes.txt")).unwrap(), b"notes");
    assert!(!installed.join("SKILL.md").exists());
}

fn assert_kept_unrecorded(out: &assert_cmd::assert::Assert, paths: &[&str]) {
    let stderr = String::from_utf8_lossy(&out.get_output().stderr).replace('\\', "/");
    let reported: Vec<_> = stderr
        .lines()
        .filter_map(|line| line.strip_prefix("kept unrecorded file: "))
        .collect();
    assert_eq!(reported, paths, "{stderr}");
}

#[test]
fn remove_by_name_deletes_all_per_client_outputs_and_lockfile_entry() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home");
    fs::create_dir_all(&home).unwrap();
    let source = tmp.path().join("source");
    let target = tmp.path().join("target");
    stage_source(&source);
    fs::create_dir_all(&target).unwrap();
    fs::create_dir_all(target.join(".git")).unwrap();
    install(&target, &source, &home);

    // Sanity check: install put the skill files in place.
    assert!(
        target
            .join(".claude/skills/create-api-endpoint/SKILL.md")
            .exists()
    );
    assert!(
        target
            .join(".github/skills/create-api-endpoint/SKILL.md")
            .exists()
    );
    assert!(
        target
            .join(".agents/skills/create-api-endpoint/SKILL.md")
            .exists()
    );

    let assert = common::upskill_cmd(&home)
        .current_dir(&target)
        .args(["remove", "create-api-endpoint"])
        .assert()
        .success();
    let stdout = String::from_utf8(assert.get_output().stdout.clone()).unwrap();
    assert!(
        stdout.contains("Removed 1 item"),
        "remove report missing: {stdout}"
    );

    for path in [
        ".claude/skills/create-api-endpoint/SKILL.md",
        ".github/skills/create-api-endpoint/SKILL.md",
        ".agents/skills/create-api-endpoint/SKILL.md",
    ] {
        assert!(
            !target.join(path).exists(),
            "still on disk after remove: {path}"
        );
    }

    let lock = fs::read_to_string(target.join(".upskill-lock.json")).unwrap();
    let parsed: serde_json::Value = serde_json::from_str(&lock).unwrap();
    let names: Vec<&str> = parsed["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| i["name"].as_str().unwrap())
        .collect();
    assert!(
        !names.contains(&"create-api-endpoint"),
        "lockfile still has the entry: {names:?}"
    );
}

#[test]
fn remove_by_source_drops_every_entry_from_that_source() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home");
    fs::create_dir_all(&home).unwrap();
    let source = tmp.path().join("source");
    let target = tmp.path().join("target");
    stage_source(&source);
    fs::create_dir_all(&target).unwrap();
    fs::create_dir_all(target.join(".git")).unwrap();
    install(&target, &source, &home);

    let source_label = format!("local:{}", source.display());

    let assert = common::upskill_cmd(&home)
        .current_dir(&target)
        .args(["remove", "--source", &source_label])
        .assert()
        .success();
    let stdout = String::from_utf8(assert.get_output().stdout.clone()).unwrap();
    // Fixture corpus = 1 skill + 2 rules + 1 agent = 4 items.
    assert!(
        stdout.contains("Removed 4 item"),
        "remove report wrong: {stdout}"
    );

    let lock = fs::read_to_string(target.join(".upskill-lock.json")).unwrap();
    let parsed: serde_json::Value = serde_json::from_str(&lock).unwrap();
    assert!(
        parsed["items"].as_array().unwrap().is_empty(),
        "lockfile not emptied: {parsed}"
    );
}

#[test]
fn remove_preserves_ancillary_files() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home");
    fs::create_dir_all(&home).unwrap();
    let source = tmp.path().join("source");
    let target = tmp.path().join("target");
    stage_source(&source);
    fs::create_dir_all(&target).unwrap();
    fs::create_dir_all(target.join(".git")).unwrap();
    install(&target, &source, &home);

    let source_label = format!("local:{}", source.display());

    common::upskill_cmd(&home)
        .current_dir(&target)
        .args(["remove", "--source", &source_label])
        .assert()
        .success();

    // ADR-0003: ancillary files are user-owned after creation. `remove`
    // must not delete them even when every item from a source goes away.
    assert!(
        target.join("CLAUDE.md").exists(),
        "CLAUDE.md must survive remove"
    );
    assert!(
        target.join("opencode.json").exists(),
        "opencode.json must survive remove"
    );
    assert!(
        target.join(".vscode/settings.json").exists(),
        ".vscode/settings.json must survive remove"
    );
}

#[test]
fn remove_bare_invocation_is_usage_error() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home");
    fs::create_dir_all(&home).unwrap();
    common::upskill_cmd(&home)
        .current_dir(tmp.path())
        .args(["remove"])
        .assert()
        .failure()
        .code(2);
}

#[test]
fn remove_names_and_source_together_is_usage_error() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home");
    fs::create_dir_all(&home).unwrap();
    common::upskill_cmd(&home)
        .current_dir(tmp.path())
        .args(["remove", "foo", "--source", "github:o/r"])
        .assert()
        .failure()
        .code(2);
}

#[test]
fn remove_unknown_name_is_general_error() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home");
    fs::create_dir_all(&home).unwrap();
    let source = tmp.path().join("source");
    let target = tmp.path().join("target");
    stage_source(&source);
    fs::create_dir_all(&target).unwrap();
    fs::create_dir_all(target.join(".git")).unwrap();
    install(&target, &source, &home);

    let assert = common::upskill_cmd(&home)
        .current_dir(&target)
        .args(["remove", "this-was-never-installed"])
        .assert()
        .failure()
        .code(1);
    let stderr = String::from_utf8(assert.get_output().stderr.clone()).unwrap();
    assert!(
        stderr.contains("this-was-never-installed"),
        "stderr should name the missing item: {stderr}"
    );
}

/// `scripts/qualify-native-instructions.py` (the smoke mode) matches the text
/// `not in lockfile: <name>` on stderr to tell an item that is not installed
/// from another removal failure. Change both together.
#[test]
fn remove_global_of_an_absent_name_says_not_in_lockfile() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home");
    let cwd = tmp.path().join("cwd");
    fs::create_dir_all(&home).unwrap();
    fs::create_dir_all(&cwd).unwrap();
    let assert = common::upskill_cmd(&home)
        .current_dir(&cwd)
        .args(["remove", "--global", "--yes", "upskill-smoke-absent"])
        .assert()
        .failure()
        .code(1);
    let stderr = String::from_utf8(assert.get_output().stderr.clone()).unwrap();
    assert!(
        stderr.contains("not in lockfile: upskill-smoke-absent"),
        "{stderr}"
    );
}
