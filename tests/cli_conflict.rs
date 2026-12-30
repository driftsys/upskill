//! Integration tests for item conflict detection and resolution flags.

mod common;

use std::fs;
use tempfile::TempDir;

/// Set up a temp dir with a lockfile containing an item from source A,
/// plus a local source directory with the same-named skill.
fn setup_conflict(tmp: &std::path::Path) {
    // Existing lockfile with item from a different source
    let lockfile = serde_json::json!({
        "schema": 1,
        "items": [{
            "kind": "skill",
            "name": "test-skill",
            "source": "github:org-a/repo-a",
            "hash": "sha256:aaa"
        }],
        "bundles": [],
        "plugins": []
    });
    fs::write(
        tmp.join(".upskill-lock.json"),
        serde_json::to_string_pretty(&lockfile).unwrap(),
    )
    .unwrap();

    // Local source with a skill that will conflict
    let skill_dir = tmp.join("source/test-skill");
    fs::create_dir_all(&skill_dir).unwrap();
    fs::write(
        skill_dir.join("SKILL.md"),
        "---\nschema: 1\nname: test-skill\ndescription: A test skill\n---\nContent here.\n",
    )
    .unwrap();

    // Fake git repo so upskill uses project scope
    fs::create_dir_all(tmp.join(".git")).unwrap();
}

#[test]
fn add_from_different_source_errors_without_force() {
    let tmp = TempDir::new().unwrap();
    let home = tmp.path().join("home");
    fs::create_dir_all(&home).unwrap();
    setup_conflict(tmp.path());

    common::upskill_cmd(&home)
        .current_dir(tmp.path())
        .args(["add", "./source"])
        .assert()
        .failure()
        .stderr(predicates::str::contains("already installed from"));
}

#[test]
fn add_from_different_source_succeeds_with_force() {
    let tmp = TempDir::new().unwrap();
    let home = tmp.path().join("home");
    fs::create_dir_all(&home).unwrap();
    setup_conflict(tmp.path());

    common::upskill_cmd(&home)
        .current_dir(tmp.path())
        .args(["add", "./source", "--force"])
        .assert()
        .success();
}

#[test]
fn add_from_same_source_succeeds_without_force() {
    let tmp = TempDir::new().unwrap();
    let home = tmp.path().join("home");
    fs::create_dir_all(&home).unwrap();

    let skill_dir = tmp.path().join("source/test-skill");
    fs::create_dir_all(&skill_dir).unwrap();
    fs::write(
        skill_dir.join("SKILL.md"),
        "---\nschema: 1\nname: test-skill\ndescription: A test skill\n---\nContent here.\n",
    )
    .unwrap();

    fs::create_dir_all(tmp.path().join(".git")).unwrap();

    // First install records the canonical (absolutized) `local:` source label.
    common::upskill_cmd(&home)
        .current_dir(tmp.path())
        .args(["add", "./source"])
        .assert()
        .success();

    // Re-adding from the SAME source must succeed without --force: the
    // recomputed source label matches the recorded one (issue #212 ensures
    // both spellings canonicalize identically).
    common::upskill_cmd(&home)
        .current_dir(tmp.path())
        .args(["add", "./source"])
        .assert()
        .success();
}

#[test]
fn add_with_exclude_skips_named_item() {
    let tmp = TempDir::new().unwrap();
    let home = tmp.path().join("home");
    fs::create_dir_all(&home).unwrap();

    let skill_a = tmp.path().join("source/skill-a");
    let skill_b = tmp.path().join("source/skill-b");
    fs::create_dir_all(&skill_a).unwrap();
    fs::create_dir_all(&skill_b).unwrap();
    fs::write(
        skill_a.join("SKILL.md"),
        "---\nschema: 1\nname: skill-a\ndescription: Skill A\n---\nA\n",
    )
    .unwrap();
    fs::write(
        skill_b.join("SKILL.md"),
        "---\nschema: 1\nname: skill-b\ndescription: Skill B\n---\nB\n",
    )
    .unwrap();

    fs::create_dir_all(tmp.path().join(".git")).unwrap();

    common::upskill_cmd(&home)
        .current_dir(tmp.path())
        .args(["add", "./source", "--exclude", "skill-b"])
        .assert()
        .success();

    let lock_content = fs::read_to_string(tmp.path().join(".upskill-lock.json")).unwrap();
    assert!(
        lock_content.contains("skill-a"),
        "expected skill-a: {lock_content}"
    );
    // The excludes record names `skill-b`, so only the items are checked.
    let lock: serde_json::Value = serde_json::from_str(&lock_content).unwrap();
    assert!(
        !lock["items"]
            .as_array()
            .unwrap()
            .iter()
            .any(|i| i["name"] == "skill-b"),
        "expected no skill-b item: {lock_content}"
    );
}

#[test]
fn add_with_alias_installs_under_alternate_name() {
    let tmp = TempDir::new().unwrap();
    let home = tmp.path().join("home");
    fs::create_dir_all(&home).unwrap();

    // Existing lockfile with item from different source (creates conflict)
    let lockfile = serde_json::json!({
        "schema": 1,
        "items": [{
            "kind": "skill",
            "name": "test-skill",
            "source": "github:org-a/repo-a",
            "hash": "sha256:aaa"
        }],
        "bundles": [],
        "plugins": []
    });
    fs::write(
        tmp.path().join(".upskill-lock.json"),
        serde_json::to_string_pretty(&lockfile).unwrap(),
    )
    .unwrap();

    // Local source with the conflicting skill
    let skill_dir = tmp.path().join("source/test-skill");
    fs::create_dir_all(&skill_dir).unwrap();
    fs::write(
        skill_dir.join("SKILL.md"),
        "---\nschema: 1\nname: test-skill\ndescription: A test skill\n---\nContent here.\n",
    )
    .unwrap();

    fs::create_dir_all(tmp.path().join(".git")).unwrap();

    // Install with alias to avoid conflict
    common::upskill_cmd(&home)
        .current_dir(tmp.path())
        .args(["add", "./source", "--as", "test-skill-v2"])
        .assert()
        .success();

    // Verify lockfile has the alias with source_name
    let lock_content = fs::read_to_string(tmp.path().join(".upskill-lock.json")).unwrap();
    assert!(
        lock_content.contains("test-skill-v2"),
        "expected alias in lockfile: {lock_content}"
    );
    assert!(
        lock_content.contains("source_name") && lock_content.contains("test-skill"),
        "expected source_name tracking: {lock_content}"
    );
}

/// The generated `name:` is the alias, not the name in the source: a client
/// lists only one of two items that declare the same name (AD-0051).
#[test]
fn add_with_alias_writes_the_alias_as_the_generated_name() {
    let tmp = TempDir::new().unwrap();
    let home = tmp.path().join("home");
    fs::create_dir_all(&home).unwrap();
    fs::create_dir_all(tmp.path().join(".git")).unwrap();
    let source = tmp.path().join("source");
    let write_items = |body: &str| {
        for (name, entry) in [
            ("my-skill", "SKILL.md"),
            ("my-rule", "RULE.md"),
            ("my-agent", "AGENT.md"),
        ] {
            let dir = source.join(name);
            fs::create_dir_all(&dir).unwrap();
            fs::write(
                dir.join(entry),
                format!(
                    "---\nschema: 1\nname: {name}\ndescription: Test\nclaude: {{name: {name}, color: teal}}\ncopilot: {{name: {name}, color: teal}}\nopencode: {{name: {name}, color: teal}}\n---\n\n{body}\n"
                ),
            )
            .unwrap();
        }
    };
    let check = |body: &str| {
        for (path, name) in [
            (".claude/skills/s2/SKILL.md", "s2"),
            (".github/skills/s2/SKILL.md", "s2"),
            (".agents/skills/s2/SKILL.md", "s2"),
            (".claude/rules/r2.md", "r2"),
            (".github/instructions/r2.instructions.md", "r2"),
            (".agents/rules/r2/RULE.md", "r2"),
            (".claude/agents/a2.md", "a2"),
            (".github/agents/a2.agent.md", "a2"),
            (".opencode/agents/a2.md", "a2"),
        ] {
            let text = fs::read_to_string(tmp.path().join(path))
                .unwrap_or_else(|error| panic!("{path}: {error}"));
            assert!(
                text.contains(&format!("\nname: {name}\n")),
                "{path}: {text}"
            );
            // The other keys of a client block stay.
            assert!(text.contains("\ncolor: teal\n"), "{path}: {text}");
            assert!(text.contains(body), "{path}: {text}");
        }
    };

    write_items("First text.");
    common::upskill_cmd(&home)
        .current_dir(tmp.path())
        .args(["add", "./source", "--as", "my-skill=s2"])
        .args(["--as", "my-rule=r2", "--as", "my-agent=a2"])
        .assert()
        .success();
    check("First text.");

    write_items("Second text.");
    common::upskill_cmd(&home)
        .current_dir(tmp.path())
        .args(["update", "--yes"])
        .assert()
        .success();
    check("Second text.");
}

fn sha256_hex(text: &str) -> String {
    use sha2::{Digest, Sha256};
    Sha256::digest(text.as_bytes())
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

/// The bare form names the only item, and `update` repairs a generated name
/// that an earlier version wrote, also when the source did not change.
#[test]
fn a_bare_alias_is_the_generated_name_and_update_repairs_an_old_one() {
    let tmp = TempDir::new().unwrap();
    let home = tmp.path().join("home");
    fs::create_dir_all(&home).unwrap();
    fs::create_dir_all(tmp.path().join(".git")).unwrap();
    let dir = tmp.path().join("source/notes");
    fs::create_dir_all(&dir).unwrap();
    fs::write(
        dir.join("SKILL.md"),
        "---\nname: notes\ndescription: Test\nclaude: {name: notes}\n---\n\nText.\n",
    )
    .unwrap();
    common::upskill_cmd(&home)
        .current_dir(tmp.path())
        .args(["add", "./source", "--claude", "--as", "notes2"])
        .assert()
        .success();
    let path = tmp.path().join(".claude/skills/notes2/SKILL.md");
    let new = fs::read_to_string(&path).unwrap();
    assert!(new.contains("\nname: notes2\n"), "{new}");

    // The state that upskill 0.11.0 left: the old name, recorded as its own.
    let old = new.replace("name: notes2", "name: notes");
    fs::write(&path, &old).unwrap();
    let lock_path = tmp.path().join(".upskill-lock.json");
    let lock = fs::read_to_string(&lock_path).unwrap();
    let (new_hash, old_hash) = (sha256_hex(&new), sha256_hex(&old));
    assert!(lock.contains(&new_hash), "{lock}");
    fs::write(&lock_path, lock.replace(&new_hash, &old_hash)).unwrap();
    common::upskill_cmd(&home)
        .current_dir(tmp.path())
        .args(["update", "--yes"])
        .assert()
        .success();
    assert_eq!(fs::read_to_string(&path).unwrap(), new);
}

#[test]
fn update_handles_aliased_items() {
    let tmp = TempDir::new().unwrap();
    let home = tmp.path().join("home");
    fs::create_dir_all(&home).unwrap();

    // Create source with a skill
    let skill_dir = tmp.path().join("source/original-skill");
    fs::create_dir_all(&skill_dir).unwrap();
    fs::write(
        skill_dir.join("SKILL.md"),
        "---\nschema: 1\nname: original-skill\ndescription: Original skill\n---\nUpdated content v2.\n",
    )
    .unwrap();

    // Lockfile with an aliased item (as if previously installed with --as)
    let lockfile = serde_json::json!({
        "schema": 1,
        "items": [{
            "kind": "skill",
            "name": "my-alias",
            "source": "local:./source",
            "source_name": "original-skill",
            "hash": "sha256:oldoldold"
        }],
        "bundles": [],
        "plugins": []
    });
    fs::write(
        tmp.path().join(".upskill-lock.json"),
        serde_json::to_string_pretty(&lockfile).unwrap(),
    )
    .unwrap();

    fs::create_dir_all(tmp.path().join(".git")).unwrap();

    // Update should succeed (finds original-skill in source, installs as my-alias)
    common::upskill_cmd(&home)
        .current_dir(tmp.path())
        .args(["update"])
        .assert()
        .success();

    // Verify the alias is preserved in lockfile
    let lock_content = fs::read_to_string(tmp.path().join(".upskill-lock.json")).unwrap();
    assert!(
        lock_content.contains("my-alias"),
        "alias preserved: {lock_content}"
    );
    assert!(
        lock_content.contains("source_name"),
        "source_name preserved: {lock_content}"
    );
}

#[test]
fn update_dry_run_handles_aliased_items() {
    let tmp = TempDir::new().unwrap();
    let home = tmp.path().join("home");
    fs::create_dir_all(&home).unwrap();

    let skill_dir = tmp.path().join("source/original-skill");
    fs::create_dir_all(&skill_dir).unwrap();
    fs::write(
        skill_dir.join("SKILL.md"),
        "---\nschema: 1\nname: original-skill\ndescription: Changed\n---\nNew content.\n",
    )
    .unwrap();

    let lockfile = serde_json::json!({
        "schema": 1,
        "items": [{
            "kind": "skill",
            "name": "my-alias",
            "source": "local:./source",
            "source_name": "original-skill",
            "hash": "sha256:oldoldold"
        }],
        "bundles": [],
        "plugins": []
    });
    fs::write(
        tmp.path().join(".upskill-lock.json"),
        serde_json::to_string_pretty(&lockfile).unwrap(),
    )
    .unwrap();

    fs::create_dir_all(tmp.path().join(".git")).unwrap();

    // Dry-run should detect changes (hash differs)
    common::upskill_cmd(&home)
        .current_dir(tmp.path())
        .args(["update", "--dry-run"])
        .assert()
        .success();
}

/// Without an alias, a client block still sets the generated `name`.
#[test]
fn a_client_block_name_applies_to_an_item_without_an_alias() {
    let tmp = TempDir::new().unwrap();
    let home = tmp.path().join("home");
    fs::create_dir_all(&home).unwrap();
    fs::create_dir_all(tmp.path().join(".git")).unwrap();
    for (name, entry) in [
        ("my-skill", "SKILL.md"),
        ("my-rule", "RULE.md"),
        ("my-agent", "AGENT.md"),
    ] {
        let dir = tmp.path().join("source").join(name);
        fs::create_dir_all(&dir).unwrap();
        fs::write(
            dir.join(entry),
            format!(
                "---\nname: {name}\ndescription: Test\nclaude: {{name: shown}}\n---\n\nText.\n"
            ),
        )
        .unwrap();
    }
    common::upskill_cmd(&home)
        .current_dir(tmp.path())
        .args(["add", "./source", "--claude"])
        .assert()
        .success();
    for path in [
        ".claude/skills/my-skill/SKILL.md",
        ".claude/rules/my-rule.md",
        ".claude/agents/my-agent.md",
    ] {
        let text = fs::read_to_string(tmp.path().join(path)).unwrap();
        assert!(text.contains("\nname: shown\n"), "{path}: {text}");
    }
}

/// An alias does not change references to the original name (debt #776).
#[test]
fn an_alias_does_not_change_the_references_of_other_items() {
    let tmp = TempDir::new().unwrap();
    let home = tmp.path().join("home");
    fs::create_dir_all(&home).unwrap();
    fs::create_dir_all(tmp.path().join(".git")).unwrap();
    for (path, text) in [
        (
            "scanner/SKILL.md",
            "---\nname: scanner\ndescription: Test\n---\n\nText.\n",
        ),
        (
            "reviewer/AGENT.md",
            "---\nname: reviewer\ndescription: Test\npreload-skills: [scanner]\n---\n\nUse the scanner skill.\n",
        ),
    ] {
        let path = tmp.path().join("source").join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }
    common::upskill_cmd(&home)
        .current_dir(tmp.path())
        .args(["add", "./source", "--claude", "--as", "scanner=scan2"])
        .assert()
        .success();
    let skill = fs::read_to_string(tmp.path().join(".claude/skills/scan2/SKILL.md")).unwrap();
    assert!(skill.contains("\nname: scan2\n"), "{skill}");
    let agent = fs::read_to_string(tmp.path().join(".claude/agents/reviewer.md")).unwrap();
    assert!(agent.contains("\n- scanner\n"), "{agent}");
    assert!(agent.contains("Use the scanner skill."), "{agent}");
}
