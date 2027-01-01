//! Report types returned by the pipeline's top-level operations.
//!
//! Every public command (`install`, `remove`, `update`, `doctor`, `list`)
//! returns a structured report rather than printing — presentation lives
//! in `main.rs`. These types are also exposed via `pub use` from the
//! parent module so consumers `use upskill::pipeline::InstallReport;`
//! works unchanged.

use serde::{Serialize, Serializer, ser::SerializeSeq};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use super::ItemKind;
use super::owned::rel_to_record;
use crate::generate::Client;
use crate::model::PackOnlyKind;
use crate::scope::Scope;

fn serialize_relative_path<S: Serializer>(path: &Path, serializer: S) -> Result<S::Ok, S::Error> {
    match rel_to_record(path) {
        Ok(portable) => serializer.serialize_str(&portable),
        Err(_) => path.serialize(serializer),
    }
}

fn serialize_relative_paths<S: Serializer>(
    paths: &[PathBuf],
    serializer: S,
) -> Result<S::Ok, S::Error> {
    let mut list = serializer.serialize_seq(Some(paths.len()))?;
    for path in paths {
        match rel_to_record(path) {
            Ok(portable) => list.serialize_element(&portable)?,
            Err(_) => list.serialize_element(path)?,
        }
    }
    list.end()
}

#[derive(Debug, Clone)]
pub struct InstalledItem {
    pub kind: ItemKind,
    pub name: String,
    pub client: Client,
    /// Path relative to the install target root.
    pub output_path: PathBuf,
    /// SHA-256 of the SSOT item directory at install time. Used by the
    /// lockfile for drift detection. Repeated across the per-
    /// client entries for the same item — they share one SSOT input.
    pub source_hash: Option<String>,
    /// Source folder this item was discovered in — the co-location
    /// grouping key (§2.1). Threaded into the lockfile so `remove <name>`
    /// can act on the whole `(source, group)` unit. This is the folder
    /// LEAF name (not a source-root-relative path), so two items with the
    /// same leaf folder name under different category directories within
    /// one source would share a group.
    pub group: Option<String>,
}

/// Tools omitted from an agent's Copilot entry file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AgentToolWarning {
    pub name: String,
    pub dropped: crate::generate::copilot::DroppedTools,
    pub entry_path: PathBuf,
}

#[derive(Debug, Default, Clone)]
pub struct InstallReport {
    /// Number of staged item files renamed into place.
    pub written_files: usize,
    /// One entry per item and client in the plan. It also includes the
    /// items listed in `conflicts` and the items whose modified files were
    /// kept because nothing is withheld from them, none of which were
    /// written; `update` relies
    /// on this so that a skipped item is not removed as no longer in the
    /// source.
    pub items: Vec<InstalledItem>,
    /// Items written or unchanged and recorded by the actual commit.
    /// Planned items that were skipped are absent.
    pub(crate) recorded_items: std::collections::BTreeSet<(ItemKind, String)>,
    /// When the install resolved a bundle (entry `source` was a
    /// `.bundle.yaml` file), every reached bundle in dependency order. The
    /// last entry is the bundle the user named. Empty for non-bundle
    /// installs.
    pub bundles: Vec<crate::model::Bundle>,
    /// Results of plugin install attempts (ADR-0008). One entry per
    /// (plugin-name, client) pair attempted. Empty when no bundles with
    /// plugins were resolved.
    pub plugin_results: Vec<PluginResult>,
    /// Results of MCP server configuration (ADR-0010). Empty when no
    /// bundles with `mcps:` were resolved.
    pub mcp_results: Vec<McpResult>,
    /// Names of items warn-skipped because a restrictive consumer selection
    /// (ADR-0012) left no client in common with the item's author `audience:`.
    /// Surfaced to the user by `main.rs`; never an error.
    pub selection_skipped: Vec<String>,
    /// Warnings for agents recorded by this install.
    pub agent_tool_warnings: Vec<AgentToolWarning>,
    /// Every output file of every item, computed before anything is
    /// written. `PreparedInstall::commit` writes it with one call.
    pub(crate) planned: Vec<super::plan::PlannedItem>,
    /// Paths recorded when this install adopted a `schema: 1` lockfile;
    /// `None` when no adoption happened. `main.rs` prints the adoption
    /// notice when it is `Some` and not empty.
    pub adopted: Option<Vec<String>>,
    /// Destinations that stopped the write of an item. Every item listed
    /// here was not written, and its lockfile entry is unchanged except its
    /// `required_by`.
    pub conflicts: Vec<super::FileConflict>,
    /// With `--force`: modified or unmanaged files that were replaced, and
    /// modified files that the new version no longer contains and that were
    /// deleted.
    pub forced: Vec<PathBuf>,
    /// Paths created, rewritten with different bytes, deleted, or left in
    /// place with adjusted executable bits, with or without `--force`.
    /// Rewrites preserve existing permissions. For unchanged files with a
    /// planned mode, only executable bits can change, and only on Unix. Each
    /// executable bit set from that mode requires the matching read bit.
    pub changed: Vec<PathBuf>,
    /// Modified files that the new version of an item no longer contains.
    /// They are kept on disk and stay in the item's record. With
    /// [`super::AddOptions::keep_unwithheld_edits`], also the modified
    /// destinations of the items that were not written because nothing is
    /// withheld from them; their lockfile entries are unchanged.
    pub kept_modified: Vec<PathBuf>,
    /// Items that were already installed from the source and that the
    /// command's `--exclude` names. `add` removed them (issue #570).
    pub removed_excluded: Vec<(ItemKind, String)>,
    /// Temporary files that could not be deleted after committing an exclusion.
    pub exclusion_cleanup_warnings: Vec<String>,
    /// Installed items of the source that the command's `--exclude` names
    /// and that `add` did not remove because a recorded file was modified.
    /// Their files and lockfile entries stay (issue #570).
    pub kept_excluded: Vec<KeptItem>,
    /// Items that an exclude kept out of this run, each once: dependencies
    /// and bundle members that the resolver skipped, and items of the
    /// source that a whole-source install did not take. An item in
    /// `removed_excluded` or `kept_excluded` is not listed here.
    pub excluded: Vec<(ItemKind, String)>,
    /// Hooks and LSP servers of the prepared bundles, each once.
    /// Empty for a kind-restricted run.
    pub pack_only_skipped: Vec<(PackOnlyKind, String)>,
}

/// What a commit would do to one item.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PreviewAction {
    Update,
    Complete,
    Remove,
    Skip,
}

/// One item of a preview that is not up to date.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreviewItem {
    pub kind: ItemKind,
    pub name: String,
    pub action: PreviewAction,
    /// Files that would be written with new content, or owned files whose
    /// bytes are kept and whose executable bits would be set to the target
    /// executable bits (each executable bit of the planned mode for which
    /// the file has the matching read bit; Unix only).
    pub write: Vec<PathBuf>,
    /// Files that would be deleted.
    pub delete: Vec<PathBuf>,
    /// Modified files that are kept (stale, or of a removed item).
    pub kept_modified: Vec<PathBuf>,
    /// With `--force`: modified or unmanaged files that would be lost.
    pub forced: Vec<PathBuf>,
    /// For `Skip`: the files that cause the skip.
    pub blocking: Vec<PathBuf>,
    /// True when only the lockfile record of the item changes.
    pub record_only: bool,
}

/// Error context attached when a command fails after it saved the
/// adoption of a `schema: 1` lockfile. `paths` are the adopted paths, for
/// the adoption notice that `main.rs` prints before the error.
#[derive(Debug, Clone)]
pub struct AdoptedBeforeFailure {
    pub paths: Vec<String>,
}

impl std::fmt::Display for AdoptedBeforeFailure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "the lockfile was adopted before this error")
    }
}

/// The error raised when the content of a source cannot be obtained: a git
/// clone that fails, or a local-path source whose path does not exist.
/// `update` finds it in the `anyhow` chain of a prepare error and skips the
/// source instead of stopping the run. `message` is the text of the error.
#[derive(Debug, Clone)]
pub struct FetchFailed {
    pub message: String,
}

impl std::fmt::Display for FetchFailed {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for FetchFailed {}

/// `add` refused names of `--exclude` that match no item. `main.rs` maps it
/// to the usage exit code.
#[derive(Debug, Clone)]
pub struct UnknownExclude {
    pub names: Vec<String>,
}

impl std::fmt::Display for UnknownExclude {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "--exclude matches no item of the source (check for a typo): {}",
            self.names.join(", ")
        )
    }
}

impl std::error::Error for UnknownExclude {}

/// Error context attached, as the outermost layer, when `update` fails after
/// it skipped sources (for either [`SkipCause`]), so that `main.rs` can print
/// the skip lines on the error path too, unless the observer already printed
/// them.
#[derive(Debug, Clone)]
pub struct SkippedBeforeFailure {
    pub sources: Vec<SkippedSource>,
}

impl std::fmt::Display for SkippedBeforeFailure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "sources were skipped before this error")
    }
}

/// Why `update` skipped a source.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SkipCause {
    /// The source, or a dependency source that it requires, could not be
    /// fetched.
    Unreachable,
    /// The source was fetched, but its plan writes an item that the
    /// lockfile records from another source that was skipped.
    RequiresSkipped,
}

/// A source of `update` that was skipped: it could not be fetched, or it
/// requires an item of a skipped source (see [`SkipCause`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SkippedSource {
    /// The source label, as recorded in the lockfile.
    pub source: String,
    pub cause: SkipCause,
    /// For [`SkipCause::Unreachable`], the error with its causes, joined by
    /// `: `; for [`SkipCause::RequiresSkipped`], the item and the skipped
    /// source that it comes from.
    pub error: String,
}

/// Result of a single plugin install attempt, for reporting to the user.
#[derive(Debug, Clone)]
pub struct PluginResult {
    /// Upskill-level plugin name (key in the bundle's `plugins:` map).
    pub name: String,
    /// Client identifier: `"claude"`, `"vscode"`, or `"opencode"`.
    pub client: String,
    /// What happened.
    pub outcome: crate::plugin::PluginOutcome,
    /// Client-specific identifier (for lockfile recording and uninstall).
    pub identifier: String,
    /// Bundle that declared this plugin.
    pub bundle: String,
    /// URL shown in warn-skip message (if available from the descriptor).
    pub install_url: Option<String>,
    /// URL with manual installation instructions (Instructions variant).
    pub instructions_url: Option<String>,
    /// Human-readable summary for manual instructions.
    pub summary: Option<String>,
    /// True for an opencode `plugin_uri` install: a write to the `plugins`
    /// array of the `opencode.json` of the scope, recorded as `config_write` in
    /// the lockfile.
    pub config_write: bool,
}

/// Result of a single MCP server configuration attempt, for reporting.
#[derive(Debug, Clone)]
pub struct McpResult {
    /// Upskill-level MCP name.
    pub name: String,
    /// Client identifier.
    pub client: String,
    /// Configuration outcome.
    pub outcome: crate::plugin::PluginOutcome,
    /// Bundle that declared this MCP server.
    pub bundle: String,
    /// Env vars declared as required (for the doctor/warn surface).
    pub requires_env: Vec<String>,
}

/// What to remove. Per ADR-0004 the user must be explicit — bare
/// `upskill remove` is not allowed; either name items or pass
/// `--source <label>`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RemoveFilter {
    /// Remove every lockfile entry whose `name` matches one of these
    /// values, regardless of kind. An item name listed here that does not
    /// match any entry is an error (the caller asked to remove a thing
    /// that is not installed).
    ByNames(Vec<String>),
    /// Remove every lockfile entry whose `source` label matches this
    /// string verbatim. When the lockfile contains no entry from the named
    /// source, nothing is deleted; a `schema: 1` lockfile is still adopted
    /// and saved.
    BySource(String),
}

#[derive(Debug, Default, Clone)]
pub struct RemoveReport {
    pub items: Vec<RemovedItem>,
    /// Paths recorded when this command adopted a `schema: 1` lockfile;
    /// `None` when no adoption happened.
    pub adopted: Option<Vec<String>>,
    /// Unrecorded regular files left after removal of items for which this
    /// command adopted only the entrypoints, relative to the install root.
    pub kept_unrecorded: Vec<PathBuf>,
    /// CLI-installed opencode modules left in the global config.
    pub kept_opencode_modules: BTreeSet<String>,
}

/// An installed item that a removal kept because of its modified files.
#[derive(Debug, Clone, Serialize)]
pub struct KeptItem {
    pub kind: ItemKind,
    pub name: String,
    /// The modified recorded files (paths relative to the target), sorted.
    pub modified: Vec<PathBuf>,
}

#[derive(Debug, Clone)]
pub struct RemovedItem {
    pub kind: ItemKind,
    pub name: String,
    /// Recorded files actually deleted from disk (paths relative to
    /// `target`), sorted. Empty when the record is empty or every recorded
    /// file was already gone or kept.
    pub deleted_files: Vec<PathBuf>,
    /// Recorded files kept because they were modified after upskill wrote
    /// them (paths relative to `target`), sorted. With `--force` this holds
    /// only recorded paths that are not regular files.
    pub kept_modified: Vec<PathBuf>,
}

/// One per-client output file the lockfile said should exist but doesn't.
#[derive(Debug, Clone, Serialize)]
pub struct MissingOutput {
    pub kind: ItemKind,
    pub name: String,
    /// Paths relative to the install target.
    pub missing_files: Vec<PathBuf>,
}

/// Recorded files of one item whose content does not match the recorded
/// content hash or legacy raw hash, or that are no longer regular files.
#[derive(Debug, Clone, Serialize)]
pub struct ModifiedFile {
    pub kind: ItemKind,
    pub name: String,
    /// Paths relative to the install target.
    pub files: Vec<PathBuf>,
}

/// Recorded files of one item that could not be inspected (for example
/// because of a permission error).
#[derive(Debug, Clone, Serialize)]
pub struct UnreadableFile {
    pub kind: ItemKind,
    pub name: String,
    /// Paths relative to the install target.
    pub files: Vec<PathBuf>,
    /// The error text for `files[0]`, the first path in sorted order. The
    /// errors of the other paths are not kept.
    pub error: String,
}

/// SSOT content hash differs from what the lockfile recorded at install
/// time. Only computed for `local:` sources still on disk —
/// remote-source drift is the job of `update --check`, which does not fetch,
/// and `update --dry-run`, which fetches.
#[derive(Debug, Clone, Serialize)]
pub struct StaleHash {
    pub kind: ItemKind,
    pub name: String,
    pub source: String,
    pub stored_hash: Option<String>,
    pub current_hash: Option<String>,
}

/// Lockfile entry whose source can no longer be reached: the local
/// path is gone, the source directory cannot be listed, or the named
/// item has been removed from the SSOT directory. The user has to
/// `remove` it explicitly to clear the lockfile, since `update` would just
/// fail trying to fetch.
#[derive(Debug, Clone, Serialize)]
pub struct OrphanEntry {
    pub kind: ItemKind,
    pub name: String,
    pub source: String,
    pub reason: OrphanReason,
    /// The read error, for [`OrphanReason::SourceUnreadable`] only.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum OrphanReason {
    /// `local:<path>` source no longer resolves to a directory on disk (for
    /// a bundle-file path, the registry root of the bundle file).
    LocalPathGone,
    /// Source still exists but no longer contains the item with this
    /// `(kind, name)` (e.g., it was renamed or removed in the SSOT).
    ItemMissingInSource,
    /// Source directory exists but its items cannot be listed (for example,
    /// a permission error); the entry carries the read error.
    SourceUnreadable,
}

/// Plugin in lockfile (status: installed) but not found when querying the
/// client CLI.  Likely uninstalled out-of-band.
#[derive(Debug, Clone, Serialize)]
pub struct MissingPlugin {
    pub name: String,
    pub client: String,
    pub identifier: String,
    pub bundle: String,
    /// The command that installs the plugin when `update` does not: the
    /// lockfile records no item from the source of the plugin's bundle, so
    /// that source is not part of an `update` run, or that source is under a
    /// kind restriction. `None` otherwise.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub repair_command: Option<String>,
}

/// A rule that the lockfile records for opencode in the global scope, whose
/// `instructions` entry is missing from the global opencode config.
#[derive(Debug, Clone, Serialize)]
pub struct MissingRuleEntry {
    pub name: String,
    pub client: String,
    /// The global opencode config file that lacks the entry.
    pub config: PathBuf,
}

/// An entry of the form that upskill writes
/// (`<home>/.agents/rules/<name>/RULE.md`) in the `instructions` array of the
/// global opencode config, for a name that the lockfile of the global scope
/// does not record as an opencode rule. An earlier removal can have failed
/// after the lockfile was saved.
#[derive(Debug, Clone, Serialize)]
pub struct StaleRuleEntry {
    pub name: String,
    /// The global opencode config file that holds the entry.
    pub config: PathBuf,
    /// `true` when the lockfile records a rule of this name for other clients
    /// than opencode; `update --global` deletes such an entry. `false` when
    /// the lockfile does not record a rule of this name; the entry must be
    /// deleted by hand.
    pub recorded: bool,
}

/// Plugin in lockfile (status: skipped) because the client CLI was not on
/// PATH, or opencode was below version 2 or gave no version, at install
/// time.  The plugin has never been installed.
#[derive(Debug, Clone, Serialize)]
pub struct SkippedPlugin {
    pub name: String,
    pub client: String,
    pub identifier: String,
    pub bundle: String,
    /// The command that installs the plugin when `update` does not: the
    /// lockfile records no item from the source of the plugin's bundle, so
    /// that source is not part of an `update` run, or that source is under a
    /// kind restriction. `None` otherwise.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub repair_command: Option<String>,
}

/// Reconciliation outcome for a single MCP server during `doctor`.
#[derive(Debug, Clone, Serialize)]
pub struct McpDoctorEntry {
    pub name: String,
    pub client: String,
    pub bundle: String,
    pub status: McpDoctorStatus,
}

/// The specific condition detected during doctor MCP reconciliation.
///
/// Only `NotRegistered` is drift that fails [`DoctorReport::is_clean`]. The
/// other non-`Ok` variants are informational "cannot verify" states — the
/// server may well be configured, upskill just cannot confirm it — so they are
/// surfaced without flipping the exit code (issue #241).
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum McpDoctorStatus {
    /// Registered in the client — no action needed.
    Ok,
    /// In the lockfile but absent from the client's registered list.
    NotRegistered,
    /// Client CLI was not found; cannot verify.
    CliNotFound,
    /// CLI returned non-zero when listing MCP servers.
    QueryFailed { stderr: String },
    /// Config-write target: the config file does not exist, so state is
    /// undetermined (the server may be configured via the client's own CLI).
    ConfigMissing,
    /// Config-write target: the config file exists but could not be read or
    /// parsed as JSON.
    ConfigUnreadable { detail: String },
}

/// An MCP record whose bundle the lockfile no longer records. `remove` and
/// `update` keep the MCP records of a bundle they drop, because MCP removal
/// is explicit. Advisory: does not affect [`DoctorReport::is_clean`].
#[derive(Debug, Clone, Serialize)]
pub struct OrphanedMcp {
    pub name: String,
    pub client: String,
    pub bundle: String,
    /// The `upskill remove-mcp` command, with `--bundle` and the scope flag,
    /// that removes the records of the server of this bundle only.
    pub remove_command: String,
}

/// An item with a non-empty `pending` record: an `add` or `update` failed
/// or was stopped between its first and its last write. Running the same
/// command again completes it.
#[derive(Debug, Clone, Serialize)]
pub struct InterruptedItem {
    pub kind: ItemKind,
    pub name: String,
    /// Paths in the pending journal that have no completed file record.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub pending_files: Vec<PendingFile>,
}

#[derive(Debug, Clone, Serialize)]
pub struct PendingFile {
    #[serde(serialize_with = "serialize_relative_path")]
    pub path: PathBuf,
    pub state: PendingFileState,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum PendingFileState {
    Present,
    Missing,
    Modified,
    Unreadable,
}

impl std::fmt::Display for PendingFileState {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Present => "present",
            Self::Missing => "missing",
            Self::Modified => "modified",
            Self::Unreadable => "unreadable",
        })
    }
}

/// A dependency-pulled item whose every requirer is no longer installed.
/// Advisory only — upskill never auto-removes (#196); the user decides.
#[derive(Debug, Clone, Serialize)]
pub struct OrphanedDependency {
    pub kind: ItemKind,
    pub name: String,
    /// The now-absent requirers (`"kind:name"`) recorded at install time.
    pub former_requirers: Vec<String>,
}

/// Paths of one global item in the Copilot layout that a released version
/// wrote. `upskill update --global` migrates outputs and drops absent records.
#[derive(Debug, Clone, Serialize)]
pub struct EarlierLayoutFile {
    pub kind: ItemKind,
    pub name: String,
    /// All earlier paths, relative to the global scope root.
    #[serde(serialize_with = "serialize_relative_paths")]
    pub files: Vec<PathBuf>,
    /// Earlier paths that are no longer present on disk.
    #[serde(
        skip_serializing_if = "Vec::is_empty",
        serialize_with = "serialize_relative_paths"
    )]
    pub missing_files: Vec<PathBuf>,
}

/// An item that the lockfiles of both reported scopes record.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct BothScopesItem {
    pub kind: ItemKind,
    pub name: String,
}

#[derive(Debug, Default, Clone, Serialize)]
pub struct DoctorReport {
    pub missing_outputs: Vec<MissingOutput>,
    /// Recorded files modified after upskill wrote them. Non-empty →
    /// `is_clean()` returns false.
    pub modified_files: Vec<ModifiedFile>,
    /// Recorded files that could not be inspected. Non-empty →
    /// `is_clean()` returns false.
    pub unreadable_files: Vec<UnreadableFile>,
    pub stale_hashes: Vec<StaleHash>,
    pub orphan_entries: Vec<OrphanEntry>,
    /// Items present only as a dependency of an item that is no longer
    /// installed. Advisory — does NOT affect `is_clean()`.
    pub orphaned_dependencies: Vec<OrphanedDependency>,
    /// Plugins recorded in the lockfile as `installed` but absent from the
    /// client's installed list (uninstalled out-of-band).  Non-empty →
    /// `is_clean()` returns false → exit 1.
    pub missing_plugins: Vec<MissingPlugin>,
    /// Plugins recorded in the lockfile as `skipped` (warn-skip at install
    /// time). Informational only — does NOT cause `is_clean()` to return
    /// false or trigger exit 1. Run `upskill update --yes` after installing the
    /// missing CLI to install them.
    pub skipped_plugins: Vec<SkippedPlugin>,
    /// MCP server reconciliation results. Entries are present for every MCP
    /// recorded in the lockfile whose bundle the lockfile records; the other
    /// records are in `orphaned_mcps` only. `McpDoctorStatus::Ok` entries are
    /// included so callers can distinguish "checked and fine" from "not
    /// checked".
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub mcp_entries: Vec<McpDoctorEntry>,
    /// MCP records whose bundle is not in the lockfile. Advisory — does NOT
    /// affect `is_clean()`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub orphaned_mcps: Vec<OrphanedMcp>,
    /// Items whose last `add` or `update` did not complete. Non-empty →
    /// `is_clean()` returns false.
    pub interrupted: Vec<InterruptedItem>,
    /// Files of a global install at the paths of an earlier version. Always
    /// empty for the project scope. Non-empty → `is_clean()` returns false.
    pub earlier_layout: Vec<EarlierLayoutFile>,
    /// Files at earlier global paths outside the lockfile's coverage.
    /// Advisory. Always empty for the project scope.
    #[serde(serialize_with = "serialize_relative_paths")]
    pub unrecorded_earlier_layout: Vec<PathBuf>,
    /// Paths that could not be inspected during the earlier global layout scan.
    /// Advisory. Omitted when the scan encountered no errors.
    #[serde(
        skip_serializing_if = "Vec::is_empty",
        serialize_with = "serialize_relative_paths"
    )]
    pub unreadable_earlier_layout: Vec<PathBuf>,
    /// Stage and exclusion temporary files in recorded output directories and
    /// in the output directories of the recorded exclude names.
    /// Advisory.
    #[serde(serialize_with = "serialize_relative_paths")]
    pub leftover_files: Vec<PathBuf>,
    /// Rules installed for opencode whose entry is missing from the global
    /// opencode config. Always empty for the project scope. Non-empty →
    /// `is_clean()` returns false.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub missing_rule_entries: Vec<MissingRuleEntry>,
    /// Entries of the form that upskill writes, in the global opencode config,
    /// for names that the lockfile does not record as opencode rules: names
    /// for which the lockfile records a rule for other clients
    /// (`recorded: true`) and names for which the lockfile records no rule
    /// (`recorded: false`). Entries in another form are
    /// not listed. Always empty for the project scope.
    /// Non-empty → `is_clean()` returns false.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub stale_rule_entries: Vec<StaleRuleEntry>,
}

impl DoctorReport {
    /// True when nothing is wrong — every per-client output is on disk,
    /// every recorded file can be read and matches its content hash or legacy
    /// raw hash,
    /// every locally-sourced item still hashes the same, every lockfile
    /// entry has a recoverable source, no installed plugin is missing
    /// from its client, no item has an interrupted operation, and no file of
    /// the scope is at an earlier global path.
    ///
    /// `skipped_plugins` (warn-skip outcomes) are informational: the user
    /// never had the CLI at install time, so this is the expected state.
    /// They are reported but do not affect cleanness.
    pub fn is_clean(&self) -> bool {
        self.missing_outputs.is_empty()
            && self.modified_files.is_empty()
            && self.unreadable_files.is_empty()
            && self.stale_hashes.is_empty()
            && self.orphan_entries.is_empty()
            && self.missing_plugins.is_empty()
            && self.interrupted.is_empty()
            && self.earlier_layout.is_empty()
            && self.missing_rule_entries.is_empty()
            && self.stale_rule_entries.is_empty()
            && !self
                .mcp_entries
                .iter()
                .any(|e| matches!(e.status, McpDoctorStatus::NotRegistered))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UpdateStatus {
    /// The source of the item was applied, and the source hash of the item
    /// equals the hash recorded in the lockfile entry; the item has no
    /// `pending` record or detected move from the earlier global layout:
    /// an item reported as up to date can have had files written or
    /// deleted (for example a missing output written again, or the files
    /// of a client that the selection no longer targets deleted) or its
    /// lockfile record changed (for example a historical source label
    /// rewritten). It also covers an item whose modified destinations were
    /// kept (listed in [`UpdateReport::kept_modified`]): nothing of it was
    /// written, and those files differ from what the source renders. Also
    /// the status of an item of a source that was not applied and that has
    /// no preview item. For a git source that was not applied because it has
    /// no changes, `update` still writes the fetched commit to the lockfile
    /// entries that the run selected, except the entry of an item whose update
    /// is skipped; that write is not a change of the item.
    UpToDate,
    /// The source of the item was applied, and the source hash of the item
    /// differs from the hash recorded in the lockfile entry (or no hash was
    /// recorded).
    Updated {
        old_hash: Option<String>,
        new_hash: Option<String>,
    },
    /// At least one earlier global Copilot output was moved to the current
    /// layout, with the same source hash.
    MovedToCurrentLayout { kept_old_copy: bool },
    /// The item had an interrupted operation (a non-empty `pending`
    /// record) and its source hash did not change. The operation was
    /// completed: its planned files were written and its `pending` record
    /// was cleared.
    CompletedInterrupted,
    /// The item no longer exists in the source. Its unchanged recorded
    /// files were deleted (modified ones are kept and listed in
    /// [`UpdateReport::kept_modified`], unless `--force`), and its lockfile
    /// entry was removed.
    Removed,
    /// The item was not written because these destinations (relative to
    /// the install target root) are modified or not managed by upskill.
    /// The files are unchanged, and the lockfile entry is unchanged except
    /// its `required_by`. Reported for an
    /// applied source, and for a source that was not applied because it
    /// has no changes (see [`SourcePreview::has_changes`]).
    SkippedModified { files: Vec<PathBuf> },
    /// The source of the item has changes, and the source was not applied:
    /// the observer did not return [`SourceDecision::Apply`], or the run is
    /// a dry run. `action` is what applying the source would do to the
    /// item; a [`PreviewAction::Skip`] item of such a source is reported
    /// here and does not cause exit code 1.
    NotApplied { action: PreviewAction },
    /// The source of the item was skipped; `cause` says why: it could not be
    /// fetched, or it requires an item of a skipped source (see
    /// [`UpdateReport::skipped_sources`]). None of its files was written, and
    /// its lockfile entry did not change, except the `files` record that the
    /// adoption of a `schema: 1` lockfile writes for every entry.
    SourceSkipped { cause: SkipCause },
}

impl UpdateStatus {
    /// True for a status that counts as a change of the item in the
    /// summaries of `update`: [`UpdateStatus::Updated`],
    /// [`UpdateStatus::MovedToCurrentLayout`], [`UpdateStatus::CompletedInterrupted`],
    /// and [`UpdateStatus::Removed`].
    pub fn is_change(&self) -> bool {
        match self {
            UpdateStatus::Updated { .. }
            | UpdateStatus::MovedToCurrentLayout { .. }
            | UpdateStatus::CompletedInterrupted
            | UpdateStatus::Removed => true,
            UpdateStatus::UpToDate
            | UpdateStatus::SkippedModified { .. }
            | UpdateStatus::NotApplied { .. }
            | UpdateStatus::SourceSkipped { .. } => false,
        }
    }
}

/// A new source name that uniquely replaces a missing name in its folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ItemRename {
    pub kind: ItemKind,
    pub old_name: String,
    pub name: String,
}

/// An unrecorded source item offered after a removal without a rename.
#[derive(Debug, Clone)]
pub struct RemovalHint {
    pub kind: ItemKind,
    /// The first removal of the source, after which this hint is printed.
    pub removed_name: String,
    pub removed_kind: ItemKind,
    pub name: String,
    pub add_command: String,
}

/// Rename, removal and audience-skip information shared by previews and reports.
#[derive(Debug, Default, Clone)]
pub struct UpdateDetails {
    pub selection_skipped: Vec<String>,
    /// Warnings for Copilot agent entries changed by the apply or its preview.
    pub agent_tool_warnings: Vec<AgentToolWarning>,
    pub renames: Vec<ItemRename>,
    pub hints: Vec<RemovalHint>,
}

#[derive(Debug, Clone)]
pub struct UpdatedItem {
    pub kind: ItemKind,
    pub name: String,
    pub source: String,
    pub status: UpdateStatus,
}

#[derive(Debug, Default, Clone)]
pub struct UpdateReport {
    pub details: UpdateDetails,
    pub items: Vec<UpdatedItem>,
    /// Recorded bundles (name, source) that their source no longer holds and
    /// whose records an applied source dropped (issue #649).
    pub vanished_bundles: Vec<(String, String)>,
    /// Dropped project modules whose exact entries stay in the global
    /// opencode config.
    pub kept_opencode_modules: BTreeSet<String>,
    /// Items that an exclude kept out of the run, each once, over all
    /// sources. Also set by a dry run.
    pub excluded: Vec<(ItemKind, String)>,
    /// Hooks and LSP servers of the prepared bundles, each once.
    /// Empty for a kind-restricted run; also set by an update dry run.
    pub pack_only_skipped: Vec<(PackOnlyKind, String)>,
    /// Paths recorded when `update` adopted a `schema: 1` lockfile, sorted
    /// and without duplicates; `None` when adoption recorded no paths or
    /// no adoption happened.
    pub adopted: Option<Vec<String>>,
    /// Modified files that `update` kept: files that the new version of an
    /// item no longer contains, files of an item that its source no longer
    /// contains, and modified destinations of an item whose source did not
    /// change and from which nothing is withheld (an entry of the run is
    /// reported as [`UpdateStatus::UpToDate`]; a dependency from another
    /// source that is not an entry of the run, for example with
    /// `update <name>`, has no [`UpdatedItem`]).
    pub kept_modified: Vec<PathBuf>,
    /// With `--force`: modified or unmanaged files that were replaced or
    /// deleted, including those of items that the source no longer contains.
    pub forced: Vec<PathBuf>,
    /// Paths created, rewritten with different bytes, deleted, or left in
    /// place with adjusted executable bits, with or without `--force`.
    /// Rewrites preserve existing permissions. For unchanged files with a
    /// planned mode, only executable bits can change, and only on Unix. Each
    /// executable bit set from that mode requires the matching read bit.
    pub changed: Vec<PathBuf>,
    /// Sources that were previewed.
    pub sources_considered: usize,
    /// Sources that were applied.
    pub sources_applied: usize,
    /// Sources with changes that were not applied (answer no, quit, dry run).
    pub sources_not_applied: usize,
    /// True when the observer returned [`SourceDecision::Stop`].
    pub stopped: bool,
    /// The plugin results of the run, with any outcome (installed, client
    /// CLI absent, unsupported version, failed, manual instructions), in the
    /// order of the sources of the run. For an applied source: those of its
    /// plugin step. For a source that is not applied because its preview
    /// changes nothing: those of the plugin repair (issue #229), which tries
    /// again every plugin recorded as skipped, or recorded as installed and
    /// reported missing. Each plugin is attempted, and listed, at most once
    /// per source of the run.
    pub plugin_results: Vec<PluginResult>,
    /// Sources of the run that were not previewed because the observer
    /// returned [`SourceDecision::Stop`] for an earlier source; 0 when the
    /// run did not stop.
    pub sources_remaining: usize,
    /// Sources that were skipped, with their [`SkipCause`]. They were not
    /// previewed and are not counted in [`UpdateReport::sources_considered`].
    pub skipped_sources: Vec<SkippedSource>,
    /// The number of distinct items that the run covers, by `(kind,
    /// installed name)`: the lockfile entries that the run selects (every
    /// entry, or with names only the named entries), also of a skipped
    /// source, and the items that the plans of the sources that were fetched
    /// and not skipped install. A skipped source adds no planned item. The
    /// number is computed before the first
    /// source is previewed, so it does not depend on where the run stops.
    pub items_in_run: usize,
}

impl UpdateReport {
    /// The number of distinct items, by `(kind, installed name)`, that have
    /// an entry in [`UpdateReport::items`] whose status is a change
    /// ([`UpdateStatus::is_change`]).
    pub fn changed_items(&self) -> usize {
        self.items
            .iter()
            .filter(|i| i.status.is_change())
            .map(|i| (i.kind, i.name.as_str()))
            .collect::<std::collections::BTreeSet<_>>()
            .len()
    }
}

/// A bundle record change or a plugin or MCP server without a lockfile record.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PreviewBundleChange {
    RecordBundle { name: String },
    InstallPlugin { name: String, client: &'static str },
    AddMcpServer { name: String, client: &'static str },
}

/// What applying one source of `update` would do now, computed after the
/// fetch of the source and before any write of it.
#[derive(Debug, Clone)]
pub struct SourcePreview {
    pub details: UpdateDetails,
    /// The source label, as recorded in the lockfile.
    pub source: String,
    /// Items that are not up to date. An up-to-date item has no entry.
    pub items: Vec<PreviewItem>,
    /// `kept modified file` notes, not changes: the modified destinations of
    /// items kept by the rule for edited files, and the kept modified stale
    /// files of items that have no other change.
    pub kept_notes: Vec<PathBuf>,
    /// Hand-shake files that applying the source would create or change.
    pub handshake: Vec<PathBuf>,
    /// Bundle record writes and unrecorded plugin or MCP registrations
    /// from the bundles resolved for this source.
    pub bundle_changes: Vec<PreviewBundleChange>,
    /// Paths adopted from a `schema: 1` lockfile just before this preview.
    pub adopted: Option<Vec<String>>,
    /// Recorded bundles of this source that the source no longer holds and
    /// whose records applying the source drops (issue #649): a vanished
    /// bundle with a member that only the bundle explains (for example an
    /// unselected one in `update <name>`) is not listed, and its record
    /// stays. A member that the source still holds stays installed when it
    /// is direct, another recorded bundle lists it, or an installed item
    /// requires it; the other members are removed. A non-empty list is a
    /// change of the preview.
    pub vanished_bundles: Vec<String>,
}

impl SourcePreview {
    /// True exactly when a commit would write or delete a file or change an
    /// item record: an item has a non-empty `write`, `delete` or `forced`,
    /// or its action is `Complete` or `Remove`, or it is `record_only`; or a
    /// hand-shake file would be created or changed; or a bundle record would
    /// be written or dropped; or a plugin or MCP server has no record.
    /// A `Skip` item and a note in `kept_notes` are not changes.
    /// The write of a new source commit
    /// to the lockfile entries of a source without changes (except the entries of
    /// skipped items) is not a change.
    pub fn has_changes(&self) -> bool {
        self.items.iter().any(|item| {
            !item.write.is_empty()
                || !item.delete.is_empty()
                || !item.forced.is_empty()
                || matches!(item.action, PreviewAction::Complete | PreviewAction::Remove)
                || item.record_only
        }) || !self.handshake.is_empty()
            || !self.bundle_changes.is_empty()
            || !self.vanished_bundles.is_empty()
    }
}

/// What `update` does with one previewed source.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SourceDecision {
    /// Apply the source, then continue with the next source.
    Apply,
    /// Do not apply the source; continue with the next source.
    Skip,
    /// Do not apply the source and stop the run.
    Stop,
}

/// What the apply of one source did, counted per item status.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SourceResult {
    pub source: String,
    pub updated: usize,
    pub moved: usize,
    pub completed: usize,
    pub removed: usize,
    /// Modified files that were kept, counted for this source before the
    /// report removes the duplicates across sources: the counts of all
    /// sources can add up to more than [`UpdateReport::kept_modified`]
    /// holds.
    pub kept_modified: usize,
    pub skipped: usize,
    /// Files that the commit and the removals of this source wrote with new
    /// content or deleted: the number of paths that this source added to
    /// [`UpdateReport::changed`].
    pub changed_files: usize,
}

/// The caller of `update`: it receives each source preview and decides,
/// and it receives the result of each applied source. `update` never reads
/// input and never prints; the observer does.
pub trait UpdateObserver {
    /// Called once with the non-empty list of skipped sources after all skip
    /// verdicts are known and before any source preview is passed to the observer.
    fn skipped_sources(&mut self, _sources: &[SkippedSource]) {}

    /// Called once per source, after its preview and before any write of
    /// it. With a dry run, the decision is ignored.
    fn preview(&mut self, preview: &SourcePreview) -> SourceDecision;
    /// Called after a source was applied.
    fn applied(&mut self, result: &SourceResult);
    /// True after an interrupt. `update` reads it in the prepare phase: it
    /// then fetches no further source and fails, and a fetch that failed is
    /// not reported as a source that could not be fetched.
    fn interrupted(&self) -> bool {
        false
    }
}

/// One entry in a [`ListReport`] — a single installed item as recorded
/// in the lockfile. Mirrors the lockfile shape; no per-client expansion.
#[derive(Debug, Clone, Serialize)]
pub struct ListedItem {
    pub kind: ItemKind,
    pub name: String,
    pub source: String,
    pub git_ref: Option<String>,
}

/// One installed bundle as recorded in the lockfile (the per-bundle
/// breakdown — see [`crate::lockfile::LockedBundle`]).
#[derive(Debug, Clone, Serialize)]
pub struct ListedBundle {
    pub name: String,
    pub source: String,
    pub git_ref: Option<String>,
    pub items: Vec<String>,
}

/// What `upskill list` reports: every item the lockfile records, plus
/// any installed bundles. Items are grouped by kind; the per-kind
/// vectors are sorted by name for deterministic output.
#[derive(Debug, Default, Clone, Serialize)]
pub struct ListReport {
    pub rules: Vec<ListedItem>,
    pub skills: Vec<ListedItem>,
    pub agents: Vec<ListedItem>,
    pub bundles: Vec<ListedBundle>,
    /// The `--exclude` names that the lockfile records, sorted. Omitted
    /// from the JSON output when empty.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub excludes: Vec<String>,
}

impl ListReport {
    /// True when the lockfile contains no items and no bundles.
    pub fn is_empty(&self) -> bool {
        self.rules.is_empty()
            && self.skills.is_empty()
            && self.agents.is_empty()
            && self.bundles.is_empty()
    }
}

/// The [`ListReport`] of one scope, with the scope and its root directory.
/// Serialized with the report fields at the same level as `scope` and `root`.
#[derive(Debug, Clone, Serialize)]
pub struct ScopedList {
    pub scope: Scope,
    pub root: PathBuf,
    #[serde(flatten)]
    pub report: ListReport,
}

/// The [`DoctorReport`] of one scope, with the scope and its root directory.
/// Serialized with the report fields at the same level as `scope` and `root`.
#[derive(Debug, Clone, Serialize)]
pub struct ScopedDoctor {
    pub scope: Scope,
    pub root: PathBuf,
    #[serde(flatten)]
    pub report: DoctorReport,
}

/// The reports of every checked scope, in the order given, and the items that
/// the lockfiles of two checked scopes both record.
#[derive(Debug, Clone, Serialize)]
pub struct DoctorScopes {
    pub scopes: Vec<ScopedDoctor>,
    /// Sorted by kind, then name. An item here is a note and does not affect
    /// `is_clean()`.
    pub in_both_scopes: Vec<BothScopesItem>,
    /// The support level of each client and kind. It does not affect
    /// `is_clean()`.
    pub support: Vec<crate::support::SupportCell>,
}

impl DoctorScopes {
    /// True when the report of every scope is clean.
    pub fn is_clean(&self) -> bool {
        self.scopes.iter().all(|s| s.report.is_clean())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_vanished_bundle_record_is_a_change_of_the_preview() {
        let mut preview = SourcePreview {
            details: Default::default(),
            source: "s".to_string(),
            items: Vec::new(),
            kept_notes: Vec::new(),
            handshake: Vec::new(),
            adopted: None,
            bundle_changes: Vec::new(),
            vanished_bundles: Vec::new(),
        };
        assert!(!preview.has_changes());
        preview.vanished_bundles.push("old".to_string());
        assert!(preview.has_changes());
    }

    #[test]
    fn doctor_report_is_clean_when_all_buckets_empty() {
        let report = DoctorReport::default();
        assert!(report.is_clean());
    }

    #[test]
    fn doctor_report_not_clean_with_any_drift() {
        let mut report = DoctorReport::default();
        report.missing_outputs.push(MissingOutput {
            kind: ItemKind::Skill,
            name: "x".into(),
            missing_files: vec![PathBuf::from("a")],
        });
        assert!(!report.is_clean());

        let mut report = DoctorReport::default();
        report.modified_files.push(ModifiedFile {
            kind: ItemKind::Skill,
            name: "x".into(),
            files: vec![PathBuf::from("a")],
        });
        assert!(!report.is_clean());

        let mut report = DoctorReport::default();
        report.unreadable_files.push(UnreadableFile {
            kind: ItemKind::Skill,
            name: "x".into(),
            files: vec![PathBuf::from("a")],
            error: "denied".into(),
        });
        assert!(!report.is_clean());

        let mut report = DoctorReport::default();
        report.stale_hashes.push(StaleHash {
            kind: ItemKind::Skill,
            name: "x".into(),
            source: "local:/p".into(),
            stored_hash: None,
            current_hash: Some("abc".into()),
        });
        assert!(!report.is_clean());

        let mut report = DoctorReport::default();
        report.orphan_entries.push(OrphanEntry {
            kind: ItemKind::Skill,
            name: "x".into(),
            source: "local:/p".into(),
            reason: OrphanReason::LocalPathGone,
            error: None,
        });
        assert!(!report.is_clean());
    }

    #[test]
    fn doctor_report_not_clean_with_a_file_at_an_earlier_global_path() {
        let mut report = DoctorReport::default();
        report.earlier_layout.push(EarlierLayoutFile {
            kind: ItemKind::Skill,
            name: "x".into(),
            files: vec![PathBuf::from(".github/skills/x/SKILL.md")],
            missing_files: vec![],
        });
        assert!(!report.is_clean());
    }

    #[test]
    fn doctor_scopes_is_clean_only_when_every_scope_is_clean() {
        let scoped = |scope, report| ScopedDoctor {
            scope,
            root: PathBuf::from("/r"),
            report,
        };
        let mut dirty = DoctorReport::default();
        dirty.interrupted.push(InterruptedItem {
            kind: ItemKind::Rule,
            name: "x".into(),
            pending_files: vec![],
        });
        let mut both = DoctorScopes {
            scopes: vec![
                scoped(Scope::Project, DoctorReport::default()),
                scoped(Scope::Global, DoctorReport::default()),
            ],
            in_both_scopes: vec![BothScopesItem {
                kind: ItemKind::Rule,
                name: "x".into(),
            }],
            support: crate::support::SUPPORT.to_vec(),
        };
        assert!(both.is_clean(), "a note does not make a scope unclean");
        both.scopes[1].report = dirty;
        assert!(!both.is_clean());
    }

    #[test]
    fn doctor_report_not_clean_with_not_registered_mcp() {
        let mut report = DoctorReport::default();
        report.mcp_entries.push(McpDoctorEntry {
            name: "my-mcp".into(),
            client: "claude".into(),
            bundle: "my-bundle".into(),
            status: McpDoctorStatus::NotRegistered,
        });
        assert!(!report.is_clean());
    }

    #[test]
    fn doctor_report_clean_with_an_orphaned_mcp() {
        let mut report = DoctorReport::default();
        report.orphaned_mcps.push(OrphanedMcp {
            name: "my-mcp".into(),
            client: "claude".into(),
            bundle: "gone".into(),
            remove_command: "upskill remove-mcp my-mcp --bundle gone --project".into(),
        });
        assert!(report.is_clean());
    }

    #[test]
    fn doctor_report_clean_with_mcp_cli_not_found_or_query_failed() {
        let mut report = DoctorReport::default();
        report.mcp_entries.push(McpDoctorEntry {
            name: "my-mcp".into(),
            client: "claude".into(),
            bundle: "my-bundle".into(),
            status: McpDoctorStatus::CliNotFound,
        });
        assert!(report.is_clean());

        let mut report = DoctorReport::default();
        report.mcp_entries.push(McpDoctorEntry {
            name: "my-mcp".into(),
            client: "claude".into(),
            bundle: "my-bundle".into(),
            status: McpDoctorStatus::QueryFailed {
                stderr: "some error".into(),
            },
        });
        assert!(report.is_clean());
    }

    #[test]
    fn doctor_report_clean_with_config_missing_or_unreadable_mcp() {
        // Config-write targets whose config file is absent or unreadable are
        // informational "cannot verify" states — they must NOT flip is_clean
        // (issue #241, no false-positive exit 1).
        let mut report = DoctorReport::default();
        report.mcp_entries.push(McpDoctorEntry {
            name: "my-mcp".into(),
            client: "vscode".into(),
            bundle: "my-bundle".into(),
            status: McpDoctorStatus::ConfigMissing,
        });
        report.mcp_entries.push(McpDoctorEntry {
            name: "my-mcp".into(),
            client: "opencode".into(),
            bundle: "my-bundle".into(),
            status: McpDoctorStatus::ConfigUnreadable {
                detail: "expected value at line 1".into(),
            },
        });
        assert!(report.is_clean());
    }

    #[test]
    fn is_change_is_true_for_updated_moved_completed_and_removed_only() {
        let changes = [
            UpdateStatus::Updated {
                old_hash: None,
                new_hash: None,
            },
            UpdateStatus::CompletedInterrupted,
            UpdateStatus::MovedToCurrentLayout {
                kept_old_copy: false,
            },
            UpdateStatus::Removed,
        ];
        for status in &changes {
            assert!(status.is_change(), "{status:?}");
        }
        let others = [
            UpdateStatus::UpToDate,
            UpdateStatus::SkippedModified { files: vec![] },
            UpdateStatus::NotApplied {
                action: PreviewAction::Update,
            },
            UpdateStatus::SourceSkipped {
                cause: SkipCause::Unreachable,
            },
        ];
        for status in &others {
            assert!(!status.is_change(), "{status:?}");
        }
    }

    #[test]
    fn changed_items_counts_an_item_once() {
        let mut report = UpdateReport::default();
        for status in [
            UpdateStatus::Updated {
                old_hash: None,
                new_hash: None,
            },
            UpdateStatus::Updated {
                old_hash: None,
                new_hash: None,
            },
        ] {
            report.items.push(UpdatedItem {
                kind: ItemKind::Skill,
                name: "x".into(),
                source: "s".into(),
                status,
            });
        }
        report.items.push(UpdatedItem {
            kind: ItemKind::Skill,
            name: "y".into(),
            source: "s".into(),
            status: UpdateStatus::UpToDate,
        });
        assert_eq!(report.changed_items(), 1);
    }

    #[test]
    fn changed_items_tells_two_kinds_with_one_name_apart() {
        let mut report = UpdateReport::default();
        for kind in [ItemKind::Skill, ItemKind::Agent] {
            report.items.push(UpdatedItem {
                kind,
                name: "x".into(),
                source: "s".into(),
                status: UpdateStatus::Removed,
            });
        }
        assert_eq!(report.changed_items(), 2);
    }
}
