//! The project manifest `upskill.toml`, at the project root.
//!
//! This version holds the two project settings that `.upskill/config.yaml`
//! held (`clients`, `registries`) and the `[recommend]` table, which a later
//! change fills. An unknown key is ignored, so that an older upskill can read
//! a manifest that uses keys added later (ADR-0048).

use std::path::Path;

use anyhow::{Context, Result};
use serde::Deserialize;

use crate::config::RegistryEntry;
use crate::select::SelectedClient;

/// File name of the project manifest.
pub const MANIFEST_FILE_NAME: &str = "upskill.toml";

/// The parsed project manifest.
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct Manifest {
    pub clients: Vec<SelectedClient>,
    pub registries: Vec<RegistryEntry>,
    pub recommend: Recommend,
}

/// The `[recommend]` table: bundles and client plugins that the project
/// recommends to each person who works in it.
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct Recommend {
    pub bundles: Vec<RecommendedBundle>,
    pub plugins: Vec<RecommendedPlugin>,
}

/// One `[[recommend.bundles]]` entry: a bundle in a source, installed in the
/// global scope.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct RecommendedBundle {
    /// Any source form that `upskill add` accepts, without `@ref`.
    pub source: String,
    /// A bundle name in that source.
    pub bundle: String,
}

/// One `[[recommend.plugins]]` entry: a client plugin.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct RecommendedPlugin {
    /// The plugin in the form `<plugin>@<marketplace-name>`.
    pub name: String,
    /// The source passed to `<cli> plugin marketplace add`.
    pub marketplace: String,
    /// The clients that the entry applies to. `None`: the clients that the
    /// merged config selects, limited to Claude Code and Copilot CLI.
    #[serde(default)]
    pub clients: Option<Vec<PluginClient>>,
}

/// A client that has plugins and can be named in a recommendation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PluginClient {
    Claude,
    Copilot,
}

/// Parse the text of an `upskill.toml`. Empty input yields the default.
pub fn parse_manifest(text: &str) -> Result<Manifest> {
    Ok(toml::from_str(text)?)
}

/// Load `<project_root>/upskill.toml`. `Ok(None)` when the file is absent; the
/// error of any other failure names the file.
pub fn load_manifest(project_root: &Path) -> Result<Option<Manifest>> {
    let path = project_root.join(MANIFEST_FILE_NAME);
    let text = match std::fs::read_to_string(&path) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e).with_context(|| format!("failed to read {}", path.display())),
    };
    parse_manifest(&text)
        .with_context(|| format!("failed to parse {}", path.display()))
        .map(Some)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_clients_and_registries() {
        let m = parse_manifest(
            "clients = [\"claude\", \"copilot\"]\n\n[[registries]]\nname = \"team\"\nsource = \"https://git.example.com/team/skills\"\n",
        )
        .unwrap();
        assert_eq!(
            m.clients,
            vec![SelectedClient::Claude, SelectedClient::Copilot]
        );
        assert_eq!(m.registries.len(), 1);
        assert_eq!(m.registries[0].name, "team");
        assert_eq!(
            m.registries[0].source,
            "https://git.example.com/team/skills"
        );
    }

    #[test]
    fn ignores_unknown_keys() {
        let text =
            "future = 1\n\n[[recommend.bundles]]\nsource = \"a/b\"\nbundle = \"x\"\nref = \"v1\"\n";
        assert!(parse_manifest(text).is_ok());
    }

    #[test]
    fn parses_recommendations() {
        let m = parse_manifest(
            r#"
[[recommend.bundles]]
source = "driftsys/metapowers"
bundle = "delegation-policies"

[[recommend.plugins]]
name = "upskill@metapowers"
marketplace = "driftsys/metapowers"

[[recommend.plugins]]
name = "some-plugin@claude-only-marketplace"
marketplace = "org/claude-only-marketplace"
clients = ["claude"]
"#,
        )
        .unwrap();
        assert_eq!(
            m.recommend.bundles,
            vec![RecommendedBundle {
                source: "driftsys/metapowers".into(),
                bundle: "delegation-policies".into()
            }]
        );
        assert_eq!(m.recommend.plugins.len(), 2);
        assert_eq!(m.recommend.plugins[0].name, "upskill@metapowers");
        assert_eq!(m.recommend.plugins[0].clients, None);
        assert_eq!(
            m.recommend.plugins[1].clients,
            Some(vec![PluginClient::Claude])
        );
    }

    #[test]
    fn rejects_unknown_plugin_client() {
        let text = "[[recommend.plugins]]\nname = \"a@b\"\nmarketplace = \"o/b\"\nclients = [\"opencode\"]\n";
        assert!(parse_manifest(text).is_err());
    }

    #[test]
    fn rejects_wrong_type() {
        assert!(parse_manifest("clients = \"claude\"\n").is_err());
    }

    #[test]
    fn rejects_syntax_error() {
        assert!(parse_manifest("clients = [").is_err());
    }

    #[test]
    fn load_manifest_is_none_when_absent() {
        let dir = tempfile::tempdir().unwrap();
        assert!(load_manifest(dir.path()).unwrap().is_none());
    }

    #[test]
    fn load_manifest_error_names_the_file() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join(MANIFEST_FILE_NAME), "clients = [").unwrap();
        let err = format!("{:#}", load_manifest(dir.path()).unwrap_err());
        assert!(err.contains("upskill.toml"), "{err}");
    }
}
