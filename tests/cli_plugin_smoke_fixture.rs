//! The fixture of the hosted-marketplace smoke test (technote T5) must stay
//! valid for `upskill lint` and `upskill pack --catalog`. The test starts no AI
//! client and makes no network call.

#![cfg(unix)]

mod common;

use std::fs;
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

const REGISTRY: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/fixtures/plugin-smoke/registry"
);

fn copy_dir(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let target = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy_dir(&entry.path(), &target);
        } else {
            // `fs::copy` keeps the permission bits, so the hook scripts stay
            // executable.
            fs::copy(entry.path(), target).unwrap();
        }
    }
}

/// Copies the fixture registry below `root` and packs every bundle with a
/// catalog. Returns the registry root, which also holds the output.
fn pack_fixture(root: &Path) -> std::path::PathBuf {
    let home = root.join("home");
    fs::create_dir_all(&home).unwrap();
    let registry = root.join("registry");
    copy_dir(Path::new(REGISTRY), &registry);
    common::upskill_cmd(&home)
        .current_dir(&registry)
        .args([
            "pack",
            "--all",
            "--out",
            registry.join("plugins").to_str().unwrap(),
            "--catalog",
            registry.to_str().unwrap(),
            "--catalog-name",
            "smoke-market",
            "--catalog-owner",
            "driftsys",
        ])
        .assert()
        .success();

    registry
}

#[test]
fn lint_strict_accepts_the_fixture_items() {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home");
    fs::create_dir_all(&home).unwrap();
    let out = common::upskill_cmd(&home)
        .current_dir(tmp.path())
        .args(["lint", "--strict", &format!("{REGISTRY}/items")])
        .output()
        .unwrap();
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(out.status.success(), "lint failed: {stdout}");
    assert!(
        stdout.contains("8 file(s) checked, 0 findings"),
        "unexpected lint output: {stdout}"
    );
}

#[test]
fn pack_catalog_writes_both_plugins_and_both_marketplace_files() {
    let tmp = tempfile::tempdir().unwrap();
    let registry = pack_fixture(tmp.path());

    for (client, source) in [
        ("claude", ".claude-plugin/marketplace.json"),
        ("copilot", ".github/plugin/marketplace.json"),
    ] {
        let plugin = registry.join(format!("plugins/smoke-{client}"));
        assert!(plugin.is_dir(), "missing plugin directory for {client}");
        let marketplace = fs::read_to_string(registry.join(source)).unwrap();
        assert!(marketplace.contains(&format!("./plugins/smoke-{client}")));
        assert!(marketplace.contains("\"smoke-market\""));

        for skill in ["smoke-skill", "smoke-command"] {
            assert!(plugin.join(format!("skills/{skill}/SKILL.md")).is_file());
        }
        assert!(plugin.join("hooks/rule.sh").is_file());
        for event in ["session-start", "subagent-start"] {
            let text =
                fs::read_to_string(plugin.join(format!("rules/smoke-rule.{event}.json"))).unwrap();
            assert!(text.contains("ruby-falcon-4821"), "{client}: {text}");
        }
        for script in ["smoke-hook/marker.sh", "smoke-counter/counter.sh"] {
            assert!(plugin.join("hooks").join(script).is_file());
        }
    }

    let claude = registry.join("plugins/smoke-claude");
    let copilot = registry.join("plugins/smoke-copilot");
    assert!(claude.join("agents/smoke-agent.md").is_file());
    assert!(copilot.join("agents/smoke-agent.agent.md").is_file());
    assert!(claude.join(".mcp.json").is_file() && copilot.join(".mcp.json").is_file());
    assert!(claude.join("hooks/hooks.json").is_file() && copilot.join("hooks.json").is_file());

    // The marker words that the T5 fixture table names, except the MCP marker,
    // which the MCP test pins.
    for (file, word) in [
        ("agents/smoke-agent.md", "cobalt-heron-3306"),
        ("skills/smoke-skill/SKILL.md", "amber-otter-1957"),
        ("skills/smoke-command/SKILL.md", "onyx-wren-5913"),
        ("hooks/context/session-start.json", "jade-lynx-7742"),
    ] {
        let text = fs::read_to_string(claude.join(file)).unwrap();
        assert!(text.contains(word), "{file} lacks {word}");
    }
    for (file, word) in [
        ("agents/smoke-agent.agent.md", "cobalt-heron-3306"),
        ("skills/smoke-skill/SKILL.md", "amber-otter-1957"),
        ("skills/smoke-command/SKILL.md", "onyx-wren-5913"),
        ("hooks/context/session-start.json", "jade-lynx-7742"),
    ] {
        let text = fs::read_to_string(copilot.join(file)).unwrap();
        assert!(text.contains(word), "copilot {file} lacks {word}");
    }
    for client in [&claude, &copilot] {
        let command = fs::read_to_string(client.join("skills/smoke-command/SKILL.md")).unwrap();
        assert!(command.contains("disable-model-invocation: true"));
    }

    // The extension mapping that C11 and P11 rely on.
    let claude_lsp = read_json(&claude.join(".lsp.json"));
    assert_eq!(
        claude_lsp["smoke-lsp"]["extensionToLanguage"][".smoke"],
        "smokelang"
    );
    let copilot_lsp = read_json(&copilot.join("lsp.json"));
    assert_eq!(
        copilot_lsp["lspServers"]["smoke-lsp"]["fileExtensions"][".smoke"],
        "smokelang"
    );

    // Each matcher belongs to its tool and runs its own script. Claude Code
    // nests the command in a group; Copilot CLI holds the matcher in the entry.
    let claude_hooks = read_json(&claude.join("hooks/hooks.json"));
    let copilot_hooks = read_json(&copilot.join("hooks.json"));
    for (matcher_claude, matcher_copilot, name) in [
        ("Bash", "bash", "match-bash"),
        ("Edit", "edit", "match-edit"),
    ] {
        let group = claude_hooks["hooks"]["PostToolUse"]
            .as_array()
            .unwrap()
            .iter()
            .find(|g| g["matcher"] == matcher_claude)
            .unwrap_or_else(|| panic!("no Claude PostToolUse group for {matcher_claude}"));
        let command = group["hooks"][0]["command"].as_str().unwrap();
        assert!(
            command.contains(&format!("hooks/smoke-{name}/{name}.sh")),
            "{command}"
        );
        let entry = copilot_hooks["hooks"]["postToolUse"]
            .as_array()
            .unwrap()
            .iter()
            .find(|e| e["matcher"] == matcher_copilot)
            .unwrap_or_else(|| panic!("no Copilot postToolUse entry for {matcher_copilot}"));
        let command = entry["bash"].as_str().unwrap();
        assert!(
            command.contains(&format!("hooks/smoke-{name}/{name}.sh")),
            "{command}"
        );
    }

    // Every smoke script runs on its own event, in both clients, with the
    // `UPSKILL_CLIENT=` prefix; no PostToolUse entry lacks a matcher.
    let claude_commands = hook_commands(&claude_hooks["hooks"], |group| {
        group["hooks"]
            .as_array()
            .unwrap()
            .iter()
            .map(|h| h["command"].as_str().unwrap().to_string())
            .collect()
    });
    let copilot_commands = hook_commands(&copilot_hooks["hooks"], |entry| {
        vec![entry["bash"].as_str().unwrap().to_string()]
    });
    for (commands, client, prefix) in [
        (&claude_commands, "claude", "UPSKILL_CLIENT=claude "),
        (&copilot_commands, "copilot", "UPSKILL_CLIENT=copilot "),
    ] {
        let (session, prompt, post) = if client == "claude" {
            ("SessionStart", "UserPromptSubmit", "PostToolUse")
        } else {
            ("sessionStart", "userPromptSubmitted", "postToolUse")
        };
        for (script, event) in [
            ("smoke-counter/counter.sh", session),
            ("smoke-hook/marker.sh", prompt),
            ("smoke-match-bash/match-bash.sh", post),
            ("smoke-match-edit/match-edit.sh", post),
        ] {
            let found: Vec<&(String, String)> = commands
                .iter()
                .filter(|(_, c)| c.contains(script))
                .collect();
            assert_eq!(
                found.len(),
                1,
                "{client}: {script} is wired {} times",
                found.len()
            );
            assert_eq!(
                found[0].0, event,
                "{client}: {script} is on the wrong event"
            );
            assert!(found[0].1.starts_with(prefix), "{client}: {}", found[0].1);
        }
        assert!(
            commands.iter().any(|(e, c)| e == session
                && c.contains("cat")
                && c.contains("hooks/context/session-start.json")),
            "{client}: no context entry on the session start"
        );
        let subagent = if client == "claude" {
            "SubagentStart"
        } else {
            "subagentStart"
        };
        for (key, event) in [(session, "session-start"), (subagent, "subagent-start")] {
            let rule = format!("hooks/rule.sh\" {client} {event} smoke-rule ");
            let found = commands
                .iter()
                .filter(|(e, c)| e == key && c.contains(&rule))
                .count();
            assert_eq!(found, 1, "{client}: rule entry on {key}");
        }
    }
    // The context entry of Claude Code keeps its matcher; the counter has none.
    let session_groups = claude_hooks["hooks"]["SessionStart"].as_array().unwrap();
    let context_group = session_groups
        .iter()
        .find(|g| {
            g["hooks"][0]["command"]
                .as_str()
                .unwrap()
                .contains("context/session-start.json")
        })
        .unwrap();
    assert_eq!(context_group["matcher"], "startup|clear|compact");
    for group in claude_hooks["hooks"]["PostToolUse"].as_array().unwrap() {
        assert!(group["matcher"].is_string(), "unmatched PostToolUse group");
    }
    for entry in copilot_hooks["hooks"]["postToolUse"].as_array().unwrap() {
        assert!(entry["matcher"].is_string(), "unmatched postToolUse entry");
    }
}

/// Flattens a hooks object into `(event, command)` pairs. `commands_of` reads
/// the commands of one group or entry.
fn hook_commands(
    hooks: &serde_json::Value,
    commands_of: impl Fn(&serde_json::Value) -> Vec<String>,
) -> Vec<(String, String)> {
    let mut all = Vec::new();
    for (event, groups) in hooks.as_object().unwrap() {
        for group in groups.as_array().unwrap() {
            for command in commands_of(group) {
                all.push((event.clone(), command));
            }
        }
    }
    all
}

fn read_json(path: &Path) -> serde_json::Value {
    serde_json::from_str(&fs::read_to_string(path).unwrap()).unwrap()
}

/// True when `program` runs. Otherwise the test prints a skip message and
/// returns early. The message shows only with `--nocapture`; the test still
/// reports `ok`.
fn available(program: &str, test: &str) -> bool {
    // Only whether the program can be started counts, not its exit code:
    // some `sh` implementations reject `--version`.
    let ok = Command::new(program).arg("--version").output().is_ok();
    if !ok {
        eprintln!("SKIPPED {test}: `{program}` is not on PATH");
    }
    ok
}

/// Starts the server from a packed JSON file, writes `input` to its stdin and
/// returns its stdout. `TMPDIR` points at `tmpdir`.
fn run_server(file: &Path, section: &str, input: &[u8], tmpdir: &Path) -> String {
    let json: serde_json::Value = serde_json::from_str(&fs::read_to_string(file).unwrap()).unwrap();
    let server = json[section].as_object().unwrap().values().next().unwrap();
    let mut command = Command::new(server["command"].as_str().unwrap());
    for arg in server["args"].as_array().unwrap() {
        command.arg(arg.as_str().unwrap());
    }
    let mut child = command
        .env("TMPDIR", tmpdir)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(input).unwrap();
    let out = child.wait_with_output().unwrap();
    assert!(
        out.status.success(),
        "server failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout).unwrap()
}

fn frame(value: &serde_json::Value) -> Vec<u8> {
    let body = value.to_string();
    format!("Content-Length: {}\r\n\r\n{body}", body.len()).into_bytes()
}

/// Splits LSP output into JSON messages. Every message needs exactly one
/// `Content-Length: N` header, an empty line and N bytes; anything else is an
/// error, including bytes after the last message.
fn parse_frames(mut bytes: &[u8]) -> Result<Vec<serde_json::Value>, String> {
    let mut messages = Vec::new();
    while !bytes.is_empty() {
        let end = bytes
            .windows(4)
            .position(|w| w == b"\r\n\r\n")
            .ok_or("no header terminator")?;
        let header = std::str::from_utf8(&bytes[..end]).map_err(|e| e.to_string())?;
        let length: usize = header
            .strip_prefix("Content-Length: ")
            .ok_or_else(|| format!("bad header `{header}`"))?
            .parse()
            .map_err(|e| format!("bad length: {e}"))?;
        let body = bytes
            .get(end + 4..end + 4 + length)
            .ok_or("body shorter than Content-Length")?;
        messages.push(serde_json::from_slice(body).map_err(|e| e.to_string())?);
        bytes = &bytes[end + 4 + length..];
    }
    Ok(messages)
}

#[test]
fn the_frame_parser_accepts_frames_and_rejects_broken_output() {
    let good = frame(&serde_json::json!({"id": 1}));
    assert_eq!(parse_frames(&good).unwrap().len(), 1);
    assert!(parse_frames(br#"{"id": 1}"#).is_err(), "unframed output");
    let wrong = b"Content-Length: 50\r\n\r\n{\"id\": 1}";
    assert!(parse_frames(wrong).is_err(), "length longer than the body");
    let short = b"Content-Length: 2\r\n\r\n{\"id\": 1}";
    assert!(parse_frames(short).is_err(), "length shorter than the body");
    let mut trailing = good.clone();
    trailing.extend(b"x");
    assert!(parse_frames(&trailing).is_err(), "trailing bytes");
}

#[test]
fn packed_mcp_server_answers_initialize_and_the_marker_tool() {
    if !available(
        "python3",
        "packed_mcp_server_answers_initialize_and_the_marker_tool",
    ) {
        return;
    }
    let tmp = tempfile::tempdir().unwrap();
    let registry = pack_fixture(tmp.path());
    let input = [
        r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18"}}"#,
        r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#,
        r#"{"jsonrpc":"2.0","id":2,"method":"tools/list"}"#,
        r#"{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"smoke_marker"}}"#,
    ]
    .join("\n")
        + "\n";
    for file in [
        "plugins/smoke-claude/.mcp.json",
        "plugins/smoke-copilot/.mcp.json",
    ] {
        let out = run_server(
            &registry.join(file),
            "mcpServers",
            input.as_bytes(),
            tmp.path(),
        );
        let lines: Vec<serde_json::Value> = out
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect();
        assert_eq!(lines.len(), 3, "{file}: {out}");
        for (line, id) in lines.iter().zip([1, 2, 3]) {
            assert_eq!(line["jsonrpc"], "2.0", "{file}: {out}");
            assert_eq!(line["id"], id, "{file}: {out}");
        }
        assert_eq!(lines[0]["result"]["serverInfo"]["name"], "smoke-mcp");
        assert_eq!(lines[1]["result"]["tools"][0]["name"], "smoke_marker");
        assert_eq!(lines[2]["result"]["content"][0]["text"], "slate-newt-2468");
    }
}

#[test]
fn packed_lsp_server_answers_document_symbol_and_writes_its_marker() {
    let name = "packed_lsp_server_answers_document_symbol_and_writes_its_marker";
    if !available("python3", name) {
        return;
    }
    let tmp = tempfile::tempdir().unwrap();
    let registry = pack_fixture(tmp.path());
    let mut input = Vec::new();
    for message in [
        serde_json::json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}),
        serde_json::json!({"jsonrpc":"2.0","method":"initialized","params":{}}),
        serde_json::json!({"jsonrpc":"2.0","id":2,"method":"textDocument/documentSymbol","params":{}}),
        serde_json::json!({"jsonrpc":"2.0","id":3,"method":"workspace/unknown"}),
        serde_json::json!({"jsonrpc":"2.0","id":4,"method":"shutdown"}),
        serde_json::json!({"jsonrpc":"2.0","method":"exit"}),
    ] {
        input.extend(frame(&message));
    }
    for (file, section) in [
        ("plugins/smoke-claude/.lsp.json", "smoke-lsp"),
        ("plugins/smoke-copilot/lsp.json", "lspServers"),
    ] {
        let marker = tmp.path().join("upskill-smoke-lsp-marker");
        let _ = fs::remove_file(&marker);
        // The Claude Code file has the server at the top level.
        let path = registry.join(file);
        let out = if section == "lspServers" {
            run_server(&path, section, &input, tmp.path())
        } else {
            let json: serde_json::Value =
                serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
            let wrapped = tmp.path().join("claude-lsp.json");
            fs::write(
                &wrapped,
                serde_json::json!({"lspServers": json}).to_string(),
            )
            .unwrap();
            run_server(&wrapped, "lspServers", &input, tmp.path())
        };
        let responses = parse_frames(out.as_bytes()).unwrap_or_else(|e| panic!("{file}: {e}"));
        let by_id = |id: u64| {
            responses
                .iter()
                .find(|r| r["id"] == id)
                .unwrap_or_else(|| panic!("{file}: no response with id {id}"))
        };
        assert_eq!(responses.len(), 4, "{file}: {responses:?}");
        assert_eq!(
            by_id(1)["result"]["capabilities"]["documentSymbolProvider"],
            true
        );
        assert_eq!(by_id(2)["result"], serde_json::json!([]));
        assert!(has_null_result(by_id(3)), "{}", by_id(3));
        assert!(has_null_result(by_id(4)), "{}", by_id(4));
        let lines = fs::read_to_string(&marker).unwrap();
        let kinds: Vec<&str> = lines
            .lines()
            .map(|line| line.split(' ').next().unwrap())
            .collect();
        assert_eq!(kinds, ["started", "documentSymbol"], "{lines}");
        for line in lines.lines() {
            // `<kind> <YYYY-MM-DDTHH:MM:SSZ> pid=<n>`
            let time = line.split(' ').nth(1).unwrap();
            assert!(is_utc_time(time), "bad time in `{line}`");
        }
        let pids: Vec<&str> = lines
            .lines()
            .map(|line| line.rsplit("pid=").next().unwrap())
            .collect();
        assert!(pids.len() == 2 && pids[0] == pids[1], "{lines}");
    }
}

#[test]
fn packed_hook_scripts_write_their_marker_files() {
    if !available("sh", "packed_hook_scripts_write_their_marker_files") {
        return;
    }
    let tmp = tempfile::tempdir().unwrap();
    let registry = pack_fixture(tmp.path());
    for (client, script, file) in [
        (
            "claude",
            "smoke-hook/marker.sh",
            "upskill-smoke-hook-marker",
        ),
        (
            "copilot",
            "smoke-counter/counter.sh",
            "upskill-smoke-session-counter",
        ),
        (
            "claude",
            "smoke-match-bash/match-bash.sh",
            "upskill-smoke-match-bash",
        ),
        (
            "copilot",
            "smoke-match-edit/match-edit.sh",
            "upskill-smoke-match-edit",
        ),
    ] {
        let dir = tempfile::tempdir().unwrap();
        let path = registry.join(format!("plugins/smoke-{client}/hooks/{script}"));
        // Two runs: the file must gain exactly one line per run (`>>`).
        for _ in 0..2 {
            // The script runs through its own mode bits, as a client runs it.
            let out = Command::new(&path)
                .env("TMPDIR", dir.path())
                .env("UPSKILL_CLIENT", client)
                .stdin(Stdio::null())
                .output()
                .unwrap();
            assert!(out.status.success(), "{script}");
            assert!(out.stdout.is_empty(), "{script} must print nothing");
        }
        let written = fs::read_to_string(dir.path().join(file)).unwrap();
        let lines: Vec<&str> = written.lines().collect();
        assert_eq!(lines.len(), 2, "{script}: {written}");
        for line in lines {
            let (tag, time) = line.split_once(' ').unwrap();
            assert_eq!(tag, client, "{script}: {line}");
            assert!(is_utc_time(time), "{script}: bad time in `{line}`");
        }
    }
}

/// Seconds since the Unix epoch of `YYYY-MM-DDTHH:MM:SSZ`, or `None` when the
/// text has another shape.
fn utc_epoch(text: &str) -> Option<i64> {
    let bytes = text.as_bytes();
    let shaped = bytes.len() == 20
        && bytes.iter().enumerate().all(|(i, b)| match i {
            4 | 7 => *b == b'-',
            10 => *b == b'T',
            13 | 16 => *b == b':',
            19 => *b == b'Z',
            _ => b.is_ascii_digit(),
        });
    if !shaped {
        return None;
    }
    let n = |range: std::ops::Range<usize>| text[range].parse::<i64>().unwrap();
    let (y, m, d) = (n(0..4), n(5..7), n(8..10));
    // Days since 1970-01-01 (proleptic Gregorian calendar).
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    Some(days * 86_400 + n(11..13) * 3600 + n(14..16) * 60 + n(17..19))
}

/// True when `text` has the UTC time format and names a time within five
/// minutes of now, so a local time with a `Z` suffix fails on a host outside
/// UTC.
fn is_utc_time(text: &str) -> bool {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs() as i64;
    utc_epoch(text).is_some_and(|t| (now - t).abs() <= 300)
}

#[test]
fn the_time_check_accepts_the_format_and_rejects_others() {
    assert_eq!(utc_epoch("1970-01-02T00:00:01Z"), Some(86_401));
    assert_eq!(utc_epoch("2026-11-26T07:14:38Z"), Some(1_795_677_278));
    assert!(utc_epoch("2026-11-26 07:14:38Z").is_none());
    assert!(utc_epoch("2026-11-26T07:14:38").is_none());
    assert!(utc_epoch("").is_none());
    assert!(
        !is_utc_time("2026-11-26T07:14:38Z"),
        "an old time is rejected"
    );
    assert!(
        !is_utc_time("2999-01-01T00:00:00Z"),
        "a future time is rejected"
    );
}

/// A response with an explicit `"result": null` and no `error`. Indexing a
/// missing key gives `Null` too, so the key itself must be present.
fn has_null_result(response: &serde_json::Value) -> bool {
    response.get("result") == Some(&serde_json::Value::Null) && response.get("error").is_none()
}

#[test]
fn a_null_result_needs_the_result_key() {
    assert!(has_null_result(
        &serde_json::json!({"jsonrpc": "2.0", "id": 3, "result": null})
    ));
    assert!(!has_null_result(
        &serde_json::json!({"jsonrpc": "2.0", "id": 3})
    ));
    assert!(!has_null_result(
        &serde_json::json!({"jsonrpc": "2.0", "id": 3, "result": null, "error": {}})
    ));
}
