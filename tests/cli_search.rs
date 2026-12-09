mod common;

use std::fs;

use predicates::prelude::PredicateBooleanExt;
use predicates::str::{contains, is_match};
use std::io::{Read, Write};
use tempfile::tempdir;

fn mock_skills_server(json_body: &'static str) -> std::net::SocketAddr {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    std::thread::spawn(move || {
        if let Ok((mut stream, _)) = listener.accept() {
            let mut buf = [0u8; 4096];
            let _ = stream.read(&mut buf);
            let response = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{}",
                json_body.len(),
                json_body
            );
            let _ = stream.write_all(response.as_bytes());
        }
    });
    addr
}

const MOCK_RESPONSE: &str = r#"{
  "query": "rust",
  "searchType": "fuzzy",
  "skills": [
    {
      "id": "github/awesome-copilot/rust-mcp-server-generator",
      "skillId": "rust-mcp-server-generator",
      "name": "rust-mcp-server-generator",
      "installs": 7608,
      "source": "github/awesome-copilot"
    },
    {
      "id": "github/anthropics/rust-analyzer",
      "skillId": "rust-analyzer",
      "name": "rust-analyzer",
      "installs": 3200,
      "source": "github/anthropics/skills"
    }
  ],
  "count": 2,
  "duration_ms": 12
}"#;

const EMPTY_RESPONSE: &str = r#"{
  "query": "zzznomatch",
  "searchType": "fuzzy",
  "skills": [],
  "count": 0,
  "duration_ms": 5
}"#;

#[test]
fn search_requires_query() {
    let cwd = tempdir().expect("must create temp dir");
    let home = cwd.path().join("home");
    fs::create_dir_all(&home).unwrap();
    common::upskill_cmd(&home)
        .current_dir(cwd.path())
        .args(["search"])
        .assert()
        .code(2);
}

#[test]
fn search_help_exits_zero() {
    let cwd = tempdir().expect("must create temp dir");
    let home = cwd.path().join("home");
    fs::create_dir_all(&home).unwrap();
    common::upskill_cmd(&home)
        .current_dir(cwd.path())
        .args(["search", "--help"])
        .assert()
        .code(0);
}

#[test]
fn search_returns_results() {
    let addr = mock_skills_server(MOCK_RESPONSE);
    let cwd = tempdir().expect("must create temp dir");
    let home = cwd.path().join("home");
    fs::create_dir_all(&home).unwrap();

    common::upskill_cmd(&home)
        .current_dir(cwd.path())
        .env("UPSKILL_REGISTRY_URL", format!("http://{}", addr))
        .args(["search", "rust"])
        .assert()
        .code(0)
        .stdout(contains("rust-mcp-server-generator"))
        .stdout(contains("awesome-copilot"))
        .stdout(contains("rust-analyzer"));
}

#[test]
fn search_shows_install_command() {
    let addr = mock_skills_server(MOCK_RESPONSE);
    let cwd = tempdir().expect("must create temp dir");
    let home = cwd.path().join("home");
    fs::create_dir_all(&home).unwrap();

    common::upskill_cmd(&home)
        .current_dir(cwd.path())
        .env("UPSKILL_REGISTRY_URL", format!("http://{}", addr))
        .args(["search", "rust"])
        .assert()
        .code(0)
        // Positional syntax: `upskill add <source> <name>`
        .stdout(is_match("upskill add \\S+ rust-mcp-server-generator").unwrap())
        // Must NOT contain the old --skill flag
        .stdout(predicates::str::contains("--skill").not());
}

#[test]
fn search_empty_results() {
    let addr = mock_skills_server(EMPTY_RESPONSE);
    let cwd = tempdir().expect("must create temp dir");
    let home = cwd.path().join("home");
    fs::create_dir_all(&home).unwrap();

    common::upskill_cmd(&home)
        .current_dir(cwd.path())
        .env("UPSKILL_REGISTRY_URL", format!("http://{}", addr))
        .args(["search", "zzznomatch"])
        .assert()
        .code(0)
        .stdout(contains("no skills found"));
}

#[test]
fn search_unreachable_registry_exits_one() {
    let cwd = tempdir().expect("must create temp dir");
    let home = cwd.path().join("home");
    fs::create_dir_all(&home).unwrap();

    common::upskill_cmd(&home)
        .current_dir(cwd.path())
        .env("UPSKILL_REGISTRY_URL", "http://127.0.0.1:1")
        .args(["search", "rust"])
        .assert()
        .code(1)
        .stderr(contains("error:"));
}

/// An old YAML config file is read with a note, and not converted (#740).
#[test]
fn search_reads_the_registries_of_an_old_yaml_config_with_a_note() {
    let cwd = tempdir().expect("must create temp dir");
    let home = cwd.path().join("home");
    fs::create_dir_all(&home).unwrap();
    let old = cwd.path().join(".upskill/config.yaml");
    fs::create_dir_all(old.parent().unwrap()).unwrap();
    fs::write(&old, "registries:\n  - name: mine\n    source: ./missing\n").unwrap();

    common::upskill_cmd(&home)
        .current_dir(cwd.path())
        .args(["search", "rust", "--registry", "mine"])
        .assert()
        .stderr(
            is_match(
                r"note: reading \S*\.upskill[/\\]config\.yaml; .* converts it to \S*upskill\.toml",
            )
            .unwrap(),
        )
        .stderr(contains("registry 'mine' not found").not());
    assert!(old.exists());
    assert!(!cwd.path().join("upskill.toml").exists());

    // With the new file too, the old file is not read and a warning names both.
    fs::write(cwd.path().join("upskill.toml"), "").unwrap();
    common::upskill_cmd(&home)
        .current_dir(cwd.path())
        .args(["search", "rust", "--registry", "mine"])
        .assert()
        .stderr(is_match(r"warning: \S*\.upskill[/\\]config\.yaml is no longer read; move its keys to \S*upskill\.toml").unwrap())
        .stderr(contains("registry 'mine' not found"));
}

/// `index` reads an old global YAML config file with a note, and `--quiet`
/// hides the note (#740).
#[test]
fn index_reads_the_registries_of_an_old_global_yaml_config() {
    let cwd = tempdir().expect("must create temp dir");
    let home = cwd.path().join("home");
    let old = home.join(".config/upskill/config.yaml");
    fs::create_dir_all(old.parent().unwrap()).unwrap();
    fs::write(&old, "registries:\n  - name: mine\n    source: ./missing\n").unwrap();

    common::upskill_cmd(&home)
        .current_dir(cwd.path())
        .args(["index", "--registry", "mine"])
        .assert()
        .stderr(
            is_match(
                r"note: reading \S*upskill[/\\]config\.yaml; .* converts it to \S*upskill[/\\]config\.toml",
            )
            .unwrap(),
        )
        .stderr(contains("registry 'mine' not found").not());
    common::upskill_cmd(&home)
        .current_dir(cwd.path())
        .args(["index", "--registry", "mine", "--quiet"])
        .assert()
        .stderr(contains("note: reading").not())
        .stderr(contains("registry 'mine' not found").not());
    assert!(old.exists());
    assert!(!home.join(".config/upskill/config.toml").exists());
}
