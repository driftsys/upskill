mod common;

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

fn tree(root: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    fn visit(root: &Path, dir: &Path, files: &mut BTreeMap<PathBuf, Vec<u8>>) {
        for entry in fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                visit(root, &path, files);
            } else {
                files.insert(
                    path.strip_prefix(root).unwrap().to_path_buf(),
                    fs::read(path).unwrap(),
                );
            }
        }
    }
    let mut files = BTreeMap::new();
    visit(root, root, &mut files);
    files
}

struct Fixture {
    _tmp: tempfile::TempDir,
    registry: PathBuf,
    home: PathBuf,
    out: PathBuf,
}

impl Fixture {
    fn new() -> Self {
        let tmp = tempfile::tempdir().unwrap();
        let registry = tmp.path().join("registry");
        let home = tmp.path().join("home");
        fs::create_dir_all(&home).unwrap();
        let source = Path::new("tests/fixtures/pack/registry");
        for (rel, bytes) in tree(source) {
            let dest = registry.join(&rel);
            fs::create_dir_all(dest.parent().unwrap()).unwrap();
            fs::write(&dest, bytes).unwrap();
            // Keep the source mode, so a script stays executable.
            let mode = fs::metadata(source.join(&rel)).unwrap().permissions();
            fs::set_permissions(&dest, mode).unwrap();
        }
        let out = tmp.path().join("out");
        Self {
            _tmp: tmp,
            registry,
            home,
            out,
        }
    }

    fn pack(&self, args: &[&str]) -> assert_cmd::Command {
        let mut cmd = common::upskill_cmd(&self.home);
        cmd.current_dir(&self.registry)
            .arg("pack")
            .args(args)
            .arg("--out")
            .arg(&self.out);
        cmd
    }

    fn codex(&self, bundle: &str) -> assert_cmd::Command {
        self.pack(&[bundle, "--codex"])
    }

    fn json(&self, path: &str) -> serde_json::Value {
        serde_json::from_slice(&fs::read(self.out.join(path)).unwrap()).unwrap()
    }
}

use serde_json::json;

#[test]
fn codex_is_written_only_with_its_flag() {
    for (flags, expected) in [
        (&[][..], &["demo-claude", "demo-copilot"][..]),
        (&["--codex"][..], &["demo-codex"][..]),
        (
            &["--claude", "--codex"][..],
            &["demo-claude", "demo-codex"][..],
        ),
        (
            &["--claude", "--copilot", "--codex"][..],
            &["demo-claude", "demo-codex", "demo-copilot"][..],
        ),
    ] {
        let f = Fixture::new();
        f.pack(&["demo"]).args(flags).assert().success();
        let mut names: Vec<_> = fs::read_dir(&f.out)
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        assert_eq!(names, expected);
    }
}

#[test]
fn the_manifest_names_the_hook_file_only_when_there_is_one() {
    let f = Fixture::new();
    f.pack(&["demo", "norules", "--codex"]).assert().success();
    assert_eq!(
        f.json("demo-codex/plugin.json"),
        json!({
            "$schema": "https://agent-plugins.org/schemas/1.0.0/plugin.schema.json",
            "name": "demo", "description": "Demo bundle", "version": "1.2.0", "license": "MIT",
            "extensions": { "com.openai": { "hooks": "./hooks/hooks.json" } }
        })
    );
    assert!(
        f.json("norules-codex/plugin.json")
            .get("extensions")
            .is_none()
    );
    assert!(!f.out.join("norules-codex/hooks").exists());
}

#[test]
fn each_rule_has_one_command_for_each_event() {
    let f = Fixture::new();
    f.codex("demo").assert().success();
    let hooks = f.json("demo-codex/hooks/hooks.json");
    for (key, event, matcher) in [
        (
            "SessionStart",
            "session-start",
            Some("^(startup|clear|compact)$"),
        ),
        ("SubagentStart", "subagent-start", None),
    ] {
        let groups = hooks["hooks"][key].as_array().unwrap();
        assert_eq!(groups.len(), 1);
        assert_eq!(groups[0].get("matcher").and_then(|v| v.as_str()), matcher);
        let handlers = groups[0]["hooks"].as_array().unwrap();
        assert_eq!(handlers.len(), 2);
        for (handler, (name, hash)) in handlers.iter().zip([
            ("naming", "f55e17a6c52d5901"),
            ("style", "9ec94105e40ce4ee"),
        ]) {
            assert_eq!(
                *handler,
                json!({
                    "type": "command",
                    "command": format!("sh \"${{PLUGIN_ROOT}}/hooks/rule.sh\" codex {event} {name} {hash}"),
                    "additionalContextLimit": 5000
                })
            );
        }
    }
    assert_eq!(
        f.json("demo-codex/rules/naming.session-start.json"),
        json!({
            "hookSpecificOutput": {"hookEventName": "SessionStart", "additionalContext": "Follow the naming instructions."}
        })
    );
    assert_eq!(
        fs::read(f.out.join("demo-codex/hooks/rule.sh")).unwrap(),
        fs::read("src/pack/rule.sh").unwrap()
    );
}

#[cfg(unix)]
fn run_rule_command(f: &Fixture, command: &str, root_variable: &str, plugin: &Path) -> String {
    use std::io::Write;
    use std::process::{Command, Stdio};

    let temp = f.home.join("tmp");
    fs::create_dir_all(&temp).unwrap();
    let mut child = Command::new("sh")
        .args(["-c", command])
        .current_dir(f.home.join("project"))
        .env(root_variable, plugin)
        .env("HOME", &f.home)
        .env("TMPDIR", &temp)
        .env_remove("CLAUDE_PROJECT_DIR")
        .env_remove("COPILOT_PROJECT_DIR")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    // The script can exit before it reads its stdin; the output shows that.
    let _ = child
        .stdin
        .take()
        .unwrap()
        .write_all(br#"{"session_id":"s1","source":"startup"}"#);
    let output = child.wait_with_output().unwrap();
    assert_eq!(output.status.code(), Some(0), "{command}");
    assert_eq!(String::from_utf8(output.stderr).unwrap(), "", "{command}");
    String::from_utf8(output.stdout).unwrap()
}

#[cfg(unix)]
#[test]
fn the_rule_command_prints_the_rule_also_when_the_project_holds_it() {
    let f = Fixture::new();
    f.codex("demo").assert().success();
    for dir in [f.home.clone(), f.home.join("project")] {
        fs::create_dir_all(dir.join(".claude/rules")).unwrap();
        fs::write(
            dir.join(".claude/rules/naming.md"),
            "Follow the naming instructions.",
        )
        .unwrap();
    }
    let hooks = f.json("demo-codex/hooks/hooks.json");
    let command = hooks["hooks"]["SessionStart"][0]["hooks"][0]["command"]
        .as_str()
        .unwrap();
    let plugin = f.out.join("demo-codex");
    let first = run_rule_command(&f, command, "PLUGIN_ROOT", &plugin);
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&first).unwrap(),
        f.json("demo-codex/rules/naming.session-start.json")
    );
    assert_eq!(run_rule_command(&f, command, "PLUGIN_ROOT", &plugin), "");
}

#[test]
fn hook_items_use_the_codex_matcher_and_the_plugin_root() {
    let f = Fixture::new();
    let path = f.registry.join("items/checks/HOOK.md");
    let raw = fs::read_to_string(&path).unwrap().replace(
        r#"claude: "Edit|Write", copilot: edit"#,
        "claude: Edit, codex: Bash",
    );
    fs::write(path, raw).unwrap();
    f.codex("hookdemo").assert().success();
    let hooks = f.json("hookdemo-codex/hooks/hooks.json");
    let context = hooks["hooks"]["SessionStart"]
        .as_array()
        .unwrap()
        .last()
        .unwrap();
    assert_eq!(
        *context,
        json!({"matcher": "^(startup|clear|compact)$", "hooks": [{
            "type": "command", "command": "cat \"${PLUGIN_ROOT}/hooks/context/session-start.json\"", "additionalContextLimit": 5000
        }]})
    );
    assert_eq!(
        hooks["hooks"]["PostToolUse"],
        json!([{"matcher": "Bash", "hooks": [{
            "type": "command", "command": "UPSKILL_CLIENT=codex \"${PLUGIN_ROOT}/hooks/edit-checks/check.sh\"", "timeout": 10
        }]}])
    );
    assert!(
        f.out
            .join("hookdemo-codex/hooks/edit-checks/check.sh")
            .is_file()
    );
}

#[test]
fn a_matcher_map_without_codex_skips_the_hook() {
    let f = Fixture::new();
    f.codex("hookdemo").assert().success();
    assert!(
        f.json("hookdemo-codex/hooks/hooks.json")["hooks"]
            .get("PostToolUse")
            .is_none()
    );
    assert!(!f.out.join("hookdemo-codex/hooks/edit-checks").exists());
    let path = f.registry.join("items/checks/HOOK.md");
    let raw = fs::read_to_string(&path)
        .unwrap()
        .replace(r#"{ claude: "Edit|Write", copilot: edit }"#, "'Edit|Write'");
    fs::write(path, raw).unwrap();
    f.codex("hookdemo").arg("--force").assert().success();
    assert_eq!(
        f.json("hookdemo-codex/hooks/hooks.json")["hooks"]["PostToolUse"][0]["matcher"],
        "Edit|Write"
    );
}

#[test]
fn client_blocks_and_audience_select_codex() {
    let f = Fixture::new();
    for (name, audience) in [("only-claude", "claude"), ("only-codex", "codex")] {
        let dir = f.registry.join("items").join(name);
        fs::create_dir_all(&dir).unwrap();
        fs::write(
            dir.join("SKILL.md"),
            format!(
                "---\nname: {name}\ndescription: Test skill\naudience: [{audience}]\n---\n\nText.\n"
            ),
        )
        .unwrap();
    }
    fs::write(f.registry.join("audience.bundle.yaml"), "schema: 1\nname: audience\ndescription: Test bundle\nitems: { skills: [alpha, only-claude, only-codex] }\n").unwrap();
    let path = f.registry.join("items/alpha/SKILL.md");
    let mut raw = fs::read_to_string(&path).unwrap();
    raw.push_str("\n<!-- @client:codex -->\nCodex text.\n<!-- @endclient -->\n<!-- @client:claude -->\nClaude text.\n<!-- @endclient -->\n");
    fs::write(path, raw).unwrap();
    f.codex("audience").assert().success();
    let root = f.out.join("audience-codex/skills");
    let text = fs::read_to_string(root.join("alpha/SKILL.md")).unwrap();
    assert!(text.contains("Codex text."));
    assert!(!text.contains("Claude text."));
    assert!(!root.join("only-claude").exists());
    assert!(root.join("only-codex/SKILL.md").is_file());
}
