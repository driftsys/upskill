//! opencode rules in the global scope (issue #581).
//!
//! opencode expands neither `**` nor a wildcard in a directory segment in
//! the `instructions` array of its global config. A rule installed with
//! `--global` is therefore listed there by the absolute path of its
//! generated file. The project scope keeps the single relative glob in
//! `<root>/opencode.json`.

mod common;

use std::fs;
use std::path::{Path, PathBuf};

struct Env {
    _tmp: tempfile::TempDir,
    home: PathBuf,
    cwd: PathBuf,
    source: PathBuf,
}

impl Env {
    /// A fake home, a directory that is not a project, and a source with
    /// the rules `rule-a` and `rule-b`.
    fn new() -> Self {
        let tmp = tempfile::tempdir().unwrap();
        let root = common::plain_path(tmp.path().canonicalize().unwrap());
        let home = root.join("home");
        let cwd = root.join("cwd");
        let source = root.join("source");
        fs::create_dir_all(&home).unwrap();
        fs::create_dir_all(&cwd).unwrap();
        let env = Env {
            _tmp: tmp,
            home,
            cwd,
            source,
        };
        env.write_rule("rule-a");
        env.write_rule("rule-b");
        env
    }

    fn write_rule(&self, name: &str) {
        let dir = self.source.join(name);
        fs::create_dir_all(&dir).unwrap();
        fs::write(
            dir.join("RULE.md"),
            format!(
                "---\nschema: 1\nname: {name}\ndescription: rule for the issue 581 tests.\n---\n\n## Body\n\nText.\n"
            ),
        )
        .unwrap();
    }

    fn run(&self, args: &[&str], xdg: Option<&Path>) -> assert_cmd::assert::Assert {
        let mut cmd = common::upskill_cmd(&self.home);
        cmd.current_dir(&self.cwd).args(args);
        if let Some(xdg) = xdg {
            cmd.env("XDG_CONFIG_HOME", xdg);
        }
        cmd.assert()
    }

    fn add_global(&self, xdg: Option<&Path>) {
        let source = self.source.to_str().unwrap();
        self.run(&["add", source, "--opencode", "--global"], xdg)
            .success();
    }

    fn config(&self) -> PathBuf {
        self.home
            .join(".config")
            .join("opencode")
            .join("opencode.json")
    }

    fn entry(&self, name: &str) -> String {
        self.home
            .join(".agents")
            .join("rules")
            .join(name)
            .join("RULE.md")
            .to_str()
            .unwrap()
            .to_string()
    }
}

fn read_json(path: &Path) -> serde_json::Value {
    serde_json::from_str(&fs::read_to_string(path).unwrap()).unwrap()
}

fn stdout(assert: &assert_cmd::assert::Assert) -> String {
    String::from_utf8_lossy(&assert.get_output().stdout).into_owned()
}

#[test]
fn global_add_writes_one_absolute_entry_per_rule_and_keeps_a_foreign_entry() {
    let env = Env::new();
    fs::create_dir_all(env.config().parent().unwrap()).unwrap();
    fs::write(
        env.config(),
        r#"{"theme": "dark", "instructions": ["/elsewhere/own.md"]}"#,
    )
    .unwrap();

    env.add_global(None);

    let config = read_json(&env.config());
    assert_eq!(
        config["instructions"],
        serde_json::json!([
            "/elsewhere/own.md",
            env.entry("rule-a"),
            env.entry("rule-b")
        ]),
        "{config}"
    );
    assert_eq!(config["theme"], "dark", "{config}");
    assert!(
        Path::new(&env.entry("rule-a")).is_file(),
        "the entry names the generated file"
    );
    assert!(!env.home.join("opencode.json").exists());
    assert!(
        !env.home.join(".config/opencode/AGENTS.md").exists(),
        "AGENTS.md of the user is not written"
    );
}

#[test]
fn global_add_twice_writes_each_entry_once() {
    let env = Env::new();
    env.add_global(None);
    env.add_global(None);

    let config = read_json(&env.config());
    assert_eq!(
        config["instructions"],
        serde_json::json!([env.entry("rule-a"), env.entry("rule-b")]),
        "{config}"
    );
}

#[cfg(unix)]
#[test]
fn global_add_retries_both_instruction_changes_after_a_failed_exclusion() {
    use std::os::unix::fs::PermissionsExt;

    let env = Env::new();
    let source = env.source.to_str().unwrap();
    env.run(&["add", source, "rule-b", "--opencode", "--global"], None)
        .success();
    let config = env.config();
    let before = fs::read(&config).unwrap();
    let original = fs::metadata(&config).unwrap().permissions();
    fs::set_permissions(&config, fs::Permissions::from_mode(0o444)).unwrap();
    if fs::OpenOptions::new().write(true).open(&config).is_ok() {
        fs::set_permissions(&config, original).unwrap();
        return;
    }
    let args = [
        "add",
        source,
        "rule-a",
        "--exclude",
        "rule-b",
        "--opencode",
        "--global",
    ];
    let failed = env.run(&args, None);
    fs::set_permissions(&config, original).unwrap();
    failed
        .failure()
        .stderr(predicates::str::contains("opencode.json"));

    let failed_config = fs::read(&config).unwrap();
    let was_installed = Path::new(&env.entry("rule-b")).is_file();
    let journal = read_json(&env.home.join(".upskill-lock.json"));
    env.run(&args, None).success();
    assert_eq!(
        instructions_of(&env),
        serde_json::json!([env.entry("rule-a")])
    );
    assert_eq!(failed_config, before);
    assert!(was_installed, "restore the excluded rule on config failure");
    assert!(journal["excludes"].as_array().is_none_or(Vec::is_empty));
    let items = journal["items"].as_array().unwrap();
    assert!(items.iter().any(|item| item["name"] == "rule-b"));
    assert!(items.iter().any(|item| item["name"] == "rule-a"
        && !item["pending"].as_array().unwrap().is_empty()));
    assert!(!Path::new(&env.entry("rule-b")).exists());
    assert!(Path::new(&env.entry("rule-a")).is_file());
}

#[test]
fn global_add_restores_the_config_if_the_final_exclusion_save_fails() {
    let env = Env::new();
    env.add_global(None);
    let source = env.source.to_str().unwrap();
    let lock_path = env.home.join(".upskill-lock.json");
    let lock_before = fs::read(&lock_path).unwrap();
    let config_before = fs::read(env.config()).unwrap();
    let linked = env.home.join("dotfile.json");
    fs::hard_link(env.config(), &linked).unwrap();
    fs::create_dir(lock_path.with_extension("json.tmp")).unwrap();

    env.run(
        &[
            "add",
            source,
            "--exclude",
            "rule-b",
            "--opencode",
            "--global",
        ],
        None,
    )
    .failure()
    .stderr(predicates::str::contains(".upskill-lock.json.tmp"));

    assert_eq!(fs::read(&lock_path).unwrap(), lock_before);
    assert_eq!(fs::read(env.config()).unwrap(), config_before);
    assert!(Path::new(&env.entry("rule-b")).is_file());
    // The rollback keeps the file, so a hard link to it still matches.
    fs::write(&linked, "{}").unwrap();
    assert_eq!(fs::read(env.config()).unwrap(), b"{}");
}

#[cfg(unix)]
#[test]
fn a_failed_global_exclusion_keeps_a_dangling_config_link() {
    let env = Env::new();
    let source = env.source.to_str().unwrap();
    let config = env.config();
    let missing = env.home.join("not-mounted/opencode.json");
    fs::create_dir_all(config.parent().unwrap()).unwrap();
    std::os::unix::fs::symlink(&missing, &config).unwrap();
    let args = [
        "add",
        source,
        "--exclude",
        "rule-b",
        "--opencode",
        "--global",
    ];

    env.run(&args, None).failure();
    assert_eq!(fs::read_link(&config).unwrap(), missing);

    fs::create_dir(missing.parent().unwrap()).unwrap();
    env.run(&args, None).success();
    assert!(missing.is_file());
    assert_eq!(fs::read_link(&config).unwrap(), missing);
}

#[test]
fn global_add_follows_an_absolute_xdg_config_home() {
    let env = Env::new();
    let xdg = env.home.parent().unwrap().join("xdg");
    env.add_global(Some(&xdg));

    let config = read_json(&xdg.join("opencode/opencode.json"));
    assert_eq!(
        config["instructions"],
        serde_json::json!([env.entry("rule-a"), env.entry("rule-b")]),
        "{config}"
    );
    assert!(!env.config().exists());
}

#[test]
fn global_add_for_another_client_writes_no_opencode_entry() {
    let env = Env::new();
    let source = env.source.to_str().unwrap();
    env.run(&["add", source, "--claude", "--global"], None)
        .success();

    assert!(!env.config().exists());
}

#[test]
fn global_add_without_a_rule_writes_no_instructions_entry() {
    let env = Env::new();
    fs::remove_dir_all(env.source.join("rule-a")).unwrap();
    fs::remove_dir_all(env.source.join("rule-b")).unwrap();
    let skill = env.source.join("skill-a/SKILL.md");
    fs::create_dir_all(skill.parent().unwrap()).unwrap();
    fs::write(
        &skill,
        "---\nschema: 1\nname: skill-a\ndescription: skill for the issue 581 tests.\n---\n\n## Body\n\nText.\n",
    )
    .unwrap();
    env.add_global(None);

    assert!(!env.config().exists());
}

#[test]
fn global_remove_deletes_only_the_entry_of_the_removed_rule() {
    let env = Env::new();
    env.add_global(None);
    let mut config = read_json(&env.config());
    config["instructions"]
        .as_array_mut()
        .unwrap()
        .push(serde_json::json!("/elsewhere/own.md"));
    fs::write(env.config(), config.to_string()).unwrap();

    env.run(&["remove", "rule-a", "--global"], None).success();

    let config = read_json(&env.config());
    assert_eq!(
        config["instructions"],
        serde_json::json!([env.entry("rule-b"), "/elsewhere/own.md"]),
        "{config}"
    );
}

#[test]
fn global_update_removes_the_entry_of_a_rule_that_the_source_no_longer_has() {
    let env = Env::new();
    env.add_global(None);
    fs::remove_dir_all(env.source.join("rule-b")).unwrap();

    env.run(&["update", "--yes", "--global"], None).code(0);

    let config = read_json(&env.config());
    assert_eq!(
        config["instructions"],
        serde_json::json!([env.entry("rule-a")]),
        "{config}"
    );
}

#[test]
fn global_doctor_reports_a_removed_entry_and_update_restores_it() {
    let env = Env::new();
    env.add_global(None);
    let clean = env.run(&["doctor", "--global"], None).code(0);
    let clean_text = stdout(&clean);
    assert!(!clean_text.contains("doctor: 0"), "{clean_text}");
    assert!(
        !clean_text.contains("not installed for opencode are listed"),
        "{clean_text}"
    );
    assert!(
        !clean_text.contains("that the lockfile does not record"),
        "{clean_text}"
    );

    let mut config = read_json(&env.config());
    config["instructions"] = serde_json::json!([env.entry("rule-b")]);
    fs::write(env.config(), config.to_string()).unwrap();

    let out = env.run(&["doctor", "--global"], None).code(1);
    let text = stdout(&out);
    assert!(
        text.contains(
            "doctor: 1 rule(s) installed for opencode are missing from the global opencode config"
        ),
        "{text}"
    );
    assert!(
        text.contains(&format!("rule rule-a ({})", env.config().display())),
        "{text}"
    );
    assert!(!text.contains("rule rule-b"), "{text}");

    env.run(&["update", "--yes", "--global"], None).code(0);

    let config = read_json(&env.config());
    assert_eq!(
        config["instructions"],
        serde_json::json!([env.entry("rule-b"), env.entry("rule-a")]),
        "{config}"
    );
    env.run(&["doctor", "--global"], None).code(0);
}

#[test]
fn global_doctor_json_lists_the_missing_entry() {
    let env = Env::new();
    env.add_global(None);
    fs::remove_file(env.config()).unwrap();

    let out = env.run(&["doctor", "--global", "--json"], None).code(1);
    let value: serde_json::Value = serde_json::from_str(&stdout(&out)).unwrap();
    let missing = &value["scopes"][0]["missing_rule_entries"];
    assert_eq!(missing.as_array().unwrap().len(), 2, "{value}");
    assert_eq!(missing[0]["name"], "rule-a", "{value}");
    assert_eq!(missing[0]["client"], "opencode", "{value}");
    assert_eq!(
        missing[0]["config"].as_str().unwrap(),
        env.config().to_str().unwrap(),
        "{value}"
    );
}

#[cfg(unix)]
#[test]
fn global_update_preview_lists_the_config_when_an_entry_would_be_added() {
    let env = Env::new();
    env.add_global(None);
    fs::remove_file(env.config()).unwrap();

    let result =
        common::update_in_terminal(env.home.parent().unwrap(), &env.home, &["--global"], "n\n");
    let out = result["stdout"].as_str().unwrap();
    assert!(lists_the_config(out), "{result}");
    assert!(!env.config().exists(), "a declined update writes nothing");
}

#[test]
fn global_add_errors_when_instructions_is_not_an_array() {
    let env = Env::new();
    fs::create_dir_all(env.config().parent().unwrap()).unwrap();
    fs::write(env.config(), r#"{"instructions": "x"}"#).unwrap();
    let source = env.source.to_str().unwrap();

    let out = env
        .run(&["add", source, "--opencode", "--global"], None)
        .failure();

    let err = String::from_utf8_lossy(&out.get_output().stderr).into_owned();
    assert!(err.contains("`instructions` must be an array"), "{err}");
}

#[test]
fn project_add_still_writes_the_single_relative_glob() {
    let env = Env::new();
    fs::create_dir_all(env.cwd.join(".git")).unwrap();
    let source = env.source.to_str().unwrap();
    env.run(&["add", source, "--opencode", "--project"], None)
        .success();

    let config = read_json(&env.cwd.join("opencode.json"));
    assert_eq!(
        config["instructions"],
        serde_json::json!([".agents/rules/**/RULE.md"]),
        "{config}"
    );
    assert!(!env.config().exists());
}

const JSONC: &str = "{ // a comment\n  \"theme\": \"x\"\n}\n";

fn write_jsonc_config(env: &Env) {
    fs::create_dir_all(env.config().parent().unwrap()).unwrap();
    fs::write(env.config(), JSONC).unwrap();
}

#[test]
fn global_add_of_a_skill_does_not_read_the_opencode_config() {
    let env = Env::new();
    fs::remove_dir_all(env.source.join("rule-a")).unwrap();
    fs::remove_dir_all(env.source.join("rule-b")).unwrap();
    let skill = env.source.join("skill-a/SKILL.md");
    fs::create_dir_all(skill.parent().unwrap()).unwrap();
    fs::write(
        &skill,
        "---\nschema: 1\nname: skill-a\ndescription: skill for the issue 581 tests.\n---\n\n## Body\n\nText.\n",
    )
    .unwrap();
    write_jsonc_config(&env);

    let source = env.source.to_str().unwrap();
    env.run(&["add", source, "--claude", "--global"], None)
        .success();

    assert_eq!(fs::read_to_string(env.config()).unwrap(), JSONC);
}

#[test]
fn global_add_of_a_rule_for_another_client_does_not_read_the_opencode_config() {
    let env = Env::new();
    write_jsonc_config(&env);

    let source = env.source.to_str().unwrap();
    env.run(&["add", source, "--claude", "--global"], None)
        .success();
    env.run(&["update", "--yes", "--global"], None).code(0);
    env.run(&["remove", "rule-a", "--global"], None).success();

    assert_eq!(fs::read_to_string(env.config()).unwrap(), JSONC);
}

#[test]
fn a_hand_written_entry_of_the_same_form_survives_add_update_and_remove() {
    let env = Env::new();
    let mine = env.entry("mine");
    fs::create_dir_all(env.config().parent().unwrap()).unwrap();
    fs::write(
        env.config(),
        serde_json::json!({ "instructions": [mine] }).to_string(),
    )
    .unwrap();

    env.add_global(None);
    let has_mine = |env: &Env| {
        read_json(&env.config())["instructions"]
            .as_array()
            .unwrap()
            .contains(&serde_json::json!(env.entry("mine")))
    };
    assert!(has_mine(&env));

    fs::remove_dir_all(env.source.join("rule-b")).unwrap();
    env.run(&["update", "--yes", "--global"], None).code(0);
    assert!(has_mine(&env));

    env.run(&["remove", "rule-a", "--global"], None).success();
    assert!(has_mine(&env));
    let config = read_json(&env.config());
    assert_eq!(
        config["instructions"],
        serde_json::json!([env.entry("mine")]),
        "{config}"
    );
}

#[test]
fn reinstalling_a_rule_for_fewer_clients_deletes_its_opencode_entry() {
    let env = Env::new();
    env.add_global(None);
    let source = env.source.to_str().unwrap();
    env.run(
        &["add", source, "rule-a", "--claude", "--global", "--force"],
        None,
    )
    .success();

    let config = read_json(&env.config());
    assert_eq!(
        config["instructions"],
        serde_json::json!([env.entry("rule-b")]),
        "{config}"
    );
}

#[test]
fn update_with_a_narrower_client_selection_deletes_the_opencode_entries() {
    let env = Env::new();
    env.add_global(None);
    env.run(&["update", "--yes", "--claude", "--global"], None)
        .code(0);

    let config = read_json(&env.config());
    assert_eq!(config["instructions"], serde_json::json!([]), "{config}");
}

#[test]
fn update_restores_the_entry_of_a_rule_whose_generated_file_was_modified() {
    let env = Env::new();
    env.add_global(None);
    let file = env.home.join(".agents/rules/rule-a/RULE.md");
    let text = fs::read_to_string(&file).unwrap();
    fs::write(&file, format!("{text}my edit\n")).unwrap();
    let mut config = read_json(&env.config());
    config["instructions"] = serde_json::json!([env.entry("rule-b")]);
    fs::write(env.config(), config.to_string()).unwrap();

    env.run(&["update", "--yes", "--global"], None).code(0);

    let config = read_json(&env.config());
    assert_eq!(
        config["instructions"],
        serde_json::json!([env.entry("rule-b"), env.entry("rule-a")]),
        "{config}"
    );
    assert!(fs::read_to_string(&file).unwrap().contains("my edit"));
}

fn set_instructions(env: &Env, value: serde_json::Value) {
    fs::create_dir_all(env.config().parent().unwrap()).unwrap();
    fs::write(
        env.config(),
        serde_json::json!({ "instructions": value }).to_string(),
    )
    .unwrap();
}

fn instructions_of(env: &Env) -> serde_json::Value {
    read_json(&env.config())["instructions"].clone()
}

#[test]
fn global_add_of_a_rule_skipped_for_an_unowned_file_writes_no_entry() {
    let env = Env::new();
    let file = env.home.join(".agents/rules/rule-a/RULE.md");
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(&file, "mine\n").unwrap();

    let source = env.source.to_str().unwrap();
    // A skipped item makes `add` exit with 1.
    env.run(&["add", source, "--opencode", "--global"], None)
        .code(1);

    assert_eq!(fs::read_to_string(&file).unwrap(), "mine\n");
    let config = read_json(&env.config());
    assert_eq!(
        config["instructions"],
        serde_json::json!([env.entry("rule-b")]),
        "{config}"
    );
}

#[test]
fn remove_keeps_a_hand_written_entry_for_a_rule_that_never_targeted_opencode() {
    let env = Env::new();
    let source = env.source.to_str().unwrap();
    env.run(&["add", source, "--claude", "--global"], None)
        .success();
    set_instructions(&env, serde_json::json!([env.entry("rule-a")]));

    env.run(&["remove", "rule-a", "--global"], None).success();

    assert_eq!(
        instructions_of(&env),
        serde_json::json!([env.entry("rule-a")])
    );
}

#[test]
fn doctor_reports_and_update_deletes_the_entry_of_a_recorded_rule_not_installed_for_opencode() {
    let env = Env::new();
    let source = env.source.to_str().unwrap();
    env.run(&["add", source, "--claude", "--global"], None)
        .success();
    // The entry of `rule-a`, which the lockfile records for claude only, is
    // left in the config (as after a removal that failed). The entry of
    // `rule-x`, a name that the lockfile does not record, and a foreign entry
    // are also in the config; `doctor` reports `rule-x` as unrecorded.
    set_instructions(
        &env,
        serde_json::json!([
            env.entry("rule-a"),
            env.entry("rule-x"),
            "/elsewhere/own.md"
        ]),
    );

    let out = env.run(&["doctor", "--global"], None).code(1);
    let text = stdout(&out);
    assert!(
        text.lines()
            .any(|l| l.trim_start().starts_with("rule rule-a")),
        "{text}"
    );
    assert!(
        text.lines().any(|l| l.contains(
            "1 rule(s) not installed for opencode are listed in the global opencode config"
        ) && l.contains("`upskill update --global` deletes the entries")),
        "{text}"
    );
    let json = env.run(&["doctor", "--global", "--json"], None).code(1);
    let value: serde_json::Value = serde_json::from_str(&stdout(&json)).unwrap();
    let stale = value["scopes"][0]["stale_rule_entries"].as_array().unwrap();
    assert_eq!(stale.len(), 2, "{value}");
    assert_eq!(stale[0]["name"], "rule-a", "{value}");
    assert_eq!(stale[0]["recorded"], true, "{value}");
    assert_eq!(stale[1]["name"], "rule-x", "{value}");
    assert_eq!(stale[1]["recorded"], false, "{value}");
    assert_eq!(
        stale[0]["config"].as_str().unwrap(),
        env.config().to_str().unwrap(),
        "{value}"
    );

    env.run(&["update", "--yes", "--global"], None).code(0);

    // `update` deletes only the entry of the recorded rule; the entry of
    // `rule-x` stays and `doctor` still reports it.
    assert_eq!(
        instructions_of(&env),
        serde_json::json!([env.entry("rule-x"), "/elsewhere/own.md"])
    );
    let out = env.run(&["doctor", "--global"], None).code(1);
    let text = stdout(&out);
    assert!(
        text.lines()
            .any(|l| l.trim_start().starts_with("rule rule-x")),
        "{text}"
    );
}

#[test]
fn doctor_reports_the_entry_of_a_rule_that_the_lockfile_no_longer_records() {
    let env = Env::new();
    env.add_global(None);
    env.run(&["remove", "rule-a", "--global"], None).success();
    // The entry of `rule-a` is left in the config, as after a removal that
    // failed after the lockfile was saved. Entries in another form, also
    // ones that name an unrecorded rule, are the user's.
    let other_form = format!("{}/", env.entry("rule-z"));
    set_instructions(
        &env,
        serde_json::json!([
            env.entry("rule-a"),
            env.entry("rule-b"),
            other_form,
            "/elsewhere/rule-z/RULE.md"
        ]),
    );

    let out = env.run(&["doctor", "--global"], None).code(1);
    let text = stdout(&out);
    assert!(
        text.lines().any(|l| l.contains(
            "1 entry(ies) in the global opencode config name rule(s) that the lockfile does not record — delete the entries by hand"
        )),
        "{text}"
    );
    assert!(
        text.lines()
            .any(|l| l.trim_start().starts_with("rule rule-a")),
        "{text}"
    );
    let json = env.run(&["doctor", "--global", "--json"], None).code(1);
    let value: serde_json::Value = serde_json::from_str(&stdout(&json)).unwrap();
    let stale = value["scopes"][0]["stale_rule_entries"].as_array().unwrap();
    assert_eq!(stale.len(), 1, "{value}");
    assert_eq!(stale[0]["name"], "rule-a", "{value}");
    assert_eq!(stale[0]["recorded"], false, "{value}");
    assert!(
        value["scopes"][0].get("missing_rule_entries").is_none(),
        "{value}"
    );

    // `update` does not delete an entry for a name that the lockfile does
    // not record.
    env.run(&["update", "--yes", "--global"], None).code(0);
    assert!(
        instructions_of(&env)
            .as_array()
            .unwrap()
            .contains(&serde_json::json!(env.entry("rule-a")))
    );
}

#[test]
fn remove_succeeds_when_the_global_config_cannot_be_edited() {
    let env = Env::new();
    env.add_global(None);
    fs::write(env.config(), r#"{"instructions": "x"}"#).unwrap();

    env.run(&["remove", "rule-a", "--global"], None).success();

    let lock = read_json(&env.home.join(".upskill-lock.json"));
    let names: Vec<_> = lock["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| i["name"].as_str().unwrap().to_string())
        .collect();
    assert_eq!(names, vec!["rule-b"], "{lock}");
    assert_eq!(
        fs::read_to_string(env.config()).unwrap(),
        r#"{"instructions": "x"}"#
    );
}

#[cfg(unix)]
#[test]
fn update_preview_lists_the_config_for_a_deletion_only_change() {
    let env = Env::new();
    env.add_global(None);
    // `--claude` narrows both rules to claude, so the preview lists the config
    // for the deletion of both entries. Declining writes nothing, so both stay.
    let result = common::update_in_terminal(
        env.home.parent().unwrap(),
        &env.home,
        &["--claude", "--global"],
        "n\n",
    );
    let out = result["stdout"].as_str().unwrap();
    assert!(lists_the_config(out), "{result}");
    assert_eq!(instructions_of(&env).as_array().unwrap().len(), 2);
}

#[test]
fn update_validates_the_global_config_before_it_writes_any_file() {
    let env = Env::new();
    env.add_global(None);
    fs::write(env.config(), r#"{"instructions": "x"}"#).unwrap();
    let lock_before = fs::read_to_string(env.home.join(".upskill-lock.json")).unwrap();

    let out = env
        .run(&["update", "--yes", "--claude", "--global"], None)
        .failure();

    let err = String::from_utf8_lossy(&out.get_output().stderr).into_owned();
    assert!(err.contains("`instructions` must be an array"), "{err}");
    assert!(
        env.home.join(".agents/rules/rule-a/RULE.md").exists(),
        "no output was deleted"
    );
    assert!(
        !env.home.join(".claude/rules/rule-a.md").exists(),
        "no rule output was created"
    );
    assert_eq!(
        fs::read_to_string(env.home.join(".upskill-lock.json")).unwrap(),
        lock_before
    );
}

fn write_skill(env: &Env) {
    let skill = env.source.join("skill-a/SKILL.md");
    fs::create_dir_all(skill.parent().unwrap()).unwrap();
    fs::write(
        &skill,
        "---\nschema: 1\nname: skill-a\ndescription: skill for the issue 581 tests.\n---\n\n## Body\n\nText.\n",
    )
    .unwrap();
}

/// A source with `rule-a` and a skill, so that the source stays non-empty.
fn env_with_one_rule_and_a_skill() -> Env {
    let env = Env::new();
    fs::remove_dir_all(env.source.join("rule-b")).unwrap();
    write_skill(&env);
    env
}

#[cfg(unix)]
fn terminal_update(env: &Env, args: &[&str]) -> String {
    let result = common::update_in_terminal(env.home.parent().unwrap(), &env.home, args, "n\n");
    format!(
        "{}{}",
        result["stdout"].as_str().unwrap(),
        result["stderr"].as_str().unwrap()
    )
}

/// True when the preview has a `write` line for the global opencode config,
/// by its path relative to the home directory. The project glob file
/// `opencode.json` at the root is not that path.
#[cfg(unix)]
fn lists_the_config(text: &str) -> bool {
    text.lines().any(|line| {
        line.trim_start().starts_with("write") && line.trim_end().ends_with(GLOBAL_CONFIG_REL)
    })
}

#[cfg(unix)]
const GLOBAL_CONFIG_REL: &str = ".config/opencode/opencode.json";

#[cfg(unix)]
#[test]
fn update_preview_lists_the_config_when_only_an_orphaned_rule_entry_is_deleted() {
    let env = Env::new();
    fs::remove_dir_all(env.source.join("rule-a")).unwrap();
    write_skill(&env);
    env.add_global(None);
    fs::remove_dir_all(env.source.join("rule-b")).unwrap();

    let text = terminal_update(&env, &["--global"]);

    assert!(lists_the_config(&text), "{text}");
}

#[test]
fn update_validates_the_config_before_it_deletes_an_orphaned_rule() {
    let env = Env::new();
    fs::remove_dir_all(env.source.join("rule-a")).unwrap();
    write_skill(&env);
    env.add_global(None);
    fs::remove_dir_all(env.source.join("rule-b")).unwrap();
    fs::write(env.config(), r#"{"instructions": "x"}"#).unwrap();

    let out = env.run(&["update", "--yes", "--global"], None).failure();

    let err = String::from_utf8_lossy(&out.get_output().stderr).into_owned();
    assert!(err.contains("`instructions` must be an array"), "{err}");
    assert!(env.home.join(".agents/rules/rule-b/RULE.md").exists());
}

#[cfg(unix)]
#[test]
fn update_preview_of_an_unchanged_install_does_not_list_the_config() {
    let env = Env::new();
    let second = env.home.parent().unwrap().join("second");
    fs::create_dir_all(second.join("rule-c")).unwrap();
    fs::write(
        second.join("rule-c/RULE.md"),
        "---\nschema: 1\nname: rule-c\ndescription: rule for the issue 581 tests.\n---\n\n## Body\n\nText.\n",
    )
    .unwrap();
    env.add_global(None);
    env.run(
        &["add", second.to_str().unwrap(), "--opencode", "--global"],
        None,
    )
    .success();

    let text = terminal_update(&env, &["--global"]);

    assert!(!lists_the_config(&text), "{text}");
}

#[test]
fn update_preview_ignores_a_skipped_rule_for_the_clients_it_would_drop() {
    let env = env_with_one_rule_and_a_skill();
    let source = env.source.to_str().unwrap();
    env.run(&["add", source, "--opencode", "--global"], None)
        .success();
    // An unowned file at the Claude path makes the rule a skipped item.
    let claude = env.home.join(".claude/rules/rule-a.md");
    fs::create_dir_all(claude.parent().unwrap()).unwrap();
    fs::write(&claude, "mine\n").unwrap();
    fs::write(env.config(), r#"{"instructions": "x"}"#).unwrap();

    let out = env.run(&["update", "--dry-run", "--claude", "--global"], None);

    let err = String::from_utf8_lossy(&out.get_output().stderr).into_owned();
    assert!(!err.contains("must be an array"), "{err}");
}

#[test]
fn update_preview_does_not_add_the_entry_of_a_skipped_rule() {
    let env = env_with_one_rule_and_a_skill();
    let source = env.source.to_str().unwrap();
    env.run(&["add", source, "--claude", "--global"], None)
        .success();
    // An unowned file at the opencode path makes the rule a skipped item.
    let file = env.home.join(".agents/rules/rule-a/RULE.md");
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(&file, "mine\n").unwrap();
    fs::create_dir_all(env.config().parent().unwrap()).unwrap();
    fs::write(env.config(), r#"{"instructions": "x"}"#).unwrap();

    let out = env.run(&["update", "--dry-run", "--opencode", "--global"], None);

    let err = String::from_utf8_lossy(&out.get_output().stderr).into_owned();
    assert!(!err.contains("must be an array"), "{err}");
}

#[test]
fn a_config_that_is_not_strict_json_fails_add_and_update_with_the_parse_error() {
    let env = Env::new();
    write_jsonc_config(&env);
    let source = env.source.to_str().unwrap();
    let out = env
        .run(&["add", source, "--opencode", "--global"], None)
        .failure();
    let err = String::from_utf8_lossy(&out.get_output().stderr).into_owned();
    assert!(err.contains("parse"), "{err}");

    let env = Env::new();
    env.add_global(None);
    write_jsonc_config(&env);
    let out = env.run(&["update", "--yes", "--global"], None).failure();
    let err = String::from_utf8_lossy(&out.get_output().stderr).into_owned();
    assert!(err.contains("parse"), "{err}");
}

#[test]
fn a_clean_global_doctor_json_omits_the_rule_entry_lists() {
    let env = Env::new();
    env.add_global(None);

    let out = env.run(&["doctor", "--global", "--json"], None).code(0);
    let value: serde_json::Value = serde_json::from_str(&stdout(&out)).unwrap();
    let scope = value["scopes"][0].as_object().unwrap();
    assert!(!scope.contains_key("missing_rule_entries"), "{value}");
    assert!(!scope.contains_key("stale_rule_entries"), "{value}");
}

#[test]
fn doctor_reports_every_rule_as_missing_when_the_config_is_not_strict_json() {
    let env = Env::new();
    env.add_global(None);
    write_jsonc_config(&env);

    let out = env.run(&["doctor", "--global", "--json"], None).code(1);

    let value: serde_json::Value = serde_json::from_str(&stdout(&out)).unwrap();
    let missing = value["scopes"][0]["missing_rule_entries"]
        .as_array()
        .unwrap();
    let names: Vec<&str> = missing
        .iter()
        .map(|m| m["name"].as_str().unwrap())
        .collect();
    assert_eq!(names, vec!["rule-a", "rule-b"], "{value}");
}

#[test]
fn project_remove_leaves_a_config_entry_under_the_project_root_alone() {
    let env = Env::new();
    let source = env.source.to_str().unwrap();
    env.run(&["add", source, "--opencode", "--project"], None)
        .success();
    // The global form of the entry, under the project root, in the place where
    // the global scope would keep it. Only the global scope edits that file.
    let config = env
        .cwd
        .join(".config")
        .join("opencode")
        .join("opencode.json");
    fs::create_dir_all(config.parent().unwrap()).unwrap();
    let entry = env
        .cwd
        .join(".agents")
        .join("rules")
        .join("rule-a")
        .join("RULE.md");
    let raw = serde_json::json!({ "instructions": [entry] }).to_string();
    fs::write(&config, &raw).unwrap();

    env.run(&["remove", "rule-a", "--project"], None).success();

    assert_eq!(fs::read_to_string(&config).unwrap(), raw);
}

#[test]
fn a_skipped_skill_does_not_stop_the_entry_of_a_rule_with_the_same_name() {
    let env = Env::new();
    fs::remove_dir_all(env.source.join("rule-b")).unwrap();
    // A skill named `rule-a`, in the directory of the rule `rule-a`.
    let skill = env.source.join("rule-a/SKILL.md");
    fs::create_dir_all(skill.parent().unwrap()).unwrap();
    fs::write(
        &skill,
        "---\nschema: 1\nname: rule-a\ndescription: skill for the issue 585 tests.\n---\n\n## Body\n\nText.\n",
    )
    .unwrap();
    // An unowned file at the opencode path of the skill makes the skill a skipped item.
    let file = env.home.join(".agents/skills/rule-a/SKILL.md");
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(&file, "mine\n").unwrap();

    let source = env.source.to_str().unwrap();
    env.run(&["add", source, "--opencode", "--global"], None)
        .code(1);

    assert_eq!(fs::read_to_string(&file).unwrap(), "mine\n");
    assert_eq!(
        instructions_of(&env),
        serde_json::json!([env.entry("rule-a")])
    );
}

#[test]
fn the_entry_of_a_rule_stays_when_a_later_add_skips_the_rule() {
    let env = Env::new();
    env.add_global(None);
    let file = env.home.join(".agents/rules/rule-a/RULE.md");
    let text = fs::read_to_string(&file).unwrap();
    fs::write(&file, format!("{text}my edit\n")).unwrap();

    let source = env.source.to_str().unwrap();
    env.run(&["add", source, "--opencode", "--global"], None)
        .code(1);

    assert_eq!(
        instructions_of(&env),
        serde_json::json!([env.entry("rule-a"), env.entry("rule-b")])
    );
}

#[test]
fn project_doctor_does_not_check_for_stale_global_rule_entries() {
    let env = Env::new();
    let source = env.source.to_str().unwrap();
    env.run(&["add", source, "--claude", "--project"], None)
        .success();
    // The global form of the entry of a claude-only rule, under the project
    // root. Only the global scope looks there.
    let config = env
        .cwd
        .join(".config")
        .join("opencode")
        .join("opencode.json");
    fs::create_dir_all(config.parent().unwrap()).unwrap();
    let entry = env
        .cwd
        .join(".agents")
        .join("rules")
        .join("rule-a")
        .join("RULE.md");
    fs::write(
        &config,
        serde_json::json!({ "instructions": [entry] }).to_string(),
    )
    .unwrap();

    env.run(&["doctor", "--project"], None).code(0);
}

#[cfg(unix)]
#[test]
fn update_preview_lists_and_the_update_deletes_a_stale_entry_that_is_the_only_change() {
    let env = Env::new();
    let source = env.source.to_str().unwrap();
    env.run(&["add", source, "--claude", "--global"], None)
        .success();
    set_instructions(&env, serde_json::json!([env.entry("rule-a")]));

    let declined = terminal_update(&env, &["--global"]);
    assert!(lists_the_config(&declined), "{declined}");
    assert_eq!(
        instructions_of(&env),
        serde_json::json!([env.entry("rule-a")]),
        "a declined update writes nothing"
    );

    let result =
        common::update_in_terminal(env.home.parent().unwrap(), &env.home, &["--global"], "y\n");
    assert_eq!(result["returncode"], 0, "{result}");
    assert_eq!(instructions_of(&env), serde_json::json!([]));
}

#[test]
fn global_add_deletes_a_stale_entry() {
    let env = Env::new();
    let source = env.source.to_str().unwrap();
    env.run(&["add", source, "--claude", "--global"], None)
        .success();
    set_instructions(&env, serde_json::json!([env.entry("rule-a")]));

    env.run(&["add", source, "--claude", "--global"], None)
        .success();

    assert_eq!(instructions_of(&env), serde_json::json!([]));
}

#[test]
fn remove_keeps_a_stale_entry_of_another_rule() {
    let env = Env::new();
    let source = env.source.to_str().unwrap();
    env.run(&["add", source, "--claude", "--global"], None)
        .success();
    set_instructions(&env, serde_json::json!([env.entry("rule-a")]));

    env.run(&["remove", "rule-b", "--global"], None).success();

    assert_eq!(
        instructions_of(&env),
        serde_json::json!([env.entry("rule-a")])
    );
}

#[test]
fn a_malformed_global_config_restores_an_excluded_rule_of_another_client() {
    let env = Env::new();
    let source = env.source.to_str().unwrap();
    env.run(&["add", source, "rule-b", "--claude", "--global"], None)
        .success();
    let rule = env.home.join(".claude/rules/rule-b.md");
    let before = fs::read(&rule).unwrap();
    let config = env.config();
    fs::create_dir_all(config.parent().unwrap()).unwrap();
    fs::write(&config, "not json").unwrap();

    env.run(
        &[
            "add",
            source,
            "rule-a",
            "--exclude",
            "rule-b",
            "--opencode",
            "--global",
        ],
        None,
    )
    .failure()
    .stderr(predicates::str::contains("opencode.json"));

    assert_eq!(fs::read(&config).unwrap(), b"not json");
    let lock = read_json(&env.home.join(".upskill-lock.json"));
    assert!(
        lock["items"]
            .as_array()
            .unwrap()
            .iter()
            .any(|item| item["name"] == "rule-b"),
        "{lock:#}"
    );
    assert_eq!(fs::read(&rule).unwrap(), before);
}

/// The rollback deletes the config that the run created: the file, or the
/// target of a link that the user made.
#[test]
fn a_failed_exclusion_save_deletes_the_config_that_it_created() {
    let linked: &[bool] = if cfg!(unix) { &[false, true] } else { &[false] };
    for &linked in linked {
        let env = Env::new();
        env.add_global(None);
        let source = env.source.to_str().unwrap();
        let config = env.config();
        fs::remove_file(&config).unwrap();
        let target = env.home.join("dotfiles/opencode.json");
        fs::create_dir(target.parent().unwrap()).unwrap();
        #[cfg(unix)]
        if linked {
            std::os::unix::fs::symlink(&target, &config).unwrap();
        }
        fs::create_dir(env.home.join(".upskill-lock.json.tmp")).unwrap();

        env.run(
            &[
                "add",
                source,
                "rule-a",
                "--exclude",
                "rule-b",
                "--opencode",
                "--global",
            ],
            None,
        )
        .failure()
        .stderr(predicates::str::contains(".upskill-lock.json.tmp"));

        assert!(!config.exists() && !target.exists());
        assert_eq!(fs::symlink_metadata(&config).is_ok(), linked);
    }
}
