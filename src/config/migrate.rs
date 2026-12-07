//! Migration of the retired YAML config files to TOML (ADR-0048).
//!
//! `.upskill/config.yaml` becomes `upskill.toml` and
//! `~/.config/upskill/config.yaml` becomes `~/.config/upskill/config.toml`.
//! This file is the only code that reads the old format. It is meant to be
//! deleted in one step, with its calls in `main.rs`, in a later release.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result};

use super::{Config, GLOBAL_CONFIG_PATH};
use crate::manifest::MANIFEST_FILE_NAME;

const PROJECT_YAML_PATH: &str = ".upskill/config.yaml";
const GLOBAL_YAML_PATH: &str = ".config/upskill/config.yaml";

/// The result of looking at one old config file.
#[derive(Debug, PartialEq, Eq)]
pub enum Migration {
    /// The old file was converted to `to` and deleted.
    Migrated { from: PathBuf, to: PathBuf },
    /// A dry run: the old file would be converted to `to`. Nothing was changed.
    WouldMigrate { from: PathBuf, to: PathBuf },
    /// Both files exist. Nothing was changed.
    BothExist { old: PathBuf, new: PathBuf },
}

/// Convert each old YAML config file whose replacement does not exist. A file
/// that cannot be parsed is an error that names it; the file is kept. With
/// `dry_run`, nothing is written or deleted and the result holds
/// [`Migration::WouldMigrate`].
pub fn migrate_yaml_configs(
    global_root: Option<&Path>,
    project_root: Option<&Path>,
    dry_run: bool,
) -> Result<Vec<Migration>> {
    let mut out = Vec::new();
    if let Some(root) = global_root {
        out.extend(migrate_one(
            root.join(GLOBAL_YAML_PATH),
            root.join(GLOBAL_CONFIG_PATH),
            dry_run,
        )?);
    }
    if let Some(root) = project_root {
        out.extend(migrate_one(
            root.join(PROJECT_YAML_PATH),
            root.join(MANIFEST_FILE_NAME),
            dry_run,
        )?);
    }
    Ok(out)
}

/// The old YAML config files that still exist, for `doctor`.
pub fn leftover_yaml_configs(
    global_root: Option<&Path>,
    project_root: Option<&Path>,
) -> Vec<PathBuf> {
    let candidates = [
        global_root.map(|r| r.join(GLOBAL_YAML_PATH)),
        project_root.map(|r| r.join(PROJECT_YAML_PATH)),
    ];
    candidates
        .into_iter()
        .flatten()
        .filter(|p| p.exists())
        .collect()
}

/// The configuration of the old YAML file `old`.
fn read_yaml(old: &Path) -> Result<Config> {
    let text = std::fs::read_to_string(old)
        .with_context(|| format!("failed to read {}", old.display()))?;
    if text.trim().is_empty() {
        return Ok(Config::default());
    }
    serde_yaml_ng::from_str(&text).with_context(|| format!("failed to parse {}", old.display()))
}

/// As [`super::load_config`], except that an old YAML file whose replacement
/// does not exist is read in its place. A dry run uses it to preview the
/// configuration that the migration would produce.
pub fn load_config_previewing(
    global_root: Option<&Path>,
    project_root: Option<&Path>,
) -> Result<Config> {
    let pending = |old: PathBuf, new: &Path| old.exists() && !new.exists();
    let global = match global_root {
        Some(root) => {
            let new = root.join(GLOBAL_CONFIG_PATH);
            if pending(root.join(GLOBAL_YAML_PATH), &new) {
                read_yaml(&root.join(GLOBAL_YAML_PATH))?
            } else {
                super::read_config_file(&new)?
            }
        }
        None => Config::default(),
    };
    let project = match project_root {
        Some(root) => {
            let new = root.join(MANIFEST_FILE_NAME);
            if pending(root.join(PROJECT_YAML_PATH), &new) {
                read_yaml(&root.join(PROJECT_YAML_PATH))?
            } else {
                super::project_layer(root)?
            }
        }
        None => Config::default(),
    };
    Ok(super::merge_configs(global, project))
}

/// The content of an old YAML file as it is written, with the `clients` values
/// as plain strings. Migration copies them unchanged, so a value that this
/// version does not know is not lost when the old file is deleted.
#[derive(Debug, Default, serde::Deserialize)]
#[serde(default)]
struct OldYaml {
    clients: Vec<String>,
    registries: Vec<super::RegistryEntry>,
}

fn read_yaml_raw(old: &Path) -> Result<OldYaml> {
    let text = std::fs::read_to_string(old)
        .with_context(|| format!("failed to read {}", old.display()))?;
    if text.trim().is_empty() {
        return Ok(OldYaml::default());
    }
    serde_yaml_ng::from_str(&text).with_context(|| format!("failed to parse {}", old.display()))
}

fn migrate_one(old: PathBuf, new: PathBuf, dry_run: bool) -> Result<Option<Migration>> {
    if !old.exists() {
        return Ok(None);
    }
    if new.exists() {
        return Ok(Some(Migration::BothExist { old, new }));
    }
    let config = read_yaml_raw(&old)?;
    if dry_run {
        return Ok(Some(Migration::WouldMigrate { from: old, to: new }));
    }
    if let Some(parent) = new.parent() {
        std::fs::create_dir_all(parent)
            .with_context(|| format!("failed to create {}", parent.display()))?;
    }
    std::fs::write(&new, to_toml(&config))
        .with_context(|| format!("failed to write {}", new.display()))?;
    std::fs::remove_file(&old).with_context(|| format!("failed to remove {}", old.display()))?;
    // `remove_dir` removes the directory only when it is empty.
    if let Some(parent) = old.parent() {
        let _ = std::fs::remove_dir(parent);
    }
    Ok(Some(Migration::Migrated { from: old, to: new }))
}

fn to_toml(config: &OldYaml) -> String {
    let mut table = toml::Table::new();
    if !config.clients.is_empty() {
        let names = config
            .clients
            .iter()
            .map(|c| toml::Value::String(c.clone()))
            .collect();
        table.insert("clients".into(), toml::Value::Array(names));
    }
    if !config.registries.is_empty() {
        let entries = config
            .registries
            .iter()
            .map(|r| {
                let mut t = toml::Table::new();
                t.insert("name".into(), toml::Value::String(r.name.clone()));
                t.insert("source".into(), toml::Value::String(r.source.clone()));
                toml::Value::Table(t)
            })
            .collect();
        table.insert("registries".into(), toml::Value::Array(entries));
    }
    toml::to_string(&table).expect("a table of strings serialises")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn migrates_project_yaml_to_manifest() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        std::fs::create_dir_all(root.join(".upskill")).unwrap();
        std::fs::write(
            root.join(PROJECT_YAML_PATH),
            "clients: [claude]\nregistries:\n  - name: team\n    source: t/t\n",
        )
        .unwrap();
        let done = migrate_yaml_configs(None, Some(root), false).unwrap();
        assert_eq!(done.len(), 1);
        assert!(!root.join(PROJECT_YAML_PATH).exists());
        let m = crate::manifest::load_manifest(root).unwrap().unwrap();
        assert_eq!(m.clients, vec![crate::select::SelectedClient::Claude]);
        assert_eq!(m.registries[0].name, "team");
        assert_eq!(m.registries[0].source, "t/t");
    }

    #[test]
    fn migration_keeps_unknown_clients_in_the_toml_file() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        std::fs::create_dir_all(root.join(".upskill")).unwrap();
        std::fs::write(root.join(PROJECT_YAML_PATH), "clients: [claude, codex]\n").unwrap();
        migrate_yaml_configs(None, Some(root), false).unwrap();
        assert!(!root.join(PROJECT_YAML_PATH).exists());
        let text = std::fs::read_to_string(root.join(MANIFEST_FILE_NAME)).unwrap();
        let table: toml::Table = text.parse().unwrap();
        let clients: Vec<&str> = table["clients"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_str().unwrap())
            .collect();
        assert_eq!(clients, vec!["claude", "codex"]);
    }

    #[test]
    fn keeps_both_files_when_the_replacement_exists() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        std::fs::create_dir_all(root.join(".upskill")).unwrap();
        std::fs::write(root.join(PROJECT_YAML_PATH), "clients: [claude]\n").unwrap();
        std::fs::write(root.join(MANIFEST_FILE_NAME), "").unwrap();
        let done = migrate_yaml_configs(None, Some(root), false).unwrap();
        assert!(matches!(done[0], Migration::BothExist { .. }));
        assert!(root.join(PROJECT_YAML_PATH).exists());
    }

    #[test]
    fn malformed_yaml_is_an_error_naming_the_file_and_keeps_it() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        std::fs::create_dir_all(root.join(".upskill")).unwrap();
        std::fs::write(root.join(PROJECT_YAML_PATH), "clients: [").unwrap();
        let err = format!(
            "{:#}",
            migrate_yaml_configs(None, Some(root), false).unwrap_err()
        );
        assert!(err.contains("config.yaml"), "{err}");
        assert!(root.join(PROJECT_YAML_PATH).exists());
    }

    #[test]
    fn leftover_lists_existing_old_files() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        assert!(leftover_yaml_configs(Some(root), Some(root)).is_empty());
        std::fs::create_dir_all(root.join(".upskill")).unwrap();
        std::fs::write(root.join(PROJECT_YAML_PATH), "").unwrap();
        assert_eq!(
            leftover_yaml_configs(Some(root), Some(root)),
            vec![root.join(PROJECT_YAML_PATH)]
        );
    }

    #[test]
    fn dry_run_changes_nothing_and_previews_the_old_settings() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        std::fs::create_dir_all(root.join(".upskill")).unwrap();
        std::fs::write(root.join(PROJECT_YAML_PATH), "clients: [claude]\n").unwrap();
        let done = migrate_yaml_configs(None, Some(root), true).unwrap();
        assert!(matches!(done[0], Migration::WouldMigrate { .. }));
        assert!(root.join(PROJECT_YAML_PATH).exists());
        assert!(!root.join(MANIFEST_FILE_NAME).exists());
        let cfg = load_config_previewing(None, Some(root)).unwrap();
        assert_eq!(cfg.clients, vec![crate::select::SelectedClient::Claude]);
    }
}
