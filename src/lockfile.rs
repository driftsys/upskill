//! Lockfile (`.upskill-lock.json`, `schema: 3`; `schema: 1` and `schema: 2`
//! are still read).
//!
//! Per [ADR-0003](../../docs/adr/0003-generation-pipeline.md). Records what
//! the pipeline installed into a consumer project so a future `update` /
//! `remove` / `doctor` can reason about state.
//!
//! Scope:
//! - Types + load/save/upsert for items and (placeholder) bundles. A new
//!   lockfile is written as `schema: 3`. A `schema: 2` lockfile has the same
//!   shape; `load` sets its schema to 3, so the next `save` writes
//!   `schema: 3`. Schema 3 adds no field to schema 2: the number changed
//!   because the top-level `excludes` list was added, and an upskill version
//!   that reads at most schema 2 would rewrite the file without that list.
//!   Such a version refuses a `schema: 3` file instead. A `schema: 1`
//!   lockfile is loaded as-is and `save` writes the schema it holds;
//!   [`Lockfile::needs_adoption`] reports it. The install step of `add`
//!   and `update`, and `remove`, convert it to `schema: 3` by adoption.
//! - Each item may carry `files` and `pending` lists of [`OwnedFile`]
//!   records. The install step of `add` and `update` fills `files` with
//!   every file it writes, and `remove` deletes only recorded files. Before
//!   its first write, the install step adds the planned files to `pending`
//!   for each item that it changes on disk (older `pending` records stay).
//!   After its last write, it sets `files` to the planned files (and the
//!   records of kept stale files) and clears `pending`.
//! - Wiring into [`crate::pipeline::install_with_lockfile`] so the lockfile
//!   is written before the first write of an install (with `pending`) and
//!   after its last write.
//! - Bundle entries are part of the schema but not yet populated (Phase 3
//!   bundle slice).

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

use crate::pipeline::{InstallReport, ItemKind};

/// On-disk filename.
pub const LOCKFILE_NAME: &str = ".upskill-lock.json";

/// The schema version of a newly created lockfile. `load` also accepts
/// `schema: 1` and `schema: 2`.
pub const CURRENT_SCHEMA: u32 = 3;

/// File kept beside the lockfile by the adoption step: a copy of the
/// `schema: 1` lockfile bytes before adoption.
pub const SCHEMA1_BACKUP_NAME: &str = ".upskill-lock.json.v1";

/// One file written for an item, recorded in the item's `files` or
/// `pending` list.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
pub struct OwnedFile {
    /// `claude` | `copilot` | `opencode`.
    pub client: String,
    /// Relative to the scope root, with `/` separators on every platform.
    pub path: String,
    /// Lowercase hex SHA-256 of the bytes written.
    pub sha256: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Lockfile {
    pub schema: u32,
    #[serde(default)]
    pub items: Vec<LockedItem>,
    #[serde(default)]
    pub bundles: Vec<LockedBundle>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub plugins: Vec<LockedPlugin>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub mcps: Vec<LockedMcp>,
    /// Item names that `add --exclude` left out of this scope. Sorted,
    /// without duplicates, and omitted from the file when empty.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub excludes: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
pub struct LockedItem {
    /// `rule` | `skill` | `agent`.
    pub kind: ItemKind,
    pub name: String,
    /// Canonical source label (see [`crate::source::InstallSource`]'s
    /// `Display` impl).
    pub source: String,
    /// Resolved git ref when the source pinned one (branch, tag, SHA).
    /// Absent for local-path sources or unpinned remotes.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[serde(rename = "ref")]
    pub git_ref: Option<String>,
    /// Commit that the source resolved to when the item was installed or last
    /// updated. Absent for a local path source and for an item installed
    /// before this field existed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub commit: Option<String>,
    /// SHA-256 of the SSOT item directory at install time. Used by future
    /// `update` / `doctor` for drift detection.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hash: Option<String>,
    /// Original item name in the source registry. Only present when the
    /// consumer installed with `--as <alias>` so `name` differs from the
    /// SSOT name. Used by `update` to locate the correct source file.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source_name: Option<String>,
    /// Recorded `"kind:name"` links to items that pulled this one in as a
    /// dependency. Links can refer to items that are no longer installed.
    /// Drives `doctor`'s orphaned-dependency check for entries without
    /// `direct`. These links never trigger auto-removal (#196).
    /// Each `add`, each source that `update` applies, and each
    /// source without changes that `update` does not apply (not in a dry
    /// run, not stopped) refreshes the field of every entry: a requirer
    /// whose `requires` the run resolved is kept only where the run's
    /// closure records it, and every other requirer is kept, also when it
    /// is not installed (#504; `prepared::refresh_required_by`). Sorted,
    /// without duplicates.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub required_by: Vec<String>,
    /// Source folder this item was discovered in — the co-location
    /// grouping key (§2.1). `remove <name>` removes every item sharing the
    /// same `(source, group)` so a co-located unit travels as one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group: Option<String>,
    /// True when `add` installed this item because the user named it, or
    /// through an install of a whole directory source without names. False
    /// (and omitted from JSON) for an item that was installed only as a bundle
    /// member or as a `requires` dependency, and for an entry written before
    /// this field existed. `add` sets it, a later `add` that names the item
    /// sets it, and only `remove` clears it; `update` keeps the recorded
    /// value. `update` keeps a member of a bundle that left its source only
    /// when the source still holds the member and, in addition, this field is
    /// true, another recorded bundle lists it, or an installed item requires
    /// it (issue #649). `update` also keeps an item
    /// with this field true when a dependency bundle that lists it is
    /// dropped, as long as its source still holds the item.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub direct: bool,
    /// Effective generation clients this item's output was written for
    /// (`claude` | `copilot` | `opencode`) — the intersection of author
    /// `audience:` and the consumer selection (ADR-0012). Empty means "all
    /// clients", so lockfiles written before this field and unrestricted
    /// installs both read as "check every client" in `doctor`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub clients: Vec<String>,
    /// Files written for this item. Omitted from JSON when empty. Filled
    /// by `add` and `update`, and by the adoption of a `schema: 1` lockfile.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub files: Vec<OwnedFile>,
    /// Files of an operation on this item that has not completed. Omitted
    /// from JSON when empty. `add` and `update` add the planned files to it
    /// before their first write, only for an item that the run changes on
    /// disk; older records stay. Cleared when the item is promoted: `files`
    /// then holds the planned records, and older hashes are dropped.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pending: Vec<OwnedFile>,
}

/// Bundle entry recorded when an install resolves a `.bundle.yaml` file
/// (the entry bundle and every transitive `requires`). The lockfile's
/// per-item `items` array still carries each rule/skill/agent
/// independently — this entry is metadata that pairs each bundle name
/// to the items it resolved to.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
pub struct LockedBundle {
    pub name: String,
    pub source: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[serde(rename = "ref")]
    pub git_ref: Option<String>,
    /// Item names declared by THIS bundle (not the transitive closure).
    /// Resolution flattens the closure into `items`; the per-bundle
    /// breakdown lives here so a future `remove <bundle>` can subtract
    /// only that bundle's contribution.
    #[serde(default)]
    pub items: Vec<String>,
    /// The kinds that `add --kind` restricted this bundle to. Empty: every kind.
    /// `update` keeps them when the record names the same source.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub kinds: Vec<ItemKind>,
    /// The clients that the install selected (`--claude`, `--copilot`,
    /// `--vscode`, `--opencode` or the `clients:` configuration), to which
    /// the plugin step limits the plugins of this bundle (#743). Empty: every
    /// client. A bare `update` keeps them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub clients: Vec<String>,
    /// The bundles whose `requires` reached this bundle, as `bundle:<name>`.
    /// Empty: the user installed this bundle directly (a root bundle), or the
    /// lockfile predates the field. `update` resolves only root bundles and
    /// reaches the others through `requires` (#648). Sorted.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub required_by: Vec<String>,
}

impl LockedBundle {
    /// A root bundle's recorded kind restriction can rule out membership.
    /// For a dependency bundle, `kinds` describes the last install and
    /// other roots may have installed more kinds.
    pub(crate) fn may_list(&self, kind: ItemKind, name: &str) -> bool {
        (!self.required_by.is_empty() || self.kinds.is_empty() || self.kinds.contains(&kind))
            && self.items.iter().any(|member| member == name)
    }
}

/// Plugin entry recorded when a bundle's `plugins:` map is installed via
/// client CLI shellout (ADR-0008). One entry per (plugin-name, client)
/// pair so `remove`/`update`/`doctor` can invoke the inverse CLI command.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
pub struct LockedPlugin {
    /// Upskill-level plugin name (key in the bundle's `plugins:` map).
    pub name: String,
    /// Client identifier: `"claude"`, `"vscode"`, or `"opencode"`.
    pub client: String,
    /// Client-specific identifier used for uninstall:
    /// - claude: `"<plugin>@<source>"`
    /// - vscode: `"<extension-id>"`
    /// - opencode: `"<module>"`
    pub identifier: String,
    /// Install scope, `"project"` or `"user"`. It selects the Claude Code scope.
    /// opencode config writes use the lockfile scope and CLI-installed opencode
    /// modules use the global config.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub scope: Option<String>,
    /// Bundle that declared this plugin.
    pub bundle: String,
    /// Install outcome recorded at `upskill add` time.
    /// `installed` — CLI shellout succeeded.
    /// `skipped`   — CLI was not on PATH, or opencode was below version 2
    ///               or gave no version (warn-skip); doctor surfaces these.
    /// Defaults to `installed` for backward-compatible lockfiles without
    /// this field (pre-v0.6.x entries were always successful installs).
    #[serde(default)]
    pub status: PluginInstallStatus,
    /// True when upskill installed the plugin by a write of `identifier` to
    /// the `plugins` array of the `opencode.json` of the scope (an opencode
    /// `plugin_uri` descriptor). `doctor` and the repair of `update` then
    /// check that file only and run no opencode command. Omitted when false,
    /// for every other install form; a lockfile without it reads as false.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub config_write: bool,
}

/// Install status of a plugin entry in the lockfile (ADR-0008 / issue #151).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord, Default)]
#[serde(rename_all = "lowercase")]
pub enum PluginInstallStatus {
    /// Plugin was successfully installed via the client CLI.
    #[default]
    Installed,
    /// Plugin was not installed because the client CLI was not on PATH, or
    /// opencode was below version 2 or gave no version, at install time
    /// (warn-skip outcome).  `upskill doctor` surfaces these
    /// so the user can install the CLI and re-run `upskill update --yes`.
    Skipped,
    /// Plugin has manual installation instructions — user must follow a URL.
    Instructions,
}

/// MCP server entry recorded when a bundle's `mcps:` map is configured
/// into a client (ADR-0010). One entry per (mcp-name, client) pair so
/// `remove`/`doctor` can invoke the inverse CLI command.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
pub struct LockedMcp {
    /// Upskill-level MCP name (key in the bundle's `mcps:` map).
    pub name: String,
    /// Client identifier: `"claude"`, `"opencode"`, etc.
    pub client: String,
    /// Install scope, `"project"` or `"user"`, as recorded. Nothing reads it:
    /// the scope of the lockfile that holds the entry selects the Claude Code
    /// scope and the opencode config file.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub scope: Option<String>,
    /// Bundle that declared this MCP server.
    pub bundle: String,
    /// Configuration outcome recorded at `upskill add` time.
    #[serde(default)]
    pub status: McpInstallStatus,
}

/// Configuration status of an MCP entry in the lockfile (ADR-0010).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord, Default)]
#[serde(rename_all = "lowercase")]
pub enum McpInstallStatus {
    /// Configured successfully (CLI shellout or config-write).
    #[default]
    Installed,
    /// Skipped — the client CLI was not on PATH and no config-write target
    /// applied (warn-skip outcome). `doctor` surfaces these.
    Skipped,
}

impl Default for Lockfile {
    fn default() -> Self {
        Self::new()
    }
}

impl LockedItem {
    /// True for a rule whose output was written for opencode. An empty
    /// `clients` list means all clients (ADR-0012).
    pub fn is_opencode_rule(&self) -> bool {
        self.kind == ItemKind::Rule
            && (self.clients.is_empty() || self.clients.iter().any(|c| c == "opencode"))
    }
}

impl Lockfile {
    /// An empty lockfile with schema [`CURRENT_SCHEMA`] (3).
    pub fn new() -> Self {
        Self {
            schema: CURRENT_SCHEMA,
            items: Vec::new(),
            bundles: Vec::new(),
            plugins: Vec::new(),
            mcps: Vec::new(),
            excludes: Vec::new(),
        }
    }

    /// Load `<project_root>/.upskill-lock.json`. Returns an empty lockfile
    /// with schema [`CURRENT_SCHEMA`] when the file does not exist. Accepts
    /// `schema` 1, 2 and 3. A `schema: 2` lockfile is returned with schema
    /// [`CURRENT_SCHEMA`], because its shape is the same; a `schema: 1`
    /// lockfile keeps schema 1 until adoption.
    ///
    /// Errors:
    /// - File exists but does not parse as a lockfile.
    /// - File parses but its `schema` is greater than the version this
    ///   implementation supports.
    /// - File parses but its `schema` is 0.
    pub fn load(project_root: &Path) -> Result<Self> {
        let path = lockfile_path(project_root);
        let raw = match std::fs::read_to_string(&path) {
            Ok(s) => s,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Self::new()),
            Err(e) => return Err(e).with_context(|| format!("read {}", path.display())),
        };

        let mut parsed: Self =
            serde_json::from_str(&raw).with_context(|| format!("parse {}", path.display()))?;

        if parsed.schema > CURRENT_SCHEMA {
            anyhow::bail!(
                "{}: schema {} is newer than this implementation supports \
                 (max {}); upgrade upskill",
                path.display(),
                parsed.schema,
                CURRENT_SCHEMA
            );
        }
        if parsed.schema == 0 {
            anyhow::bail!(
                "{}: unsupported schema {} (expected {})",
                path.display(),
                parsed.schema,
                CURRENT_SCHEMA
            );
        }
        if parsed.schema == 2 {
            parsed.schema = CURRENT_SCHEMA;
        }
        Ok(parsed)
    }

    /// True when the loaded lockfile has `schema: 1`.
    pub fn needs_adoption(&self) -> bool {
        self.schema == 1
    }

    /// Add or replace by `(kind, name)`. Items are kept sorted for
    /// deterministic on-disk output.
    pub fn upsert(&mut self, item: LockedItem) {
        self.items
            .retain(|existing| !(existing.kind == item.kind && existing.name == item.name));
        self.items.push(item);
        self.items.sort();
    }

    /// Remove by `(kind, name)`.
    pub fn remove(&mut self, kind: ItemKind, name: &str) {
        self.items
            .retain(|existing| !(existing.kind == kind && existing.name == name));
    }

    /// True when a dependency has recorded requirers and none of them is
    /// installed. Direct installs are independent of their requirers.
    pub fn is_orphaned_dependency(&self, entry: &LockedItem) -> bool {
        self.is_orphaned_dependency_except(entry, |_| false)
    }

    /// The same check with the requirers scheduled for removal ignored.
    pub(crate) fn is_orphaned_dependency_except(
        &self,
        entry: &LockedItem,
        removed: impl Fn(&str) -> bool,
    ) -> bool {
        !entry.direct
            && !entry.required_by.is_empty()
            && entry.required_by.iter().all(|requirer| {
                if removed(requirer) {
                    return true;
                }
                let Some((kind, name)) = requirer.split_once(':') else {
                    return true;
                };
                !kind
                    .parse::<ItemKind>()
                    .is_ok_and(|kind| self.items.iter().any(|i| i.kind == kind && i.name == name))
            })
    }

    /// Names of the rules whose output was written for opencode, by
    /// [`LockedItem::is_opencode_rule`].
    pub fn opencode_rule_names(&self) -> std::collections::BTreeSet<String> {
        self.items
            .iter()
            .filter(|i| i.is_opencode_rule())
            .map(|i| i.name.clone())
            .collect()
    }

    /// Names of the rules that are not written for opencode: an item of kind
    /// rule whose `clients` is not empty and does not list `opencode`.
    pub fn other_client_rule_names(&self) -> std::collections::BTreeSet<String> {
        self.items
            .iter()
            .filter(|i| i.kind == ItemKind::Rule && !i.is_opencode_rule())
            .map(|i| i.name.clone())
            .collect()
    }

    /// The root bundle records that `bundle` is reached from through the
    /// `required_by` chain, sorted by name. Empty when `bundle` is a root
    /// itself or when no requirer chain leads to a recorded root bundle.
    pub fn root_bundles_of(&self, bundle: &LockedBundle) -> Vec<&LockedBundle> {
        let mut roots: Vec<&LockedBundle> = Vec::new();
        let mut seen = std::collections::BTreeSet::new();
        let mut pending: Vec<&LockedBundle> = vec![bundle];
        while let Some(current) = pending.pop() {
            if !seen.insert(current.name.as_str()) {
                continue;
            }
            for requirer in &current.required_by {
                let Some(name) = requirer.strip_prefix("bundle:") else {
                    continue;
                };
                if let Some(record) = self.bundles.iter().find(|b| b.name == name) {
                    if record.required_by.is_empty() {
                        if !roots.iter().any(|r| r.name == record.name) {
                            roots.push(record);
                        }
                    } else {
                        pending.push(record);
                    }
                }
            }
        }
        roots.sort();
        roots
    }

    /// Add or replace a bundle entry by `name`. Bundles are kept sorted
    /// for deterministic on-disk output.
    pub fn upsert_bundle(&mut self, bundle: LockedBundle) {
        self.bundles.retain(|existing| existing.name != bundle.name);
        self.bundles.push(bundle);
        self.bundles.sort();
    }

    /// Add or replace a plugin entry by `(name, client)`. Plugins are
    /// kept sorted for deterministic on-disk output.
    pub fn upsert_plugin(&mut self, plugin: LockedPlugin) {
        self.plugins
            .retain(|existing| !(existing.name == plugin.name && existing.client == plugin.client));
        self.plugins.push(plugin);
        self.plugins.sort();
    }

    /// Remove all plugin entries matching `name` (across all clients).
    pub fn remove_plugins_by_name(&mut self, name: &str) {
        self.plugins.retain(|existing| existing.name != name);
    }

    /// Add or replace an MCP entry by `(name, client)`. Sorted for
    /// deterministic on-disk output.
    pub fn upsert_mcp(&mut self, mcp: LockedMcp) {
        self.mcps
            .retain(|existing| !(existing.name == mcp.name && existing.client == mcp.client));
        self.mcps.push(mcp);
        self.mcps.sort();
    }

    /// Remove all MCP entries matching `name` (across all clients).
    pub fn remove_mcps_by_name(&mut self, name: &str) {
        self.mcps.retain(|existing| existing.name != name);
    }

    /// Remove the MCP entries matching `name` whose bundle is `bundle`.
    /// Entries of other bundles are kept.
    pub fn remove_mcps_of_bundle(&mut self, name: &str, bundle: &str) {
        self.mcps
            .retain(|existing| !(existing.name == name && existing.bundle == bundle));
    }

    /// Update the excludes of the scope: the recorded names plus `added`,
    /// minus `requested`. The names are sorted and without duplicates.
    pub fn record_excludes(&mut self, added: &[String], requested: &[String]) {
        let mut names: std::collections::BTreeSet<String> = self.excludes.iter().cloned().collect();
        names.extend(added.iter().cloned());
        for name in requested {
            names.remove(name);
        }
        self.excludes = names.into_iter().collect();
    }

    /// Persist to `<project_root>/.upskill-lock.json`. Pretty-printed JSON
    /// with a trailing newline so editors don't fight us.
    pub fn save(&self, project_root: &Path) -> Result<()> {
        let path = lockfile_path(project_root);
        let mut json = serde_json::to_string_pretty(self).context("serialize lockfile")?;
        json.push('\n');
        if std::fs::read(&path).is_ok_and(|bytes| bytes.windows(2).any(|pair| pair == b"\r\n")) {
            json = json.replace('\n', "\r\n");
        }
        let tmp_path = path.with_extension("json.tmp");
        std::fs::write(&tmp_path, json).with_context(|| format!("write {}", tmp_path.display()))?;
        std::fs::rename(&tmp_path, &path)
            .with_context(|| format!("rename {} to {}", tmp_path.display(), path.display()))
    }
}

fn lockfile_path(project_root: &Path) -> PathBuf {
    project_root.join(LOCKFILE_NAME)
}

/// Where an item came from: the source label, its pinned ref, and the
/// commit that the fetch resolved.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceStamp {
    pub label: String,
    pub git_ref: Option<String>,
    pub commit: Option<String>,
}

/// Project an [`InstallReport`] into one [`LockedItem`] per unique `(kind,
/// name)` (the report has one entry per kind × name × client; the lockfile
/// records each item once).
///
/// `source_for` is a per-item lookup: it maps each `(kind, name)` to a
/// [`SourceStamp`], the `Display` form of the [`InstallSource`](crate::source::InstallSource) it came from,
/// that source's pinned ref and the commit that the fetch resolved. This lets
/// cross-source dependency-pulled items record their own source rather than
/// the entry source's. `hash` is looked up by the caller (the pipeline) per
/// item; threading these through here keeps the lockfile module free of
/// filesystem and source concerns.
pub fn items_from_report(
    report: &InstallReport,
    source_for: impl Fn(ItemKind, &str) -> SourceStamp,
    required_by: &std::collections::BTreeMap<(ItemKind, String), Vec<String>>,
    mut hash_for: impl FnMut(ItemKind, &str) -> Option<String>,
) -> Vec<LockedItem> {
    use std::collections::BTreeMap;
    // Collapse the per-client `report.items` into one `LockedItem` per
    // (kind, name), accumulating the set of generation clients written (in
    // first-seen / ALL_CLIENTS order) so `doctor` checks only what was
    // actually emitted under the consumer selection.
    let mut order: Vec<(ItemKind, String)> = Vec::new();
    let mut meta: BTreeMap<(ItemKind, String), (Option<String>, Vec<String>)> = BTreeMap::new();
    for entry in &report.items {
        let key = (entry.kind, entry.name.clone());
        let slot = meta.entry(key.clone()).or_insert_with(|| {
            order.push(key.clone());
            (entry.group.clone(), Vec::new())
        });
        let client_name = entry.client.name().to_string();
        if !slot.1.contains(&client_name) {
            slot.1.push(client_name);
        }
    }
    let mut out = Vec::new();
    for key in order {
        let (group, clients) = meta.remove(&key).expect("meta populated for every key");
        let (kind, name) = key;
        let SourceStamp {
            label: source,
            git_ref,
            commit,
        } = source_for(kind, &name);
        out.push(LockedItem {
            kind,
            name: name.clone(),
            source,
            git_ref,
            commit,
            hash: hash_for(kind, &name),
            source_name: None,
            required_by: required_by
                .get(&(kind, name.clone()))
                .cloned()
                .unwrap_or_default(),
            group,
            direct: false,
            clients,
            files: Vec::new(),
            pending: Vec::new(),
        });
    }
    out
}

#[cfg(test)]
mod tests {

    use super::*;
    use crate::generate::Client;
    use crate::pipeline::InstalledItem;
    use std::path::PathBuf;

    fn names(list: &[&str]) -> Vec<String> {
        list.iter().map(|n| (*n).to_string()).collect()
    }

    #[test]
    fn record_excludes_accumulates_sorts_and_deduplicates() {
        let mut lock = Lockfile::new();
        lock.record_excludes(&names(&["b", "a", "b"]), &[]);
        assert_eq!(lock.excludes, names(&["a", "b"]));
        lock.record_excludes(&names(&["c"]), &[]);
        assert_eq!(lock.excludes, names(&["a", "b", "c"]));
    }

    #[test]
    fn record_excludes_removes_the_requested_names() {
        let mut lock = Lockfile::new();
        lock.record_excludes(&names(&["a", "b"]), &[]);
        lock.record_excludes(&names(&["c"]), &names(&["a"]));
        assert_eq!(lock.excludes, names(&["b", "c"]));
        lock.record_excludes(&[], &names(&["b", "c"]));
        assert!(lock.excludes.is_empty());
    }

    #[test]
    fn a_lockfile_without_excludes_keeps_its_bytes() {
        for raw in [
            "{\n  \"schema\": 1,\n  \"items\": [],\n  \"bundles\": []\n}\n",
            "{\n  \"schema\": 3,\n  \"items\": [],\n  \"bundles\": []\n}\n",
        ] {
            let tmp = tempfile::tempdir().unwrap();
            std::fs::write(tmp.path().join(LOCKFILE_NAME), raw).unwrap();
            let lock = Lockfile::load(tmp.path()).unwrap();
            lock.save(tmp.path()).unwrap();
            let saved = std::fs::read_to_string(tmp.path().join(LOCKFILE_NAME)).unwrap();
            assert_eq!(saved, raw);
            assert!(!saved.contains("\"excludes\""));
        }
    }

    #[test]
    fn record_excludes_drops_a_name_that_is_both_added_and_requested() {
        let mut lock = Lockfile::new();
        lock.record_excludes(&names(&["a"]), &names(&["a"]));
        assert!(lock.excludes.is_empty());
    }

    #[test]
    fn bundle_kinds_default_to_empty_and_are_omitted_when_empty() {
        let bundle: super::LockedBundle = serde_json::from_value(serde_json::json!({
            "name": "bun", "source": "local:/source", "items": ["r"]
        }))
        .unwrap();
        assert!(bundle.kinds.is_empty());
        assert!(
            serde_json::to_value(&bundle)
                .unwrap()
                .get("kinds")
                .is_none()
        );
    }

    fn item(kind: ItemKind, name: &str) -> LockedItem {
        LockedItem {
            direct: false,
            kind,
            name: name.to_string(),
            source: "github:driftsys/skills".to_string(),
            git_ref: Some("v1.0.0".to_string()),
            commit: None,
            hash: Some("sha256:deadbeef".to_string()),
            source_name: None,
            required_by: vec![],
            group: None,
            clients: vec![],
            files: Vec::new(),
            pending: Vec::new(),
        }
    }

    fn with_clients(kind: ItemKind, name: &str, clients: &[&str]) -> LockedItem {
        LockedItem {
            clients: clients.iter().map(|c| (*c).to_string()).collect(),
            ..item(kind, name)
        }
    }

    #[test]
    fn direct_is_written_when_true_and_omitted_when_false() {
        let plain = serde_json::to_value(item(ItemKind::Skill, "s")).unwrap();
        assert!(plain.get("direct").is_none(), "{plain}");
        let direct = LockedItem {
            direct: true,
            ..item(ItemKind::Skill, "s")
        };
        let json = serde_json::to_value(&direct).unwrap();
        assert_eq!(json["direct"], true);
        let back: LockedItem = serde_json::from_value(json).unwrap();
        assert!(back.direct);
        let without: LockedItem = serde_json::from_value(plain).unwrap();
        assert!(!without.direct);
    }

    #[test]
    fn a_rule_with_no_recorded_clients_is_an_opencode_rule() {
        assert!(item(ItemKind::Rule, "r").is_opencode_rule());
        assert!(with_clients(ItemKind::Rule, "r", &["claude", "opencode"]).is_opencode_rule());
        assert!(!with_clients(ItemKind::Rule, "r", &["claude"]).is_opencode_rule());
        assert!(!item(ItemKind::Skill, "s").is_opencode_rule());
    }

    #[test]
    fn opencode_and_other_client_rule_names_split_the_rules() {
        let mut lock = Lockfile::new();
        lock.upsert(item(ItemKind::Rule, "all"));
        lock.upsert(with_clients(ItemKind::Rule, "oc", &["opencode"]));
        lock.upsert(with_clients(ItemKind::Rule, "cl", &["claude"]));
        lock.upsert(with_clients(ItemKind::Skill, "sk", &["claude"]));
        let set = |names: &[&str]| -> std::collections::BTreeSet<String> {
            names.iter().map(|n| (*n).to_string()).collect()
        };
        assert_eq!(lock.opencode_rule_names(), set(&["all", "oc"]));
        assert_eq!(lock.other_client_rule_names(), set(&["cl"]));
    }

    #[test]
    fn new_lockfile_has_current_schema() {
        let lock = Lockfile::new();
        assert_eq!(lock.schema, 3);
        assert_eq!(CURRENT_SCHEMA, 3);
        assert!(lock.items.is_empty());
        assert!(lock.bundles.is_empty());
    }

    #[test]
    fn load_accepts_schema_1_and_reports_needs_adoption() {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::write(
            tmp.path().join(LOCKFILE_NAME),
            r#"{"schema": 1, "items": [], "bundles": []}"#,
        )
        .unwrap();
        let lock = Lockfile::load(tmp.path()).expect("load");
        assert_eq!(lock.schema, 1);
        assert!(lock.needs_adoption());
        assert!(!Lockfile::new().needs_adoption());
    }

    #[test]
    fn load_accepts_schema_3_with_files_and_pending() {
        let tmp = tempfile::tempdir().unwrap();
        let owned = |client: &str, path: &str| OwnedFile {
            client: client.to_string(),
            path: path.to_string(),
            sha256: "ab".repeat(32),
        };
        let mut it = item(ItemKind::Skill, "code-review");
        it.files = vec![
            owned("claude", ".claude/skills/code-review/SKILL.md"),
            owned("copilot", ".github/skills/code-review/SKILL.md"),
        ];
        it.pending = vec![owned("opencode", ".agents/skills/code-review/SKILL.md")];
        let mut lock = Lockfile::new();
        lock.upsert(it);
        lock.save(tmp.path()).expect("save");

        let raw = std::fs::read_to_string(tmp.path().join(LOCKFILE_NAME)).unwrap();
        assert!(raw.contains("\"schema\": 3"));
        let loaded = Lockfile::load(tmp.path()).expect("load");
        assert_eq!(loaded, lock);
        assert_eq!(loaded.items[0].files.len(), 2);
        assert_eq!(loaded.items[0].pending.len(), 1);
        assert!(!loaded.needs_adoption());
    }

    #[test]
    fn schema_1_lockfile_is_saved_back_as_schema_1() {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::write(
            tmp.path().join(LOCKFILE_NAME),
            r#"{"schema": 1, "items": [], "bundles": []}"#,
        )
        .unwrap();
        let mut lock = Lockfile::load(tmp.path()).expect("load");
        lock.upsert(item(ItemKind::Skill, "code-review"));
        lock.save(tmp.path()).expect("save");
        let raw = std::fs::read_to_string(tmp.path().join(LOCKFILE_NAME)).unwrap();
        assert!(raw.contains("\"schema\": 1"));
    }

    #[test]
    fn load_rejects_schema_4() {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::write(
            tmp.path().join(LOCKFILE_NAME),
            r#"{"schema": 4, "items": [], "bundles": []}"#,
        )
        .unwrap();
        let err = Lockfile::load(tmp.path()).expect_err("must reject");
        assert!(err.to_string().contains("schema 4"));
    }

    #[test]
    fn schema_2_lockfile_is_saved_as_schema_3_with_its_content() {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::write(
            tmp.path().join(LOCKFILE_NAME),
            r#"{"schema": 2, "items": [], "bundles": [], "excludes": ["x"]}"#,
        )
        .unwrap();
        let lock = Lockfile::load(tmp.path()).expect("load");
        assert_eq!(lock.schema, 3);
        assert!(!lock.needs_adoption());
        lock.save(tmp.path()).expect("save");
        let reloaded = Lockfile::load(tmp.path()).expect("reload");
        assert_eq!(reloaded, lock);
        let raw = std::fs::read_to_string(tmp.path().join(LOCKFILE_NAME)).unwrap();
        assert!(raw.contains("\"schema\": 3"));
        assert!(raw.contains("\"x\""));
    }

    #[test]
    fn load_rejects_schema_0() {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::write(
            tmp.path().join(LOCKFILE_NAME),
            r#"{"schema": 0, "items": [], "bundles": []}"#,
        )
        .unwrap();
        let err = Lockfile::load(tmp.path()).expect_err("must reject");
        assert!(err.to_string().contains("unsupported schema 0"));
    }

    #[test]
    fn item_without_files_omits_the_keys() {
        let json = serde_json::to_string(&item(ItemKind::Skill, "code-review")).unwrap();
        assert!(!json.contains("\"files\""));
        assert!(!json.contains("\"pending\""));
    }

    #[test]
    fn upsert_replaces_existing_item_with_same_kind_and_name() {
        let mut lock = Lockfile::new();
        lock.upsert(item(ItemKind::Skill, "code-review"));
        let mut updated = item(ItemKind::Skill, "code-review");
        updated.git_ref = Some("v2.0.0".to_string());
        lock.upsert(updated);
        assert_eq!(lock.items.len(), 1);
        assert_eq!(lock.items[0].git_ref, Some("v2.0.0".to_string()));
    }

    #[test]
    fn upsert_keeps_distinct_kinds_separate() {
        // A rule and a skill with the same name MUST coexist.
        let mut lock = Lockfile::new();
        lock.upsert(item(ItemKind::Rule, "shared-name"));
        lock.upsert(item(ItemKind::Skill, "shared-name"));
        assert_eq!(lock.items.len(), 2);
    }

    #[test]
    fn items_are_sorted_for_deterministic_output() {
        let mut lock = Lockfile::new();
        lock.upsert(item(ItemKind::Skill, "z"));
        lock.upsert(item(ItemKind::Skill, "a"));
        let names: Vec<_> = lock.items.iter().map(|i| i.name.as_str()).collect();
        assert_eq!(names, vec!["a", "z"]);
    }

    #[test]
    fn remove_filters_by_kind_and_name() {
        let mut lock = Lockfile::new();
        lock.upsert(item(ItemKind::Rule, "shared-name"));
        lock.upsert(item(ItemKind::Skill, "shared-name"));
        lock.remove(ItemKind::Rule, "shared-name");
        assert_eq!(lock.items.len(), 1);
        assert_eq!(lock.items[0].kind, ItemKind::Skill);
    }

    #[test]
    fn save_and_load_roundtrip() {
        let tmp = tempfile::tempdir().unwrap();
        let mut lock = Lockfile::new();
        lock.upsert(item(ItemKind::Skill, "code-review"));
        lock.save(tmp.path()).expect("save");

        let loaded = Lockfile::load(tmp.path()).expect("load");
        assert_eq!(loaded, lock);
    }

    #[test]
    fn save_is_atomic_no_tmp_file_remains() {
        let tmp = tempfile::tempdir().unwrap();
        let mut lock = Lockfile::new();
        lock.upsert(item(ItemKind::Skill, "test-atomic"));
        lock.save(tmp.path()).expect("save");

        // The .tmp file must not persist after a successful save.
        let tmp_path = tmp.path().join(".upskill-lock.json.tmp");
        assert!(
            !tmp_path.exists(),
            ".tmp file should not persist after save"
        );
        // The actual lockfile must exist.
        assert!(tmp.path().join(LOCKFILE_NAME).exists());
    }

    #[test]
    fn load_missing_file_returns_empty() {
        let tmp = tempfile::tempdir().unwrap();
        let lock = Lockfile::load(tmp.path()).expect("load");
        assert_eq!(lock, Lockfile::new());
    }

    #[test]
    fn load_rejects_newer_schema() {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::write(
            tmp.path().join(LOCKFILE_NAME),
            r#"{"schema": 99, "items": [], "bundles": []}"#,
        )
        .unwrap();
        let err = Lockfile::load(tmp.path()).expect_err("must reject");
        assert!(err.to_string().contains("schema 99"));
    }

    #[test]
    fn load_rejects_unrecognised_shape() {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::write(tmp.path().join(LOCKFILE_NAME), r#"{"random": "shape"}"#).unwrap();
        Lockfile::load(tmp.path()).expect_err("must reject");
    }

    #[test]
    fn items_from_report_dedupes_per_kind_name() {
        // Build a report with one skill installed for all three clients —
        // the lockfile should record it as one item, not three.
        let report = InstallReport {
            written_files: 0,
            recorded_items: Default::default(),
            bundles: Vec::new(),
            plugin_results: Vec::new(),
            mcp_results: Vec::new(),
            selection_skipped: Vec::new(),
            planned: Vec::new(),
            adopted: None,
            conflicts: Vec::new(),
            kept_modified: Vec::new(),
            removed_excluded: Vec::new(),
            exclusion_cleanup_warnings: Vec::new(),
            kept_excluded: Vec::new(),
            excluded: Vec::new(),
            pack_only_skipped: Vec::new(),
            forced: Vec::new(),
            changed: Vec::new(),
            items: vec![
                InstalledItem {
                    kind: ItemKind::Skill,
                    name: "code-review".into(),
                    client: Client::Claude,
                    output_path: PathBuf::from(".claude/skills/code-review/SKILL.md"),
                    source_hash: Some("sha256:abc".into()),
                    group: Some("code-review".into()),
                },
                InstalledItem {
                    kind: ItemKind::Skill,
                    name: "code-review".into(),
                    client: Client::Copilot,
                    output_path: PathBuf::from(".github/skills/code-review/SKILL.md"),
                    source_hash: Some("sha256:abc".into()),
                    group: Some("code-review".into()),
                },
                InstalledItem {
                    kind: ItemKind::Skill,
                    name: "code-review".into(),
                    client: Client::OpenCode,
                    output_path: PathBuf::from(".agents/skills/code-review/SKILL.md"),
                    source_hash: Some("sha256:abc".into()),
                    group: Some("code-review".into()),
                },
            ],
        };

        let items = items_from_report(
            &report,
            |_, _| SourceStamp {
                label: "local:./src".to_string(),
                git_ref: None,
                commit: None,
            },
            &std::collections::BTreeMap::new(),
            |_, _| Some("sha256:abc".into()),
        );
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].kind, ItemKind::Skill);
        assert_eq!(items[0].name, "code-review");
        assert_eq!(items[0].source, "local:./src");
        assert_eq!(items[0].hash, Some("sha256:abc".into()));
        // The co-location group flows through from the report entry.
        assert_eq!(items[0].group, Some("code-review".into()));
    }

    #[test]
    fn upsert_plugin_adds_new_entry() {
        let mut lock = Lockfile::new();
        lock.upsert_plugin(LockedPlugin {
            config_write: false,
            name: "superpowers".into(),
            client: "claude".into(),
            identifier: "superpowers@anthropics/claude-plugins".into(),
            scope: Some("project".into()),
            bundle: "baseline".into(),
            status: PluginInstallStatus::Installed,
        });
        assert_eq!(lock.plugins.len(), 1);
        assert_eq!(lock.plugins[0].name, "superpowers");
    }

    #[test]
    fn upsert_plugin_replaces_by_name_and_client() {
        let mut lock = Lockfile::new();
        lock.upsert_plugin(LockedPlugin {
            config_write: false,
            name: "superpowers".into(),
            client: "claude".into(),
            identifier: "superpowers@old-source".into(),
            scope: Some("project".into()),
            bundle: "baseline".into(),
            status: PluginInstallStatus::Installed,
        });
        lock.upsert_plugin(LockedPlugin {
            config_write: false,
            name: "superpowers".into(),
            client: "claude".into(),
            identifier: "superpowers@new-source".into(),
            scope: Some("user".into()),
            bundle: "baseline".into(),
            status: PluginInstallStatus::Installed,
        });
        assert_eq!(lock.plugins.len(), 1);
        assert_eq!(lock.plugins[0].identifier, "superpowers@new-source");
    }

    #[test]
    fn upsert_plugin_keeps_different_clients_separate() {
        let mut lock = Lockfile::new();
        lock.upsert_plugin(LockedPlugin {
            config_write: false,
            name: "superpowers".into(),
            client: "claude".into(),
            identifier: "superpowers@src".into(),
            scope: Some("project".into()),
            bundle: "baseline".into(),
            status: PluginInstallStatus::Installed,
        });
        lock.upsert_plugin(LockedPlugin {
            config_write: false,
            name: "superpowers".into(),
            client: "vscode".into(),
            identifier: "anthropic.superpowers".into(),
            scope: None,
            bundle: "baseline".into(),
            status: PluginInstallStatus::Installed,
        });
        assert_eq!(lock.plugins.len(), 2);
    }

    #[test]
    fn remove_plugins_by_name_removes_all_clients() {
        let mut lock = Lockfile::new();
        lock.upsert_plugin(LockedPlugin {
            config_write: false,
            name: "superpowers".into(),
            client: "claude".into(),
            identifier: "superpowers@src".into(),
            scope: Some("project".into()),
            bundle: "baseline".into(),
            status: PluginInstallStatus::Installed,
        });
        lock.upsert_plugin(LockedPlugin {
            config_write: false,
            name: "superpowers".into(),
            client: "vscode".into(),
            identifier: "anthropic.superpowers".into(),
            scope: None,
            bundle: "baseline".into(),
            status: PluginInstallStatus::Installed,
        });
        lock.remove_plugins_by_name("superpowers");
        assert!(lock.plugins.is_empty());
    }

    #[test]
    fn plugins_roundtrip_through_save_and_load() {
        let tmp = tempfile::tempdir().unwrap();
        let mut lock = Lockfile::new();
        lock.upsert_plugin(LockedPlugin {
            config_write: false,
            name: "superpowers".into(),
            client: "claude".into(),
            identifier: "superpowers@anthropics/claude-plugins".into(),
            scope: Some("project".into()),
            bundle: "baseline".into(),
            status: PluginInstallStatus::Installed,
        });
        lock.save(tmp.path()).expect("save");
        let loaded = Lockfile::load(tmp.path()).expect("load");
        assert_eq!(loaded.plugins, lock.plugins);
    }

    #[test]
    fn skipped_plugin_roundtrips_through_save_and_load() {
        let tmp = tempfile::tempdir().unwrap();
        let mut lock = Lockfile::new();
        lock.upsert_plugin(LockedPlugin {
            config_write: false,
            name: "superpowers".into(),
            client: "vscode".into(),
            identifier: "anthropic.superpowers".into(),
            scope: None,
            bundle: "baseline".into(),
            status: PluginInstallStatus::Skipped,
        });
        lock.save(tmp.path()).expect("save");
        let loaded = Lockfile::load(tmp.path()).expect("load");
        assert_eq!(loaded.plugins[0].status, PluginInstallStatus::Skipped);
    }

    #[test]
    fn plugin_without_status_field_defaults_to_installed_on_load() {
        let tmp = tempfile::tempdir().unwrap();
        // Simulate a pre-v0.6.x lockfile that has plugins but no status field.
        std::fs::write(
            tmp.path().join(LOCKFILE_NAME),
            r#"{"schema": 1, "items": [], "bundles": [], "plugins": [{"name": "sp", "client": "claude", "identifier": "sp@src", "bundle": "b"}]}"#,
        )
        .unwrap();
        let lock = Lockfile::load(tmp.path()).expect("must parse");
        assert_eq!(lock.plugins[0].status, PluginInstallStatus::Installed);
    }

    #[test]
    fn is_orphaned_dependency_compares_kind_and_name_of_the_requirers() {
        let mut lock = Lockfile::new();
        let mut e = item(ItemKind::Skill, "e");
        e.required_by = vec!["skill:d".to_string()];
        lock.items.push(e.clone());
        // No requirer installed: orphaned.
        assert!(lock.is_orphaned_dependency(&e));
        // A rule named `d` is not the skill `d`.
        lock.items.push(item(ItemKind::Rule, "d"));
        assert!(lock.is_orphaned_dependency(&e));
        // The skill `d` is installed: not orphaned.
        lock.items.push(item(ItemKind::Skill, "d"));
        assert!(!lock.is_orphaned_dependency(&e));
    }

    #[test]
    fn is_orphaned_dependency_is_true_when_several_requirers_are_all_absent() {
        let lock = Lockfile::new();
        let mut e = item(ItemKind::Skill, "e");
        e.required_by = vec!["skill:d1".to_string(), "skill:d2".to_string()];
        assert!(lock.is_orphaned_dependency(&e));
    }

    #[test]
    fn is_orphaned_dependency_is_false_when_the_installed_requirer_is_first_or_last() {
        for requirers in [["skill:y", "skill:z"], ["skill:z", "skill:y"]] {
            let mut lock = Lockfile::new();
            lock.items.push(item(ItemKind::Skill, "y"));
            let mut e = item(ItemKind::Skill, "e");
            e.required_by = requirers.iter().map(|r| r.to_string()).collect();
            assert!(!lock.is_orphaned_dependency(&e), "{requirers:?}");
        }
    }

    #[test]
    fn is_orphaned_dependency_is_false_with_one_installed_requirer_or_none_named() {
        let mut lock = Lockfile::new();
        lock.items.push(item(ItemKind::Skill, "y"));
        let mut e = item(ItemKind::Skill, "e");
        e.required_by = vec!["skill:d".to_string(), "skill:y".to_string()];
        assert!(!lock.is_orphaned_dependency(&e));
        e.required_by.clear();
        assert!(!lock.is_orphaned_dependency(&e));
    }

    #[test]
    fn locked_item_serializes_source_name_when_present() {
        let item = LockedItem {
            direct: false,
            kind: ItemKind::Skill,
            name: "brainstorming-v2".to_string(),
            source: "github:other-org/repo".to_string(),
            git_ref: None,
            commit: None,
            hash: None,
            source_name: Some("brainstorming".to_string()),
            required_by: vec![],
            group: None,
            clients: vec![],
            files: Vec::new(),
            pending: Vec::new(),
        };
        let json = serde_json::to_string(&item).unwrap();
        assert!(json.contains("\"source_name\":\"brainstorming\""), "{json}");
    }

    #[test]
    fn locked_item_omits_source_name_when_none() {
        let item = LockedItem {
            direct: false,
            kind: ItemKind::Skill,
            name: "brainstorming".to_string(),
            source: "github:driftsys/superpowers".to_string(),
            git_ref: None,
            commit: None,
            hash: None,
            source_name: None,
            required_by: vec![],
            group: None,
            clients: vec![],
            files: Vec::new(),
            pending: Vec::new(),
        };
        let json = serde_json::to_string(&item).unwrap();
        assert!(!json.contains("source_name"), "{json}");
    }

    #[test]
    fn upsert_mcp_replaces_by_name_and_client() {
        let mut lock = Lockfile::new();
        lock.upsert_mcp(LockedMcp {
            name: "drawio".into(),
            client: "claude".into(),
            scope: Some("project".into()),
            bundle: "with-mcp".into(),
            status: McpInstallStatus::Installed,
        });
        lock.upsert_mcp(LockedMcp {
            name: "drawio".into(),
            client: "claude".into(),
            scope: Some("project".into()),
            bundle: "with-mcp".into(),
            status: McpInstallStatus::Skipped,
        });
        assert_eq!(lock.mcps.len(), 1);
        assert_eq!(lock.mcps[0].status, McpInstallStatus::Skipped);
    }

    #[test]
    fn remove_mcps_by_name_drops_all_clients() {
        let mut lock = Lockfile::new();
        for client in ["claude", "opencode"] {
            lock.upsert_mcp(LockedMcp {
                name: "drawio".into(),
                client: client.into(),
                scope: None,
                bundle: "with-mcp".into(),
                status: McpInstallStatus::Installed,
            });
        }
        lock.remove_mcps_by_name("drawio");
        assert!(lock.mcps.is_empty());
    }

    #[test]
    fn existing_lockfile_without_plugins_field_loads_fine() {
        let tmp = tempfile::tempdir().unwrap();
        // Simulates a lockfile from before the plugins field existed.
        std::fs::write(
            tmp.path().join(LOCKFILE_NAME),
            r#"{"schema": 1, "items": [], "bundles": []}"#,
        )
        .unwrap();
        let lock = Lockfile::load(tmp.path()).expect("must parse");
        assert!(lock.plugins.is_empty());
    }

    #[test]
    fn bundle_required_by_defaults_to_empty_and_round_trips() {
        let old: LockedBundle =
            serde_json::from_str(r#"{"name":"b","source":"local:/r","items":[]}"#).unwrap();
        assert!(old.required_by.is_empty());
        assert!(!serde_json::to_string(&old).unwrap().contains("required_by"));
        let mut dep = old.clone();
        dep.required_by = vec!["bundle:top".into()];
        let text = serde_json::to_string(&dep).unwrap();
        assert!(text.contains(r#""required_by":["bundle:top"]"#), "{text}");
        let back: LockedBundle = serde_json::from_str(&text).unwrap();
        assert_eq!(back, dep);
    }

    #[test]
    fn root_bundles_of_follows_the_requirer_chain() {
        let bundle = |name: &str, by: &[&str]| LockedBundle {
            name: name.into(),
            source: "local:/r".into(),
            git_ref: None,
            items: vec![],
            kinds: vec![],
            clients: vec![],
            required_by: by.iter().map(|s| s.to_string()).collect(),
        };
        let lock = Lockfile {
            bundles: vec![
                bundle("top", &[]),
                bundle("mid", &["bundle:top"]),
                bundle("leaf", &["bundle:mid"]),
                bundle("stray", &["bundle:gone"]),
                bundle("other", &[]),
                bundle("shared", &["bundle:mid", "bundle:other"]),
            ],
            ..Default::default()
        };
        let root = |n: &str| {
            let b = lock.bundles.iter().find(|b| b.name == n).unwrap();
            lock.root_bundles_of(b)
                .iter()
                .map(|r| r.name.clone())
                .collect::<Vec<_>>()
        };
        assert_eq!(root("leaf"), vec!["top"]);
        assert_eq!(root("shared"), vec!["other", "top"]);
        assert!(root("top").is_empty());
        assert!(root("stray").is_empty());
    }
}
