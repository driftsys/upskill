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
        .write_all(br#"{"session_id":"s1","source":"startup","agent_id":"a1"}"#);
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
        for file in [
            ".claude/rules/naming.md",
            ".github/instructions/naming.instructions.md",
            ".copilot/instructions/naming.instructions.md",
            ".agents/rules/naming/RULE.md",
        ] {
            let path = dir.join(file);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, "Follow the naming instructions.").unwrap();
        }
    }
    let hooks = f.json("demo-codex/hooks/hooks.json");
    let plugin = f.out.join("demo-codex");
    for (key, event) in [
        ("SessionStart", "session-start"),
        ("SubagentStart", "subagent-start"),
    ] {
        let command = hooks["hooks"][key][0]["hooks"][0]["command"]
            .as_str()
            .unwrap();
        let text = f.json(&format!("demo-codex/rules/naming.{event}.json"));
        assert_eq!(text["hookSpecificOutput"]["hookEventName"], key);
        let first = run_rule_command(&f, command, "PLUGIN_ROOT", &plugin);
        assert_eq!(
            serde_json::from_str::<serde_json::Value>(&first).unwrap(),
            text
        );
        assert_eq!(run_rule_command(&f, command, "PLUGIN_ROOT", &plugin), "");
    }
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
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let script = f.out.join("hookdemo-codex/hooks/edit-checks/check.sh");
        assert_ne!(
            fs::metadata(script).unwrap().permissions().mode() & 0o111,
            0
        );
    }
}

#[test]
fn a_matcher_map_without_codex_skips_the_hook() {
    let f = Fixture::new();
    f.codex("hookdemo").assert().success().stderr("");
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

impl Fixture {
    fn bundle(&self, name: &str, body: &str) {
        fs::write(
            self.registry.join(format!("{name}.bundle.yaml")),
            format!("schema: 1\nname: {name}\ndescription: Test bundle\n{body}\n"),
        )
        .unwrap();
    }

    fn item(&self, name: &str, file: &str, extra: &str) {
        let dir = self.registry.join("items").join(name);
        fs::create_dir_all(&dir).unwrap();
        fs::write(
            dir.join(file),
            format!("---\nname: {name}\ndescription: Test item\n{extra}\n---\n\nText.\n"),
        )
        .unwrap();
    }

    fn policy(&self, name: &str, content: &str) {
        let dir = self.registry.join("items").join(name).join("agents");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("openai.yaml"), content).unwrap();
    }
}

#[test]
fn a_user_only_skill_gets_the_codex_policy() {
    let f = Fixture::new();
    f.item("user-only", "SKILL.md", "disable-model-invocation: true");
    f.item(
        "explicit-false",
        "SKILL.md",
        "disable-model-invocation: false",
    );
    f.bundle("b", "items: { skills: [user-only, explicit-false, alpha] }");
    f.codex("b").assert().success();
    let skills = f.out.join("b-codex/skills");
    assert_eq!(
        fs::read(skills.join("user-only/agents/openai.yaml")).unwrap(),
        b"policy:\n  allow_implicit_invocation: false\n"
    );
    assert!(
        fs::read_to_string(skills.join("user-only/SKILL.md"))
            .unwrap()
            .contains("disable-model-invocation: true")
    );
    for name in ["explicit-false", "alpha"] {
        assert!(!skills.join(name).join("agents/openai.yaml").exists());
    }
}

#[test]
fn an_author_policy_file_is_kept_or_refused() {
    let valid = "interface:\n  display_name: X\npolicy:\n  allow_implicit_invocation: false\n";
    for (content, accepted) in [
        (valid, true),
        ("interface:\n  display_name: X\n", false),
        ("policy:\n  allow_implicit_invocation: true\n", false),
        ("policy: [\n", false),
    ] {
        let f = Fixture::new();
        f.item("user-only", "SKILL.md", "disable-model-invocation: true");
        f.policy("user-only", content);
        f.policy("alpha", "policy: [\n");
        f.bundle("b", "items: { skills: [user-only, alpha] }");
        let result = f.codex("b").assert();
        if accepted {
            result.success();
            assert_eq!(
                fs::read(f.out.join("b-codex/skills/user-only/agents/openai.yaml")).unwrap(),
                content.as_bytes()
            );
            assert_eq!(
                fs::read(f.out.join("b-codex/skills/alpha/agents/openai.yaml")).unwrap(),
                b"policy: [\n"
            );
        } else {
            let result = result.code(1);
            let stderr = String::from_utf8_lossy(&result.get_output().stderr);
            for expected in [
                "user-only",
                "agents/openai.yaml",
                "policy.allow_implicit_invocation: false",
            ] {
                assert!(stderr.contains(expected), "{stderr}");
            }
            assert!(!f.out.exists());
            f.pack(&["b", "--claude"]).assert().success();
        }
    }
}

#[test]
fn mcp_json_uses_the_portable_types() {
    let f = Fixture::new();
    f.bundle("b", r#"items: {}
mcps:
  local: { local: { command: node, args: [server.js], env: { MODE: fast } } }
  hosted: { remote: { type: http, url: "https://example.com/mcp", headers: { Authorization: "Bearer ${TOKEN}" } } }
  old: { remote: { type: sse, url: "https://example.com/sse" } }"#);
    f.pack(&["b", "norules", "--codex"]).assert().success();
    assert_eq!(
        f.json("b-codex/mcp.json"),
        json!({
            "$schema": "https://agent-plugins.org/schemas/1.0.0/mcp.schema.json",
            "mcpServers": {
                "hosted": {"type": "streamable-http", "url": "https://example.com/mcp", "headers": {"Authorization": "Bearer ${TOKEN}"}},
                "local": {"type": "stdio", "command": "node", "args": ["server.js"], "env": {"MODE": "fast"}},
                "old": {"type": "sse", "url": "https://example.com/sse"}
            }
        })
    );
    assert!(!f.out.join("b-codex/.mcp.json").exists());
    assert!(!f.out.join("norules-codex/mcp.json").exists());
}

#[test]
fn left_out_parts_are_named_also_with_quiet() {
    for two in [false, true] {
        let f = Fixture::new();
        f.item("scoped", "RULE.md", "scope: { paths: ['src/**'] }");
        f.item("excluded", "AGENT.md", "mode: subagent\naudience: [claude]");
        f.item("another", "AGENT.md", "mode: subagent");
        f.item("other", "RULE.md", "scope: { paths: ['src/**'] }");
        let mut body = format!(
            "items: {{ skills: [alpha], rules: [{}], agents: [{}] }}\nlsps:\n  ra: {{ command: ra, extensions: {{ .rs: rust }} }}\n",
            if two { "scoped, other" } else { "scoped" },
            if two {
                "helper, excluded, another"
            } else {
                "helper, excluded"
            }
        );
        if two {
            body.push_str("  clang: { command: clang, extensions: { .c: c } }\n");
        }
        body.push_str(r#"mcps:
  abs: { local: { command: /usr/bin/x } }
  hosted: { remote: { type: http, url: "https://example.com/mcp", headers: { Authorization: "Bearer ${TOKEN}" } } }
"#);
        if two {
            body.push_str(r#"  old: { remote: { type: sse, url: "https://example.com/sse" } }
  second: { remote: { type: http, url: "https://example.com/${X}", headers: { authorization: literal } } }
"#);
        }
        f.bundle("b", &body);
        let result = f.pack(&["b", "--codex", "--quiet"]).assert().success();
        let stderr = String::from_utf8_lossy(&result.get_output().stderr);
        let expected = if two {
            [
                "2 rules with a path scope are not in the plugin (other, scoped)",
                "2 agents are not in the plugin (another, helper)",
                "2 LSP servers are not in the plugin (clang, ra)",
                "2 MCP servers are in the plugin, but Codex ignores them (abs, old): use a command on PATH or a path that starts with `./`, and not the transport `sse`",
                "2 MCP servers hold a `${...}` variable that Codex does not replace (hosted, second)",
                "2 MCP servers hold an `Authorization` header that Codex does not list (hosted, second)",
            ]
        } else {
            [
                "1 rule with a path scope is not in the plugin (scoped)",
                "1 agent is not in the plugin (helper)",
                "1 LSP server is not in the plugin (ra)",
                "1 MCP server is in the plugin, but Codex ignores it (abs): use a command on PATH or a path that starts with `./`, and not the transport `sse`",
                "1 MCP server holds a `${...}` variable that Codex does not replace (hosted)",
                "1 MCP server holds an `Authorization` header that Codex does not list (hosted)",
            ]
        };
        assert_eq!(
            stderr,
            expected
                .map(|line| format!("warning: bundle `b` for Codex: {line}\n"))
                .concat()
        );
        let servers = f.json("b-codex/mcp.json");
        assert_eq!(
            servers["mcpServers"].as_object().unwrap().len(),
            if two { 4 } else { 2 }
        );
        let result = f
            .pack(&["b", "--claude", "--copilot", "--quiet"])
            .assert()
            .success();
        let stderr = String::from_utf8_lossy(&result.get_output().stderr);
        assert!(
            stderr.lines().all(|line| line.contains("path scope")),
            "{stderr}"
        );
    }
}

#[test]
fn codex_refuses_a_bundle_name_outside_the_manifest_rule() {
    for name in ["My_Bundle", "a--b", "a..b", "a.", ".a", &"a".repeat(65)] {
        let f = Fixture::new();
        f.bundle(name, "items: { skills: [alpha] }");
        for flags in [&["--codex"][..], &["--claude", "--codex"][..]] {
            let result = f.pack(&[name]).args(flags).assert().code(1);
            let stderr = String::from_utf8_lossy(&result.get_output().stderr);
            assert!(stderr.contains(name), "{stderr}");
            assert!(stderr.contains("a Codex plugin name must have 1 to 64 lowercase ASCII letters, digits, '.' and '-', start and end with a letter or digit, and not contain '--' or '..'"), "{stderr}");
            assert!(!f.out.exists());
        }
        f.pack(&["--all", "--codex"])
            .arg("--catalog")
            .arg(f._tmp.path())
            .args(["--catalog-name", "m", "--catalog-owner", "o"])
            .assert()
            .code(1)
            .stderr(predicates::str::contains("a Codex plugin name must have"));
        assert!(!f.out.exists());
        assert!(
            !f._tmp
                .path()
                .join(".agents/plugins/marketplace.json")
                .exists()
        );
        f.pack(&[name, "--claude"]).assert().success();
    }
    for name in ["a.b-1", "1a", "a", &"a".repeat(64)] {
        let f = Fixture::new();
        f.bundle(name, "items: { skills: [alpha] }");
        f.codex(name).assert().success();
    }
}

#[test]
fn codex_refuses_an_mcp_server_that_sets_a_reserved_env_name() {
    for name in ["PLUGIN_ROOT", "PLUGIN_DATA"] {
        let f = Fixture::new();
        f.bundle(
            "b",
            &format!("items: {{ skills: [alpha] }}\nmcps:\n  s: {{ local: {{ command: node, env: {{ {name}: /x }} }} }}"),
        );
        for flags in [&["--codex"][..], &["--claude", "--codex"][..]] {
            let result = f.pack(&["b"]).args(flags).assert().code(1);
            let stderr = String::from_utf8_lossy(&result.get_output().stderr);
            assert!(
                stderr.contains(&format!("MCP server `s` sets `{name}` in `env`: the Codex plugin format reserves this name, and Codex sets it itself; remove it from `env` or use another name")),
                "{stderr}"
            );
            assert!(!f.out.exists());
        }
        f.pack(&["b", "--claude"]).assert().success();
        assert_eq!(
            f.json("b-claude/.mcp.json")["mcpServers"]["s"]["env"],
            json!({name: "/x"})
        );
    }
}

#[test]
fn a_bundle_with_only_agents_has_nothing_to_pack_for_codex() {
    let f = Fixture::new();
    f.bundle("b", "items: { agents: [helper] }");
    f.codex("b")
        .assert()
        .code(2)
        .stderr(predicates::str::contains(
            "1 agent is not in the plugin (helper)",
        ));
    assert!(!f.out.exists());
}

#[test]
fn third_party_plugins_give_no_skill_for_codex() {
    let f = Fixture::new();
    let result = f.codex("demo").assert().success();
    let stderr = String::from_utf8_lossy(&result.get_output().stderr);
    assert!(
        stderr.contains("bundle `demo` for Codex") && !stderr.contains("plugins"),
        "{stderr}"
    );
    assert!(!f.out.join("demo-codex/skills/demo-plugins").exists());
}

#[test]
fn the_codex_catalog_is_merged() {
    let mut f = Fixture::new();
    f.out = f._tmp.path().join("plugins");
    let path = f._tmp.path().join(".agents/plugins/marketplace.json");
    f.codex("demo")
        .arg("--catalog")
        .arg(f._tmp.path())
        .args(["--catalog-name", "m", "--catalog-owner", "o"])
        .assert()
        .success();
    let mut value: serde_json::Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    assert_eq!(value["plugins"][0]["source"], "./plugins/demo-codex");
    for other in [
        ".claude-plugin/marketplace.json",
        ".github/plugin/marketplace.json",
    ] {
        assert!(!f._tmp.path().join(other).exists());
    }
    value["interface"] = json!({"displayName": "M"});
    let external = json!({"name": "external", "source": {"url": "https://example.com/plugin"}});
    value["plugins"]
        .as_array_mut()
        .unwrap()
        .push(external.clone());
    fs::write(&path, serde_json::to_vec(&value).unwrap()).unwrap();
    f.codex("demo")
        .arg("--catalog")
        .arg(f._tmp.path())
        .arg("--force")
        .assert()
        .success();
    let value: serde_json::Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    assert_eq!(value["interface"], json!({"displayName": "M"}));
    assert!(value["plugins"].as_array().unwrap().contains(&external));
    f.bundle("demo", "items: { agents: [helper] }");
    let result = f
        .pack(&["--all", "--codex", "--force"])
        .arg("--catalog")
        .arg(f._tmp.path())
        .assert()
        .success();
    assert!(String::from_utf8_lossy(&result.get_output().stdout).contains("Removed demo from"));
    let value: serde_json::Value = serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
    assert!(
        value["plugins"]
            .as_array()
            .unwrap()
            .iter()
            .all(|entry| entry["name"] != "demo")
    );
}

#[test]
fn codex_refuses_a_catalog_name_that_codex_does_not_accept() {
    let message = "a Codex marketplace name must be nonempty and hold only ASCII letters, digits, '_' and '-'";
    let mut f = Fixture::new();
    f.out = f._tmp.path().join("plugins");
    let root = f._tmp.path().to_path_buf();
    let path = root.join(".agents/plugins/marketplace.json");
    for name in ["my.market", "a b", "march\u{e9}"] {
        for flags in [&["--codex"][..], &["--claude", "--codex"][..]] {
            f.pack(&["demo"])
                .args(flags)
                .arg("--catalog")
                .arg(&root)
                .args(["--catalog-name", name, "--catalog-owner", "o"])
                .assert()
                .code(1)
                .stderr(predicates::str::contains(message))
                .stderr(predicates::str::contains(name));
            assert!(!f.out.exists());
            assert!(!path.exists());
            assert!(!root.join(".claude-plugin").exists());
        }
    }
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    for header in [
        r#"{"name":"my.market","plugins":[]}"#,
        r#"{"plugins":[]}"#,
        r#"{"name":"","plugins":[]}"#,
    ] {
        fs::write(&path, header).unwrap();
        f.codex("demo")
            .arg("--catalog")
            .arg(&root)
            .assert()
            .code(1)
            .stderr(predicates::str::contains(message));
        assert!(!f.out.exists());
        assert_eq!(fs::read_to_string(&path).unwrap(), header);
    }
    fs::write(&path, r#"{"name":"My_Market-1","plugins":[]}"#).unwrap();
    f.codex("demo")
        .arg("--catalog")
        .arg(&root)
        .assert()
        .success();
    // The rule applies only to the Codex file, also in a run for every client.
    f.pack(&["demo", "--claude", "--copilot"])
        .arg("--catalog")
        .arg(&root)
        .args(["--catalog-name", "my.market", "--catalog-owner", "o"])
        .assert()
        .success();
    f.pack(&["demo", "--claude", "--copilot", "--codex", "--force"])
        .arg("--catalog")
        .arg(&root)
        .assert()
        .success();
    for other in [
        ".claude-plugin/marketplace.json",
        ".github/plugin/marketplace.json",
    ] {
        let value: serde_json::Value =
            serde_json::from_slice(&fs::read(root.join(other)).unwrap()).unwrap();
        assert_eq!(value["name"], "my.market");
    }
}

#[test]
fn a_required_bundle_gives_its_parts_warnings_and_errors() {
    let f = Fixture::new();
    f.bundle(
        "base",
        r#"items: { skills: [alpha], agents: [helper] }
lsps:
  ra: { command: ra, extensions: { .rs: rust } }
mcps:
  abs: { local: { command: /usr/bin/x } }
  shared: { local: { command: node } }
  hosted: { remote: { type: http, url: "https://example.com/mcp", headers: { Authorization: "Bearer ${TOKEN}" } } }"#,
    );
    f.bundle(
        "b",
        "items: {}\nrequires: [{ name: base }]\nmcps:\n  own: { local: { command: node } }\n  shared: { local: { command: node } }",
    );
    let result = f.codex("b").assert().success();
    let stderr = String::from_utf8_lossy(&result.get_output().stderr);
    for expected in [
        "1 agent is not in the plugin (helper)",
        "1 LSP server is not in the plugin (ra)",
        "Codex ignores it (abs)",
        "does not replace (hosted)",
        "does not list (hosted)",
    ] {
        assert!(stderr.contains(expected), "{expected}: {stderr}");
    }
    let servers = f.json("b-codex/mcp.json");
    let names: Vec<_> = servers["mcpServers"].as_object().unwrap().keys().collect();
    assert_eq!(names, ["abs", "hosted", "own", "shared"]);

    f.bundle(
        "other",
        "items: {}\nrequires: [{ name: base }]\nmcps:\n  shared: { local: { command: deno } }",
    );
    f.codex("other")
        .assert()
        .code(1)
        .stderr(predicates::str::contains("MCP server `shared` is declared with different content by the bundles `base` and `other`"));
    f.bundle(
        "base",
        "items: { skills: [alpha] }\nmcps:\n  s: { local: { command: node, env: { PLUGIN_ROOT: /x } } }",
    );
    f.codex("b")
        .arg("--force")
        .assert()
        .code(1)
        .stderr(predicates::str::contains(
            "MCP server `s` sets `PLUGIN_ROOT` in `env`",
        ));
    f.item("user-only", "SKILL.md", "disable-model-invocation: true");
    f.policy("user-only", "interface: {}\n");
    f.bundle("base", "items: { skills: [user-only] }");
    f.codex("b")
        .arg("--force")
        .assert()
        .code(1)
        .stderr(predicates::str::contains("skill `user-only`"));
}

#[test]
fn a_codex_skill_has_no_fields_of_another_client() {
    let f = Fixture::new();
    f.item(
        "s",
        "SKILL.md",
        "claude: { model: opus }\ncopilot: { model: gpt }\nopencode: { model: x }",
    );
    f.bundle("b", "items: { skills: [s] }");
    f.codex("b").assert().success();
    assert_eq!(
        fs::read_to_string(f.out.join("b-codex/skills/s/SKILL.md")).unwrap(),
        "---\nname: s\ndescription: Test item\n---\n\nText.\n"
    );
}

#[test]
fn rule_and_skill_resources_are_copied_with_their_modes() {
    let f = Fixture::new();
    f.item("r", "RULE.md", "license: MIT");
    f.item("s", "SKILL.md", "license: MIT");
    for item in ["r", "s"] {
        let path = f.registry.join("items").join(item).join("check.sh");
        fs::write(&path, "exit 0\n").unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
            let plain = path.with_file_name("notes.txt");
            fs::write(&plain, "Notes.\n").unwrap();
            fs::set_permissions(&plain, fs::Permissions::from_mode(0o644)).unwrap();
        }
    }
    f.bundle("b", "items: { rules: [r], skills: [s] }");
    f.codex("b").assert().success();
    for path in ["b-codex/rules/r/check.sh", "b-codex/skills/s/check.sh"] {
        let path = f.out.join(path);
        assert_eq!(fs::read_to_string(&path).unwrap(), "exit 0\n");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = |path: &Path| fs::metadata(path).unwrap().permissions().mode() & 0o111;
            assert_ne!(mode(&path), 0, "{}", path.display());
            assert_eq!(mode(&path.with_file_name("notes.txt")), 0);
        }
    }
    let text = f.json("b-codex/rules/r.session-start.json");
    let text = text["hookSpecificOutput"]["additionalContext"]
        .as_str()
        .unwrap();
    assert!(text.ends_with("in its subdirectory `r`."), "{text}");
}

#[test]
fn a_codex_rule_above_the_size_limit_is_refused() {
    let f = Fixture::new();
    f.item("long", "RULE.md", "license: MIT");
    let path = f.registry.join("items/long/RULE.md");
    let mut raw = fs::read_to_string(&path).unwrap();
    raw.push_str(&"word ".repeat(2000));
    fs::write(&path, raw).unwrap();
    f.bundle("b", "items: { rules: [long] }");
    f.codex("b")
        .assert()
        .code(1)
        .stderr(predicates::str::contains("the limit is 10000 bytes"));
    assert!(!f.out.exists());
}

#[test]
fn every_context_hook_has_the_codex_limit() {
    let f = Fixture::new();
    f.item(
        "ctx",
        "HOOK.md",
        "events: { prompt-submit: , post-tool: , subagent-start: }",
    );
    f.bundle("b", "items: { hooks: [ctx] }");
    f.codex("b").assert().success();
    let hooks = f.json("b-codex/hooks/hooks.json");
    for event in ["UserPromptSubmit", "PostToolUse", "SubagentStart"] {
        assert_eq!(
            hooks["hooks"][event][0]["hooks"][0]["additionalContextLimit"], 5000,
            "{event}"
        );
    }
}

#[test]
fn different_lsp_declarations_fail_only_with_another_client() {
    let f = Fixture::new();
    f.bundle(
        "base",
        "items: { skills: [alpha] }\nlsps:\n  ra: { command: one, extensions: { .rs: rust } }",
    );
    f.bundle(
        "b",
        "items: {}\nrequires: [{ name: base }]\nlsps:\n  ra: { command: two, extensions: { .rs: rust } }",
    );
    f.pack(&["b", "--claude", "--codex"])
        .assert()
        .code(1)
        .stderr(predicates::str::contains(
            "LSP server `ra` is declared with different content",
        ));
    assert!(!f.out.exists());
    f.codex("b").assert().success();
}
