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
fn install_job_covers_both_windows_targets() {
    let w = workflow();
    assert_eq!(
        targets(&w["jobs"]["install-windows"]),
        ["aarch64-pc-windows-msvc", "x86_64-pc-windows-msvc"]
    );
}
