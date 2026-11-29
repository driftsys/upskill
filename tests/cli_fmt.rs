//! ATDD tests for `upskill fmt`.
//!
//! Canonicalises YAML frontmatter in place and formats the markdown body
//! via the shared dprint pass (same formatter the generation pipeline
//! uses). Author command — refuses to run inside a consumer project
//! (`.upskill-lock.json` at the path's root) per ADR-0004.

mod common;

use std::fs;
use std::path::Path;

fn write(path: &Path, contents: &str) {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    fs::write(path, contents).unwrap();
}

#[test]
fn fmt_reorders_frontmatter_keys_canonically() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home");
    fs::create_dir_all(&home).unwrap();
    let item = tmp.path().join("scrambled/SKILL.md");
    // Canonical order is schema → name → description → audience → license →
    // metadata. Author wrote them in the wrong order.
    write(
        &item,
        concat!(
            "---\n",
            "name: scrambled\n",
            "license: proprietary\n",
            "schema: 1\n",
            "description: A skill written with shuffled keys.\n",
            "metadata:\n",
            "  version: \"1.0.0\"\n",
            "---\n",
            "\n",
            "## Body\n",
            "\n",
            "Untouched.\n",
        ),
    );

    common::upskill_cmd(&home)
        .current_dir(tmp.path())
        .args(["fmt"])
        .assert()
        .success();

    let after = fs::read_to_string(&item).unwrap();
    let yaml_end = after[4..].find("---").expect("frontmatter still ends");
    let yaml = &after[4..4 + yaml_end];
    let schema = yaml.find("schema:").unwrap();
    let name = yaml.find("name:").unwrap();
    let description = yaml.find("description:").unwrap();
    let license = yaml.find("license:").unwrap();
    let metadata = yaml.find("metadata:").unwrap();
    assert!(
        schema < name && name < description && description < license && license < metadata,
        "keys not in canonical order:\n{yaml}"
    );

    // This body is already dprint-canonical, so it must survive unchanged.
    assert!(after.contains("\n\n## Body\n\nUntouched.\n"), "{after}");
}

#[test]
fn fmt_formats_markdown_body() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home");
    fs::create_dir_all(&home).unwrap();
    let item = tmp.path().join("dirty/SKILL.md");
    write(
        &item,
        concat!(
            "---\n",
            "schema: 1\n",
            "name: dirty\n",
            "description: A skill whose body needs formatting.\n",
            "---\n",
            "\n",
            "## Body\n",
            "\n",
            "\n",
            "* one\n",
            "* two\n",
        ),
    );

    common::upskill_cmd(&home)
        .current_dir(tmp.path())
        .args(["fmt"])
        .assert()
        .success();

    let after = fs::read_to_string(&item).unwrap();
    assert!(
        after.ends_with("---\n\n## Body\n\n- one\n- two\n"),
        "body not formatted:\n{after}"
    );
}

#[test]
fn fmt_is_idempotent() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home");
    fs::create_dir_all(&home).unwrap();
    let item = tmp.path().join("already-canonical/SKILL.md");
    write(
        &item,
        concat!(
            "---\n",
            "schema: 1\n",
            "name: already-canonical\n",
            "description: Already in canonical key order.\n",
            "license: proprietary\n",
            "metadata:\n",
            "  version: \"1.0.0\"\n",
            "---\n",
            "\n",
            "## Body\n",
        ),
    );

    common::upskill_cmd(&home)
        .current_dir(tmp.path())
        .args(["fmt"])
        .assert()
        .success();
    let pass1 = fs::read_to_string(&item).unwrap();

    common::upskill_cmd(&home)
        .current_dir(tmp.path())
        .args(["fmt"])
        .assert()
        .success();
    let pass2 = fs::read_to_string(&item).unwrap();

    assert_eq!(pass1, pass2, "fmt must be idempotent");
}

#[test]
fn fmt_preserves_already_canonical_body_structure() {
    // dprint normalises `*italic*` → `_italic_`; code fences and HTML
    // comments are preserved. The test uses already-canonical dprint output
    // so the body should survive the round-trip unchanged.
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home");
    fs::create_dir_all(&home).unwrap();
    let item = tmp.path().join("preserve-body/SKILL.md");
    // Body already in dprint canonical form (underscores, not asterisks).
    let body = concat!(
        "\n",
        "## A heading\n",
        "\n",
        "Some prose with _italic_ and **bold**.\n",
        "\n",
        "```rust\n",
        "fn main() {}\n",
        "```\n",
        "\n",
        "<!-- a comment -->\n",
    );
    write(
        &item,
        &format!(
            "---\nschema: 1\nname: preserve-body\ndescription: Body must be preserved verbatim.\n---\n{body}"
        ),
    );

    common::upskill_cmd(&home)
        .current_dir(tmp.path())
        .args(["fmt"])
        .assert()
        .success();

    let after = fs::read_to_string(&item).unwrap();
    assert!(
        after.ends_with(body),
        "body changed:\n{after}\n\nexpected suffix:\n{body}"
    );
}

#[test]
fn fmt_refuses_to_run_inside_consumer_project() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home");
    fs::create_dir_all(&home).unwrap();
    fs::write(
        tmp.path().join(".upskill-lock.json"),
        r#"{"schema":2,"items":[]}"#,
    )
    .unwrap();

    let assert = common::upskill_cmd(&home)
        .current_dir(tmp.path())
        .args(["fmt"])
        .assert()
        .failure()
        .code(2);
    let stderr = String::from_utf8(assert.get_output().stderr.clone()).unwrap();
    assert!(
        stderr.contains("consumer project") || stderr.contains(".upskill-lock.json"),
        "expected refusal: {stderr}"
    );
}

#[test]
fn fmt_reports_files_changed_count() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home");
    fs::create_dir_all(&home).unwrap();
    // needs-fmt: frontmatter out of order — will be changed.
    write(
        &tmp.path().join("needs-fmt/SKILL.md"),
        concat!(
            "---\n",
            "name: needs-fmt\n",
            "schema: 1\n",
            "description: Out-of-order frontmatter.\n",
            "---\n",
            "\n",
            "## body\n",
        ),
    );
    // clean: already in fully canonical form (correct key order + blank-line
    // seam) — must not be changed.
    write(
        &tmp.path().join("clean/SKILL.md"),
        concat!(
            "---\n",
            "schema: 1\n",
            "name: clean\n",
            "description: Already canonical.\n",
            "---\n",
            "\n",
            "## body\n",
        ),
    );

    let assert = common::upskill_cmd(&home)
        .current_dir(tmp.path())
        .args(["fmt"])
        .assert()
        .success();
    let out = String::from_utf8(assert.get_output().stdout.clone()).unwrap();
    assert!(
        out.contains("1 file") && out.contains("changed"),
        "expected change count: {out}"
    );
}

#[test]
fn fmt_orders_command_keys_canonically() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home");
    fs::create_dir_all(&home).unwrap();
    let path = tmp.path().join("release-notes/COMMAND.md");
    write(
        &path,
        "---\nargument-hint: \"[version]\"\ndescription: Write the notes\nname: release-notes\nschema: 1\n---\n\nWrite the notes.\n",
    );
    common::upskill_cmd(&home)
        .current_dir(tmp.path())
        .args(["fmt", "."])
        .assert()
        .success();
    let after = fs::read_to_string(&path).unwrap();
    let lines: Vec<_> = after.lines().collect();
    assert_eq!(lines.len(), 8, "{after}");
    assert_eq!(lines[0], "---", "{after}");
    assert_eq!(lines[5], "---", "{after}");
    assert!(after.ends_with("Write the notes.\n"), "{after}");
    for (line, key) in
        lines
            .iter()
            .skip(1)
            .zip(["schema:", "name:", "description:", "argument-hint:"])
    {
        assert!(line.starts_with(key), "{after}");
    }
    common::upskill_cmd(&home)
        .current_dir(tmp.path())
        .args(["fmt", "."])
        .assert()
        .success();
    assert_eq!(fs::read_to_string(&path).unwrap(), after);
}

#[test]
fn fmt_orders_every_command_key_canonically() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home");
    fs::create_dir_all(&home).unwrap();
    let path = tmp.path().join("release-notes/COMMAND.md");
    write(
        &path,
        "---\nignore: [\"*.tmp\"]\nmetadata: {team: docs}\nlicense: MIT\nargument-hint: \"[version]\"\ndescription: Write the notes\nname: release-notes\nschema: 1\n---\n\nWrite the notes.\n",
    );
    common::upskill_cmd(&home)
        .current_dir(tmp.path())
        .args(["fmt", "."])
        .assert()
        .success();
    let after = fs::read_to_string(&path).unwrap();
    let keys: Vec<_> = after
        .lines()
        .skip(1)
        .take_while(|line| *line != "---")
        .map(|line| line.split(':').next().unwrap().to_string())
        .collect();
    assert_eq!(
        keys,
        [
            "schema",
            "name",
            "description",
            "argument-hint",
            "license",
            "metadata",
            "ignore"
        ],
        "{after}"
    );
}

#[test]
fn fmt_refuses_a_command_with_an_unknown_field_or_a_client_block() {
    for (extra, field) in [("audience: [x]\n", "audience"), ("claude: {}\n", "claude")] {
        let tmp = tempfile::tempdir().unwrap();
        let home = tmp.path().join("home");
        fs::create_dir_all(&home).unwrap();
        let path = tmp.path().join("release-notes/COMMAND.md");
        let raw = format!(
            "---\nschema: 1\nname: release-notes\ndescription: Write the notes\n{extra}---\n\nWrite the notes.\n"
        );
        write(&path, &raw);
        let assert = common::upskill_cmd(&home)
            .current_dir(tmp.path())
            .args(["fmt", "."])
            .assert()
            .failure();
        let stderr = String::from_utf8(assert.get_output().stderr.clone()).unwrap();
        assert!(stderr.contains(field), "{field}: {stderr}");
        assert_eq!(fs::read_to_string(&path).unwrap(), raw);
    }
}

#[test]
fn fmt_orders_hook_keys_canonically() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home");
    fs::create_dir_all(&home).unwrap();
    let path = tmp.path().join("guard/HOOK.md");
    write(
        &path,
        "---\nignore:\n  - draft.md\nmetadata:\n  version: \"1.0\"\nlicense: MIT\nevents:\n  session-start:\n  prompt-submit:\ndescription: Test hook\nname: guard\nschema: 1\n---\n\nText.\n",
    );
    common::upskill_cmd(&home)
        .current_dir(tmp.path())
        .args(["fmt", "."])
        .assert()
        .success();
    let after = fs::read_to_string(&path).unwrap();
    assert_eq!(
        after,
        "---\nschema: 1\nname: guard\ndescription: Test hook\nevents:\n  session-start:\n  prompt-submit:\nlicense: MIT\nmetadata:\n  version: \"1.0\"\nignore:\n  - draft.md\n---\n\nText.\n"
    );
    common::upskill_cmd(&home)
        .current_dir(tmp.path())
        .args(["fmt", "."])
        .assert()
        .success();
    assert_eq!(fs::read_to_string(&path).unwrap(), after);
}

#[test]
fn fmt_formats_the_body_of_a_hook() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home");
    fs::create_dir_all(&home).unwrap();
    let path = tmp.path().join("guard/HOOK.md");
    write(
        &path,
        "---\nschema: 1\nname: guard\ndescription: Test hook\nevents:\n  session-start:\n---\n\n* one\n* two\n",
    );
    common::upskill_cmd(&home)
        .current_dir(tmp.path())
        .args(["fmt", "."])
        .assert()
        .success();
    assert_eq!(
        fs::read_to_string(&path).unwrap(),
        "---\nschema: 1\nname: guard\ndescription: Test hook\nevents:\n  session-start:\n---\n\n- one\n- two\n"
    );
}

/// Issue #663: `fmt` formats an item one category level down
/// (`<dir>/items/<name>/`), and leaves an item in a hidden directory alone.
#[test]
fn fmt_formats_an_item_in_a_category_directory_and_skips_a_hidden_one() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home");
    fs::create_dir_all(&home).unwrap();
    let scrambled = "---\ndescription: Shuffled keys.\nname: deep\n---\n\nBody.\n";
    let item = tmp.path().join("reg/items/deep/SKILL.md");
    let hidden = tmp.path().join("reg/.cache/deep/SKILL.md");
    write(&item, scrambled);
    write(&hidden, scrambled);

    common::upskill_cmd(&home)
        .current_dir(tmp.path())
        .args(["fmt", "reg"])
        .assert()
        .success();

    let after = fs::read_to_string(&item).unwrap();
    assert!(
        after.find("name:").unwrap() < after.find("description:").unwrap(),
        "{after}"
    );
    assert_eq!(fs::read_to_string(&hidden).unwrap(), scrambled);
}
