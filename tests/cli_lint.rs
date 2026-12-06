//! ATDD tests for `upskill lint`.
//!
//! Validates SSOT files against the format spec. Default mode emits
//! warnings and exits 0 unless an error rule fires; `--strict` promotes
//! warnings to errors. Author command (per ADR-0004): refuses to run
//! inside a consumer project (detects `.upskill-lock.json` at the path's
//! root).

mod common;

use predicates::prelude::PredicateBooleanExt;
use std::fs;
use std::path::Path;

const FIXTURES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures");

const UNFORMATTED_SKILL_MD: &str = concat!(
    "---\n",
    "schema: 1\n",
    "name: dirty\n",
    "description: Body uses asterisk bullets that dprint rewrites.\n",
    "---\n",
    "\n",
    "## Body\n",
    "\n",
    "* one\n",
    "* two\n",
);

/// Write a script file with the executable bit that a hook `run` file needs.
fn write_script(path: &Path) {
    write(path, "exit 0\n");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
    }
}

fn write(path: &Path, contents: &str) {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    fs::write(path, contents).unwrap();
}

#[test]
fn lint_clean_fixture_corpus_exits_zero() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home");
    fs::create_dir_all(&home).unwrap();
    let source = tmp.path().join("source");
    let from = format!("{FIXTURES}/items");
    copy_dir_all(Path::new(&from), &source).unwrap();

    let assert = common::upskill_cmd(&home)
        .current_dir(&source)
        .args(["lint"])
        .assert()
        .success();
    let out = String::from_utf8(assert.get_output().stdout.clone()).unwrap();
    assert!(out.contains("0 findings"), "expected clean: {out}");
}

#[test]
fn lint_flags_h1_in_body_as_warning() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home");
    fs::create_dir_all(&home).unwrap();
    let item = tmp.path().join("bad-h1/SKILL.md");
    write(
        &item,
        concat!(
            "---\n",
            "schema: 1\n",
            "name: bad-h1\n",
            "description: H1 in body must be flagged.\n",
            "---\n",
            "\n",
            "# Forbidden heading\n",
            "\n",
            "## Body\n",
            "\n",
            "Some text.\n",
        ),
    );

    let assert = common::upskill_cmd(&home)
        .current_dir(tmp.path())
        .args(["lint"])
        .assert()
        .success(); // warnings only, exit 0 by default
    let out = String::from_utf8(assert.get_output().stdout.clone()).unwrap();
    assert!(out.contains("body-h1"), "expected body-h1 finding: {out}");
    assert!(out.contains("warning"), "expected warning level: {out}");
}

#[test]
fn lint_flags_unformatted_body_as_warning() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home");
    fs::create_dir_all(&home).unwrap();
    let item = tmp.path().join("dirty/SKILL.md");
    write(&item, UNFORMATTED_SKILL_MD);

    let assert = common::upskill_cmd(&home)
        .current_dir(tmp.path())
        .args(["lint"])
        .assert()
        .success(); // warnings only, exit 0 by default
    let out = String::from_utf8(assert.get_output().stdout.clone()).unwrap();
    assert!(
        out.contains("body-format"),
        "expected body-format finding: {out}"
    );
    assert!(out.contains("warning"), "expected warning level: {out}");
}

#[test]
fn lint_strict_fails_on_unformatted_body() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home");
    fs::create_dir_all(&home).unwrap();
    let item = tmp.path().join("dirty/SKILL.md");
    write(&item, UNFORMATTED_SKILL_MD);

    common::upskill_cmd(&home)
        .current_dir(tmp.path())
        .args(["lint", "--strict"])
        .assert()
        .failure(); // --strict promotes the warning to an error → non-zero exit
}

#[test]
fn lint_flags_fence_without_language_as_warning() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home");
    fs::create_dir_all(&home).unwrap();
    let item = tmp.path().join("no-fence-lang/SKILL.md");
    write(
        &item,
        concat!(
            "---\n",
            "schema: 1\n",
            "name: no-fence-lang\n",
            "description: Fence without lang hint must be flagged.\n",
            "---\n",
            "\n",
            "## Example\n",
            "\n",
            "```\n",
            "echo hi\n",
            "```\n",
        ),
    );

    let assert = common::upskill_cmd(&home)
        .current_dir(tmp.path())
        .args(["lint"])
        .assert()
        .success();
    let out = String::from_utf8(assert.get_output().stdout.clone()).unwrap();
    assert!(
        out.contains("fence-lang"),
        "expected fence-lang finding: {out}"
    );
}

#[test]
fn lint_strict_promotes_warnings_to_errors() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home");
    fs::create_dir_all(&home).unwrap();
    let item = tmp.path().join("strict-h1/SKILL.md");
    write(
        &item,
        concat!(
            "---\n",
            "schema: 1\n",
            "name: strict-h1\n",
            "description: Body H1 promoted to error in --strict.\n",
            "---\n",
            "\n",
            "# Body H1 here\n",
        ),
    );

    common::upskill_cmd(&home)
        .current_dir(tmp.path())
        .args(["lint", "--strict"])
        .assert()
        .failure()
        .code(1);
}

#[test]
fn lint_flags_name_directory_mismatch_as_error() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home");
    fs::create_dir_all(&home).unwrap();
    // Directory named foo, frontmatter name is bar — error per §2.1.
    let item = tmp.path().join("foo/SKILL.md");
    write(
        &item,
        concat!(
            "---\n",
            "schema: 1\n",
            "name: bar\n",
            "description: Name mismatch with directory.\n",
            "---\n",
            "\n",
            "## Body\n",
        ),
    );

    common::upskill_cmd(&home)
        .current_dir(tmp.path())
        .args(["lint"])
        .assert()
        .failure()
        .code(1);
}

#[test]
fn lint_flags_unbalanced_directive_as_error() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home");
    fs::create_dir_all(&home).unwrap();
    let item = tmp.path().join("unbalanced/SKILL.md");
    write(
        &item,
        concat!(
            "---\n",
            "schema: 1\n",
            "name: unbalanced\n",
            "description: Open without close.\n",
            "---\n",
            "\n",
            "## Body\n",
            "\n",
            "<!-- @client:claude -->\n",
            "Never closed.\n",
        ),
    );

    common::upskill_cmd(&home)
        .current_dir(tmp.path())
        .args(["lint"])
        .assert()
        .failure()
        .code(1);
}

#[test]
fn lint_refuses_to_run_inside_consumer_project() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home");
    fs::create_dir_all(&home).unwrap();
    // Marker file says "this is a consumer project, not a source tree".
    fs::write(
        tmp.path().join(".upskill-lock.json"),
        r#"{"schema":2,"items":[]}"#,
    )
    .unwrap();

    let assert = common::upskill_cmd(&home)
        .current_dir(tmp.path())
        .args(["lint"])
        .assert()
        .failure()
        .code(2);
    let stderr = String::from_utf8(assert.get_output().stderr.clone()).unwrap();
    assert!(
        stderr.contains("consumer project") || stderr.contains(".upskill-lock.json"),
        "expected refusal message: {stderr}"
    );
}

#[test]
fn lint_flags_bundle_item_name_collision() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home");
    fs::create_dir_all(&home).unwrap();
    let root = tmp.path();

    // Create a skill named "baseline"
    let skill_dir = root.join("baseline");
    fs::create_dir_all(&skill_dir).unwrap();
    fs::write(
        skill_dir.join("SKILL.md"),
        "---\nschema: 1\nname: baseline\ndescription: a skill\n---\n# body\n",
    )
    .unwrap();

    // Create a bundle also named "baseline"
    let bundles_dir = root.join("bundles");
    fs::create_dir_all(&bundles_dir).unwrap();
    fs::write(
        bundles_dir.join("baseline.bundle.yaml"),
        "schema: 1\nname: baseline\ndescription: a bundle\nitems:\n  skills:\n    - baseline\n",
    )
    .unwrap();

    common::upskill_cmd(&home)
        .current_dir(root)
        .args(["lint"])
        .assert()
        .failure()
        .stdout(predicates::str::contains("name-collision"))
        .stdout(predicates::str::contains("baseline"));
}

#[test]
fn lint_excludes_a_command_only_directory_from_name_collision() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home");
    fs::create_dir_all(&home).unwrap();
    write(
        &tmp.path().join("standup/COMMAND.md"),
        "---\nschema: 1\nname: standup\ndescription: Write the notes\n---\n\nWrite the notes.\n",
    );
    write(
        &tmp.path().join("standup.bundle.yaml"),
        "schema: 1\nname: standup\ndescription: a bundle\nitems:\n  commands:\n    - standup\n",
    );
    common::upskill_cmd(&home)
        .current_dir(tmp.path())
        .args(["lint", "--strict"])
        .assert()
        .success()
        .stdout(predicates::str::contains("name-collision").not())
        .stdout(predicates::str::contains("0 findings"));
}

/// Counterpart of the test above: a skill directory that has a bundle's name
/// is still reported, so the exclusion is limited to command and hook items.
#[test]
fn lint_still_reports_a_skill_directory_that_collides_with_a_bundle_next_to_a_command() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home");
    fs::create_dir_all(&home).unwrap();
    write(
        &tmp.path().join("standup/COMMAND.md"),
        "---\nschema: 1\nname: standup\ndescription: Write the notes\n---\n\nWrite the notes.\n",
    );
    write(
        &tmp.path().join("standup.bundle.yaml"),
        "schema: 1\nname: standup\ndescription: a bundle\nitems:\n  commands:\n    - standup\n",
    );
    write(
        &tmp.path().join("baseline/SKILL.md"),
        "---\nschema: 1\nname: baseline\ndescription: A skill\n---\n\nBody.\n",
    );
    write(
        &tmp.path().join("baseline.bundle.yaml"),
        "schema: 1\nname: baseline\ndescription: a bundle\nitems:\n  skills:\n    - baseline\n",
    );
    common::upskill_cmd(&home)
        .current_dir(tmp.path())
        .args(["lint", "--strict"])
        .assert()
        .failure()
        .stdout(predicates::str::contains("name-collision"))
        .stdout(predicates::str::contains("baseline"))
        .stdout(predicates::str::contains("standup.bundle.yaml").not());
}

#[test]
fn lint_accepts_items_without_schema_field() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home");
    fs::create_dir_all(&home).unwrap();
    let root = tmp.path().join("source");
    for (dir, entrypoint) in [
        ("plain-skill", "SKILL.md"),
        ("plain-rule", "RULE.md"),
        ("plain-agent", "AGENT.md"),
    ] {
        write(
            &root.join(dir).join(entrypoint),
            "---\ndescription: An item without schema.\n---\n\nBody.\n",
        );
    }

    let assert = common::upskill_cmd(&home)
        .current_dir(&root)
        .args(["lint", "--strict"])
        .assert()
        .success();
    let out = String::from_utf8(assert.get_output().stdout.clone()).unwrap();
    assert!(
        out.contains("3 file(s) checked, 0 findings"),
        "expected three clean files: {out}"
    );
}

#[test]
fn lint_rejects_bundle_without_schema_field() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home");
    fs::create_dir_all(&home).unwrap();
    let root = tmp.path().join("source");
    write(
        &root.join("bundles/meta.bundle.yaml"),
        "name: meta\ndescription: d\nitems: {}\n",
    );

    common::upskill_cmd(&home)
        .current_dir(&root)
        .args(["lint"])
        .assert()
        .failure()
        .stdout(predicates::str::contains("missing field `schema`"));
}

/// #539: a `SKILL.claude.md` file is an ordinary resource; `lint` reports
/// no finding for it.
#[test]
fn lint_accepts_client_named_body_file_without_warning() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home");
    fs::create_dir_all(&home).unwrap();
    let root = tmp.path().join("source");
    write(
        &root.join("demo/SKILL.md"),
        "---\nschema: 1\nname: demo\ndescription: A demo skill.\n---\n\nBody.\n",
    );
    write(&root.join("demo/SKILL.claude.md"), "Claude-named file.\n");

    let assert = common::upskill_cmd(&home)
        .current_dir(&root)
        .args(["lint", "--strict"])
        .assert()
        .success();
    let out = String::from_utf8(assert.get_output().stdout.clone()).unwrap();
    assert!(
        out.contains("1 file(s) checked, 0 findings"),
        "expected one clean file: {out}"
    );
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
fn lint_accepts_a_command_with_argument_hint() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home");
    fs::create_dir_all(&home).unwrap();
    write(
        &tmp.path().join("release-notes/COMMAND.md"),
        "---\nschema: 1\nname: release-notes\ndescription: Write the release notes\nargument-hint: \"[version]\"\n---\n\n## Steps\n\nWrite the notes for $ARGUMENTS.\n",
    );
    common::upskill_cmd(&home)
        .current_dir(tmp.path())
        .args(["lint", "--strict", "."])
        .assert()
        .success()
        .stdout(predicates::str::contains("1 file(s)"));
}

#[test]
fn lint_flags_a_command_without_name_as_error() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home");
    fs::create_dir_all(&home).unwrap();
    write(
        &tmp.path().join("release-notes/COMMAND.md"),
        "---\nschema: 1\ndescription: Write the release notes\n---\n\nWrite the notes.\n",
    );
    common::upskill_cmd(&home)
        .current_dir(tmp.path())
        .args(["lint", "--strict", "."])
        .assert()
        .code(1)
        .stdout(predicates::str::contains("[frontmatter]"))
        .stdout(predicates::str::contains("missing field `name`"));
}

#[test]
fn lint_flags_a_command_name_that_differs_from_its_directory() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home");
    fs::create_dir_all(&home).unwrap();
    write(
        &tmp.path().join("foo/COMMAND.md"),
        "---\nschema: 1\nname: bar\ndescription: Write the notes\n---\n\nWrite the notes.\n",
    );
    common::upskill_cmd(&home)
        .current_dir(tmp.path())
        .args(["lint", "--strict", "."])
        .assert()
        .code(1)
        .stdout(predicates::str::contains(
            "command `name: bar` must equal directory `foo`",
        ));
}

#[test]
fn lint_flags_a_command_name_mismatch_from_a_bare_relative_path() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home");
    fs::create_dir_all(&home).unwrap();
    write(
        &tmp.path().join("foo/COMMAND.md"),
        "---\nschema: 1\nname: bar\ndescription: Write the notes\n---\n\nWrite the notes.\n",
    );
    for arg in ["COMMAND.md", "."] {
        common::upskill_cmd(&home)
            .current_dir(tmp.path().join("foo"))
            .args(["lint", "--strict", arg])
            .assert()
            .code(1)
            .stdout(predicates::str::contains(
                "command `name: bar` must equal directory `foo`",
            ));
    }
}

#[test]
fn lint_flags_a_skill_name_mismatch_from_a_bare_relative_path() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home");
    fs::create_dir_all(&home).unwrap();
    write(
        &tmp.path().join("foo/SKILL.md"),
        "---\nschema: 1\nname: bar\ndescription: Write the notes\n---\n\nWrite the notes.\n",
    );
    for arg in ["SKILL.md", "."] {
        common::upskill_cmd(&home)
            .current_dir(tmp.path().join("foo"))
            .args(["lint", "--strict", arg])
            .assert()
            .code(1)
            .stdout(predicates::str::contains(
                "skill `name: bar` must equal directory `foo`",
            ));
    }
}

#[test]
fn lint_flags_a_skill_name_mismatch_through_a_parent_path() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home");
    fs::create_dir_all(&home).unwrap();
    write(
        &tmp.path().join("foo/SKILL.md"),
        "---\nschema: 1\nname: bar\ndescription: Write the notes\n---\n\nWrite the notes.\n",
    );
    fs::create_dir_all(tmp.path().join("foo/sub")).unwrap();
    for arg in ["..", "../SKILL.md"] {
        common::upskill_cmd(&home)
            .current_dir(tmp.path().join("foo/sub"))
            .args(["lint", "--strict", arg])
            .assert()
            .code(1)
            .stdout(predicates::str::contains(
                "skill `name: bar` must equal directory `foo`",
            ));
    }
}

#[test]
fn lint_flags_a_command_name_mismatch_through_a_parent_path() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home");
    fs::create_dir_all(&home).unwrap();
    write(
        &tmp.path().join("foo/COMMAND.md"),
        "---\nschema: 1\nname: bar\ndescription: Write the notes\n---\n\nWrite the notes.\n",
    );
    fs::create_dir_all(tmp.path().join("foo/sub")).unwrap();
    common::upskill_cmd(&home)
        .current_dir(tmp.path().join("foo/sub"))
        .args(["lint", "--strict", "../COMMAND.md"])
        .assert()
        .code(1)
        .stdout(predicates::str::contains(
            "command `name: bar` must equal directory `foo`",
        ));
}

/// A symbolic link to a skill directory is compared by the name that the
/// path has as written, not by the name of the link target.
#[cfg(unix)]
#[test]
fn lint_compares_a_skill_through_a_symlinked_directory_by_the_link_name() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home");
    fs::create_dir_all(&home).unwrap();
    write(
        &tmp.path().join("store/target/SKILL.md"),
        "---\nschema: 1\nname: linked\ndescription: Write the notes\n---\n\nWrite the notes.\n",
    );
    fs::create_dir_all(tmp.path().join("skills")).unwrap();
    std::os::unix::fs::symlink(
        tmp.path().join("store/target"),
        tmp.path().join("skills/linked"),
    )
    .unwrap();
    common::upskill_cmd(&home)
        .current_dir(tmp.path())
        .args(["lint", "--strict", "skills/linked/SKILL.md"])
        .assert()
        .success()
        .stdout(predicates::str::contains("must equal directory").not());
    // The same directory under another link name does not match `linked`.
    std::os::unix::fs::symlink(
        tmp.path().join("store/target"),
        tmp.path().join("skills/other"),
    )
    .unwrap();
    common::upskill_cmd(&home)
        .current_dir(tmp.path())
        .args(["lint", "--strict", "skills/other/SKILL.md"])
        .assert()
        .code(1)
        .stdout(predicates::str::contains(
            "skill `name: linked` must equal directory `other`",
        ));
}

#[test]
fn lint_flags_a_command_and_a_skill_in_one_directory() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home");
    fs::create_dir_all(&home).unwrap();
    for entry in ["COMMAND.md", "SKILL.md"] {
        write(
            &tmp.path().join("both").join(entry),
            "---\nschema: 1\nname: both\ndescription: Write the notes\n---\n\nWrite the notes.\n",
        );
    }
    common::upskill_cmd(&home)
        .current_dir(tmp.path())
        .args(["lint", "--strict", "."])
        .assert()
        .code(1)
        .stdout(predicates::str::contains("[command-with-skill]"))
        .stdout(predicates::str::contains(
            "a COMMAND.md and a SKILL.md cannot share the directory `both`",
        ));
    // The finding is an error: it fails the run without `--strict` too.
    common::upskill_cmd(&home)
        .current_dir(tmp.path())
        .args(["lint", "."])
        .assert()
        .code(1)
        .stdout(predicates::str::contains("error"))
        .stdout(predicates::str::contains("[command-with-skill]"));
}

#[test]
fn lint_flags_an_unknown_command_field_as_error() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home");
    fs::create_dir_all(&home).unwrap();
    write(
        &tmp.path().join("release-notes/COMMAND.md"),
        "---\nschema: 1\nname: release-notes\ndescription: Write the notes\naudience: [claude]\n---\n\nWrite the notes.\n",
    );
    common::upskill_cmd(&home)
        .current_dir(tmp.path())
        .args(["lint", "--strict", "."])
        .assert()
        .code(1)
        .stdout(predicates::str::contains("unknown field `audience`"));
}

fn lint_hook_case(
    name: &str,
    extra: &str,
    events: &str,
    body: &str,
    script: bool,
    expected: Option<(&str, &str)>,
) {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home");
    fs::create_dir_all(&home).unwrap();
    let source = tmp.path().join("source");
    let dir = source.join(name);
    write(
        &dir.join("HOOK.md"),
        &format!("---\nschema: 1\ndescription: Test hook\n{extra}events:\n{events}---\n\n{body}"),
    );
    if script {
        write_script(&dir.join("check.sh"));
    }
    let assert = common::upskill_cmd(&home)
        .current_dir(tmp.path())
        .args(["lint", "--strict"])
        .arg(&source)
        .assert();
    if let Some((rule, message)) = expected {
        assert
            .code(1)
            .stdout(predicates::str::contains(rule))
            .stdout(predicates::str::contains(message));
    } else {
        assert.success().stdout(predicates::str::contains("1 file"));
    }
}

#[test]
fn lint_accepts_a_hook_with_a_context_and_a_command_event() {
    lint_hook_case(
        "guard",
        "",
        "  session-start:\n  post-tool: { matcher: edit, run: check.sh }\n",
        "## session-start\n\nRead the guide.\n\n## post-tool\n\nChecks the file.\n",
        true,
        None,
    );
}

#[test]
fn lint_accepts_a_hook_name_that_differs_from_its_directory() {
    lint_hook_case(
        "checks",
        "name: edit-checks\n",
        "  session-start:\n",
        "Text.\n",
        false,
        None,
    );
}

#[test]
fn lint_flags_an_unknown_hook_event() {
    lint_hook_case(
        "guard",
        "",
        "  on-save:\n",
        "Text.\n",
        false,
        Some(("[hook-event]", "unknown event `on-save`; expected one of:")),
    );
}

#[test]
fn lint_flags_a_context_hook_without_text() {
    lint_hook_case(
        "guard",
        "",
        "  session-start:\n  prompt-submit:\n",
        "## session-start\n\nText.\n",
        false,
        Some(("[hook-text]", "context hook `prompt-submit` has no text")),
    );
}

#[test]
fn lint_flags_a_context_hook_on_an_event_without_context() {
    lint_hook_case(
        "guard",
        "",
        "  stop:\n",
        "Text.\n",
        false,
        Some((
            "[hook-event]",
            "event `stop` has no `run`, and a context hook is valid only on",
        )),
    );
}

#[test]
fn lint_flags_a_level_2_heading_that_is_not_an_event() {
    lint_hook_case(
        "guard",
        "",
        "  session-start:\n",
        "## session-start\n\nA.\n\n## Details\n\nB.\n",
        false,
        Some(("[hook-heading]", "use a level-3 heading for content")),
    );
}

#[test]
fn lint_flags_a_run_file_that_does_not_exist() {
    lint_hook_case(
        "guard",
        "",
        "  post-tool: { run: missing.sh }\n",
        "",
        false,
        Some(("[hook-run]", "names no file in the item directory")),
    );
}

#[test]
#[cfg(unix)]
fn lint_flags_a_run_file_that_is_a_symbolic_link() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home");
    fs::create_dir_all(&home).unwrap();
    let source = tmp.path().join("source");
    let dir = source.join("guard");
    write(
        &dir.join("HOOK.md"),
        "---\nschema: 1\ndescription: Test hook\nevents:\n  post-tool: { run: go.sh }\n---\n\n",
    );
    write(&tmp.path().join("real.sh"), "exit 0\n");
    std::os::unix::fs::symlink(tmp.path().join("real.sh"), dir.join("go.sh")).unwrap();
    common::upskill_cmd(&home)
        .current_dir(tmp.path())
        .args(["lint", "--strict"])
        .arg(&source)
        .assert()
        .code(1)
        .stdout(predicates::str::contains("[hook-run]"))
        .stdout(predicates::str::contains(
            "run file `go.sh` is a symbolic link; pack does not copy it",
        ));
}

#[test]
fn lint_flags_a_run_value_with_a_path() {
    lint_hook_case(
        "guard",
        "",
        "  post-tool: { run: ../check.sh }\n",
        "",
        false,
        Some(("[hook-run]", "without a path or arguments")),
    );
}

#[test]
fn lint_flags_a_timeout_without_run() {
    lint_hook_case(
        "guard",
        "",
        "  session-start: { timeout: 5 }\n",
        "Text.\n",
        false,
        Some(("[hook-event]", "sets `timeout` without `run`")),
    );
}

#[test]
fn lint_flags_a_matcher_on_a_context_hook_of_prompt_submit_and_stop() {
    for event in ["prompt-submit", "stop"] {
        lint_hook_case(
            "guard",
            "",
            &format!("  {event}: {{ matcher: edit }}\n"),
            "Text.\n",
            false,
            Some((
                "[hook-event]",
                &format!("a context hook on `{event}` cannot have a `matcher`"),
            )),
        );
    }
}

#[test]
fn lint_accepts_a_matcher_on_a_command_hook_of_stop() {
    lint_hook_case(
        "guard",
        "",
        "  stop: { matcher: edit, run: check.sh }\n",
        "Checks the file.\n",
        true,
        None,
    );
}

#[test]
#[cfg(unix)]
fn lint_flags_a_run_file_without_an_executable_bit() {
    use std::os::unix::fs::PermissionsExt;
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home");
    fs::create_dir_all(&home).unwrap();
    let source = tmp.path().join("source");
    let dir = source.join("guard");
    write(
        &dir.join("HOOK.md"),
        "---\nschema: 1\ndescription: Test hook\nevents:\n  post-tool: { run: check.sh }\n---\n\n",
    );
    write_script(&dir.join("check.sh"));
    fs::set_permissions(dir.join("check.sh"), fs::Permissions::from_mode(0o644)).unwrap();
    common::upskill_cmd(&home)
        .current_dir(tmp.path())
        .args(["lint", "--strict"])
        .arg(&source)
        .assert()
        .code(1)
        .stdout(predicates::str::contains("[hook-run]"))
        .stdout(predicates::str::contains(
            "run file `check.sh` is not executable",
        ));
}

#[test]
fn lint_names_an_unnamed_hook_after_its_directory_when_run_inside_it() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home");
    fs::create_dir_all(&home).unwrap();
    let dir = tmp.path().join("guard");
    write(
        &dir.join("HOOK.md"),
        "---\nschema: 1\ndescription: Test hook\nevents:\n  session-start:\n---\n\nText.\n",
    );
    common::upskill_cmd(&home)
        .current_dir(&dir)
        .args(["lint", "--strict", "."])
        .assert()
        .success();
}

#[test]
fn lint_flags_a_hook_name_outside_the_name_rule() {
    lint_hook_case(
        "upper",
        "name: Upper\n",
        "  session-start:\n",
        "Text.\n",
        false,
        Some((
            "[hook-name]",
            "hook name `Upper` must consist of lowercase letters",
        )),
    );
}

#[test]
fn lint_flags_a_hook_named_context() {
    lint_hook_case(
        "context",
        "",
        "  session-start:\n",
        "Text.\n",
        false,
        Some(("[hook-name]", "the hook name `context` is reserved")),
    );
}

#[test]
fn lint_flags_an_unknown_hook_field() {
    lint_hook_case(
        "guard",
        "audience: [claude]\n",
        "  session-start:\n",
        "Text.\n",
        false,
        Some(("[frontmatter]", "unknown field `audience`")),
    );
}

/// Issue #617: an unreadable directory under the source holds no bundle and
/// does not make `lint` fail.
#[cfg(unix)]
#[test]
fn lint_skips_an_unreadable_directory_in_the_source() {
    use std::os::unix::fs::PermissionsExt;

    /// Restores the mode of the directory on drop, also when the test panics.
    struct Restore<'a>(&'a Path);
    impl Drop for Restore<'_> {
        fn drop(&mut self) {
            let _ = fs::set_permissions(self.0, fs::Permissions::from_mode(0o755));
        }
    }

    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home");
    fs::create_dir_all(&home).unwrap();
    let source = tmp.path().join("reg");
    write(
        &source.join("one/SKILL.md"),
        "---\nname: one\ndescription: Skill one.\n---\n\nBody.\n",
    );
    // A bundle in a readable sibling directory: lint must still find it.
    write(
        &source.join("zz/x.bundle.yaml"),
        "schema: 1\nname: x\ndescription: bundle x.\nitems:\n  skills:\n    - one\n",
    );
    let docs = source.join("docs");
    fs::create_dir_all(&docs).unwrap();

    fs::set_permissions(&docs, fs::Permissions::from_mode(0o000)).unwrap();
    let _restore = Restore(&docs);
    if fs::read_dir(&docs).is_ok() {
        eprintln!("skipped: running as root, the permission has no effect");
        return;
    }
    common::upskill_cmd(&home)
        .current_dir(tmp.path())
        .args(["lint", source.to_str().unwrap()])
        .assert()
        .success()
        .stdout(predicates::str::contains("2 file(s) checked"));
}

/// Issue #663: `lint` checks the items that `pack` finds one category level
/// down (`<dir>/items/<name>/`), not only the bundle file at the root.
#[test]
fn lint_checks_items_in_a_category_directory() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home");
    fs::create_dir_all(&home).unwrap();
    let source = tmp.path().join("reg");
    write(
        &source.join("items/good/SKILL.md"),
        "---\nname: good\ndescription: Skill good.\n---\n\nBody.\n",
    );
    write(
        &source.join("items/bad/SKILL.md"),
        "---\nname: other\ndescription: Skill bad.\n---\n\nBody.\n",
    );
    write(
        &source.join("reg.bundle.yaml"),
        "schema: 1\nname: reg\ndescription: bundle reg.\nitems:\n  skills:\n    - good\n",
    );
    common::upskill_cmd(&home)
        .current_dir(tmp.path())
        .args(["lint", source.to_str().unwrap()])
        .assert()
        .failure()
        .stdout(predicates::str::contains("3 file(s) checked"))
        .stdout(predicates::str::contains("name-matches-dir"))
        .stdout(predicates::str::contains(
            Path::new("items")
                .join("bad")
                .join("SKILL.md")
                .display()
                .to_string(),
        ));
}

/// Issue #663: the `name-collision` check also sees an item in a category
/// directory.
#[test]
fn lint_reports_a_bundle_name_that_collides_with_an_item_in_a_category_directory() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home");
    fs::create_dir_all(&home).unwrap();
    let source = tmp.path().join("reg");
    write(
        &source.join("items/dup/SKILL.md"),
        "---\nname: dup\ndescription: Skill dup.\n---\n\nBody.\n",
    );
    write(
        &source.join("dup.bundle.yaml"),
        "schema: 1\nname: dup\ndescription: bundle dup.\nitems:\n  skills:\n    - dup\n",
    );
    common::upskill_cmd(&home)
        .current_dir(tmp.path())
        .args(["lint", source.to_str().unwrap()])
        .assert()
        .failure()
        .stdout(predicates::str::contains("name-collision"))
        .stdout(predicates::str::contains("collides with skill 'dup'"));
}

/// An item in a hidden directory is checked, because `pack` finds it.
#[test]
fn lint_checks_an_item_in_a_hidden_directory() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home");
    fs::create_dir_all(&home).unwrap();
    let source = tmp.path().join("reg");
    write(
        &source.join("good/SKILL.md"),
        "---\nname: good\ndescription: Skill good.\n---\n\nBody.\n",
    );
    for hidden in [".x/bad/SKILL.md", ".y/SKILL.md", "items/.draft/SKILL.md"] {
        write(
            &source.join(hidden),
            "---\nname: other\ndescription: Skill bad.\n---\n\nBody.\n",
        );
    }
    common::upskill_cmd(&home)
        .current_dir(tmp.path())
        .args(["lint", source.to_str().unwrap()])
        .assert()
        .failure()
        .stdout(predicates::str::contains("4 file(s) checked"))
        .stdout(predicates::str::contains(".draft"));
}

/// A bundle named like a hidden item collides with it.
#[test]
fn lint_reports_a_bundle_name_that_collides_with_an_item_in_a_hidden_directory() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home");
    fs::create_dir_all(&home).unwrap();
    let source = tmp.path().join("reg");
    write(
        &source.join(".x/dup/SKILL.md"),
        "---\nname: dup\ndescription: Skill dup.\n---\n\nBody.\n",
    );
    write(
        &source.join("dup.bundle.yaml"),
        "schema: 1\nname: dup\ndescription: bundle dup.\nitems:\n  skills:\n    - dup\n",
    );
    common::upskill_cmd(&home)
        .current_dir(tmp.path())
        .args(["lint", source.to_str().unwrap()])
        .assert()
        .failure()
        .stdout(predicates::str::contains("collides with skill 'dup'"));
}

/// A rule or agent is named by its frontmatter `name`, as `add` names it: a
/// bundle named like the folder does not collide, a bundle named like the
/// declared name does, and the message names the kind.
#[test]
fn lint_name_collision_uses_the_declared_name_of_a_rule_or_agent() {
    for (file, kind) in [("RULE.md", "rule"), ("AGENT.md", "agent")] {
        let tmp = tempfile::tempdir().unwrap();
        let home = tmp.path().join("home");
        fs::create_dir_all(&home).unwrap();
        let source = tmp.path().join("reg");
        write(
            &source.join("items/folder").join(file),
            "---\nname: declared\ndescription: An item.\n---\n\nBody.\n",
        );
        write(
            &source.join("folder.bundle.yaml"),
            "schema: 1\nname: folder\ndescription: bundle.\nitems:\n  skills:\n    - x\n",
        );
        common::upskill_cmd(&home)
            .current_dir(tmp.path())
            .args(["lint", source.to_str().unwrap()])
            .assert()
            .stdout(predicates::str::contains("name-collision").not());

        write(
            &source.join("declared.bundle.yaml"),
            "schema: 1\nname: declared\ndescription: bundle.\nitems:\n  skills:\n    - x\n",
        );
        common::upskill_cmd(&home)
            .current_dir(tmp.path())
            .args(["lint", source.to_str().unwrap()])
            .assert()
            .failure()
            .stdout(predicates::str::contains(format!(
                "collides with {kind} 'declared'"
            )));
    }
}

#[test]
fn lint_checks_a_hidden_bundle_file_for_contents_and_name_collisions() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home");
    fs::create_dir_all(&home).unwrap();
    let source = tmp.path().join("reg");
    write(
        &source.join(".ok/SKILL.md"),
        "---\nschema: 1\nname: .ok\ndescription: Hidden skill.\n---\n\nBody.\n",
    );
    write(
        &source.join(".ok.bundle.yaml"),
        concat!(
            "schema: 1\nname: .ok\ndescription: Hidden bundle.\nitems:\n  skills: [.ok]\n",
            "lsps:\n  ra:\n    command: rust-analyzer\n    extensions: { '.': rust }\n",
        ),
    );
    common::upskill_cmd(&home)
        .current_dir(&source)
        .arg("lint")
        .assert()
        .failure()
        .stdout(predicates::str::contains("2 file(s) checked"))
        .stdout(predicates::str::contains(
            "extension `.` must have at least one character after the dot",
        ))
        .stdout(predicates::str::contains(
            "bundle name '.ok' collides with skill '.ok'",
        ));
}

#[test]
fn lint_reports_the_first_item_kind_that_collides_with_a_bundle_name() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home");
    fs::create_dir_all(&home).unwrap();
    let source = tmp.path().join("reg");
    write(
        &source.join("alpha/RULE.md"),
        "---\nschema: 1\nname: shared\ndescription: A rule.\n---\n\nBody.\n",
    );
    write(
        &source.join("zeta/AGENT.md"),
        "---\nschema: 1\nname: shared\ndescription: An agent.\n---\n\nBody.\n",
    );
    write(
        &source.join("shared.bundle.yaml"),
        "schema: 1\nname: shared\ndescription: A bundle.\nitems:\n  rules: [shared]\n",
    );
    common::upskill_cmd(&home)
        .current_dir(&source)
        .arg("lint")
        .assert()
        .failure()
        .stdout(predicates::str::contains(
            "bundle name 'shared' collides with rule 'shared'",
        ));
}

#[test]
fn lint_checks_each_co_located_item_name_for_bundle_collisions() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home");
    fs::create_dir_all(&home).unwrap();
    let source = tmp.path().join("reg");
    write(
        &source.join("shared/SKILL.md"),
        "---\nschema: 1\nname: shared\ndescription: A skill.\n---\n\nBody.\n",
    );
    write(
        &source.join("shared/RULE.md"),
        "---\nschema: 1\nname: guard\ndescription: A rule.\n---\n\nBody.\n",
    );
    for (name, kind) in [("shared", "skills"), ("guard", "rules")] {
        write(
            &source.join(format!("{name}.bundle.yaml")),
            &format!(
                "schema: 1\nname: {name}\ndescription: A bundle.\nitems:\n  {kind}: [{name}]\n"
            ),
        );
    }
    common::upskill_cmd(&home)
        .current_dir(&source)
        .arg("lint")
        .assert()
        .failure()
        .stdout(predicates::str::contains(
            "bundle name 'shared' collides with skill 'shared'",
        ))
        .stdout(predicates::str::contains(
            "bundle name 'guard' collides with rule 'guard'",
        ));
}

/// The bundle walk does not follow symbolic links, as in `pack` and `add`:
/// a linked bundle file is not checked.
#[cfg(unix)]
#[test]
fn lint_does_not_follow_a_symbolic_link_to_a_bundle_file() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home");
    fs::create_dir_all(&home).unwrap();
    let source = tmp.path().join("reg");
    let outside = tmp.path().join("outside");
    write(
        &outside.join("x.bundle.yaml"),
        "schema: 1\nname: x\ndescription: bundle x.\nitems:\n  skills:\n    - one\n",
    );
    write(
        &source.join("one/SKILL.md"),
        "---\nname: one\ndescription: Skill one.\n---\n\nBody.\n",
    );
    std::os::unix::fs::symlink(outside.join("x.bundle.yaml"), source.join("x.bundle.yaml"))
        .unwrap();
    std::os::unix::fs::symlink(&outside, source.join("linked")).unwrap();
    common::upskill_cmd(&home)
        .current_dir(tmp.path())
        .args(["lint", source.to_str().unwrap()])
        .assert()
        .success()
        .stdout(predicates::str::contains("1 file(s) checked"));
}

/// An unreadable `skills`, `rules` or `agents` directory is an error, as in
/// `pack`, because the items in it would not be checked.
#[cfg(unix)]
#[test]
fn lint_fails_on_an_unreadable_kind_directory() {
    use std::os::unix::fs::PermissionsExt;

    struct Restore<'a>(&'a Path);
    impl Drop for Restore<'_> {
        fn drop(&mut self) {
            let _ = fs::set_permissions(self.0, fs::Permissions::from_mode(0o755));
        }
    }

    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home");
    fs::create_dir_all(&home).unwrap();
    let source = tmp.path().join("reg");
    write(
        &source.join("one/SKILL.md"),
        "---\nname: one\ndescription: Skill one.\n---\n\nBody.\n",
    );
    for kind_dir in ["skills", "rules", "agents"] {
        let dir = source.join(kind_dir);
        fs::create_dir_all(&dir).unwrap();
        fs::set_permissions(&dir, fs::Permissions::from_mode(0o000)).unwrap();
        let _restore = Restore(&dir);
        if fs::read_dir(&dir).is_ok() {
            eprintln!("skipped: running as root, the permission has no effect");
            return;
        }
        common::upskill_cmd(&home)
            .current_dir(tmp.path())
            .args(["lint", source.to_str().unwrap()])
            .assert()
            .failure()
            .stderr(predicates::str::contains(kind_dir));
        drop(_restore);
        fs::remove_dir(&dir).unwrap();
    }
}

/// A skill is named by its folder, whatever its frontmatter `name` says.
#[test]
fn lint_name_collision_names_a_skill_by_its_folder() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home");
    fs::create_dir_all(&home).unwrap();
    let source = tmp.path().join("reg");
    write(
        &source.join("items/folder/SKILL.md"),
        "---\nname: declared\ndescription: A skill.\n---\n\nBody.\n",
    );
    write(
        &source.join("folder.bundle.yaml"),
        "schema: 1\nname: folder\ndescription: bundle.\nitems:\n  skills:\n    - x\n",
    );
    common::upskill_cmd(&home)
        .current_dir(tmp.path())
        .args(["lint", source.to_str().unwrap()])
        .assert()
        .failure()
        .stdout(predicates::str::contains("collides with skill 'folder'"));
}

/// Issue #642: `lint` reports each name in `items` of a bundle that resolves
/// to no item directory, matched as `add` matches it: a skill or command by
/// its folder, a rule or agent by its frontmatter `name`, and a name only by
/// an item of its own kind. The bundle is in `bundles/` and the items in
/// `skills/`; relative paths to the registry, to `bundles/` and to the
/// bundle file, and absolute paths to the registry and to the bundle file,
/// give the same findings, and a valid bundle gives none.
#[test]
fn lint_reports_a_bundle_item_that_no_item_directory_provides() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home");
    fs::create_dir_all(&home).unwrap();
    let source = tmp.path().join("reg");
    for (rel, body) in [
        ("skills/alpha/SKILL.md", "name: alpha"),
        ("skills/skdir/SKILL.md", "name: other"),
        ("skills/folder/RULE.md", "name: declared"),
        ("skills/agdir/AGENT.md", "name: agname"),
    ] {
        write(
            &source.join(rel),
            &format!("---\n{body}\ndescription: An item.\n---\n\nBody.\n"),
        );
    }
    write(
        &source.join("bundles/b.bundle.yaml"),
        "schema: 1\nname: b\ndescription: bundle b.\nitems:\n  skills: [alpha, skdir, other]\n  rules: [declared, folder]\n  agents: [agname, agdir]\n  commands: [alpha, nocmd]\n  hooks: [nohook]\n",
    );
    write(
        &source.join("bundles/g.bundle.yaml"),
        "schema: 1\nname: g\ndescription: bundle g.\nitems:\n  skills: [alpha, skdir]\n  rules: [declared]\n  agents: [agname]\n",
    );
    let bundle = Path::new("bundles").join("b.bundle.yaml");
    let absolute = source.join(&bundle);
    let paths: [&Path; 5] = [
        Path::new("."),
        Path::new("bundles"),
        &bundle,
        &source,
        &absolute,
    ];
    for path in paths {
        let assert = common::upskill_cmd(&home)
            .current_dir(&source)
            .args(["lint", path.to_str().unwrap()])
            .assert()
            .failure();
        let stdout = String::from_utf8(assert.get_output().stdout.clone()).unwrap();
        let reported: Vec<&str> = stdout
            .lines()
            .filter(|line| line.contains("[bundle-item]"))
            .collect();
        for missing in [
            "rule 'folder'",
            "skill 'other'",
            "agent 'agdir'",
            "command 'alpha'",
            "command 'nocmd'",
            "hook 'nohook'",
        ] {
            assert!(
                reported
                    .iter()
                    .any(|line| line.contains(&format!("bundle 'b' lists {missing}"))),
                "{missing} not reported for {}:\n{stdout}",
                path.display()
            );
        }
        assert_eq!(reported.len(), 6, "{}:\n{stdout}", path.display());
    }
    common::upskill_cmd(&home)
        .current_dir(source.join("bundles"))
        .args(["lint", "g.bundle.yaml"])
        .assert()
        .success()
        .stdout(predicates::str::contains("1 file(s) checked, 0 findings"));
}

/// Issue #642: `lint` searches the registry root that `add <bundle file>`
/// uses. For a bundle in a hidden directory whose tree holds no item, that
/// root is the directory that holds its `bundles` directory, not an ancestor
/// with items, so an item of that ancestor does not resolve the name.
#[test]
fn lint_uses_the_registry_root_of_add_for_a_bundle_file_in_a_hidden_directory() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home");
    fs::create_dir_all(&home).unwrap();
    let source = tmp.path().join("reg");
    write(
        &source.join("skills/alpha/SKILL.md"),
        "---\nname: alpha\ndescription: Skill alpha.\n---\n\nBody.\n",
    );
    let bundle = source.join(".grp/bundles/b.bundle.yaml");
    write(
        &bundle,
        "schema: 1\nname: b\ndescription: bundle b.\nitems:\n  skills: [alpha]\n",
    );
    common::upskill_cmd(&home)
        .current_dir(&source)
        .args(["lint", bundle.to_str().unwrap()])
        .assert()
        .failure()
        .stdout(predicates::str::contains(
            "[bundle-item] bundle 'b' lists skill 'alpha'",
        ));
}
