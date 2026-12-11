//! Checks of `.github/workflows/release.yml` that no workflow run shows: a
//! manual run on a branch must not publish, and a broken Windows install must
//! block publishing.

use serde_yaml_ng::Value;

fn workflow() -> Value {
    serde_yaml_ng::from_str(include_str!("../.github/workflows/release.yml"))
        .expect("release workflow is valid YAML")
}

fn targets(job: &Value) -> Vec<String> {
    let mut targets: Vec<String> = job["strategy"]["matrix"]["include"]
        .as_sequence()
        .unwrap()
        .iter()
        .map(|entry| entry["target"].as_str().unwrap().to_owned())
        .collect();
    targets.sort();
    targets
}

#[test]
fn release_job_publishes_only_for_a_tag() {
    let w = workflow();
    assert_eq!(
        w["jobs"]["release"]["if"].as_str(),
        Some("startsWith(github.ref, 'refs/tags/')")
    );
}

#[test]
fn release_job_waits_for_the_windows_install() {
    let w = workflow();
    let needs: Vec<&str> = w["jobs"]["release"]["needs"]
        .as_sequence()
        .unwrap()
        .iter()
        .map(|n| n.as_str().unwrap())
        .collect();
    assert!(needs.contains(&"build"), "{needs:?}");
    assert!(needs.contains(&"install-windows"), "{needs:?}");
}

#[test]
fn build_matrix_lists_every_release_target() {
    let w = workflow();
    assert_eq!(
        targets(&w["jobs"]["build"]),
        [
            "aarch64-apple-darwin",
            "aarch64-pc-windows-msvc",
            "aarch64-unknown-linux-musl",
            "x86_64-apple-darwin",
            "x86_64-pc-windows-msvc",
            "x86_64-unknown-linux-musl",
        ]
    );
}

#[test]
fn windows_builds_link_the_c_runtime_statically() {
    let w = workflow();
    let build = &w["jobs"]["build"];
    for entry in build["strategy"]["matrix"]["include"]
        .as_sequence()
        .unwrap()
    {
        if entry["target"].as_str().unwrap().contains("-windows-") {
            assert_eq!(
                entry["rustflags"].as_str(),
                Some("-C target-feature=+crt-static"),
                "{entry:?}"
            );
        }
    }
    let cargo_step = build["steps"]
        .as_sequence()
        .unwrap()
        .iter()
        .find(|s| s["name"].as_str() == Some("Build (cargo)"))
        .expect("Build (cargo) step");
    assert_eq!(
        cargo_step["env"]["RUSTFLAGS"].as_str(),
        Some("${{ matrix.rustflags }}")
    );
}

#[test]
fn install_job_covers_both_windows_targets_on_their_own_runner() {
    let w = workflow();
    let job = &w["jobs"]["install-windows"];
    assert_eq!(
        targets(job),
        ["aarch64-pc-windows-msvc", "x86_64-pc-windows-msvc"]
    );
    for entry in job["strategy"]["matrix"]["include"].as_sequence().unwrap() {
        let want = match entry["target"].as_str().unwrap() {
            "x86_64-pc-windows-msvc" => "windows-latest",
            _ => "windows-11-arm",
        };
        assert_eq!(entry["os"].as_str(), Some(want), "{entry:?}");
    }
}

fn steps(job: &Value) -> &Vec<Value> {
    job["steps"].as_sequence().unwrap()
}

fn step_named<'a>(job: &'a Value, name: &str) -> &'a Value {
    steps(job)
        .iter()
        .find(|s| s["name"].as_str() == Some(name))
        .unwrap_or_else(|| panic!("step {name}"))
}

/// A failed install must fail the run: no job or step on the path to
/// publishing may continue on error.
#[test]
fn no_gating_job_continues_on_error() {
    let w = workflow();
    for name in ["build", "install-windows", "release"] {
        let job = &w["jobs"][name];
        assert!(job["continue-on-error"].is_null(), "{name}");
        for step in steps(job) {
            assert!(step["continue-on-error"].is_null(), "{name}: {step:?}");
        }
    }
}

#[test]
fn package_step_rejects_a_dynamic_c_runtime() {
    let w = workflow();
    let run = step_named(&w["jobs"]["build"], "Package")["run"]
        .as_str()
        .unwrap();
    assert!(run.contains("test -f \"${exe}\""), "{run}");
    assert!(
        run.contains("grep -aiqE 'vcruntime[0-9]+\\.dll|api-ms-win-crt' \"${exe}\"; then"),
        "{run}"
    );
}

#[test]
fn install_step_checks_the_installed_file_is_the_built_one() {
    let w = workflow();
    let run = step_named(
        &w["jobs"]["install-windows"],
        "Install with install.ps1 and run the binary",
    )["run"]
        .as_str()
        .unwrap();
    assert!(run.contains("if ($want -ne $got) { throw"), "{run}");
    let script = include_str!("../.github/scripts/check-install-iex.ps1");
    assert!(script.contains("if ($want -ne $got) { throw"), "{script}");
}

/// Users run `irm ... | iex`; both PowerShell 7 and 5.1 run the script that
/// way.
#[test]
fn install_job_runs_the_script_through_invoke_expression_in_both_shells() {
    let w = workflow();
    let mut shells: Vec<&str> = steps(&w["jobs"]["install-windows"])
        .iter()
        .filter(|s| {
            s["run"]
                .as_str()
                .is_some_and(|r| r.contains("check-install-iex.ps1"))
        })
        .map(|s| s["shell"].as_str().unwrap())
        .collect();
    shells.sort();
    assert_eq!(shells, ["powershell", "pwsh"]);
    let script = include_str!("../.github/scripts/check-install-iex.ps1");
    assert!(
        script.contains("Get-Content -Raw ./install.ps1 | Invoke-Expression"),
        "{script}"
    );
}
