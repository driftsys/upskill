//! User configuration loading and merging.
//!
//! Loads from `~/.config/upskill/config.toml` (global) and the project
//! manifest `upskill.toml` (project, see [`crate::manifest`]). Project entries
//! override global entries with the same name. The old YAML config files are
//! not read; [`migrate`] converts them.

pub mod migrate;

use std::path::Path;

use anyhow::{Context, Result};
use serde::Deserialize;

use crate::select::{ClientSelection, SelectedClient};

/// Top-level configuration.
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct Config {
    pub registries: Vec<RegistryEntry>,
    /// Persistent consumer-side client selection (ADR-0012). Empty means the
    /// built-in default: emit for the original four selected surfaces. An
    /// unknown value in the file is dropped, so a list with no known client is
    /// empty.
    #[serde(deserialize_with = "crate::manifest::known_clients")]
    pub clients: Vec<SelectedClient>,
}

/// A named registry source.
#[derive(Debug, Clone, Deserialize)]
pub struct RegistryEntry {
    pub name: String,
    pub source: String,
}

/// Parse a TOML string into a [`Config`]. Empty input yields the default.
pub fn parse_config(text: &str) -> Result<Config> {
    Ok(toml::from_str(text)?)
}

/// The dotted paths of the keys in the text of a `config.toml` that this
/// version does not read. Empty on a syntax error.
pub fn config_unknown_keys(text: &str) -> Vec<String> {
    use crate::manifest::{Level, collect_unknown};
    let Ok(table) = text.parse::<toml::Table>() else {
        return Vec::new();
    };
    let mut out = Vec::new();
    collect_unknown(
        &table,
        "",
        &[
            Level::Keys("clients"),
            Level::Entries("registries", &["name", "source"]),
        ],
        &mut out,
    );
    out
}

/// Merge two config layers. Project entries override global entries by name;
/// global entries not shadowed are preserved. `clients:` does not merge
/// element-wise: a project `clients:` replaces the global one wholesale, so a
/// narrower project selection wins over a broader global one (ADR-0012).
pub fn merge_configs(global: Config, project: Config) -> Config {
    let mut registries = project.registries;
    let project_names: Vec<String> = registries.iter().map(|r| r.name.clone()).collect();
    for entry in global.registries {
        if !project_names.iter().any(|n| n == &entry.name) {
            registries.push(entry);
        }
    }
    let clients = if project.clients.is_empty() {
        global.clients
    } else {
        project.clients
    };
    Config {
        registries,
        clients,
    }
}

/// Resolve the effective client selection. Precedence, highest first:
/// per-invocation flags, then the merged config `clients:`, then the built-in
/// default (the original four surfaces). An empty `flag_clients` means no client flag was
/// passed on the command line.
pub fn resolve_client_selection(
    flag_clients: &[SelectedClient],
    config: &Config,
) -> ClientSelection {
    if !flag_clients.is_empty() {
        ClientSelection::restrict(flag_clients)
    } else {
        ClientSelection::restrict(&config.clients)
    }
}

/// Load configuration from standard paths, merging global and project layers.
///
/// - Global: `<global_root>/.config/upskill/config.toml`
/// - Project: the `clients` and `registries` of `<project_root>/upskill.toml`
///
/// Missing files are treated as empty config (no error). A file that cannot be
/// parsed is an error that names the file.
pub fn load_config(global_root: Option<&Path>, project_root: Option<&Path>) -> Result<Config> {
    let global = match global_root {
        Some(root) => read_config_file(&root.join(GLOBAL_CONFIG_PATH))?,
        None => Config::default(),
    };
    let project = match project_root {
        Some(root) => project_layer(root)?,
        None => Config::default(),
    };
    Ok(merge_configs(global, project))
}

/// The project layer: `clients` and `registries` of `<root>/upskill.toml`.
fn project_layer(root: &Path) -> Result<Config> {
    Ok(match crate::manifest::load_manifest(root)? {
        Some(m) => Config {
            registries: m.registries,
            clients: m.clients,
        },
        None => Config::default(),
    })
}

/// Path of the global config under the home directory.
pub const GLOBAL_CONFIG_PATH: &str = ".config/upskill/config.toml";

fn read_config_file(path: &Path) -> Result<Config> {
    match std::fs::read_to_string(path) {
        Ok(contents) => {
            parse_config(&contents).with_context(|| format!("failed to parse {}", path.display()))
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Config::default()),
        Err(e) => Err(e).with_context(|| format!("failed to read {}", path.display())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_unknown_config_keys() {
        assert_eq!(
            config_unknown_keys("other = 2\nclients = [\"claude\"]\n"),
            vec!["other".to_string()]
        );
        assert!(config_unknown_keys("clients = [").is_empty());
    }

    #[test]
    fn registries_is_a_known_config_key() {
        let text = "[[registries]]\nname = \"a\"\nsource = \"b\"\nextra = 1\n";
        assert_eq!(
            config_unknown_keys(text),
            vec!["registries[0].extra".to_string()]
        );
    }

    #[test]
    fn parse_config_with_registries() {
        let text = "[[registries]]\nname = \"foo\"\nsource = \"https://example.com/foo\"\n\n[[registries]]\nname = \"bar\"\nsource = \"https://example.com/bar\"\n";
        let cfg = parse_config(text).unwrap();
        assert_eq!(cfg.registries.len(), 2);
        assert_eq!(cfg.registries[0].name, "foo");
        assert_eq!(cfg.registries[0].source, "https://example.com/foo");
        assert_eq!(cfg.registries[1].name, "bar");
    }

    #[test]
    fn parse_empty_config() {
        let cfg = parse_config("").unwrap();
        assert!(cfg.registries.is_empty());
    }

    #[test]
    fn parse_config_no_registries_key() {
        let cfg = parse_config("other_key = \"value\"\n").unwrap();
        assert!(cfg.registries.is_empty());
    }

    #[test]
    fn merge_layers_project_overrides_global() {
        let global = Config {
            registries: vec![
                RegistryEntry {
                    name: "a".into(),
                    source: "global-a".into(),
                },
                RegistryEntry {
                    name: "b".into(),
                    source: "global-b".into(),
                },
            ],
            ..Default::default()
        };
        let project = Config {
            registries: vec![RegistryEntry {
                name: "a".into(),
                source: "project-a".into(),
            }],
            ..Default::default()
        };
        let merged = merge_configs(global, project);
        assert_eq!(merged.registries.len(), 2);
        assert_eq!(merged.registries[0].name, "a");
        assert_eq!(merged.registries[0].source, "project-a");
        assert_eq!(merged.registries[1].name, "b");
        assert_eq!(merged.registries[1].source, "global-b");
    }

    #[test]
    fn parse_config_with_clients() {
        let cfg = parse_config("clients = [\"claude\", \"opencode\"]\n").unwrap();
        assert_eq!(
            cfg.clients,
            vec![SelectedClient::Claude, SelectedClient::OpenCode]
        );
    }

    #[test]
    fn parse_config_drops_unknown_clients_from_a_mixed_list() {
        let cfg = parse_config("clients = [\"cursor\", \"claude\"]\n").unwrap();
        assert_eq!(cfg.clients, vec![SelectedClient::Claude]);
    }

    #[test]
    fn parse_config_with_only_unknown_clients_is_an_empty_list() {
        let cfg = parse_config("clients = [\"cursor\"]\n").unwrap();
        assert!(cfg.clients.is_empty());
    }

    #[test]
    fn parse_config_keeps_vscode_as_a_known_client() {
        let cfg = parse_config("clients = [\"codex\", \"vscode\"]\n").unwrap();
        assert_eq!(cfg.clients, vec![SelectedClient::VsCode]);
    }

    #[test]
    fn parse_config_rejects_a_non_string_client() {
        assert!(parse_config("clients = [1]\n").is_err());
    }

    #[test]
    fn project_clients_replace_global_clients() {
        let global = Config {
            clients: vec![
                SelectedClient::Claude,
                SelectedClient::Copilot,
                SelectedClient::OpenCode,
            ],
            ..Default::default()
        };
        let project = Config {
            clients: vec![SelectedClient::Claude],
            ..Default::default()
        };
        let merged = merge_configs(global, project);
        assert_eq!(merged.clients, vec![SelectedClient::Claude]);
    }

    #[test]
    fn empty_project_clients_fall_back_to_global() {
        let global = Config {
            clients: vec![SelectedClient::OpenCode],
            ..Default::default()
        };
        let merged = merge_configs(global, Config::default());
        assert_eq!(merged.clients, vec![SelectedClient::OpenCode]);
    }

    #[test]
    fn flags_override_config_selection() {
        let config = Config {
            clients: vec![SelectedClient::Claude],
            ..Default::default()
        };
        // A flag selection wins over config.
        let sel = resolve_client_selection(&[SelectedClient::OpenCode], &config);
        assert!(sel.targets_generation(crate::generate::Client::OpenCode));
        assert!(!sel.targets_generation(crate::generate::Client::Claude));
    }

    #[test]
    fn no_flags_use_config_selection() {
        let config = Config {
            clients: vec![SelectedClient::Claude],
            ..Default::default()
        };
        let sel = resolve_client_selection(&[], &config);
        assert!(sel.targets_generation(crate::generate::Client::Claude));
        assert!(!sel.targets_generation(crate::generate::Client::Copilot));
    }

    #[test]
    fn no_flags_no_config_targets_all() {
        let sel = resolve_client_selection(&[], &Config::default());
        assert!(sel.is_all());
    }

    #[test]
    fn load_config_returns_default_when_no_files() {
        let cfg = load_config(
            Some(Path::new("/nonexistent/global")),
            Some(Path::new("/nonexistent/project")),
        )
        .unwrap();
        assert!(cfg.registries.is_empty());
    }

    #[test]
    fn load_config_reads_global_toml_and_manifest() {
        let tmp = tempfile::tempdir().unwrap();
        let home = tmp.path().join("home");
        let project = tmp.path().join("project");
        std::fs::create_dir_all(home.join(".config/upskill")).unwrap();
        std::fs::create_dir_all(&project).unwrap();
        std::fs::write(
            home.join(GLOBAL_CONFIG_PATH),
            "clients = [\"opencode\"]\n[[registries]]\nname = \"global\"\nsource = \"g/g\"\n",
        )
        .unwrap();
        std::fs::write(
            project.join("upskill.toml"),
            "clients = [\"claude\"]\n[[registries]]\nname = \"team\"\nsource = \"t/t\"\n",
        )
        .unwrap();
        let cfg = load_config(Some(&home), Some(&project)).unwrap();
        assert_eq!(cfg.clients, vec![SelectedClient::Claude]);
        let names: Vec<&str> = cfg.registries.iter().map(|r| r.name.as_str()).collect();
        assert_eq!(names, ["team", "global"]);
    }

    #[test]
    fn load_config_ignores_yaml_files() {
        let tmp = tempfile::tempdir().unwrap();
        let home = tmp.path().join("home");
        let project = tmp.path().join("project");
        std::fs::create_dir_all(home.join(".config/upskill")).unwrap();
        std::fs::create_dir_all(project.join(".upskill")).unwrap();
        std::fs::write(
            home.join(".config/upskill/config.yaml"),
            "clients: [claude]\n",
        )
        .unwrap();
        std::fs::write(project.join(".upskill/config.yaml"), "clients: [claude]\n").unwrap();
        let cfg = load_config(Some(&home), Some(&project)).unwrap();
        assert!(cfg.clients.is_empty());
        assert!(cfg.registries.is_empty());
    }

    #[test]
    fn load_config_error_names_the_global_file() {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(tmp.path().join(".config/upskill")).unwrap();
        std::fs::write(tmp.path().join(GLOBAL_CONFIG_PATH), "clients = [").unwrap();
        let err = format!("{:#}", load_config(Some(tmp.path()), None).unwrap_err());
        assert!(err.contains("config.toml"), "{err}");
    }
}
