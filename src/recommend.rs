//! Recommended bundles and plugins of the project manifest: which of them are
//! missing on this machine, and the command that adds each.
//!
//! The functions here start no process and print nothing. The caller supplies
//! the result of each plugin presence check, so that the checks can run under
//! a deadline and be cached.

use crate::lockfile::Lockfile;
use crate::pipeline::discovery::shell_quote;
use crate::select::SelectedClient;
use crate::source::{InstallSource, parse_install_source, parse_install_source_label};

pub use crate::manifest::{PluginClient, Recommend, RecommendedBundle, RecommendedPlugin};

/// A recommended entry that this machine lacks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Missing {
    /// Stable identity, used by the notice cache:
    /// `bundle:<source>#<bundle>` or `plugin:<client>:<name>`.
    pub id: String,
    /// Text for people: `bundle <bundle> from <source>` or
    /// `plugin <name> for Claude Code` / `for Copilot CLI`.
    pub label: String,
    /// The command that adds the entry.
    pub command: String,
}

fn has_control(value: &str) -> bool {
    value.chars().any(|c| c.is_ascii_control())
}

fn bundle_is_valid(b: &RecommendedBundle) -> bool {
    !has_control(&b.source) && !has_control(&b.bundle)
}

fn plugin_is_valid(p: &RecommendedPlugin) -> bool {
    !has_control(&p.name) && !has_control(&p.marketplace)
}

/// The entries of `rec` that this upskill skips because a value holds a
/// control character (a newline, a carriage return, a tab or any other
/// character below U+0020, or DEL), written as `recommend.bundles[0]` or
/// `recommend.plugins[1]`. Such a value could not be printed in a one-line
/// command.
pub fn invalid_entries(rec: &Recommend) -> Vec<String> {
    let bundles = rec
        .bundles
        .iter()
        .enumerate()
        .filter(|(_, b)| !bundle_is_valid(b))
        .map(|(i, _)| format!("recommend.bundles[{i}]"));
    let plugins = rec
        .plugins
        .iter()
        .enumerate()
        .filter(|(_, p)| !plugin_is_valid(p))
        .map(|(i, _)| format!("recommend.plugins[{i}]"));
    bundles.chain(plugins).collect()
}

/// The recommended bundles that the global lockfile does not record. A bundle
/// is recorded when the lockfile has one of that name from the same source,
/// whatever its ref. An invalid entry (see [`invalid_entries`]) is skipped.
pub fn missing_bundles(rec: &Recommend, global_lock: Option<&Lockfile>) -> Vec<Missing> {
    rec.bundles
        .iter()
        .filter(|b| bundle_is_valid(b))
        .filter(|b| {
            !global_lock.is_some_and(|lock| {
                lock.bundles
                    .iter()
                    .any(|l| l.name == b.bundle && same_source(&b.source, &l.source))
            })
        })
        .map(|b| Missing {
            id: format!("bundle:{}#{}", b.source, b.bundle),
            label: format!("bundle {} from {}", b.bundle, b.source),
            command: format!(
                "upskill add {} {} --global",
                shell_quote(&b.source),
                shell_quote(&b.bundle)
            ),
        })
        .collect()
}

/// True when `manifest_source` (any form that `upskill add` accepts) and
/// `lock_label` (a lockfile source label) name the same source. The ref is not
/// compared; GitHub owner and name are compared without case and without a
/// trailing `.git`.
pub fn same_source(manifest_source: &str, lock_label: &str) -> bool {
    let (Ok(a), Ok(b)) = (
        parse_install_source(manifest_source),
        parse_install_source_label(lock_label),
    ) else {
        return false;
    };
    match (a, b) {
        (InstallSource::Github(a), InstallSource::Github(b)) => {
            let bare = |name: &str| name.strip_suffix(".git").unwrap_or(name).to_lowercase();
            a.owner.eq_ignore_ascii_case(&b.owner)
                && bare(&a.name) == bare(&b.name)
                && a.subfolder == b.subfolder
        }
        (InstallSource::Git(a), InstallSource::Git(b)) => {
            a.url == b.url && a.subfolder == b.subfolder
        }
        (InstallSource::LocalPath(a), InstallSource::LocalPath(b)) => a == b,
        _ => false,
    }
}

/// The (client, plugin) pairs that the recommendation applies to. An entry
/// with `clients` applies to those. An entry without applies to the Claude Code
/// and Copilot CLI members of `config_clients`, or to both when
/// `config_clients` is empty. An invalid entry (see [`invalid_entries`]) has no
/// target.
pub fn plugin_targets<'a>(
    rec: &'a Recommend,
    config_clients: &[SelectedClient],
) -> Vec<(PluginClient, &'a RecommendedPlugin)> {
    let mut targets = Vec::new();
    for plugin in rec.plugins.iter().filter(|p| plugin_is_valid(p)) {
        for client in [PluginClient::Claude, PluginClient::Copilot] {
            let applies = match &plugin.clients {
                Some(list) => list.contains(&client),
                None => {
                    let selected = match client {
                        PluginClient::Claude => SelectedClient::Claude,
                        PluginClient::Copilot => SelectedClient::Copilot,
                    };
                    config_clients.is_empty() || config_clients.contains(&selected)
                }
            };
            if applies {
                targets.push((client, plugin));
            }
        }
    }
    targets
}

/// The targets whose plugin is not installed. `present` returns `Some(true)`
/// or `Some(false)`, or `None` when the CLI is absent, failed or timed out;
/// such an entry is not reported.
pub fn missing_plugins(
    targets: &[(PluginClient, &RecommendedPlugin)],
    mut present: impl FnMut(PluginClient, &str) -> Option<bool>,
) -> Vec<Missing> {
    targets
        .iter()
        .filter(|(client, plugin)| present(*client, &plugin.name) == Some(false))
        .map(|(client, plugin)| plugin_missing(*client, plugin))
        .collect()
}

/// The notice cache id of a recommended plugin for a client.
pub fn plugin_id(client: PluginClient, plugin: &RecommendedPlugin) -> String {
    let key = match client {
        PluginClient::Claude => "claude",
        PluginClient::Copilot => "copilot",
    };
    format!("plugin:{key}:{}", plugin.name)
}

fn plugin_missing(client: PluginClient, plugin: &RecommendedPlugin) -> Missing {
    let (cli, display, scope) = match client {
        PluginClient::Claude => ("claude", "Claude Code", " --scope user"),
        PluginClient::Copilot => ("copilot", "Copilot CLI", ""),
    };
    Missing {
        id: plugin_id(client, plugin),
        label: format!("plugin {} for {display}", plugin.name),
        command: format!(
            "{cli} plugin marketplace add {} && {cli} plugin install {}{scope}",
            shell_quote(&plugin.marketplace),
            shell_quote(&plugin.name)
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bundle_rec() -> Recommend {
        Recommend {
            bundles: vec![RecommendedBundle {
                source: "driftsys/metapowers".into(),
                bundle: "delegation-policies".into(),
            }],
            plugins: vec![],
        }
    }

    fn plugin(clients: Option<Vec<PluginClient>>) -> RecommendedPlugin {
        RecommendedPlugin {
            name: "upskill@metapowers".into(),
            marketplace: "driftsys/metapowers".into(),
            clients,
        }
    }

    fn plugin_rec(clients: Option<Vec<PluginClient>>) -> Recommend {
        Recommend {
            bundles: vec![],
            plugins: vec![plugin(clients)],
        }
    }

    fn clients_of(targets: &[(PluginClient, &RecommendedPlugin)]) -> Vec<PluginClient> {
        targets.iter().map(|(c, _)| *c).collect()
    }

    #[test]
    fn bundle_missing_without_lockfile() {
        let missing = missing_bundles(&bundle_rec(), None);
        assert_eq!(
            missing,
            vec![Missing {
                id: "bundle:driftsys/metapowers#delegation-policies".into(),
                label: "bundle delegation-policies from driftsys/metapowers".into(),
                command: "upskill add driftsys/metapowers delegation-policies --global".into(),
            }]
        );
    }

    #[test]
    fn bundle_satisfied_by_recorded_bundle_any_ref() {
        let lock: Lockfile = serde_json::from_str(
            r#"{"schema":3,"items":[],"bundles":[{"name":"delegation-policies","source":"github:driftsys/metapowers@v1.2","ref":"v1.2"}]}"#,
        )
        .unwrap();
        assert!(missing_bundles(&bundle_rec(), Some(&lock)).is_empty());
    }

    #[test]
    fn bundle_of_another_source_is_missing() {
        let lock: Lockfile = serde_json::from_str(
            r#"{"schema":3,"items":[],"bundles":[{"name":"delegation-policies","source":"github:driftsys/other"}]}"#,
        )
        .unwrap();
        assert_eq!(missing_bundles(&bundle_rec(), Some(&lock)).len(), 1);
    }

    #[test]
    fn bundle_of_another_name_from_the_same_source_is_missing() {
        let lock: Lockfile = serde_json::from_str(
            r#"{"schema":3,"items":[],"bundles":[{"name":"baseline","source":"github:driftsys/metapowers"}]}"#,
        )
        .unwrap();
        assert_eq!(missing_bundles(&bundle_rec(), Some(&lock)).len(), 1);
    }

    fn bundle_with(source: &str, bundle: &str) -> Recommend {
        Recommend {
            bundles: vec![RecommendedBundle {
                source: source.into(),
                bundle: bundle.into(),
            }],
            plugins: vec![],
        }
    }

    #[test]
    fn bundle_command_quotes_a_value_with_a_space() {
        let missing = missing_bundles(&bundle_with("./my registry", "my bundle"), None);
        assert_eq!(
            missing[0].command,
            "upskill add './my registry' 'my bundle' --global"
        );
    }

    #[test]
    fn plugin_command_quotes_a_value_with_a_space() {
        let rec = Recommend {
            bundles: vec![],
            plugins: vec![RecommendedPlugin {
                name: "my plugin@m".into(),
                marketplace: "./my market".into(),
                clients: Some(vec![PluginClient::Claude]),
            }],
        };
        let targets = plugin_targets(&rec, &[]);
        let missing = missing_plugins(&targets, |_, _| Some(false));
        assert_eq!(
            missing[0].command,
            "claude plugin marketplace add './my market' && claude plugin install 'my plugin@m' --scope user"
        );
    }

    #[test]
    fn commands_quote_an_embedded_single_quote() {
        let missing = missing_bundles(&bundle_with("o'brien/x", "it's"), None);
        assert_eq!(
            missing[0].command,
            "upskill add 'o'\\''brien/x' 'it'\\''s' --global"
        );
        let rec = Recommend {
            bundles: vec![],
            plugins: vec![RecommendedPlugin {
                name: "it's@m".into(),
                marketplace: "o'b/m".into(),
                clients: Some(vec![PluginClient::Claude]),
            }],
        };
        let targets = plugin_targets(&rec, &[]);
        let missing = missing_plugins(&targets, |_, _| Some(false));
        assert_eq!(
            missing[0].command,
            "claude plugin marketplace add 'o'\\''b/m' && claude plugin install 'it'\\''s@m' --scope user"
        );
    }

    #[test]
    fn an_entry_with_a_control_character_is_invalid_and_skipped() {
        for bad in ["a\nb", "a\rb", "a\tb", "a\u{1b}b", "a\u{7f}b"] {
            let rec = Recommend {
                bundles: vec![
                    RecommendedBundle {
                        source: "ok/ok".into(),
                        bundle: "fine".into(),
                    },
                    RecommendedBundle {
                        source: bad.into(),
                        bundle: "x".into(),
                    },
                    RecommendedBundle {
                        source: "ok/ok".into(),
                        bundle: bad.into(),
                    },
                ],
                plugins: vec![
                    RecommendedPlugin {
                        name: bad.into(),
                        marketplace: "o/m".into(),
                        clients: None,
                    },
                    RecommendedPlugin {
                        name: "p@m".into(),
                        marketplace: bad.into(),
                        clients: None,
                    },
                    RecommendedPlugin {
                        name: "p@m".into(),
                        marketplace: "o/m".into(),
                        clients: None,
                    },
                ],
            };
            assert_eq!(
                invalid_entries(&rec),
                [
                    "recommend.bundles[1]",
                    "recommend.bundles[2]",
                    "recommend.plugins[0]",
                    "recommend.plugins[1]"
                ],
                "{bad:?}"
            );
            let missing = missing_bundles(&rec, None);
            assert_eq!(missing.len(), 1, "{bad:?}");
            assert_eq!(missing[0].id, "bundle:ok/ok#fine");
            let targets = plugin_targets(&rec, &[SelectedClient::Claude]);
            assert_eq!(targets.len(), 1, "{bad:?}");
            assert_eq!(targets[0].1.marketplace, "o/m");
        }
    }

    #[test]
    fn same_source_forms() {
        assert!(same_source(
            "driftsys/metapowers",
            "github:driftsys/metapowers@v1"
        ));
        assert!(same_source(
            "https://github.com/Driftsys/metapowers.git",
            "github:driftsys/metapowers"
        ));
        assert!(same_source(
            "https://git.example.com/a/b",
            "https://git.example.com/a/b@main"
        ));
        assert!(!same_source("driftsys/metapowers", "github:driftsys/other"));
        assert!(!same_source(
            "https://git.example.com/a/b",
            "https://git.example.com/a/c@main"
        ));
        assert!(!same_source(
            "driftsys/metapowers:sub",
            "github:driftsys/metapowers"
        ));
    }

    #[test]
    fn plugin_targets_default_to_config_clients() {
        let rec = plugin_rec(None);
        assert_eq!(
            clients_of(&plugin_targets(&rec, &[SelectedClient::Claude])),
            vec![PluginClient::Claude]
        );
        assert_eq!(
            clients_of(&plugin_targets(&rec, &[])),
            vec![PluginClient::Claude, PluginClient::Copilot]
        );
        assert!(
            plugin_targets(&rec, &[SelectedClient::VsCode, SelectedClient::OpenCode]).is_empty()
        );
    }

    #[test]
    fn plugin_targets_of_an_empty_client_list_are_empty() {
        let rec = plugin_rec(Some(Vec::new()));
        assert!(plugin_targets(&rec, &[]).is_empty());
        assert!(plugin_targets(&rec, &[SelectedClient::Claude]).is_empty());
    }

    #[test]
    fn plugin_targets_of_no_client_list_follow_the_selected_clients() {
        let rec = plugin_rec(None);
        assert_eq!(
            clients_of(&plugin_targets(&rec, &[SelectedClient::Copilot])),
            vec![PluginClient::Copilot]
        );
    }

    #[test]
    fn plugin_targets_use_entry_clients() {
        let rec = plugin_rec(Some(vec![PluginClient::Claude]));
        assert_eq!(
            clients_of(&plugin_targets(&rec, &[SelectedClient::Copilot])),
            vec![PluginClient::Claude]
        );
    }

    #[test]
    fn missing_plugins_commands() {
        let rec = plugin_rec(None);
        let targets = plugin_targets(&rec, &[]);
        let missing = missing_plugins(&targets, |_, _| Some(false));
        assert_eq!(missing.len(), 2);
        assert_eq!(missing[0].id, "plugin:claude:upskill@metapowers");
        assert_eq!(
            missing[0].label,
            "plugin upskill@metapowers for Claude Code"
        );
        assert_eq!(
            missing[0].command,
            "claude plugin marketplace add driftsys/metapowers && claude plugin install upskill@metapowers --scope user"
        );
        assert_eq!(missing[1].id, "plugin:copilot:upskill@metapowers");
        assert_eq!(
            missing[1].label,
            "plugin upskill@metapowers for Copilot CLI"
        );
        assert_eq!(
            missing[1].command,
            "copilot plugin marketplace add driftsys/metapowers && copilot plugin install upskill@metapowers"
        );
        assert!(missing_plugins(&targets, |_, _| None).is_empty());
        assert!(missing_plugins(&targets, |_, _| Some(true)).is_empty());
    }
}
