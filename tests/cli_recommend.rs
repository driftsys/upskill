//! ATDD tests for the recommendations of `update --notice`.
mod common;

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

const BUNDLE_LINE: &str = "Run \"upskill add driftsys/metapowers delegation-policies --global\"";
const BUNDLE_COMMAND: &str = "upskill add driftsys/metapowers delegation-policies --global";
const CLAUDE_LINE: &str = "claude plugin marketplace add driftsys/metapowers && claude plugin install upskill@metapowers --scope user";

struct Env {
    _tmp: tempfile::TempDir,
    home: PathBuf,
    repo: PathBuf,
    bin: PathBuf,
}

fn env() -> Env {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home");
    let repo = tmp.path().join("repo");
    let bin = tmp.path().join("bin");
    for dir in [&home, &repo, &bin] {
        fs::create_dir_all(dir).unwrap();
    }
    fs::create_dir_all(repo.join(".git")).unwrap();
    Env {
        _tmp: tmp,
        home,
        repo,
        bin,
    }
}

const BUNDLE_MANIFEST: &str =
    "[[recommend.bundles]]\nsource = \"driftsys/metapowers\"\nbundle = \"delegation-policies\"\n";
const CLAUDE_MANIFEST: &str = "[[recommend.plugins]]\nname = \"upskill@metapowers\"\nmarketplace = \"driftsys/metapowers\"\nclients = [\"claude\"]\n";

/// A `PATH` that holds the fake CLIs and the system tools, and no other CLI.
fn path_with(bin: &Path) -> std::ffi::OsString {
    #[cfg(unix)]
    {
        let mut entries = vec![bin.to_owned()];
        entries.extend(std::env::split_paths("/usr/bin:/bin"));
        std::env::join_paths(entries).unwrap()
    }
    #[cfg(windows)]
    {
        let mut entries = vec![bin.to_owned()];
        if let Some(val) = std::env::var_os("PATH") {
            entries.extend(std::env::split_paths(&val));
        }
        std::env::join_paths(entries).unwrap()
    }
}

/// A fake CLI that appends a line to `marker`, runs `extra`, and prints
/// `output`. `extra` is a shell command on Unix and a batch command on Windows.
fn write_fake_cli(bin: &Path, name: &str, output: &str, marker: &Path, extra: &str) {
    #[cfg(unix)]
    {
        let script = bin.join(name);
        fs::write(
            &script,
            format!(
                "#!/bin/sh\necho called >> '{}'\n{extra}\ncat <<'UPSKILLEOF'\n{output}\nUPSKILLEOF\n",
                marker.display()
            ),
        )
        .unwrap();
        use std::os::unix::fs::PermissionsExt;
        let mut perms = fs::metadata(&script).unwrap().permissions();
        perms.set_mode(0o755);
        fs::set_permissions(&script, perms).unwrap();
    }
    #[cfg(windows)]
    {
        let script = bin.join(format!("{name}.bat"));
        let mut content = format!(
            "@echo off\r\necho called >> \"{}\"\r\n{extra}\r\n",
            marker.display()
        );
        for line in output.lines() {
            content.push_str(&format!("echo {line}\r\n"));
        }
        fs::write(&script, content).unwrap();
    }
}

fn sleep_command(secs: u32) -> String {
    #[cfg(unix)]
    {
        format!("sleep {secs}")
    }
    #[cfg(windows)]
    {
        format!("ping -n {} 127.0.0.1 > nul", secs + 1)
    }
}

fn notice(e: &Env, cwd: &Path, extra: &[&str]) -> (String, String, bool) {
    let out = common::upskill_cmd(&e.home)
        .current_dir(cwd)
        .env("XDG_CACHE_HOME", e.home.join("cache"))
        .env("UPSKILL_NO_UPDATE_CHECK", "1")
        .env("PATH", path_with(&e.bin))
        .args(["update", "--notice"])
        .args(extra)
        .output()
        .unwrap();
    (
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
        out.status.success(),
    )
}

fn write_manifest(dir: &Path, text: &str) {
    fs::write(dir.join("upskill.toml"), text).unwrap();
}

fn write_global_lock_with_bundle(home: &Path) {
    let lock = serde_json::json!({
        "schema": 3,
        "items": [],
        "bundles": [{
            "name": "delegation-policies",
            "source": "github:driftsys/metapowers",
            "items": []
        }]
    });
    fs::write(home.join(".upskill-lock.json"), lock.to_string()).unwrap();
}

#[test]
fn notice_prints_missing_bundle_command() {
    let e = env();
    write_manifest(&e.repo, BUNDLE_MANIFEST);
    let (out, err, ok) = notice(&e, &e.repo, &[]);
    assert!(ok);
    assert!(out.contains(BUNDLE_LINE), "stdout: {out}");
    assert!(err.is_empty(), "stderr: {err}");
    let (out, err, ok) = notice(&e, &e.repo, &[]);
    assert!(ok);
    assert!(!out.contains("recommends"), "stdout: {out}");
    assert!(err.is_empty());
}

#[test]
fn notice_quiet_for_installed_bundle() {
    let e = env();
    write_manifest(&e.repo, BUNDLE_MANIFEST);
    write_global_lock_with_bundle(&e.home);
    let (out, _, ok) = notice(&e, &e.repo, &[]);
    assert!(ok);
    assert!(!out.contains("recommends"), "stdout: {out}");
}

#[test]
fn notice_prints_missing_claude_plugin() {
    let e = env();
    write_manifest(&e.repo, CLAUDE_MANIFEST);
    let marker = e.bin.join("marker");
    write_fake_cli(&e.bin, "claude", "No plugins installed", &marker, "");
    let (out, err, ok) = notice(&e, &e.repo, &[]);
    assert!(ok);
    assert!(out.contains(CLAUDE_LINE), "stdout: {out}");
    assert!(err.is_empty(), "stderr: {err}");
}

#[test]
fn notice_quiet_for_installed_claude_plugin() {
    let e = env();
    write_manifest(&e.repo, CLAUDE_MANIFEST);
    let marker = e.bin.join("marker");
    write_fake_cli(&e.bin, "claude", "upskill@metapowers", &marker, "");
    let (out, _, ok) = notice(&e, &e.repo, &[]);
    assert!(ok);
    assert!(!out.contains("recommends"), "stdout: {out}");
}

#[test]
fn notice_skips_plugin_cli_not_on_path() {
    let e = env();
    write_manifest(&e.repo, CLAUDE_MANIFEST);
    let (out, err, ok) = notice(&e, &e.repo, &[]);
    assert!(ok);
    assert!(!out.contains("claude plugin"), "stdout: {out}");
    assert!(err.is_empty());
}

#[test]
fn notice_plugin_check_cached_for_a_day() {
    let e = env();
    write_manifest(&e.repo, CLAUDE_MANIFEST);
    let marker = e.bin.join("marker");
    write_fake_cli(&e.bin, "claude", "No plugins installed", &marker, "");
    let (out, _, _) = notice(&e, &e.repo, &["--repeat"]);
    assert!(out.contains(CLAUDE_LINE));
    write_fake_cli(&e.bin, "claude", "upskill@metapowers", &marker, "");
    let calls = fs::read_to_string(&marker).unwrap().lines().count();
    let (out, _, ok) = notice(&e, &e.repo, &["--repeat"]);
    assert!(ok);
    assert!(out.contains(CLAUDE_LINE), "cached result: {out}");
    let after = fs::read_to_string(&marker).unwrap().lines().count();
    assert_eq!(calls, after, "the CLI must not be called again");
}

#[test]
fn notice_repeat_prints_every_run() {
    let e = env();
    write_manifest(&e.repo, BUNDLE_MANIFEST);
    for _ in 0..2 {
        let (out, _, ok) = notice(&e, &e.repo, &["--repeat"]);
        assert!(ok);
        assert!(out.contains(BUNDLE_LINE), "stdout: {out}");
    }
}

#[test]
fn notice_quiet_flag_prints_nothing() {
    let e = env();
    write_manifest(&e.repo, BUNDLE_MANIFEST);
    let (out, err, ok) = notice(&e, &e.repo, &["--quiet"]);
    assert!(ok);
    assert!(out.is_empty() && err.is_empty(), "{out} {err}");
}

#[test]
fn notice_silent_on_malformed_manifest() {
    let e = env();
    write_manifest(&e.repo, "clients = [");
    let (out, err, ok) = notice(&e, &e.repo, &[]);
    assert!(ok);
    assert!(!out.contains("recommends"), "stdout: {out}");
    assert!(err.is_empty(), "stderr: {err}");
}

#[test]
fn notice_kills_hanging_plugin_cli() {
    let e = env();
    write_manifest(&e.repo, CLAUDE_MANIFEST);
    let marker = e.bin.join("marker");
    write_fake_cli(&e.bin, "claude", "", &marker, &sleep_command(30));
    let start = Instant::now();
    let (out, err, ok) = notice(&e, &e.repo, &[]);
    assert!(ok);
    assert!(
        start.elapsed() < Duration::from_secs(10),
        "took {:?}",
        start.elapsed()
    );
    assert!(!out.contains("claude plugin"), "stdout: {out}");
    assert!(err.is_empty(), "stderr: {err}");
}

#[test]
fn notice_without_home_lockfile_reports_all_bundles() {
    let e = env();
    write_manifest(
        &e.repo,
        &format!(
            "{BUNDLE_MANIFEST}\n[[recommend.bundles]]\nsource = \"driftsys/metapowers\"\nbundle = \"baseline\"\n"
        ),
    );
    let (out, _, ok) = notice(&e, &e.repo, &[]);
    assert!(ok);
    assert_eq!(out.matches("recommends").count(), 2, "stdout: {out}");
}

#[cfg(unix)]
#[test]
fn notice_without_home_reports_all_bundles() {
    let e = env();
    write_manifest(&e.repo, BUNDLE_MANIFEST);
    let out = common::upskill_cmd(&e.home)
        .current_dir(&e.repo)
        .env_remove("HOME")
        .env("XDG_CACHE_HOME", e.home.join("cache"))
        .env("UPSKILL_NO_UPDATE_CHECK", "1")
        .env("PATH", path_with(&e.bin))
        .args(["update", "--notice"])
        .output()
        .unwrap();
    assert!(out.status.success());
    assert!(out.stderr.is_empty());
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains(BUNDLE_LINE), "stdout: {stdout}");
}

#[test]
fn notice_ignores_manifest_in_home() {
    let e = env();
    write_manifest(&e.home, BUNDLE_MANIFEST);
    let (out, err, ok) = notice(&e, &e.home, &[]);
    assert!(ok);
    assert!(!out.contains("recommends"), "stdout: {out}");
    assert!(err.is_empty());
}

#[test]
fn notice_ignores_subdirectory() {
    let e = env();
    write_manifest(&e.repo, BUNDLE_MANIFEST);
    let sub = e.repo.join("sub");
    fs::create_dir_all(&sub).unwrap();
    let (out, _, ok) = notice(&e, &sub, &[]);
    assert!(ok);
    assert!(!out.contains("recommends"), "stdout: {out}");
}

fn exit_failure_command() -> &'static str {
    #[cfg(unix)]
    {
        "exit 1"
    }
    #[cfg(windows)]
    {
        "exit /b 1"
    }
}

/// Make the plugin check of the repo due again.
fn make_plugin_check_due(e: &Env) {
    let path = e.home.join("cache").join("upskill").join("notice.json");
    let mut json: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
    for state in json["recommend"].as_object_mut().unwrap().values_mut() {
        state["plugins_checked_at"] = serde_json::json!(0);
    }
    fs::write(&path, json.to_string()).unwrap();
}

#[test]
fn notice_failed_plugin_check_keeps_the_cached_result() {
    let e = env();
    write_manifest(&e.repo, &format!("{BUNDLE_MANIFEST}\n{CLAUDE_MANIFEST}"));
    let marker = e.bin.join("marker");
    write_fake_cli(&e.bin, "claude", "No plugins installed", &marker, "");
    let (out, _, _) = notice(&e, &e.repo, &[]);
    assert!(
        out.contains(CLAUDE_LINE) && out.contains(BUNDLE_LINE),
        "{out}"
    );

    make_plugin_check_due(&e);
    write_fake_cli(&e.bin, "claude", "", &marker, exit_failure_command());
    let calls = fs::read_to_string(&marker).unwrap().lines().count();
    let (out, err, ok) = notice(&e, &e.repo, &[]);
    assert!(ok && err.is_empty());
    assert!(!out.contains("recommends"), "second run: {out}");
    assert!(
        fs::read_to_string(&marker).unwrap().lines().count() > calls,
        "the check must have run"
    );

    make_plugin_check_due(&e);
    write_fake_cli(&e.bin, "claude", "No plugins installed", &marker, "");
    let (out, _, ok) = notice(&e, &e.repo, &[]);
    assert!(ok);
    assert!(!out.contains("recommends"), "third run: {out}");
}

fn doctor(e: &Env, cwd: &Path, extra: &[&str]) -> std::process::Output {
    common::upskill_cmd(&e.home)
        .current_dir(cwd)
        .env("XDG_CACHE_HOME", e.home.join("cache"))
        .env("UPSKILL_NO_UPDATE_CHECK", "1")
        .env("PATH", path_with(&e.bin))
        .arg("doctor")
        .args(extra)
        .output()
        .unwrap()
}

#[test]
fn doctor_lists_missing_recommendations_exit_unchanged() {
    let e = env();
    write_manifest(&e.repo, &format!("{BUNDLE_MANIFEST}{CLAUDE_MANIFEST}"));
    let marker = e.bin.join("marker");
    write_fake_cli(&e.bin, "claude", "no plugins", &marker, "");
    let out = doctor(&e, &e.repo, &[]);
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(out.status.success(), "{stdout}");
    assert!(stdout.contains("delegation-policies"), "{stdout}");
    assert!(stdout.contains(BUNDLE_COMMAND), "{stdout}");
    assert!(stdout.contains(CLAUDE_LINE), "{stdout}");
}

#[test]
fn doctor_names_unknown_keys() {
    let e = env();
    write_manifest(&e.repo, "future = 1\n");
    let cfg = e.home.join(".config/upskill");
    fs::create_dir_all(&cfg).unwrap();
    fs::write(cfg.join("config.toml"), "other = 2\n").unwrap();
    let out = doctor(&e, &e.repo, &[]);
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(out.status.success(), "{stdout}");
    // The temporary directory path can differ in spelling (a symbolic link on
    // macOS), so each note is matched by its text and the file name.
    let has_note = |file: &str, key: &str| {
        let tail = format!("has the unknown key `{key}`, which this upskill ignores");
        stdout
            .lines()
            .any(|line| line.starts_with("note: ") && line.contains(file) && line.ends_with(&tail))
    };
    assert!(has_note("upskill.toml", "future"), "{stdout}");
    assert!(has_note("config.toml", "other"), "{stdout}");
}

#[test]
fn doctor_fails_on_malformed_global_config_without_a_manifest() {
    let e = env();
    let cfg = e.home.join(".config/upskill");
    fs::create_dir_all(&cfg).unwrap();
    fs::write(cfg.join("config.toml"), "clients = [").unwrap();
    let out = doctor(&e, &e.repo, &[]);
    assert_eq!(out.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&out.stderr).contains("config.toml"));
}

#[test]
fn doctor_fails_on_malformed_manifest() {
    let e = env();
    write_manifest(&e.repo, "clients = [");
    let out = doctor(&e, &e.repo, &[]);
    assert_eq!(out.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&out.stderr).contains("upskill.toml"));
}

#[test]
fn doctor_json_has_manifest_section() {
    let e = env();
    write_manifest(&e.repo, &format!("future = 1\n{BUNDLE_MANIFEST}"));
    fs::create_dir_all(e.repo.join(".upskill")).unwrap();
    fs::write(e.repo.join(".upskill/config.yaml"), "clients: [claude]\n").unwrap();
    let out = doctor(&e, &e.repo, &["--json"]);
    assert!(out.status.success());
    let json: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(
        json["manifest"]["unknown_keys"],
        serde_json::json!(["future"])
    );
    let missing = &json["manifest"]["missing_recommendations"];
    assert_eq!(missing[0]["command"], serde_json::json!(BUNDLE_COMMAND));
    let leftovers = json["leftover_configs"].as_array().unwrap();
    assert_eq!(leftovers.len(), 1);
    assert!(leftovers[0].as_str().unwrap().ends_with("config.yaml"));
}

#[test]
fn doctor_json_omits_manifest_without_file() {
    let e = env();
    let out = doctor(&e, &e.repo, &["--json"]);
    let json: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert!(json.get("manifest").is_none());
    assert!(json.get("leftover_configs").is_none());
}

const CODEX_MANIFEST: &str = "[[recommend.plugins]]\nname = \"upskill@metapowers\"\nmarketplace = \"driftsys/metapowers\"\nclients = [\"codex\"]\n";

#[test]
fn doctor_notes_unknown_plugin_client_exit_unchanged() {
    let e = env();
    write_manifest(&e.repo, CODEX_MANIFEST);
    let out = doctor(&e, &e.repo, &[]);
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(out.status.success(), "{stdout}");
    let tail = "has the unknown client `codex` for the plugin `upskill@metapowers`, which this upskill ignores";
    assert!(
        stdout.lines().any(|line| line.starts_with("note: ")
            && line.contains("upskill.toml")
            && line.ends_with(tail)),
        "{stdout}"
    );
    // The entry applies to no client, so it is not reported as missing.
    assert!(!stdout.contains("recommends"), "{stdout}");
}

#[test]
fn doctor_json_lists_unknown_plugin_clients() {
    let e = env();
    write_manifest(&e.repo, CODEX_MANIFEST);
    let out = doctor(&e, &e.repo, &["--json"]);
    assert!(out.status.success());
    let json: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(
        json["manifest"]["unknown_plugin_clients"],
        serde_json::json!([{ "plugin": "upskill@metapowers", "client": "codex" }])
    );
}

#[test]
fn update_succeeds_with_an_unknown_plugin_client() {
    let e = env();
    write_manifest(&e.repo, CODEX_MANIFEST);
    let out = common::upskill_cmd(&e.home)
        .current_dir(&e.repo)
        .env("XDG_CACHE_HOME", e.home.join("cache"))
        .env("UPSKILL_NO_UPDATE_CHECK", "1")
        .env("PATH", path_with(&e.bin))
        .args(["update", "--yes"])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
}

#[test]
fn doctor_reports_entry_without_clients_but_not_entry_with_only_unknown_clients() {
    let e = env();
    let manifest = format!(
        "{CODEX_MANIFEST}\n[[recommend.plugins]]\nname = \"control@metapowers\"\nmarketplace = \"driftsys/metapowers\"\n"
    )
    .replace("upskill@metapowers", "codex-only@metapowers");
    write_manifest(&e.repo, &manifest);
    let marker = e.bin.join("marker");
    write_fake_cli(&e.bin, "claude", "no plugins", &marker, "");
    let out = doctor(&e, &e.repo, &[]);
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(out.status.success(), "{stdout}");
    assert!(
        stdout.contains("claude plugin install control@metapowers"),
        "{stdout}"
    );
    assert!(
        !stdout.contains("claude plugin install codex-only@metapowers"),
        "{stdout}"
    );
}
