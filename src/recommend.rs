//! Recommended bundles and plugins of the project manifest: which of them are
//! missing on this machine, and the command that adds each.
//!
//! The functions here start no process and print nothing. The caller supplies
//! the result of each plugin presence check, so that the checks can run under
//! a deadline and be cached.

use crate::lockfile::Lockfile;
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

/// The recommended bundles that the global lockfile does not record. A bundle
/// is recorded when the lockfile has one of that name from the same source,
/// whatever its ref.
pub fn missing_bundles(rec: &Recommend, global_lock: Option<&Lockfile>) -> Vec<Missing> {
    rec.bundles
        .iter()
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
            command: format!("upskill add {} {} --global", b.source, b.bundle),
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
/// `config_clients` is empty.
pub fn plugin_targets<'a>(
    rec: &'a Recommend,
    config_clients: &[SelectedClient],
) -> Vec<(PluginClient, &'a RecommendedPlugin)> {
    let mut targets = Vec::new();
    for plugin in &rec.plugins {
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

fn plugin_missing(client: PluginClient, plugin: &RecommendedPlugin) -> Missing {
    let (key, cli, display, scope) = match client {
        PluginClient::Claude => ("claude", "claude", "Claude Code", " --scope user"),
        PluginClient::Copilot => ("copilot", "copilot", "Copilot CLI", ""),
    };
    Missing {
        id: format!("plugin:{key}:{}", plugin.name),
        label: format!("plugin {} for {display}", plugin.name),
        command: format!(
            "{cli} plugin marketplace add {} && {cli} plugin install {}{scope}",
            plugin.marketplace, plugin.name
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
