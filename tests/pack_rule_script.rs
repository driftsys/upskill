#![cfg(unix)]
//! Tests of `src/pack/rule.sh`, the script that a plugin hook runs to print the
//! text of one rule.

use std::fs;
use std::io::Write;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{SystemTime, UNIX_EPOCH};

const SCRIPT: &str = include_str!("../src/pack/rule.sh");
const TEXT: &str = "{\"additionalContext\":\"Rule text.\"}\n";
const EVENTS: [&str; 2] = ["session-start", "subagent-start"];
const SESSION: &str = r#"{"session_id":"s1","source":"startup"}"#;

/// A plugin directory and the home, temporary and project directories of one
/// test.
struct Fixture {
    _tmp: tempfile::TempDir,
    root: PathBuf,
    home: PathBuf,
    temp: PathBuf,
    project: PathBuf,
}

impl Fixture {
    fn new() -> Self {
        Self::with_plugin_name("plugin")
    }

    fn with_plugin_name(name: &str) -> Self {
        let tmp = tempfile::tempdir().unwrap();
        let base = fs::canonicalize(tmp.path()).unwrap();
        let fixture = Fixture {
            _tmp: tmp,
            root: base.join(name),
            home: base.join("home"),
            temp: base.join("temp"),
            project: base.join("project"),
        };
        for dir in ["hooks", "rules"] {
            fs::create_dir_all(fixture.root.join(dir)).unwrap();
        }
        for dir in [&fixture.home, &fixture.temp, &fixture.project] {
            fs::create_dir(dir).unwrap();
        }
        fs::write(fixture.root.join("hooks/rule.sh"), SCRIPT).unwrap();
        for event in EVENTS {
            fixture.text("r", event, TEXT);
        }
        fixture
    }

    fn text(&self, rule: &str, event: &str, text: &str) {
        let file = self.root.join(format!("rules/{rule}.{event}.json"));
        fs::write(file, text).unwrap();
    }

    /// `sh` in the plugin directory, with the directories of this test.
    fn shell(&self, env: &[(&str, &Path)]) -> Command {
        let mut command = Command::new("sh");
        command
            .current_dir(&self.root)
            .env("HOME", &self.home)
            .env("TMPDIR", &self.temp)
            .env_remove("CLAUDE_PROJECT_DIR")
            .env_remove("COPILOT_PROJECT_DIR")
            .env_remove("CLAUDE_CONFIG_DIR")
            .env_remove("COPILOT_HOME")
            .envs(env.iter().copied())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        command
    }

    /// Start the script. It waits until its stdin is written and closed.
    fn spawn(&self, args: [&str; 4], env: &[(&str, &Path)]) -> Child {
        let mut command = self.shell(env);
        command.arg("hooks/rule.sh").args(args).spawn().unwrap()
    }

    /// Run the script after `file` got the temporary name of its process.
    fn run_with_leftover(&self, file: &Path) -> String {
        let script = "ln \"$1\" \"$2/.$$.tmp\" && \
                      exec sh hooks/rule.sh claude session-start r h1";
        let mut command = self.shell(&[]);
        command
            .args(["-c", script, "sh"])
            .arg(file)
            .arg(self.markers());
        let mut child = command.spawn().unwrap();
        send(&mut child, SESSION);
        finish(child)
    }

    /// Run the script one time and return the marker that it wrote.
    fn first_marker(&self) -> PathBuf {
        assert_eq!(self.run(CLAUDE_START, SESSION), TEXT);
        let entry = fs::read_dir(self.markers()).unwrap().next().unwrap();
        entry.unwrap().path()
    }

    fn run_with_env(&self, args: [&str; 4], stdin: &str, env: &[(&str, &Path)]) -> String {
        let mut child = self.spawn(args, env);
        send(&mut child, stdin);
        finish(child)
    }

    fn run(&self, args: [&str; 4], stdin: &str) -> String {
        self.run_with_env(args, stdin, &[])
    }

    /// Replace one command of the script and return the `PATH` that finds it.
    fn shim(&self, command: &str, body: &str) -> PathBuf {
        let dir = self.project.join("shim");
        fs::create_dir_all(&dir).unwrap();
        let file = dir.join(command);
        fs::write(&file, format!("#!/bin/sh\n{body}\n")).unwrap();
        fs::set_permissions(&file, fs::Permissions::from_mode(0o755)).unwrap();
        let mut path = dir.into_os_string();
        path.push(":");
        path.push(std::env::var_os("PATH").unwrap());
        path.into()
    }

    /// The marker directory that the script uses for this user.
    fn markers(&self) -> PathBuf {
        let output = Command::new("id").arg("-u").output().unwrap();
        let uid = String::from_utf8(output.stdout).unwrap();
        self.temp.join(format!("upskill-rules-{}", uid.trim()))
    }
}

/// Write the input of the script and close its stdin.
fn send(child: &mut Child, stdin: &str) {
    // The script can exit without reading stdin, which breaks the pipe.
    let _ = child.stdin.take().unwrap().write_all(stdin.as_bytes());
}

/// Wait for the script, assert exit code 0 and an empty stderr, return stdout.
fn finish(child: Child) -> String {
    let output = child.wait_with_output().unwrap();
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(0), "stderr: {stderr}");
    assert_eq!(stderr, "");
    String::from_utf8(output.stdout).unwrap()
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs()
}

fn write_file(path: PathBuf) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, "rule\n").unwrap();
}

const CLAUDE_START: [&str; 4] = ["claude", "session-start", "r", "h1"];
const CLAUDE_SUBAGENT: [&str; 4] = ["claude", "subagent-start", "r", "h1"];
const COPILOT_START: [&str; 4] = ["copilot", "session-start", "r", "h1"];
const COPILOT_SUBAGENT: [&str; 4] = ["copilot", "subagent-start", "r", "h1"];

#[test]
fn prints_the_file_two_times_without_a_session_identifier() {
    let f = Fixture::new();
    assert_eq!(f.run(CLAUDE_START, "{}"), TEXT);
    assert_eq!(f.run(CLAUDE_START, "{}"), TEXT);
}

#[test]
fn prints_one_time_for_one_session_event() {
    let f = Fixture::new();
    assert_eq!(f.run(CLAUDE_START, SESSION), TEXT);
    assert_eq!(f.run(CLAUDE_START, SESSION), "");
}

#[test]
fn prints_again_for_another_source_agent_rule_or_hash() {
    let f = Fixture::new();
    f.text("q", "subagent-start", TEXT);
    let input = r#"{"session_id":"s1","source":"startup","agent_id":"a1"}"#;
    let other_source = r#"{"session_id":"s1","source":"resume","agent_id":"a1"}"#;
    let other_agent = r#"{"session_id":"s1","source":"startup","agent_id":"a2"}"#;
    assert_eq!(f.run(CLAUDE_SUBAGENT, input), TEXT);
    assert_eq!(f.run(CLAUDE_SUBAGENT, input), "");
    assert_eq!(f.run(CLAUDE_SUBAGENT, other_source), TEXT);
    assert_eq!(f.run(CLAUDE_SUBAGENT, other_agent), TEXT);
    let other_rule = ["claude", "subagent-start", "q", "h1"];
    assert_eq!(f.run(other_rule, input), TEXT);
    let other_hash = ["claude", "subagent-start", "r", "h2"];
    assert_eq!(f.run(other_hash, input), TEXT);
}

#[test]
fn prints_again_when_the_marker_is_older_than_10_seconds() {
    let f = Fixture::new();
    assert_eq!(f.run(CLAUDE_START, SESSION), TEXT);
    let entries: Vec<_> = fs::read_dir(f.markers()).unwrap().collect();
    assert_eq!(entries.len(), 1);
    let marker = entries[0].as_ref().unwrap().path();
    let old = now() - 11;
    fs::write(&marker, format!("{old}\n")).unwrap();
    assert_eq!(f.run(CLAUDE_START, SESSION), TEXT);
    let written: u64 = fs::read_to_string(&marker).unwrap().trim().parse().unwrap();
    assert!(
        written > old,
        "marker holds {written}, expected after {old}"
    );
}

#[test]
fn several_runs_at_the_same_time_print_one_time() {
    let f = Fixture::new();
    let mut children: Vec<Child> = (0..8).map(|_| f.spawn(CLAUDE_START, &[])).collect();
    for child in &mut children {
        send(child, SESSION);
    }
    let outputs: Vec<String> = children.into_iter().map(finish).collect();
    let printed = outputs.iter().filter(|output| !output.is_empty()).count();
    assert_eq!(printed, 1, "outputs: {outputs:?}");
    assert_eq!(fs::read_dir(f.markers()).unwrap().count(), 1);
}

#[test]
fn several_runs_at_the_same_time_print_one_time_for_an_old_marker() {
    let f = Fixture::new();
    let marker = f.first_marker();
    let old = now() - 11;
    fs::write(&marker, format!("{old}\n")).unwrap();
    let mut children: Vec<Child> = (0..8).map(|_| f.spawn(CLAUDE_START, &[])).collect();
    for child in &mut children {
        send(child, SESSION);
    }
    let outputs: Vec<String> = children.into_iter().map(finish).collect();
    let printed = outputs.iter().filter(|output| !output.is_empty()).count();
    assert_eq!(printed, 1, "outputs: {outputs:?}");
    let written: u64 = fs::read_to_string(&marker).unwrap().trim().parse().unwrap();
    assert!(
        written > old,
        "marker holds {written}, expected after {old}"
    );
    // The marker and the claim of its old time. No temporary file remains.
    assert_eq!(fs::read_dir(f.markers()).unwrap().count(), 2);
}

/// The claim of `marker` when it holds the time `old`.
fn claim_of(marker: &Path, old: u64) -> PathBuf {
    let mut claim = marker.as_os_str().to_owned();
    claim.push(format!(".{old}"));
    claim.into()
}

fn write_time(file: &Path, time: u64) {
    fs::write(file, format!("{time}\n")).unwrap();
}

#[test]
fn prints_nothing_when_another_process_claimed_the_old_marker() {
    let f = Fixture::new();
    let marker = f.first_marker();
    let old = now() - 11;
    write_time(&marker, old);
    write_time(&claim_of(&marker, old), now());
    assert_eq!(f.run(CLAUDE_START, SESSION), "");
}

#[test]
fn prints_one_time_after_a_process_stopped_with_a_claim() {
    let f = Fixture::new();
    let marker = f.first_marker();
    let old = now() - 11;
    write_time(&marker, old);
    write_time(&claim_of(&marker, old), old);
    assert_eq!(f.run(CLAUDE_START, SESSION), TEXT);
    assert_eq!(f.run(CLAUDE_START, SESSION), "");
}

#[test]
fn prints_when_a_temporary_file_is_left_as_a_second_name_of_the_marker() {
    let f = Fixture::new();
    let marker = f.first_marker();
    write_time(&marker, now() - 1000);
    assert_eq!(f.run_with_leftover(&marker), TEXT);
}

#[test]
fn prints_when_a_temporary_file_is_left_as_a_second_name_of_a_claim() {
    let f = Fixture::new();
    let marker = f.first_marker();
    let old = now() - 1000;
    write_time(&marker, old);
    let claim = claim_of(&marker, old);
    write_time(&claim, old);
    assert_eq!(f.run_with_leftover(&claim), TEXT);
}

#[test]
fn prints_when_the_marker_time_starts_with_a_zero() {
    let f = Fixture::new();
    let marker = f.first_marker();
    fs::write(&marker, "0899\n").unwrap();
    assert_eq!(f.run(CLAUDE_START, SESSION), TEXT);
}

#[test]
fn prints_when_the_marker_time_is_in_the_future() {
    let f = Fixture::new();
    let marker = f.first_marker();
    write_time(&marker, now() + 3600);
    assert_eq!(f.run(CLAUDE_START, SESSION), TEXT);
    assert_eq!(f.run(CLAUDE_START, SESSION), "");
}

#[test]
fn prints_nothing_when_the_marker_is_written_after_the_run_read_the_time() {
    let f = Fixture::new();
    f.first_marker();
    // The first `date` of the run returns a time before the time of the marker.
    let early = now() - 2;
    let body = format!("[ -e \"$0.used\" ] && exec /bin/date \"$@\"\n: >\"$0.used\"\necho {early}");
    let path = f.shim("date", &body);
    let env: [(&str, &Path); 1] = [("PATH", &path)];
    assert_eq!(f.run_with_env(CLAUDE_START, SESSION, &env), "");
}

#[test]
fn prints_when_hard_links_are_not_supported() {
    let f = Fixture::new();
    let path = f.shim("ln", "exit 1");
    let env: [(&str, &Path); 1] = [("PATH", &path)];
    assert_eq!(f.run_with_env(CLAUDE_START, SESSION, &env), TEXT);
    assert_eq!(f.run_with_env(CLAUDE_START, SESSION, &env), TEXT);
    assert_eq!(fs::read_dir(f.markers()).unwrap().count(), 0);
}

#[test]
fn prints_without_an_error_message_when_the_marker_cannot_be_written() {
    let f = Fixture::new();
    let marker = f.first_marker();
    write_time(&marker, now() - 11);
    fs::set_permissions(f.markers(), fs::Permissions::from_mode(0o500)).unwrap();
    let output = f.run(CLAUDE_START, SESSION);
    fs::set_permissions(f.markers(), fs::Permissions::from_mode(0o700)).unwrap();
    assert_eq!(output, TEXT);
}

#[test]
fn reads_an_input_with_a_byte_that_is_not_utf_8() {
    let f = Fixture::new();
    let env: [(&str, &Path); 1] = [("LC_ALL", Path::new("en_US.UTF-8"))];
    let input = b"{\"session_id\":\"s1\",\"cwd\":\"\xff\"}";
    let run = || {
        let mut child = f.spawn(CLAUDE_START, &env);
        let _ = child.stdin.take().unwrap().write_all(input);
        finish(child)
    };
    assert_eq!(run(), TEXT);
    assert_eq!(run(), "");
}

#[test]
fn reads_the_camel_case_identifiers() {
    let f = Fixture::new();
    let input = r#"{"sessionId":"s1"}"#;
    assert_eq!(f.run(COPILOT_START, input), TEXT);
    assert_eq!(f.run(COPILOT_START, input), "");

    let first = r#"{"sessionId":"s1","agentId":"a1"}"#;
    let second = r#"{"sessionId":"s1","agentId":"a2"}"#;
    assert_eq!(f.run(COPILOT_SUBAGENT, first), TEXT);
    assert_eq!(f.run(COPILOT_SUBAGENT, first), "");
    assert_eq!(f.run(COPILOT_SUBAGENT, second), TEXT);
}

#[test]
fn subagent_start_without_an_agent_identifier_prints_two_times() {
    let f = Fixture::new();
    assert_eq!(f.run(CLAUDE_SUBAGENT, SESSION), TEXT);
    assert_eq!(f.run(CLAUDE_SUBAGENT, SESSION), TEXT);
}

#[test]
fn claude_prints_nothing_when_the_project_holds_the_rule() {
    let f = Fixture::new();
    write_file(f.project.join(".claude/rules/r.md"));
    let env: [(&str, &Path); 1] = [("CLAUDE_PROJECT_DIR", &f.project)];
    assert_eq!(f.run_with_env(CLAUDE_START, "{}", &env), "");
    assert_eq!(f.run_with_env(CLAUDE_SUBAGENT, "{}", &env), "");
}

#[test]
fn claude_uses_the_cwd_of_the_input_without_the_variable() {
    let f = Fixture::new();
    write_file(f.project.join(".claude/rules/r.md"));
    let input = serde_json::json!({ "cwd": f.project }).to_string();
    assert_eq!(f.run(CLAUDE_START, &input), "");
}

#[test]
fn claude_prints_nothing_when_the_home_directory_holds_the_rule() {
    let f = Fixture::new();
    write_file(f.home.join(".claude/rules/r.md"));
    assert_eq!(f.run(CLAUDE_START, "{}"), "");
    assert_eq!(f.run(CLAUDE_SUBAGENT, "{}"), "");
}

#[test]
fn claude_prints_when_the_home_holds_the_rule_and_the_config_directory_is_set() {
    let f = Fixture::new();
    write_file(f.home.join(".claude/rules/r.md"));
    let env: [(&str, &Path); 1] = [("CLAUDE_CONFIG_DIR", &f.temp)];
    assert_ne!(f.run_with_env(CLAUDE_START, "{}", &env), "");
    assert_ne!(f.run_with_env(CLAUDE_SUBAGENT, "{}", &env), "");
}

#[test]
fn copilot_prints_when_the_home_holds_the_rule_and_the_copilot_home_is_set() {
    let f = Fixture::new();
    write_file(f.home.join(".copilot/instructions/r.instructions.md"));
    let env: [(&str, &Path); 1] = [("COPILOT_HOME", &f.temp)];
    assert_ne!(f.run_with_env(COPILOT_START, "{}", &env), "");
}

#[test]
fn copilot_prints_nothing_at_session_start_when_the_project_or_home_holds_the_rule() {
    let project = Fixture::new();
    write_file(
        project
            .project
            .join(".github/instructions/r.instructions.md"),
    );
    let env: [(&str, &Path); 1] = [("COPILOT_PROJECT_DIR", &project.project)];
    assert_eq!(project.run_with_env(COPILOT_START, "{}", &env), "");

    let home = Fixture::new();
    write_file(home.home.join(".copilot/instructions/r.instructions.md"));
    assert_eq!(home.run(COPILOT_START, "{}"), "");
}

#[test]
fn copilot_prints_at_subagent_start_when_the_project_holds_the_rule() {
    let f = Fixture::new();
    write_file(f.project.join(".github/instructions/r.instructions.md"));
    let env: [(&str, &Path); 1] = [("COPILOT_PROJECT_DIR", &f.project)];
    assert_eq!(f.run_with_env(COPILOT_SUBAGENT, "{}", &env), TEXT);
}

#[test]
fn replaces_the_token_with_the_escaped_absolute_path() {
    let f = Fixture::with_plugin_name("a \"b\\c d");
    f.text(
        "r",
        "session-start",
        "{\"additionalContext\":\"T @UPSKILL_RULE_DIR@.\"}\n",
    );
    let output = f.run(CLAUDE_START, "{}");
    let value: serde_json::Value = serde_json::from_str(&output).unwrap();
    let expected = format!("T {}/rules.", f.root.to_str().unwrap());
    assert_eq!(value["additionalContext"], expected.as_str());
}

#[test]
fn prints_when_the_marker_directory_is_a_symbolic_link() {
    let f = Fixture::new();
    let target = f.project.join("target");
    fs::create_dir(&target).unwrap();
    symlink(&target, f.markers()).unwrap();
    assert_eq!(f.run(CLAUDE_START, SESSION), TEXT);
    assert_eq!(f.run(CLAUDE_START, SESSION), TEXT);
    assert_eq!(fs::read_dir(&target).unwrap().count(), 0);
}

#[test]
fn prints_when_the_temporary_directory_is_not_writable() {
    let f = Fixture::new();
    fs::set_permissions(&f.temp, fs::Permissions::from_mode(0o555)).unwrap();
    let first = f.run(CLAUDE_START, SESSION);
    let second = f.run(CLAUDE_START, SESSION);
    fs::set_permissions(&f.temp, fs::Permissions::from_mode(0o755)).unwrap();
    assert_eq!(first, TEXT);
    assert_eq!(second, TEXT);
}

#[test]
fn creates_the_marker_directory_with_mode_700() {
    let f = Fixture::new();
    f.run(CLAUDE_START, SESSION);
    let mode = fs::metadata(f.markers()).unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o700);
}

#[test]
fn prints_nothing_and_exits_0_when_the_text_file_is_missing() {
    let f = Fixture::new();
    let missing = ["claude", "session-start", "absent", "h1"];
    assert_eq!(f.run(missing, SESSION), "");
}
