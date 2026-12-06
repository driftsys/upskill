use serde_yaml_ng::Value;

#[test]
fn ci_bootstrap_step_sets_github_token() {
    let workflow: Value = serde_yaml_ng::from_str(include_str!("../.github/workflows/ci.yml"))
        .expect("CI workflow is valid YAML");
    let mut found = false;
    for job in workflow["jobs"].as_mapping().unwrap().values() {
        let Some(steps) = job["steps"].as_sequence() else {
            continue;
        };
        for step in steps {
            if step["run"]
                .as_str()
                .is_some_and(|run| run.lines().any(|line| line.trim() == "./bootstrap"))
            {
                assert_eq!(
                    step["env"]["GITHUB_TOKEN"].as_str(),
                    Some("${{ github.token }}")
                );
                found = true;
            }
        }
    }
    assert!(found, "ci.yml must run ./bootstrap");
}

#[cfg(unix)]
mod script {
    use std::fs;
    use std::os::unix::fs::PermissionsExt;
    use std::path::Path;
    use std::process::Command;

    use sha2::{Digest, Sha256};

    const TOKEN: &str = "bootstrap-test-token";
    const ACCEPTED_TOKEN_CALLS: &[&str] = &[
        "git-std lookup|Authorization: Bearer bootstrap-test-token",
        "git-std download|",
        "git-std download|",
        "prim lookup|Authorization: Bearer bootstrap-test-token",
        "prim download|",
        "prim download|",
    ];
    const REFUSED_TOKEN_CALLS: &[&str] = &[
        "git-std lookup|Authorization: Bearer bootstrap-test-token",
        "git-std lookup|",
        "git-std download|",
        "git-std download|",
        "prim lookup|Authorization: Bearer bootstrap-test-token",
        "prim lookup|",
        "prim download|",
        "prim download|",
    ];

    const CURL: &str = r#"#!/bin/sh
set -eu
printf '%s\n' "$@" >> "$FIXTURES/arguments"
header=
output=
while [ "$#" -gt 0 ]; do
    case "$1" in
        -H)
            if [ "$2" = @- ]; then
                IFS= read -r header
            else
                header=$2
            fi
            shift
            ;;
        -o)
            output=$2
            shift
            ;;
        https://*) url=$1 ;;
    esac
    shift
done
case "$url" in
    */git-std/releases/*) tool=git-std ;;
    */prim/releases/*) tool=prim ;;
    *) exit 2 ;;
esac
case "$url" in
    */latest)
        printf '%s lookup|%s\n' "$tool" "$header" >> "$FIXTURES/calls"
        if [ -n "$header" ] && [ "$REFUSE_TOKEN" = 1 ]; then
            printf 'curl: HTTP 401\n' >&2
            exit 22
        fi
        printf '{"tag_name": "v1.2.3"}\n'
        ;;
    *)
        printf '%s download|%s\n' "$tool" "$header" >> "$FIXTURES/calls"
        case "$url" in
            *.sha256)
                archive=${url##*/}
                printf '%s  %s\n' "$(cat "$FIXTURES/$tool.hash")" "${archive%.sha256}" > "$output"
                ;;
            *) cp "$FIXTURES/$tool.tar.gz" "$output" ;;
        esac
        ;;
esac
"#;

    fn executable(path: &Path, script: &str) {
        fs::write(path, script).unwrap();
        fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
    }

    fn run_bootstrap(token: Option<&str>, refuse_token: bool, trace: bool, calls: &[&str]) {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        let bin = root.join("bin");
        let install = root.join("installed");
        fs::create_dir(&bin).unwrap();
        executable(&bin.join("curl"), CURL);
        executable(
            &bin.join("git"),
            "#!/bin/sh\n[ \"$#\" = 2 ] && [ \"$1\" = std ] && [ \"$2\" = bootstrap ]\n",
        );
        for tool in ["git-std", "prim"] {
            executable(&root.join(tool), "#!/bin/sh\nexit 0\n");
            let archive = root.join(format!("{tool}.tar.gz"));
            assert!(
                Command::new("tar")
                    .current_dir(root)
                    .arg("-czf")
                    .arg(&archive)
                    .arg(tool)
                    .status()
                    .unwrap()
                    .success()
            );
            let hash: String = Sha256::digest(fs::read(archive).unwrap())
                .iter()
                .map(|byte| format!("{byte:02x}"))
                .collect();
            fs::write(root.join(format!("{tool}.hash")), hash).unwrap();
        }

        let mut command = Command::new("/bin/bash");
        if trace {
            command.arg("-x");
        }
        command
            .arg(Path::new(env!("CARGO_MANIFEST_DIR")).join("bootstrap"))
            .current_dir(root)
            .env_clear()
            .env("PATH", format!("{}:/usr/bin:/bin", bin.display()))
            .env("HOME", root)
            .env("TMPDIR", root)
            .env("GIT_STD_INSTALL_DIR", &install)
            .env("FIXTURES", root)
            .env("REFUSE_TOKEN", if refuse_token { "1" } else { "0" });
        if let Some(token) = token {
            command.env("GITHUB_TOKEN", token);
        }
        let output = command.output().unwrap();
        let stdout = String::from_utf8(output.stdout).unwrap();
        let stderr = String::from_utf8(output.stderr).unwrap();
        let arguments = fs::read_to_string(root.join("arguments")).unwrap();
        assert!(!stdout.contains(TOKEN), "token in stdout");
        assert!(!stderr.contains(TOKEN), "token in stderr");
        assert!(!arguments.contains(TOKEN), "token in curl arguments");
        assert!(output.status.success(), "{stderr}");
        if trace {
            assert!(stderr.contains("+ exec git std bootstrap"), "trace stopped");
        }
        assert!(install.join("git-std").is_file());
        assert!(install.join("prim").is_file());
        let recorded = fs::read_to_string(root.join("calls")).unwrap();
        assert_eq!(recorded.lines().collect::<Vec<_>>(), calls);
        let lines: Vec<_> = stderr
            .lines()
            .filter(|line| !trace || !line.starts_with('+'))
            .collect();
        if refuse_token {
            assert_eq!(lines.len(), 2, "one retry message per lookup");
            for line in lines {
                assert!(line.contains("with GITHUB_TOKEN failed"), "{line}");
                assert!(line.contains("retried without it"), "{line}");
            }
        } else {
            assert!(lines.is_empty(), "{stderr}");
        }
    }

    #[test]
    fn unset_or_empty_token_sends_no_header() {
        for token in [None, Some("")] {
            run_bootstrap(
                token,
                false,
                false,
                &[
                    "git-std lookup|",
                    "git-std download|",
                    "git-std download|",
                    "prim lookup|",
                    "prim download|",
                    "prim download|",
                ],
            );
        }
    }

    #[test]
    fn token_is_passed_on_stdin_only_for_release_lookups() {
        run_bootstrap(Some(TOKEN), false, false, ACCEPTED_TOKEN_CALLS);
    }

    #[test]
    fn a_refused_token_retries_each_lookup_once_without_the_header() {
        run_bootstrap(Some(TOKEN), true, false, REFUSED_TOKEN_CALLS);
    }

    #[test]
    fn tracing_hides_an_accepted_token() {
        run_bootstrap(Some(TOKEN), false, true, ACCEPTED_TOKEN_CALLS);
    }

    #[test]
    fn tracing_hides_a_refused_token() {
        run_bootstrap(Some(TOKEN), true, true, REFUSED_TOKEN_CALLS);
    }
}
