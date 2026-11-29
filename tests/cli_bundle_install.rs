//! ATDD tests for `upskill add <bundle-file>` (bundle install path).
//!
//! `install_with_lockfile` detects when its source resolves to a
//! `.bundle.yaml` file, walks up to the registry root, discovers sibling
//! bundles, resolves transitively, and installs only the items the
//! resolution names. The lockfile records the entry bundle and every
//! transitive dependency.

mod common;

use std::fs;
use std::path::Path;

const FIXTURES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures");

/// Stage `tests/fixtures/items` and `tests/fixtures/bundles` into a
/// fresh registry root so each test starts with a clean copy. Items
/// land at the root level (format-spec §2.1, ADR-0006); bundles keep
/// their `bundles/` subdirectory.
fn stage_registry(root: &Path) {
    copy_dir_all(Path::new(&format!("{FIXTURES}/items")), root).unwrap();
    copy_dir_all(
        Path::new(&format!("{FIXTURES}/bundles")),
        &root.join("bundles"),
    )
    .unwrap();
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
fn bundle_install_writes_only_referenced_items() {
    // `platform-baseline.bundle.yaml` references every fixture item, so a
    // bundle install renders the same files as a directory install.
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home");
    fs::create_dir_all(&home).unwrap();
    let registry = tmp.path().join("registry");
    let target = tmp.path().join("target");
    stage_registry(&registry);
    fs::create_dir_all(&target).unwrap();
    fs::create_dir_all(target.join(".git")).unwrap();

    let bundle = registry.join("bundles/platform-baseline.bundle.yaml");
    common::upskill_cmd(&home)
        .current_dir(&target)
        .args(["add", bundle.to_str().unwrap()])
        .assert()
        .success();

    assert!(
        target
            .join(".claude/skills/create-api-endpoint/SKILL.md")
            .exists(),
        "skill installed"
    );
    assert!(
        target
            .join(".github/instructions/api-conventions.instructions.md")
            .exists(),
        "rule installed"
    );
    assert!(
        target
            .join(".opencode/agents/security-reviewer.md")
            .exists(),
        "agent installed"
    );
}

#[test]
fn bundle_install_records_bundle_in_lockfile() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home");
    fs::create_dir_all(&home).unwrap();
    let registry = tmp.path().join("registry");
    let target = tmp.path().join("target");
    stage_registry(&registry);
    fs::create_dir_all(&target).unwrap();
    fs::create_dir_all(target.join(".git")).unwrap();

    let bundle = registry.join("bundles/platform-baseline.bundle.yaml");
    common::upskill_cmd(&home)
        .current_dir(&target)
        .args(["add", bundle.to_str().unwrap()])
        .assert()
        .success();

    let raw = fs::read_to_string(target.join(".upskill-lock.json")).unwrap();
    let lock: serde_json::Value = serde_json::from_str(&raw).unwrap();

    let bundles = lock["bundles"].as_array().expect("bundles array");
    assert_eq!(bundles.len(), 1, "one bundle resolved");
    assert_eq!(bundles[0]["name"], "platform-baseline");
    let items = bundles[0]["items"].as_array().expect("bundle items array");
    assert_eq!(items.len(), 4, "1 skill + 2 rules + 1 agent");

    // Item entries land in the regular per-item array too.
    let names: Vec<&str> = lock["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| i["name"].as_str().unwrap())
        .collect();
    assert!(names.contains(&"create-api-endpoint"));
    assert!(names.contains(&"api-conventions"));
    assert!(names.contains(&"license-awareness"));
    assert!(names.contains(&"security-reviewer"));
}

#[test]
fn bundle_install_resolves_transitive_requires() {
    // `platform-extras` requires `platform-baseline`. Installing extras
    // should record both bundles in the lockfile and install items from
    // both bundles' union.
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home");
    fs::create_dir_all(&home).unwrap();
    let registry = tmp.path().join("registry");
    let target = tmp.path().join("target");
    stage_registry(&registry);
    fs::create_dir_all(&target).unwrap();
    fs::create_dir_all(target.join(".git")).unwrap();

    // `extras` has rule `license-awareness`; baseline has the rest.
    // Mark them disjoint so the union is exact (no conflict).
    // Adjust the extras fixture in-place: drop overlap with baseline.
    let extras_path = registry.join("bundles/platform-extras.bundle.yaml");
    let extras = fs::read_to_string(&extras_path).unwrap();
    // Normalise line endings for Windows compatibility (git autocrlf).
    let extras = extras.replace("\r\n", "\n");
    // The fixture lists `license-awareness` which overlaps with baseline.
    // Replace with a non-overlapping rule so the resolver succeeds.
    fs::write(
        &extras_path,
        extras.replace(
            "items:\n  rules:\n    - license-awareness",
            "items:\n  rules: []",
        ),
    )
    .unwrap();

    common::upskill_cmd(&home)
        .current_dir(&target)
        .args(["add", extras_path.to_str().unwrap()])
        .assert()
        .success();

    let raw = fs::read_to_string(target.join(".upskill-lock.json")).unwrap();
    let lock: serde_json::Value = serde_json::from_str(&raw).unwrap();
    let bundles = lock["bundles"].as_array().expect("bundles array");
    let names: Vec<&str> = bundles
        .iter()
        .map(|b| b["name"].as_str().unwrap())
        .collect();
    assert!(
        names.contains(&"platform-extras") && names.contains(&"platform-baseline"),
        "transitive bundles recorded: {names:?}"
    );

    // Items from baseline must be installed too — extras alone has no rules.
    assert!(
        target
            .join(".github/instructions/api-conventions.instructions.md")
            .exists(),
        "baseline rule installed via transitive resolution"
    );
}

#[test]
fn bundle_install_errors_on_item_conflict() {
    // The fixture's `extras` lists `license-awareness` which baseline
    // also lists — that's a (kind=rule, name=license-awareness) conflict
    // when extras requires baseline. Resolution must fail.
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home");
    fs::create_dir_all(&home).unwrap();
    let registry = tmp.path().join("registry");
    let target = tmp.path().join("target");
    stage_registry(&registry);
    fs::create_dir_all(&target).unwrap();
    fs::create_dir_all(target.join(".git")).unwrap();

    let extras = registry.join("bundles/platform-extras.bundle.yaml");
    let assert = common::upskill_cmd(&home)
        .current_dir(&target)
        .args(["add", extras.to_str().unwrap()])
        .assert()
        .failure()
        .code(1);

    let stderr = String::from_utf8(assert.get_output().stderr.clone()).unwrap();
    assert!(
        stderr.contains("item conflict") && stderr.contains("license-awareness"),
        "expected item-conflict error: {stderr}"
    );
}

/// Stage a registry with the **sibling layout**: bundles and items live
/// in separate peer directories under the registry root. This is the
/// layout described in format-spec §2.2 and used by metapowers.
///
/// ```text
/// registry/
/// ├── bundles/
/// │   └── sibling-test.bundle.yaml
/// └── skills/
///     └── license-awareness/
///         └── RULE.md
/// ```
fn stage_sibling_layout_registry(root: &Path) {
    // bundles/ subdir
    let bundles_dir = root.join("bundles");
    fs::create_dir_all(&bundles_dir).unwrap();
    fs::write(
        bundles_dir.join("sibling-test.bundle.yaml"),
        "\
schema: 1
name: sibling-test
description: Test bundle with sibling layout
license: MIT

items:
  rules:
    - license-awareness
",
    )
    .unwrap();

    // skills/ subdir containing the item
    let item_dir = root.join("skills/license-awareness");
    fs::create_dir_all(&item_dir).unwrap();
    fs::copy(
        Path::new(&format!("{FIXTURES}/items/license-awareness/RULE.md")),
        item_dir.join("RULE.md"),
    )
    .unwrap();
}

#[test]
fn bundle_install_sibling_layout_discovers_items_in_peer_directories() {
    // Regression test for #161: when bundles/ and skills/ are siblings
    // under the registry root, `find_registry_root` must detect the
    // registry root and `install_*` must find items in subdirectories.
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home");
    fs::create_dir_all(&home).unwrap();
    let registry = tmp.path().join("registry");
    let target = tmp.path().join("target");
    stage_sibling_layout_registry(&registry);
    fs::create_dir_all(&target).unwrap();
    fs::create_dir_all(target.join(".git")).unwrap();

    let bundle = registry.join("bundles/sibling-test.bundle.yaml");
    common::upskill_cmd(&home)
        .current_dir(&target)
        .args(["add", bundle.to_str().unwrap()])
        .assert()
        .success();

    // The rule must be installed for all clients.
    assert!(
        target
            .join(".github/instructions/license-awareness.instructions.md")
            .exists(),
        "copilot rule installed from sibling layout"
    );
    assert!(
        target
            .join(".agents/rules/license-awareness/RULE.md")
            .exists(),
        "opencode rule installed from sibling layout"
    );

    // Lockfile must record the bundle and item.
    let raw = fs::read_to_string(target.join(".upskill-lock.json")).unwrap();
    let lock: serde_json::Value = serde_json::from_str(&raw).unwrap();
    let items: Vec<&str> = lock["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| i["name"].as_str().unwrap())
        .collect();
    assert!(
        items.contains(&"license-awareness"),
        "lockfile records installed item: {items:?}"
    );
}

/// A bundle and one of its items named together install the item once, so
/// the summary counts the files written and lists each client once.
#[test]
fn summary_counts_an_item_named_with_its_bundle_once() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home");
    fs::create_dir_all(&home).unwrap();
    fs::create_dir_all(tmp.path().join(".git")).unwrap();
    let registry = tmp.path().join("reg");
    for name in ["s1", "s2"] {
        fs::create_dir_all(registry.join(name)).unwrap();
        fs::write(
            registry.join(name).join("SKILL.md"),
            format!("---\nschema: 1\nname: {name}\ndescription: Use for {name}\n---\nBody.\n"),
        )
        .unwrap();
    }
    fs::write(
        registry.join("pack.bundle.yaml"),
        "schema: 1\nname: pack\ndescription: Two skills\nlicense: MIT\n\nitems:\n  skills:\n    - s1\n    - s2\n",
    )
    .unwrap();

    let out = common::upskill_cmd(&home)
        .current_dir(tmp.path())
        .args(["add", "./reg", "pack", "s1", "--claude", "--project"])
        .assert()
        .success();

    let stdout = String::from_utf8(out.get_output().stdout.clone()).unwrap();
    assert!(
        stdout.contains("Installed 2 files from"),
        "stdout: {stdout}"
    );
    assert!(!stdout.contains("claude, claude"), "stdout: {stdout}");
    assert_eq!(stdout.matches("→ claude").count(), 2, "stdout: {stdout}");
    for name in ["s1", "s2"] {
        assert!(
            tmp.path()
                .join(format!(".claude/skills/{name}/SKILL.md"))
                .exists()
        );
    }
}

/// A bundle whose `lsps` entry is invalid is refused before any file is
/// written.
#[test]
fn add_refuses_a_bundle_with_an_invalid_lsp_entry() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home");
    fs::create_dir_all(&home).unwrap();
    fs::create_dir_all(tmp.path().join(".git")).unwrap();
    let registry = tmp.path().join("reg");
    fs::create_dir_all(registry.join("s1")).unwrap();
    fs::write(
        registry.join("s1").join("SKILL.md"),
        "---\nschema: 1\nname: s1\ndescription: Use for s1\n---\nBody.\n",
    )
    .unwrap();
    fs::write(
        registry.join("pack.bundle.yaml"),
        "schema: 1\nname: pack\ndescription: One skill\nlicense: MIT\n\nitems:\n  skills:\n    - s1\n\nlsps:\n  ra:\n    command: rust-analyzer\n    extensions: { rs: rust }\n",
    )
    .unwrap();

    let out = common::upskill_cmd(&home)
        .current_dir(tmp.path())
        .args(["add", "./reg", "pack", "--project", "--claude"])
        .assert()
        .failure();

    let stderr = String::from_utf8(out.get_output().stderr.clone()).unwrap();
    assert!(
        stderr.contains("extension `rs` must start with a dot"),
        "stderr: {stderr}"
    );
    assert!(!tmp.path().join(".claude").exists());
}

/// Write a registry for the issue #642 tests: items whose folder and
/// frontmatter names differ, and `b.bundle.yaml`, which lists names that
/// resolve (`alpha`, `skdir`, `declared`, `agname`) and names that do not.
/// A skill or command is matched by its folder, a rule or agent by its
/// frontmatter `name`, and a name only by an item of its own kind (`alpha`
/// is a skill, not a command). `c.bundle.yaml` requires `b`.
fn stage_unresolved_registry(registry: &Path) {
    let write = |rel: &str, body: &str| {
        let path = registry.join(rel);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, body).unwrap();
    };
    write(
        "alpha/SKILL.md",
        "---\nname: alpha\ndescription: Skill alpha.\n---\n\nBody.\n",
    );
    write(
        "skdir/SKILL.md",
        "---\nname: other\ndescription: A skill.\n---\n\nBody.\n",
    );
    write(
        "folder/RULE.md",
        "---\nname: declared\ndescription: A rule.\n---\n\nBody.\n",
    );
    write(
        "agdir/AGENT.md",
        "---\nname: agname\ndescription: An agent.\n---\n\nBody.\n",
    );
    write(
        "b.bundle.yaml",
        "schema: 1\nname: b\ndescription: bundle b.\nitems:\n  skills: [alpha, skdir, other]\n  rules: [declared, folder]\n  agents: [agname, agdir]\n  commands: [alpha, nocmd]\n  hooks: [nohook]\n",
    );
    write(
        "c.bundle.yaml",
        "schema: 1\nname: c\ndescription: bundle c.\nitems:\n  skills: [alpha]\nrequires:\n  - name: b\n",
    );
}

const UNRESOLVED: &str = "provides: rule `folder`, skill `other`, agent `agdir`, command `alpha`, command `nocmd`, hook `nohook`";

/// Issue #642: `add` of a bundle that lists names that no item directory of
/// its source provides fails, names each one, and writes nothing. This
/// holds for the bundle requested by name, for a bundle reached through
/// `requires`, for a request that also names an item, and for a bundle file.
#[test]
fn bundle_install_errors_on_a_listed_item_that_no_item_directory_provides() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home");
    let registry = tmp.path().join("reg");
    let project = tmp.path().join("proj");
    fs::create_dir_all(&home).unwrap();
    fs::create_dir_all(&project).unwrap();
    stage_unresolved_registry(&registry);
    let reg = registry.to_str().unwrap().to_string();
    let file = registry.join("b.bundle.yaml").to_str().unwrap().to_string();
    for args in [
        vec![reg.as_str(), "b"],
        vec![reg.as_str(), "c"],
        vec![reg.as_str(), "b", "alpha"],
        vec![file.as_str()],
    ] {
        common::upskill_cmd(&home)
            .current_dir(&project)
            .arg("add")
            .args(&args)
            .args(["--project", "--claude"])
            .assert()
            .code(1)
            .stderr(predicates::str::contains("bundle `b` lists items"))
            .stderr(predicates::str::contains(UNRESOLVED));
        assert!(!project.join(".claude").exists(), "{args:?}");
        assert!(!project.join(".upskill-lock.json").exists(), "{args:?}");
    }
}

/// Issue #642: a listed name that no item provides is not checked when the
/// run excludes it, on the bundle path and on the path of a request that
/// also names an item. `add` accepts `--exclude alpha` only because a skill
/// `alpha` exists; the bundle lists `alpha` as a command, which no item
/// provides.
#[test]
fn bundle_install_accepts_an_unresolved_listed_item_that_the_run_excludes() {
    for extra in [&[][..], &["beta"][..]] {
        let tmp = tempfile::tempdir().unwrap();
        let home = tmp.path().join("home");
        let registry = tmp.path().join("reg");
        let project = tmp.path().join("proj");
        fs::create_dir_all(&home).unwrap();
        fs::create_dir_all(&project).unwrap();
        for name in ["alpha", "beta"] {
            fs::create_dir_all(registry.join(name)).unwrap();
            fs::write(
                registry.join(name).join("SKILL.md"),
                format!("---\nname: {name}\ndescription: Skill {name}.\n---\n\nBody.\n"),
            )
            .unwrap();
        }
        fs::write(
            registry.join("b.bundle.yaml"),
            "schema: 1\nname: b\ndescription: bundle b.\nitems:\n  skills: [beta]\n  commands: [alpha]\n",
        )
        .unwrap();
        common::upskill_cmd(&home)
            .current_dir(&project)
            .args(["add", registry.to_str().unwrap(), "b"])
            .args(extra)
            .args(["--exclude", "alpha", "--project", "--claude"])
            .assert()
            .success();
        assert!(
            project.join(".claude/skills/beta/SKILL.md").exists(),
            "{extra:?}"
        );
        assert!(!project.join(".claude/skills/alpha").exists(), "{extra:?}");
    }
}
