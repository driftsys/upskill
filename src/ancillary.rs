//! Ancillary file management for the v0.2 install pipeline.
//!
//! Per [ADR-0003](../../docs/adr/0003-generation-pipeline.md) §"Ancillary
//! file handling" and format-spec §7.5. The pipeline writes per-client item
//! output (rules / skills / agents) to the paths in §7; some clients also
//! need a single one-time hand-shake file at the consumer-project root for
//! discovery to work. Those files are managed here, separately from the
//! per-item generation pipeline:
//!
//! - **`CLAUDE.md`** — project scope only, created once with `@AGENTS.md`
//!   content if absent.
//!   Bridges Claude Code (which does not natively read `AGENTS.md`) to the
//!   project-level instructions Claude users expect to live in `AGENTS.md`.
//!   Never overwritten — protects user customisations.
//!
//! - **`opencode.json`** — when the post-run lockfile records a rule of the
//!   run (also a skipped rule with a previous entry), the project-scope glob
//!   `.agents/rules/**/RULE.md` is added to the `instructions[]` array.
//!   Idempotent (existing entry → no-op); unknown keys preserved. opencode
//!   discovers rules through this glob; without it, rules under
//!   `.agents/rules/` are invisible. In the global scope the file is the
//!   global opencode config, and it gets one absolute path per rule that the
//!   install writes instead of the glob (`sync_opencode_global_rules`).
//!
//! - **`.vscode/settings.json`** — project scope only, when the post-run
//!   lockfile records a rule of the run (also a skipped rule with an entry),
//!   the entry `".github/instructions": true` is added to the
//!   `chat.instructionsFilesLocations` object. VS Code Copilot uses this map
//!   (`Record<string, boolean>`) to discover instruction files. The default
//!   already includes `.github/instructions`, but writing it explicitly
//!   documents the project dependency. Idempotent and respectful of an
//!   existing user value (true *or* false) for the same path. Unknown keys
//!   preserved.
//!
//! Global installs write no `CLAUDE.md` or `.vscode/settings.json`, nor
//! preview them in a dry run. Files created by earlier versions stay in place.

use anyhow::{Context, Result};
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use crate::model::bundle::{McpLocal, McpRemote};
use crate::plugin::{PluginOutcome, PluginScope};

/// Filename written at the consumer-project root.
const CLAUDE_MD: &str = "CLAUDE.md";

/// Content the bridge file ships with. The single `@AGENTS.md` line is the
/// Claude Code "load this file" directive; everything Claude Code needs at
/// the project level is then expected to live in `AGENTS.md`.
const CLAUDE_MD_BRIDGE: &str = "@AGENTS.md\n";

/// opencode config filename.
const OPENCODE_JSON: &str = "opencode.json";

/// Keys of `opencode.json` that hold plugin entries. opencode reads both;
/// upskill writes `PLUGINS_KEY` and accepts either when it looks up or
/// removes an entry.
const PLUGIN_KEYS: [&str; 2] = ["plugin", "plugins"];
const PLUGINS_KEY: &str = "plugins";

/// Directory of the opencode config file for a scope.
///
/// - Project scope: `root`, the project root.
/// - Global scope: `$XDG_CONFIG_HOME/opencode`, or `<root>/.config/opencode`
///   when `XDG_CONFIG_HOME` is unset, empty or not an absolute path. `root`
///   is the home directory in the global scope.
///
/// A trial with opencode 2.1.4 confirmed `<root>/.config/opencode` as the global
/// directory and showed that `<root>/opencode.json` is ignored (ADR-0008). In
/// the trials of issue #581, opencode loaded the `instructions` of the
/// `XDG_CONFIG_HOME` location; no trial tested the plugin or MCP entries
/// there.
pub fn opencode_config_dir(scope: PluginScope, root: &Path) -> PathBuf {
    opencode_config_dir_with(scope, root, std::env::var_os("XDG_CONFIG_HOME"))
}

fn opencode_config_dir_with(
    scope: PluginScope,
    root: &Path,
    xdg_config_home: Option<std::ffi::OsString>,
) -> PathBuf {
    match scope {
        PluginScope::Project => root.to_path_buf(),
        PluginScope::User => opencode_xdg_config_dir(xdg_config_home)
            .unwrap_or_else(|| opencode_home_config_dir(root)),
    }
}

fn opencode_xdg_config_dir(xdg_config_home: Option<std::ffi::OsString>) -> Option<PathBuf> {
    xdg_config_home
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .map(|xdg| xdg.join("opencode"))
}

fn opencode_home_config_dir(home: &Path) -> PathBuf {
    home.join(".config").join("opencode")
}

fn opencode_json_path(scope: PluginScope, root: &Path) -> PathBuf {
    opencode_config_dir(scope, root).join(OPENCODE_JSON)
}

/// Glob entry added to opencode's `instructions[]` in the project scope so rules under
/// `.agents/rules/` are discovered (opencode walks the glob, which dot-aware
/// matches the hidden `.agents/` directory per ADR-0003 implementation note).
const OPENCODE_RULES_GLOB: &str = ".agents/rules/**/RULE.md";

/// VS Code workspace settings file at the consumer-project root.
const VSCODE_SETTINGS: &str = ".vscode/settings.json";

/// VS Code Copilot setting key whose value is a `Record<string, boolean>`
/// mapping path globs to whether VS Code searches them for instruction
/// files.
const VSCODE_INSTRUCTIONS_KEY: &str = "chat.instructionsFilesLocations";

/// Path entry inserted into `chat.instructionsFilesLocations` so VS Code
/// Copilot picks up generated rule files at `.github/instructions/`. This is
/// the Copilot rule path of the project scope (format-spec §7). In the global
/// scope the rule files are written to `.copilot/instructions/`, which this
/// entry does not point at.
const VSCODE_INSTRUCTIONS_PATH: &str = ".github/instructions";

/// Outcome of a single ancillary write, surfaced for callers that want to
/// log or report what happened.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AncillaryAction {
    /// File did not exist; we created it.
    Created,
    /// File already existed; we updated it (e.g., appended an entry).
    Updated,
    /// File already existed and required no change.
    Preserved,
}

/// A hand-shake file write that has been computed but not yet performed.
///
/// The `ensure_*` functions and `pending_handshake_changes` both build their
/// result from this type, so the files they write and the files they report
/// are always the same.
struct PendingWrite {
    /// Path of the file, including `target`.
    path: PathBuf,
    /// Full new content of the file.
    content: String,
    /// `Created` when the file is absent, `Updated` when it exists.
    action: AncillaryAction,
}

impl PendingWrite {
    fn json(path: PathBuf, value: &Value, action: AncillaryAction) -> Result<Self> {
        let json = serde_json::to_string_pretty(value).context("serialize JSON")?;
        Ok(Self {
            path,
            content: format!("{json}\n"),
            action,
        })
    }

    /// Create the parent directory when needed, then write the content.
    fn apply(&self) -> Result<AncillaryAction> {
        if let Some(parent) = self.path.parent() {
            std::fs::create_dir_all(parent)
                .with_context(|| format!("create dir {}", parent.display()))?;
        }
        std::fs::write(&self.path, &self.content)
            .with_context(|| format!("write {}", self.path.display()))?;
        Ok(self.action)
    }
}

/// Apply a computed write, or report `Preserved` when nothing changes.
fn apply_pending(pending: Option<PendingWrite>) -> Result<AncillaryAction> {
    match pending {
        Some(write) => write.apply(),
        None => Ok(AncillaryAction::Preserved),
    }
}

/// The hand-shake files that `ensure_claude_bridge`,
/// `ensure_opencode_rules_registered` and
/// `ensure_vscode_instructions_registered` would create or change, as paths
/// relative to `target`, sorted. Writes nothing.
///
/// Returns the same errors as the `ensure_*` functions when an existing file
/// cannot be read or has an unsupported shape.
///
/// In the global scope opencode gets one absolute path per rule in
/// `opencode_rules`, the names of the rules that this install writes for
/// opencode, and loses the path of each rule in `dropped`, the rules that stop
/// targeting opencode (see `sync_opencode_global_rules`), instead of the
/// glob. The global opencode config file is listed when an entry would be
/// added or deleted, and is not read when both sets are empty; the path is
/// relative to `target` when the file is inside it. Neither set is used in
/// the project scope.
///
/// The global scope has no `CLAUDE.md` and no `.vscode/settings.json` (#518):
/// Claude Code reads `~/.claude/rules` and Copilot CLI reads
/// `~/.copilot/instructions` without a hand-shake file.
pub fn pending_handshake_changes(
    target: &Path,
    scope: PluginScope,
    has_rules: bool,
    opencode_rules: &BTreeSet<String>,
    dropped: &BTreeSet<String>,
) -> Result<Vec<PathBuf>> {
    pending_handshake_changes_with(
        target,
        scope,
        has_rules,
        opencode_rules,
        dropped,
        std::env::var_os("XDG_CONFIG_HOME"),
    )
}

fn pending_handshake_changes_with(
    target: &Path,
    scope: PluginScope,
    has_rules: bool,
    opencode_rules: &BTreeSet<String>,
    dropped: &BTreeSet<String>,
    xdg_config_home: Option<std::ffi::OsString>,
) -> Result<Vec<PathBuf>> {
    let pending = match scope {
        PluginScope::Project => [
            claude_bridge_pending(target),
            opencode_rules_pending(target, has_rules)?,
            vscode_instructions_pending(target, has_rules)?,
        ],
        PluginScope::User => [
            None,
            opencode_global_rules_pending(
                &opencode_config_dir_with(scope, target, xdg_config_home).join(OPENCODE_JSON),
                target,
                opencode_rules,
                dropped,
            )?,
            None,
        ],
    };
    let mut paths: Vec<PathBuf> = pending
        .into_iter()
        .flatten()
        .map(|write| {
            write
                .path
                .strip_prefix(target)
                .map(Path::to_path_buf)
                .unwrap_or(write.path)
        })
        .collect();
    paths.sort();
    Ok(paths)
}

/// Ensure `<target>/CLAUDE.md` exists with the bridge content.
///
/// - Absent → created with `CLAUDE_MD_BRIDGE`.
/// - Present → never modified, regardless of content. A user (or a previous
///   `upskill` run) may have customised the file; preserving it is part of
///   the contract per ADR-0003.
pub fn ensure_claude_bridge(target: &Path) -> Result<AncillaryAction> {
    apply_pending(claude_bridge_pending(target))
}

fn claude_bridge_pending(target: &Path) -> Option<PendingWrite> {
    let path = target.join(CLAUDE_MD);
    if path.exists() {
        return None;
    }
    Some(PendingWrite {
        path,
        content: CLAUDE_MD_BRIDGE.to_string(),
        action: AncillaryAction::Created,
    })
}

/// Ensure `<target>/opencode.json` lists `.agents/rules/**/RULE.md` in
/// `instructions[]` so opencode can discover rule files. No-op when the
/// install contains no rules. This is the project scope; the global scope
/// uses [`sync_opencode_global_rules`].
///
/// Behaviour:
/// - `has_rules == false` → `Preserved`, file untouched.
/// - File absent + has_rules → `Created` with
///   `{"instructions": [".agents/rules/**/RULE.md"]}`.
/// - File present and entry already in `instructions[]` → `Preserved`.
/// - File present without `instructions` → `Updated`, array added; other
///   keys preserved.
/// - File present with `instructions` lacking the entry → `Updated`,
///   entry appended; existing entries preserved.
///
/// `instructions` MUST be an array; if the existing file has it set to a
/// non-array value, this function returns an error rather than clobbering
/// user data.
pub fn ensure_opencode_rules_registered(target: &Path, has_rules: bool) -> Result<AncillaryAction> {
    apply_pending(opencode_rules_pending(target, has_rules)?)
}

fn opencode_rules_pending(target: &Path, has_rules: bool) -> Result<Option<PendingWrite>> {
    if !has_rules {
        return Ok(None);
    }

    let path = target.join(OPENCODE_JSON);
    match std::fs::read_to_string(&path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            let new_doc = json!({ "instructions": [OPENCODE_RULES_GLOB] });
            PendingWrite::json(path, &new_doc, AncillaryAction::Created).map(Some)
        }
        Err(e) => Err(e).with_context(|| format!("read {}", path.display())),
        Ok(raw) => {
            let mut doc: Value =
                serde_json::from_str(&raw).with_context(|| format!("parse {}", path.display()))?;
            if !doc.is_object() {
                anyhow::bail!("{}: top-level value must be an object", path.display());
            }

            let obj = doc.as_object_mut().expect("checked is_object");
            match obj.get_mut("instructions") {
                None => {
                    obj.insert("instructions".to_string(), json!([OPENCODE_RULES_GLOB]));
                }
                Some(existing) => {
                    let arr = existing.as_array_mut().with_context(|| {
                        format!("{}: `instructions` must be an array", path.display())
                    })?;
                    if arr.iter().any(|v| v.as_str() == Some(OPENCODE_RULES_GLOB)) {
                        return Ok(None);
                    }
                    arr.push(json!(OPENCODE_RULES_GLOB));
                }
            }

            PendingWrite::json(path, &doc, AncillaryAction::Updated).map(Some)
        }
    }
}

/// The `instructions` entry of the global opencode config for the rule
/// `name`: the absolute path of its generated file under `root`, the global
/// root. The path is built from separate components, so that one separator
/// style results on every platform.
///
/// A trial with opencode 2.1.4 on macOS showed that the global config expands
/// neither `**` nor a wildcard in a directory segment. It loads a single
/// absolute path. Other platforms were not tested (ADR-0008, issue #581).
fn opencode_global_rule_entry(root: &Path, name: &str) -> String {
    root.join(".agents")
        .join("rules")
        .join(name)
        .join("RULE.md")
        .to_string_lossy()
        .into_owned()
}

/// Add the entries of the rules in `add` to the `instructions` array of the
/// global opencode config, delete the entries of the rules in `remove`, and
/// write the file when that changes it. `root` is the global root (the home
/// directory); the file is `<opencode config dir>/opencode.json`.
///
/// For each name the entry is the absolute path
/// `<root>/.agents/rules/<name>/RULE.md`. Only the entries of the names in
/// `add` and `remove` are touched: every other entry, also one of the same
/// form for another rule, and every other key is kept. The file is not read
/// when both sets are empty.
///
/// - Nothing to add and nothing to remove → `Preserved`, file not read.
/// - File absent and nothing to add → `Preserved`, nothing is created.
/// - File absent → `Created`.
/// - Entries already as wanted → `Preserved`.
/// - Otherwise → `Updated`.
///
/// `instructions` MUST be an array when the file has it; otherwise this
/// function returns an error and leaves the file as it is.
pub fn sync_opencode_global_rules(
    root: &Path,
    add: &BTreeSet<String>,
    remove: &BTreeSet<String>,
) -> Result<AncillaryAction> {
    apply_pending(opencode_global_rules_pending(
        &opencode_json_path(PluginScope::User, root),
        root,
        add,
        remove,
    )?)
}

/// Apply both instruction changes together and restore the old config if
/// the caller cannot commit the accompanying lockfile.
pub(crate) fn commit_with_opencode_global_rules(
    root: &Path,
    add: &BTreeSet<String>,
    remove: &BTreeSet<String>,
    commit: impl FnOnce() -> Result<()>,
) -> Result<()> {
    let path = opencode_json_path(PluginScope::User, root);
    let Some(write) = opencode_global_rules_pending(&path, root, add, remove)? else {
        return commit();
    };
    let (path, backup, permissions) = match write.action {
        AncillaryAction::Updated => {
            // Respect a read-only config, even on systems that allow its
            // replacement, and update the referent of a symlink.
            let path = path
                .canonicalize()
                .with_context(|| format!("resolve {}", path.display()))?;
            let file = std::fs::OpenOptions::new()
                .write(true)
                .open(&path)
                .with_context(|| format!("write {}", path.display()))?;
            let mode = file.metadata()?.permissions();
            let contents =
                std::fs::read(&path).with_context(|| format!("read {}", path.display()))?;
            let backup = stage_opencode_config(&path, &contents, Some(mode.clone()))?;
            (path, Some(backup), Some(mode))
        }
        AncillaryAction::Created => {
            let parent = path.parent().context("missing opencode config parent")?;
            std::fs::create_dir_all(parent)
                .with_context(|| format!("create dir {}", parent.display()))?;
            (path, None, None)
        }
        AncillaryAction::Preserved => unreachable!("a pending write always changes the config"),
    };
    let staged = stage_opencode_config(&path, write.content.as_bytes(), permissions)?;
    if backup.is_some() {
        staged
            .persist(&path)
            .with_context(|| format!("write {}", path.display()))?;
    } else {
        staged
            .persist_noclobber(&path)
            .with_context(|| format!("create {}", path.display()))?;
    }

    if let Err(err) = commit() {
        return match backup {
            Some(backup) => match backup.persist(&path) {
                Ok(_) => Err(err),
                Err(failed) => {
                    let cause = failed.error;
                    let saved = failed.file.into_temp_path().keep().with_context(|| {
                        format!(
                            "preserve the backup of {} after a failed restore ({cause})",
                            path.display()
                        )
                    })?;
                    Err(err.context(format!(
                        "cannot restore {} from {}: {cause}",
                        path.display(),
                        saved.display()
                    )))
                }
            },
            None => match std::fs::remove_file(&path) {
                Ok(()) => Err(err),
                Err(cause) => {
                    Err(err.context(format!("cannot remove {}: {cause}", path.display())))
                }
            },
        };
    }
    Ok(())
}

fn stage_opencode_config(
    path: &Path,
    contents: &[u8],
    permissions: Option<std::fs::Permissions>,
) -> Result<tempfile::NamedTempFile> {
    use std::io::Write;

    let parent = path.parent().context("missing opencode config parent")?;
    let result: Result<_> = (|| {
        let mut file = tempfile::NamedTempFile::new_in(parent)?;
        file.write_all(contents)?;
        if let Some(permissions) = permissions {
            file.as_file().set_permissions(permissions)?;
        }
        Ok(file)
    })();
    result.with_context(|| format!("stage {}", path.display()))
}

/// The names of the rules whose entry the global opencode config under
/// `root` lists: each string in its `instructions` array that is exactly
/// `<root>/.agents/rules/<name>/RULE.md`, as [`sync_opencode_global_rules`]
/// writes it. Entries in another form are ignored. The file is read and
/// parsed once. The set is empty when the file is absent, cannot be read as
/// JSON, or has no `instructions` array.
pub fn opencode_global_rule_names(root: &Path) -> BTreeSet<String> {
    rule_names_in(&opencode_json_path(PluginScope::User, root), root)
}

fn rule_names_in(path: &Path, root: &Path) -> BTreeSet<String> {
    let Ok(raw) = std::fs::read_to_string(path) else {
        return BTreeSet::new();
    };
    let Ok(doc) = serde_json::from_str::<Value>(&raw) else {
        return BTreeSet::new();
    };
    let Some(arr) = doc.get("instructions").and_then(Value::as_array) else {
        return BTreeSet::new();
    };
    let rules_dir = root.join(".agents").join("rules");
    arr.iter()
        .filter_map(Value::as_str)
        .filter_map(|entry| {
            let path = Path::new(entry);
            if path.file_name()? != "RULE.md" {
                return None;
            }
            let dir = path.parent()?;
            if dir.parent()? != rules_dir {
                return None;
            }
            let name = dir.file_name()?.to_str()?;
            // Keep only the exact string that upskill writes, so that an
            // entry with another separator or a trailing separator is not
            // taken as upskill's.
            (opencode_global_rule_entry(root, name) == entry).then(|| name.to_string())
        })
        .collect()
}

/// The change that [`sync_opencode_global_rules`] would make, to the file at
/// `path`. Returns `None` without reading the file when `add` and `remove`
/// are both empty.
fn opencode_global_rules_pending(
    path: &Path,
    root: &Path,
    add: &BTreeSet<String>,
    remove: &BTreeSet<String>,
) -> Result<Option<PendingWrite>> {
    if add.is_empty() && remove.is_empty() {
        return Ok(None);
    }
    let path = path.to_path_buf();
    let wanted: Vec<String> = add
        .iter()
        .map(|name| opencode_global_rule_entry(root, name))
        .collect();
    let unwanted: Vec<String> = remove
        .iter()
        .map(|name| opencode_global_rule_entry(root, name))
        .collect();
    let raw = match std::fs::read_to_string(&path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            if wanted.is_empty() {
                return Ok(None);
            }
            let new_doc = json!({ "instructions": wanted });
            return PendingWrite::json(path, &new_doc, AncillaryAction::Created).map(Some);
        }
        Err(e) => return Err(e).with_context(|| format!("read {}", path.display())),
        Ok(raw) => raw,
    };
    let mut doc: Value =
        serde_json::from_str(&raw).with_context(|| format!("parse {}", path.display()))?;
    let obj = doc
        .as_object_mut()
        .with_context(|| format!("{}: top-level value must be an object", path.display()))?;
    let Some(existing) = obj.get_mut("instructions") else {
        if wanted.is_empty() {
            return Ok(None);
        }
        obj.insert("instructions".to_string(), json!(wanted));
        return PendingWrite::json(path, &doc, AncillaryAction::Updated).map(Some);
    };
    let arr = existing
        .as_array_mut()
        .with_context(|| format!("{}: `instructions` must be an array", path.display()))?;
    let before = arr.clone();
    arr.retain(|v| v.as_str().is_none_or(|s| !unwanted.iter().any(|u| u == s)));
    for entry in wanted {
        if !arr.iter().any(|v| v.as_str() == Some(entry.as_str())) {
            arr.push(json!(entry));
        }
    }
    if *arr == before {
        return Ok(None);
    }
    PendingWrite::json(path, &doc, AncillaryAction::Updated).map(Some)
}

/// Ensure `<target>/.vscode/settings.json` lists `.github/instructions` in
/// `chat.instructionsFilesLocations` so VS Code Copilot discovers generated
/// rule files. No-op when the install contains no rules.
///
/// Behaviour:
/// - `has_rules == false` → `Preserved`, file untouched.
/// - File absent + has_rules → `Created` with
///   `{"chat.instructionsFilesLocations": {".github/instructions": true}}`.
/// - File present without `chat.instructionsFilesLocations` → `Updated`,
///   key added; other keys preserved.
/// - File present with the path entry already (any boolean value) →
///   `Preserved`. We respect `false` because the user explicitly turned the
///   default location off; flipping it back would override their choice.
/// - File present with the key but the path absent → `Updated`, entry
///   appended with `true`; existing entries preserved.
///
/// `chat.instructionsFilesLocations` MUST be an object; if the existing
/// file has it set to a non-object value, this function returns an error
/// rather than clobbering user data. The same applies to the top level of
/// `settings.json`.
///
/// Limitation: `serde_json` parses strict JSON. VS Code natively writes
/// JSONC (line comments, trailing commas) and a user-edited
/// `settings.json` may legally contain either. This function returns an
/// error on those, matching the `opencode.json` handler. Tracked as a
/// follow-up if it bites in practice.
pub fn ensure_vscode_instructions_registered(
    target: &Path,
    has_rules: bool,
) -> Result<AncillaryAction> {
    apply_pending(vscode_instructions_pending(target, has_rules)?)
}

fn vscode_instructions_pending(target: &Path, has_rules: bool) -> Result<Option<PendingWrite>> {
    if !has_rules {
        return Ok(None);
    }

    let path = target.join(VSCODE_SETTINGS);
    match std::fs::read_to_string(&path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            let new_doc = json!({
                VSCODE_INSTRUCTIONS_KEY: { VSCODE_INSTRUCTIONS_PATH: true },
            });
            PendingWrite::json(path, &new_doc, AncillaryAction::Created).map(Some)
        }
        Err(e) => Err(e).with_context(|| format!("read {}", path.display())),
        Ok(raw) => {
            let mut doc: Value =
                serde_json::from_str(&raw).with_context(|| format!("parse {}", path.display()))?;
            if !doc.is_object() {
                anyhow::bail!("{}: top-level value must be an object", path.display());
            }

            let obj = doc.as_object_mut().expect("checked is_object");
            match obj.get_mut(VSCODE_INSTRUCTIONS_KEY) {
                None => {
                    obj.insert(
                        VSCODE_INSTRUCTIONS_KEY.to_string(),
                        json!({ VSCODE_INSTRUCTIONS_PATH: true }),
                    );
                }
                Some(existing) => {
                    let map = existing.as_object_mut().with_context(|| {
                        format!(
                            "{}: `{}` must be an object",
                            path.display(),
                            VSCODE_INSTRUCTIONS_KEY
                        )
                    })?;
                    if map.contains_key(VSCODE_INSTRUCTIONS_PATH) {
                        return Ok(None);
                    }
                    map.insert(VSCODE_INSTRUCTIONS_PATH.to_string(), json!(true));
                }
            }

            PendingWrite::json(path, &doc, AncillaryAction::Updated).map(Some)
        }
    }
}

/// Write a plugin URI to the `plugins[]` array in the opencode config file
/// of `scope` (see [`opencode_config_dir`]).
///
/// Idempotent: if the URI is already present under `plugins` or under the older
/// `plugin` key, no change is made.
/// Creates the file if absent. Returns `PluginOutcome::Failed` if the file
/// exists but is not a JSON object or `plugins` is not an array.
pub fn write_opencode_plugin_uri(
    target: &Path,
    scope: PluginScope,
    plugin_uri: &str,
) -> PluginOutcome {
    let path = opencode_json_path(scope, target);
    match std::fs::read_to_string(&path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            let new_doc = json!({ PLUGINS_KEY: [plugin_uri] });
            if let Err(e) = write_pretty_json(&path, &new_doc) {
                return PluginOutcome::Failed {
                    exit_code: None,
                    stderr: e.to_string(),
                };
            }
            PluginOutcome::Success
        }
        Err(e) => PluginOutcome::Failed {
            exit_code: None,
            stderr: format!("read {}: {e}", path.display()),
        },
        Ok(raw) => {
            let mut doc: Value = match serde_json::from_str(&raw) {
                Ok(v) => v,
                Err(e) => {
                    return PluginOutcome::Failed {
                        exit_code: None,
                        stderr: format!("parse {}: {e}", path.display()),
                    };
                }
            };
            if !doc.is_object() {
                return PluginOutcome::Failed {
                    exit_code: None,
                    stderr: format!("{}: top-level value must be an object", path.display()),
                };
            }

            let obj = doc.as_object_mut().expect("checked is_object");
            if obj.get(PLUGINS_KEY).is_some_and(|v| !v.is_array()) {
                return PluginOutcome::Failed {
                    exit_code: None,
                    stderr: format!("{}: `plugins` must be an array", path.display()),
                };
            }
            let in_legacy_key = obj
                .get("plugin")
                .and_then(Value::as_array)
                .is_some_and(|a| a.iter().any(|v| v.as_str() == Some(plugin_uri)));
            if in_legacy_key {
                return PluginOutcome::Success;
            }
            match obj.get_mut(PLUGINS_KEY) {
                None => {
                    obj.insert(PLUGINS_KEY.to_string(), json!([plugin_uri]));
                }
                Some(existing) => {
                    let Some(arr) = existing.as_array_mut() else {
                        return PluginOutcome::Failed {
                            exit_code: None,
                            stderr: format!("{}: `plugins` must be an array", path.display()),
                        };
                    };
                    if arr.iter().any(|v| v.as_str() == Some(plugin_uri)) {
                        return PluginOutcome::Success;
                    }
                    arr.push(json!(plugin_uri));
                }
            }

            if let Err(e) = write_pretty_json(&path, &doc) {
                return PluginOutcome::Failed {
                    exit_code: None,
                    stderr: e.to_string(),
                };
            }
            PluginOutcome::Success
        }
    }
}

/// True when the `plugin[]` or `plugins[]` array of the opencode config file
/// of `scope` holds `identifier`. False when the file is absent, cannot be
/// read or parsed, or has no such entry.
pub fn opencode_plugin_listed(target: &Path, scope: PluginScope, identifier: &str) -> bool {
    opencode_plugin_listed_at(&opencode_json_path(scope, target), identifier)
}

/// `opencode plugin add` writes to the global config even in a project.
pub(crate) fn opencode_module_listed(home: Option<&Path>, identifier: &str) -> bool {
    opencode_xdg_config_dir(std::env::var_os("XDG_CONFIG_HOME"))
        .or_else(|| home.map(opencode_home_config_dir))
        .is_some_and(|dir| opencode_plugin_listed_at(&dir.join(OPENCODE_JSON), identifier))
}

fn opencode_plugin_listed_at(path: &Path, identifier: &str) -> bool {
    let Ok(raw) = std::fs::read_to_string(path) else {
        return false;
    };
    let Ok(doc) = serde_json::from_str::<Value>(&raw) else {
        return false;
    };
    PLUGIN_KEYS.iter().any(|key| {
        doc.get(key)
            .and_then(Value::as_array)
            .is_some_and(|a| a.iter().any(|v| v.as_str() == Some(identifier)))
    })
}

/// Remove a plugin URI from the `plugin[]` and `plugins[]` arrays of the
/// opencode config file of `scope`.
///
/// No-op if the file is absent or the URI is in neither array.
pub fn remove_opencode_plugin_uri(
    target: &Path,
    scope: PluginScope,
    plugin_uri: &str,
) -> Result<()> {
    let path = opencode_json_path(scope, target);
    let raw = match std::fs::read_to_string(&path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(e).with_context(|| format!("read {}", path.display())),
        Ok(r) => r,
    };

    let mut doc: Value =
        serde_json::from_str(&raw).with_context(|| format!("parse {}", path.display()))?;

    let Some(obj) = doc.as_object_mut() else {
        anyhow::bail!("{}: top-level value must be an object", path.display());
    };

    // Both keys are processed and the file is written before an error for a
    // non-array key is reported, so a removal in one key is not lost.
    let mut changed = false;
    let mut first_error = None;
    for key in PLUGIN_KEYS {
        if let Some(existing) = obj.get_mut(key) {
            let Some(arr) = existing.as_array_mut() else {
                first_error.get_or_insert_with(|| {
                    anyhow::anyhow!("{}: `{key}` must be an array", path.display())
                });
                continue;
            };
            let before = arr.len();
            arr.retain(|v| v.as_str() != Some(plugin_uri));
            changed |= arr.len() < before;
        }
    }
    if changed {
        write_pretty_json(&path, &doc)?;
    }
    if let Some(err) = first_error {
        return Err(err);
    }

    Ok(())
}

// ---------------------------------------------------------------------------
// MCP config-write fallbacks (ADR-0010, issue #237)
//
// Each MCP target has its own config file and root key; the CLI is preferred
// and these writers run only when the target's CLI is absent. All writes are
// merge-preserving via `upsert_mcp_server` and never expand `${VAR}` values.
// ---------------------------------------------------------------------------

/// Filename Claude Code reads for project-scoped MCP servers (root key
/// `mcpServers`).
const CLAUDE_MCP_JSON: &str = ".mcp.json";
/// Filename VS Code reads for workspace MCP servers (root key `servers`).
const VSCODE_MCP_JSON: &str = ".vscode/mcp.json";
/// User-scope file the GitHub Copilot CLI reads (root key `mcpServers`).
/// Copilot has no documented project-scope config file, so the fallback is
/// always user-scope (issue #237 caveat).
const COPILOT_MCP_CONFIG: &str = ".copilot/mcp-config.json";

/// Resolve `~/.copilot/mcp-config.json`. `None` when neither `HOME` nor
/// `USERPROFILE` is set.
fn copilot_mcp_config_path() -> Option<std::path::PathBuf> {
    crate::source::home_dir().map(|home| home.join(COPILOT_MCP_CONFIG))
}

// -- Claude / Copilot share the `{ "<root>": { "<name>": { … } } }` shape --

/// `mcpServers`-style server object for a local (stdio) descriptor:
/// `{ command, args?, env? }`.
pub(crate) fn mcp_servers_local_value(local: &McpLocal) -> Value {
    let mut server = serde_json::Map::new();
    server.insert("command".into(), json!(local.command));
    if !local.args.is_empty() {
        server.insert("args".into(), json!(local.args));
    }
    if !local.env.is_empty() {
        server.insert("env".into(), json!(local.env));
    }
    Value::Object(server)
}

/// `mcpServers`-style server object for a remote descriptor:
/// `{ type, url, headers? }`.
pub(crate) fn mcp_servers_remote_value(remote: &McpRemote) -> Value {
    let mut server = serde_json::Map::new();
    server.insert("type".into(), json!(remote.transport_type));
    server.insert("url".into(), json!(remote.url));
    if !remote.headers.is_empty() {
        server.insert("headers".into(), json!(remote.headers));
    }
    Value::Object(server)
}

/// Write a local (stdio) MCP server into `<target>/.mcp.json` under
/// `mcpServers.<name>`. Merge-preserving; creates the file if absent.
/// Used as the fallback when the `claude` CLI is not on PATH.
pub fn write_claude_mcp_local(target: &Path, name: &str, local: &McpLocal) -> PluginOutcome {
    upsert_mcp_server(
        &target.join(CLAUDE_MCP_JSON),
        "mcpServers",
        name,
        mcp_servers_local_value(local),
    )
}

/// Write a remote MCP server into `<target>/.mcp.json` under
/// `mcpServers.<name>`. Merge-preserving; creates the file if absent.
pub fn write_claude_mcp_remote(target: &Path, name: &str, remote: &McpRemote) -> PluginOutcome {
    upsert_mcp_server(
        &target.join(CLAUDE_MCP_JSON),
        "mcpServers",
        name,
        mcp_servers_remote_value(remote),
    )
}

/// Write a local (stdio) MCP server into `~/.copilot/mcp-config.json` under
/// `mcpServers.<name>` (Copilot's user-scope file). Fallback when the
/// `copilot` CLI is not on PATH.
pub fn write_copilot_mcp_local(name: &str, local: &McpLocal) -> PluginOutcome {
    let Some(path) = copilot_mcp_config_path() else {
        return PluginOutcome::Failed {
            exit_code: None,
            stderr: "could not determine HOME for ~/.copilot/mcp-config.json".into(),
        };
    };
    upsert_mcp_server(&path, "mcpServers", name, mcp_servers_local_value(local))
}

/// Write a remote MCP server into `~/.copilot/mcp-config.json` under
/// `mcpServers.<name>`.
pub fn write_copilot_mcp_remote(name: &str, remote: &McpRemote) -> PluginOutcome {
    let Some(path) = copilot_mcp_config_path() else {
        return PluginOutcome::Failed {
            exit_code: None,
            stderr: "could not determine HOME for ~/.copilot/mcp-config.json".into(),
        };
    };
    upsert_mcp_server(&path, "mcpServers", name, mcp_servers_remote_value(remote))
}

// -- VS Code: `.vscode/mcp.json`, root key `servers`, stdio typed `"stdio"` --

/// VS Code server object for a local (stdio) descriptor:
/// `{ type: "stdio", command, args?, env? }`.
fn vscode_local_value(local: &McpLocal) -> Value {
    let mut server = serde_json::Map::new();
    server.insert("type".into(), json!("stdio"));
    server.insert("command".into(), json!(local.command));
    if !local.args.is_empty() {
        server.insert("args".into(), json!(local.args));
    }
    if !local.env.is_empty() {
        server.insert("env".into(), json!(local.env));
    }
    Value::Object(server)
}

/// VS Code server object for a remote descriptor: `{ type, url, headers? }`
/// where `type` is the `http`/`sse` transport value.
fn vscode_remote_value(remote: &McpRemote) -> Value {
    let mut server = serde_json::Map::new();
    server.insert("type".into(), json!(remote.transport_type));
    server.insert("url".into(), json!(remote.url));
    if !remote.headers.is_empty() {
        server.insert("headers".into(), json!(remote.headers));
    }
    Value::Object(server)
}

/// Write a local (stdio) MCP server into `<target>/.vscode/mcp.json` under
/// `servers.<name>`. Merge-preserving; fallback when `code` is not on PATH.
pub fn write_vscode_mcp_local(target: &Path, name: &str, local: &McpLocal) -> PluginOutcome {
    upsert_mcp_server(
        &target.join(VSCODE_MCP_JSON),
        "servers",
        name,
        vscode_local_value(local),
    )
}

/// Write a remote MCP server into `<target>/.vscode/mcp.json` under
/// `servers.<name>`.
pub fn write_vscode_mcp_remote(target: &Path, name: &str, remote: &McpRemote) -> PluginOutcome {
    upsert_mcp_server(
        &target.join(VSCODE_MCP_JSON),
        "servers",
        name,
        vscode_remote_value(remote),
    )
}

// -- opencode: `opencode.json`, root key `mcp`, distinct field shape --

/// opencode server object for a local descriptor: `{ type: "local",
/// command: [command, args…], environment? }`. opencode folds command+args
/// into one array and names the env map `environment`.
fn opencode_local_value(local: &McpLocal) -> Value {
    let mut command = Vec::with_capacity(local.args.len() + 1);
    command.push(local.command.clone());
    command.extend(local.args.iter().cloned());

    let mut server = serde_json::Map::new();
    server.insert("type".into(), json!("local"));
    server.insert("command".into(), json!(command));
    if !local.env.is_empty() {
        server.insert("environment".into(), json!(local.env));
    }
    Value::Object(server)
}

/// opencode server object for a remote descriptor: `{ type: "remote", url,
/// headers? }`.
fn opencode_remote_value(remote: &McpRemote) -> Value {
    let mut server = serde_json::Map::new();
    server.insert("type".into(), json!("remote"));
    server.insert("url".into(), json!(remote.url));
    if !remote.headers.is_empty() {
        server.insert("headers".into(), json!(remote.headers));
    }
    Value::Object(server)
}

/// Write a local MCP server into the opencode config file of `scope` under
/// `mcp.<name>`. Merge-preserving (opencode.json also holds
/// `instructions`/`plugins`); this is opencode's only configuration path — it
/// has no `mcp add` CLI verb.
pub fn write_opencode_mcp_local(
    target: &Path,
    scope: PluginScope,
    name: &str,
    local: &McpLocal,
) -> PluginOutcome {
    upsert_mcp_server(
        &opencode_json_path(scope, target),
        "mcp",
        name,
        opencode_local_value(local),
    )
}

/// Write a remote MCP server into the opencode config file of `scope` under
/// `mcp.<name>`.
pub fn write_opencode_mcp_remote(
    target: &Path,
    scope: PluginScope,
    name: &str,
    remote: &McpRemote,
) -> PluginOutcome {
    upsert_mcp_server(
        &opencode_json_path(scope, target),
        "mcp",
        name,
        opencode_remote_value(remote),
    )
}

/// Shared merge: insert `server` at `<root_key>.<name>` in `path`,
/// preserving any other top-level keys and any sibling servers. Creates the
/// file (and parent dirs) when absent.
fn upsert_mcp_server(path: &Path, root_key: &str, name: &str, server: Value) -> PluginOutcome {
    let mut doc: Value = match std::fs::read_to_string(path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => json!({}),
        Err(e) => {
            return PluginOutcome::Failed {
                exit_code: None,
                stderr: format!("read {}: {e}", path.display()),
            };
        }
        Ok(raw) => match serde_json::from_str(&raw) {
            Ok(v) => v,
            Err(e) => {
                return PluginOutcome::Failed {
                    exit_code: None,
                    stderr: format!("parse {}: {e}", path.display()),
                };
            }
        },
    };

    if !doc.is_object() {
        return PluginOutcome::Failed {
            exit_code: None,
            stderr: format!("{}: top-level value must be an object", path.display()),
        };
    }
    let obj = doc.as_object_mut().expect("checked is_object");
    let servers = obj
        .entry(root_key)
        .or_insert_with(|| Value::Object(serde_json::Map::new()));
    let Some(servers) = servers.as_object_mut() else {
        return PluginOutcome::Failed {
            exit_code: None,
            stderr: format!("{}: `{root_key}` must be an object", path.display()),
        };
    };
    servers.insert(name.to_string(), server);

    if let Err(e) = write_pretty_json(path, &doc) {
        return PluginOutcome::Failed {
            exit_code: None,
            stderr: e.to_string(),
        };
    }
    PluginOutcome::Success
}

/// Remove an MCP server from `<target>/.mcp.json`. No-op if absent.
pub fn remove_claude_mcp(target: &Path, name: &str) -> Result<()> {
    remove_mcp_server(&target.join(CLAUDE_MCP_JSON), "mcpServers", name)
}

/// Remove an MCP server from `<target>/.vscode/mcp.json`. No-op if absent.
pub fn remove_vscode_mcp(target: &Path, name: &str) -> Result<()> {
    remove_mcp_server(&target.join(VSCODE_MCP_JSON), "servers", name)
}

/// Remove an MCP server from the `mcp` map of the opencode config file of
/// `scope`. No-op if absent.
pub fn remove_opencode_mcp(target: &Path, scope: PluginScope, name: &str) -> Result<()> {
    remove_mcp_server(&opencode_json_path(scope, target), "mcp", name)
}

/// Remove an MCP server from `~/.copilot/mcp-config.json`. No-op if absent or
/// if HOME is unset.
pub fn remove_copilot_mcp(name: &str) -> Result<()> {
    match copilot_mcp_config_path() {
        Some(path) => remove_mcp_server(&path, "mcpServers", name),
        None => Ok(()),
    }
}

/// Shared removal: drop `<root_key>.<name>` from `path`. No-op if the file is
/// absent. Preserves all other keys and servers.
fn remove_mcp_server(path: &Path, root_key: &str, name: &str) -> Result<()> {
    let raw = match std::fs::read_to_string(path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(e).with_context(|| format!("read {}", path.display())),
        Ok(r) => r,
    };
    let mut doc: Value =
        serde_json::from_str(&raw).with_context(|| format!("parse {}", path.display()))?;
    if let Some(servers) = doc.get_mut(root_key).and_then(Value::as_object_mut) {
        servers.remove(name);
    }
    write_pretty_json(path, &doc)
}

// ---------------------------------------------------------------------------
// MCP doctor reconciliation for config-write targets (issue #237, #241)
// ---------------------------------------------------------------------------

/// Result of probing a config-write target's file for a named MCP server.
/// Lets `doctor` distinguish "configured", "drifted", "file absent", and
/// "file unreadable" instead of collapsing the last three into a silent skip
/// (issue #241).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum McpConfigState {
    /// The server is present in the target's config file.
    Present,
    /// The config file exists but the server entry is gone (genuine drift).
    Missing,
    /// The config file does not exist — state undetermined (the server may be
    /// configured via the client's own CLI in a store upskill cannot read).
    FileAbsent,
    /// The config file exists but could not be read or parsed as JSON.
    Unreadable(String),
}

/// Doctor query: is `<root_key>.<name>` present in the JSON config at `path`?
/// Distinguishes absent from unreadable so `doctor` can surface a broken or
/// missing config instead of silently skipping it.
fn mcp_config_state(path: &Path, root_key: &str, name: &str) -> McpConfigState {
    let raw = match std::fs::read_to_string(path) {
        Ok(raw) => raw,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return McpConfigState::FileAbsent,
        Err(e) => return McpConfigState::Unreadable(e.to_string()),
    };
    let doc: Value = match serde_json::from_str(&raw) {
        Ok(doc) => doc,
        Err(e) => return McpConfigState::Unreadable(e.to_string()),
    };
    if doc
        .get(root_key)
        .and_then(Value::as_object)
        .is_some_and(|m| m.contains_key(name))
    {
        McpConfigState::Present
    } else {
        McpConfigState::Missing
    }
}

/// Doctor state for a VS Code MCP entry (`.vscode/mcp.json` `servers.<name>`).
pub fn vscode_mcp_state(target: &Path, name: &str) -> McpConfigState {
    mcp_config_state(&target.join(VSCODE_MCP_JSON), "servers", name)
}

/// Doctor state for an opencode MCP entry (`mcp.<name>` in the opencode
/// config file of `scope`).
pub fn opencode_mcp_state(target: &Path, scope: PluginScope, name: &str) -> McpConfigState {
    mcp_config_state(&opencode_json_path(scope, target), "mcp", name)
}

/// Doctor state for a Copilot MCP entry (`~/.copilot/mcp-config.json`
/// `mcpServers.<name>`). Treated as `FileAbsent` when HOME is unset.
pub fn copilot_mcp_state(name: &str) -> McpConfigState {
    match copilot_mcp_config_path() {
        Some(path) => mcp_config_state(&path, "mcpServers", name),
        None => McpConfigState::FileAbsent,
    }
}

fn write_pretty_json(path: &Path, value: &Value) -> Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .with_context(|| format!("create dir {}", parent.display()))?;
    }
    let json = serde_json::to_string_pretty(value).context("serialize JSON")?;
    std::fs::write(path, format!("{json}\n")).with_context(|| format!("write {}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn creates_claude_md_when_absent() {
        let tmp = tempfile::tempdir().unwrap();
        let action = ensure_claude_bridge(tmp.path()).expect("ensure");

        assert_eq!(action, AncillaryAction::Created);
        let content = std::fs::read_to_string(tmp.path().join("CLAUDE.md")).unwrap();
        assert_eq!(content, CLAUDE_MD_BRIDGE);
    }

    #[test]
    fn preserves_existing_claude_md_verbatim() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("CLAUDE.md");
        let user_content = "# My CLAUDE.md\n\nUser customisations here.\n";
        std::fs::write(&path, user_content).unwrap();

        let action = ensure_claude_bridge(tmp.path()).expect("ensure");

        assert_eq!(action, AncillaryAction::Preserved);
        let content = std::fs::read_to_string(&path).unwrap();
        assert_eq!(content, user_content, "must not overwrite user content");
    }

    #[test]
    fn second_call_after_create_is_preserve() {
        let tmp = tempfile::tempdir().unwrap();
        let first = ensure_claude_bridge(tmp.path()).expect("ensure 1");
        let second = ensure_claude_bridge(tmp.path()).expect("ensure 2");
        assert_eq!(first, AncillaryAction::Created);
        assert_eq!(second, AncillaryAction::Preserved);
    }

    fn snapshot(root: &Path) -> Vec<(PathBuf, Option<String>)> {
        fn walk(dir: &Path, root: &Path, out: &mut Vec<(PathBuf, Option<String>)>) {
            let mut entries: Vec<_> = std::fs::read_dir(dir)
                .unwrap()
                .map(|e| e.unwrap().path())
                .collect();
            entries.sort();
            for p in entries {
                let rel = p.strip_prefix(root).unwrap().to_path_buf();
                if p.is_dir() {
                    out.push((rel, None));
                    walk(&p, root, out);
                } else {
                    out.push((rel, Some(std::fs::read_to_string(&p).unwrap())));
                }
            }
        }
        let mut out = Vec::new();
        walk(root, root, &mut out);
        out
    }

    fn all_three() -> Vec<PathBuf> {
        let mut v = vec![
            PathBuf::from("CLAUDE.md"),
            PathBuf::from("opencode.json"),
            PathBuf::from(".vscode").join("settings.json"),
        ];
        v.sort();
        v
    }

    #[test]
    fn pending_handshake_changes_lists_each_missing_file() {
        let tmp = tempfile::tempdir().unwrap();
        let got = pending_handshake_changes(
            tmp.path(),
            PluginScope::Project,
            true,
            &BTreeSet::new(),
            &BTreeSet::new(),
        )
        .unwrap();
        assert_eq!(got, all_three());
    }

    #[test]
    fn pending_handshake_changes_without_rules_lists_only_claude_md() {
        let tmp = tempfile::tempdir().unwrap();
        let got = pending_handshake_changes(
            tmp.path(),
            PluginScope::Project,
            false,
            &BTreeSet::new(),
            &BTreeSet::new(),
        )
        .unwrap();
        assert_eq!(got, vec![PathBuf::from("CLAUDE.md")]);
    }

    #[test]
    fn pending_handshake_changes_is_empty_after_the_ensure_functions_ran() {
        let tmp = tempfile::tempdir().unwrap();
        ensure_claude_bridge(tmp.path()).unwrap();
        ensure_opencode_rules_registered(tmp.path(), true).unwrap();
        ensure_vscode_instructions_registered(tmp.path(), true).unwrap();
        assert!(
            pending_handshake_changes(
                tmp.path(),
                PluginScope::Project,
                true,
                &BTreeSet::new(),
                &BTreeSet::new()
            )
            .unwrap()
            .is_empty()
        );
    }

    #[test]
    fn pending_handshake_changes_writes_nothing() {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::write(tmp.path().join(OPENCODE_JSON), "{\"theme\": \"dark\"}\n").unwrap();
        let before = snapshot(tmp.path());
        let got = pending_handshake_changes(
            tmp.path(),
            PluginScope::Project,
            true,
            &BTreeSet::new(),
            &BTreeSet::new(),
        )
        .unwrap();
        assert_eq!(got.len(), 3);
        assert_eq!(snapshot(tmp.path()), before);
        assert!(!tmp.path().join(".vscode").exists());
    }

    #[test]
    fn pending_handshake_changes_skips_opencode_json_that_holds_the_entry() {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::write(
            tmp.path().join(OPENCODE_JSON),
            r#"{"theme": "dark", "instructions": ["a.md", ".agents/rules/**/RULE.md"]}"#,
        )
        .unwrap();
        let got = pending_handshake_changes(
            tmp.path(),
            PluginScope::Project,
            true,
            &BTreeSet::new(),
            &BTreeSet::new(),
        )
        .unwrap();
        let mut expected = vec![
            PathBuf::from("CLAUDE.md"),
            PathBuf::from(".vscode").join("settings.json"),
        ];
        expected.sort();
        assert_eq!(got, expected);
    }

    #[test]
    fn pending_handshake_changes_reports_an_existing_file_that_would_be_updated() {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::write(
            tmp.path().join(OPENCODE_JSON),
            r#"{"instructions": ["a.md"]}"#,
        )
        .unwrap();
        let got = pending_handshake_changes(
            tmp.path(),
            PluginScope::Project,
            true,
            &BTreeSet::new(),
            &BTreeSet::new(),
        )
        .unwrap();
        assert!(got.contains(&PathBuf::from(OPENCODE_JSON)));
    }

    #[test]
    fn pending_handshake_changes_errors_like_the_ensure_function() {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::write(tmp.path().join(OPENCODE_JSON), r#"{"instructions": "x"}"#).unwrap();
        assert!(
            pending_handshake_changes(
                tmp.path(),
                PluginScope::Project,
                true,
                &BTreeSet::new(),
                &BTreeSet::new()
            )
            .is_err()
        );
    }

    fn read_opencode(target: &Path) -> Value {
        let raw = std::fs::read_to_string(target.join(OPENCODE_JSON)).unwrap();
        serde_json::from_str(&raw).unwrap()
    }

    #[test]
    fn opencode_no_rules_is_no_op() {
        let tmp = tempfile::tempdir().unwrap();
        let action = ensure_opencode_rules_registered(tmp.path(), false).expect("ensure");
        assert_eq!(action, AncillaryAction::Preserved);
        assert!(!tmp.path().join(OPENCODE_JSON).exists(), "no file created");
    }

    #[test]
    fn opencode_creates_file_when_absent_and_has_rules() {
        let tmp = tempfile::tempdir().unwrap();
        let action = ensure_opencode_rules_registered(tmp.path(), true).expect("ensure");
        assert_eq!(action, AncillaryAction::Created);
        let doc = read_opencode(tmp.path());
        assert_eq!(doc["instructions"][0], OPENCODE_RULES_GLOB);
    }

    #[test]
    fn opencode_preserves_existing_entry() {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::write(
            tmp.path().join(OPENCODE_JSON),
            format!(
                "{{\"instructions\": [\"{}\"], \"theme\": \"dark\"}}",
                OPENCODE_RULES_GLOB
            ),
        )
        .unwrap();

        let action = ensure_opencode_rules_registered(tmp.path(), true).expect("ensure");
        assert_eq!(action, AncillaryAction::Preserved);
        let doc = read_opencode(tmp.path());
        // Other keys preserved.
        assert_eq!(doc["theme"], "dark");
        assert_eq!(doc["instructions"].as_array().unwrap().len(), 1);
    }

    #[test]
    fn opencode_appends_when_instructions_present_without_entry() {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::write(
            tmp.path().join(OPENCODE_JSON),
            r#"{"instructions": ["other.md"], "theme": "dark"}"#,
        )
        .unwrap();

        let action = ensure_opencode_rules_registered(tmp.path(), true).expect("ensure");
        assert_eq!(action, AncillaryAction::Updated);
        let doc = read_opencode(tmp.path());
        let arr = doc["instructions"].as_array().unwrap();
        assert_eq!(arr.len(), 2);
        assert_eq!(arr[0], "other.md");
        assert_eq!(arr[1], OPENCODE_RULES_GLOB);
        assert_eq!(doc["theme"], "dark", "other keys preserved");
    }

    #[test]
    fn opencode_adds_instructions_when_field_absent() {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::write(
            tmp.path().join(OPENCODE_JSON),
            r#"{"theme": "dark", "model": "sonnet"}"#,
        )
        .unwrap();

        let action = ensure_opencode_rules_registered(tmp.path(), true).expect("ensure");
        assert_eq!(action, AncillaryAction::Updated);
        let doc = read_opencode(tmp.path());
        assert_eq!(doc["instructions"][0], OPENCODE_RULES_GLOB);
        assert_eq!(doc["theme"], "dark");
        assert_eq!(doc["model"], "sonnet");
    }

    #[test]
    fn opencode_errors_on_non_array_instructions() {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::write(
            tmp.path().join(OPENCODE_JSON),
            r#"{"instructions": "not-an-array"}"#,
        )
        .unwrap();

        let err =
            ensure_opencode_rules_registered(tmp.path(), true).expect_err("must reject non-array");
        assert!(err.to_string().contains("instructions"));
    }

    #[test]
    fn opencode_errors_on_non_object_top_level() {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::write(tmp.path().join(OPENCODE_JSON), r#"["not", "an", "object"]"#).unwrap();
        let err = ensure_opencode_rules_registered(tmp.path(), true).expect_err("must reject");
        assert!(err.to_string().contains("object"));
    }

    fn read_vscode(target: &Path) -> Value {
        let raw = std::fs::read_to_string(target.join(VSCODE_SETTINGS)).unwrap();
        serde_json::from_str(&raw).unwrap()
    }

    #[test]
    fn vscode_no_rules_is_no_op() {
        let tmp = tempfile::tempdir().unwrap();
        let action = ensure_vscode_instructions_registered(tmp.path(), false).expect("ensure");
        assert_eq!(action, AncillaryAction::Preserved);
        assert!(
            !tmp.path().join(VSCODE_SETTINGS).exists(),
            "no file created"
        );
    }

    #[test]
    fn vscode_creates_file_when_absent_and_has_rules() {
        let tmp = tempfile::tempdir().unwrap();
        let action = ensure_vscode_instructions_registered(tmp.path(), true).expect("ensure");
        assert_eq!(action, AncillaryAction::Created);
        let doc = read_vscode(tmp.path());
        assert_eq!(doc[VSCODE_INSTRUCTIONS_KEY][VSCODE_INSTRUCTIONS_PATH], true);
    }

    #[test]
    fn vscode_adds_key_when_absent() {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(tmp.path().join(".vscode")).unwrap();
        std::fs::write(
            tmp.path().join(VSCODE_SETTINGS),
            r#"{"editor.tabSize": 2, "files.eol": "\n"}"#,
        )
        .unwrap();

        let action = ensure_vscode_instructions_registered(tmp.path(), true).expect("ensure");
        assert_eq!(action, AncillaryAction::Updated);
        let doc = read_vscode(tmp.path());
        assert_eq!(doc[VSCODE_INSTRUCTIONS_KEY][VSCODE_INSTRUCTIONS_PATH], true);
        assert_eq!(doc["editor.tabSize"], 2, "other keys preserved");
        assert_eq!(doc["files.eol"], "\n");
    }

    #[test]
    fn vscode_appends_when_key_present_without_path() {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(tmp.path().join(".vscode")).unwrap();
        std::fs::write(
            tmp.path().join(VSCODE_SETTINGS),
            r#"{"chat.instructionsFilesLocations": {".cursor/rules": true}}"#,
        )
        .unwrap();

        let action = ensure_vscode_instructions_registered(tmp.path(), true).expect("ensure");
        assert_eq!(action, AncillaryAction::Updated);
        let doc = read_vscode(tmp.path());
        let map = doc[VSCODE_INSTRUCTIONS_KEY].as_object().unwrap();
        assert_eq!(map.len(), 2);
        assert_eq!(map[".cursor/rules"], true, "existing entry preserved");
        assert_eq!(map[VSCODE_INSTRUCTIONS_PATH], true);
    }

    #[test]
    fn vscode_preserves_when_path_already_true() {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(tmp.path().join(".vscode")).unwrap();
        let original = r#"{"chat.instructionsFilesLocations": {".github/instructions": true}}"#;
        std::fs::write(tmp.path().join(VSCODE_SETTINGS), original).unwrap();

        let action = ensure_vscode_instructions_registered(tmp.path(), true).expect("ensure");
        assert_eq!(action, AncillaryAction::Preserved);
    }

    #[test]
    fn vscode_preserves_when_path_explicitly_false() {
        // User said "don't search here". We don't override the choice — only
        // insert if the path key is absent altogether.
        let tmp = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(tmp.path().join(".vscode")).unwrap();
        std::fs::write(
            tmp.path().join(VSCODE_SETTINGS),
            r#"{"chat.instructionsFilesLocations": {".github/instructions": false}}"#,
        )
        .unwrap();

        let action = ensure_vscode_instructions_registered(tmp.path(), true).expect("ensure");
        assert_eq!(action, AncillaryAction::Preserved);
        let doc = read_vscode(tmp.path());
        assert_eq!(
            doc[VSCODE_INSTRUCTIONS_KEY][VSCODE_INSTRUCTIONS_PATH], false,
            "user-set false is preserved"
        );
    }

    #[test]
    fn vscode_errors_on_non_object_instructions_value() {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(tmp.path().join(".vscode")).unwrap();
        std::fs::write(
            tmp.path().join(VSCODE_SETTINGS),
            r#"{"chat.instructionsFilesLocations": ["not", "an", "object"]}"#,
        )
        .unwrap();

        let err = ensure_vscode_instructions_registered(tmp.path(), true)
            .expect_err("must reject non-object value");
        assert!(err.to_string().contains(VSCODE_INSTRUCTIONS_KEY));
    }

    #[test]
    fn vscode_errors_on_non_object_top_level() {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(tmp.path().join(".vscode")).unwrap();
        std::fs::write(tmp.path().join(VSCODE_SETTINGS), r#"["array", "top"]"#).unwrap();
        let err = ensure_vscode_instructions_registered(tmp.path(), true).expect_err("must reject");
        assert!(err.to_string().contains("object"));
    }

    #[test]
    fn write_opencode_plugin_uri_creates_file_when_absent() {
        let tmp = tempfile::tempdir().unwrap();
        let outcome = write_opencode_plugin_uri(
            tmp.path(),
            PluginScope::Project,
            "sp@git+https://example.com",
        );
        assert_eq!(outcome, crate::plugin::PluginOutcome::Success);
        let content: serde_json::Value = serde_json::from_str(
            &std::fs::read_to_string(tmp.path().join("opencode.json")).unwrap(),
        )
        .unwrap();
        let plugins = content["plugins"].as_array().unwrap();
        assert_eq!(plugins.len(), 1);
        assert_eq!(plugins[0], "sp@git+https://example.com");
    }

    #[test]
    fn write_opencode_plugin_uri_appends_to_existing() {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::write(
            tmp.path().join("opencode.json"),
            r#"{"instructions": [".agents/rules/**/RULE.md"], "plugins": ["existing@foo"]}"#,
        )
        .unwrap();
        let outcome = write_opencode_plugin_uri(
            tmp.path(),
            PluginScope::Project,
            "sp@git+https://example.com",
        );
        assert_eq!(outcome, crate::plugin::PluginOutcome::Success);
        let content: serde_json::Value = serde_json::from_str(
            &std::fs::read_to_string(tmp.path().join("opencode.json")).unwrap(),
        )
        .unwrap();
        let plugins = content["plugins"].as_array().unwrap();
        assert_eq!(plugins.len(), 2);
        assert_eq!(plugins[0], "existing@foo");
        assert_eq!(plugins[1], "sp@git+https://example.com");
        assert!(content["instructions"].is_array());
    }

    #[test]
    fn opencode_plugin_listed_reads_the_plugin_array() {
        let tmp = tempfile::tempdir().unwrap();
        assert!(!opencode_plugin_listed(
            tmp.path(),
            PluginScope::Project,
            "sp"
        ));
        std::fs::write(
            tmp.path().join("opencode.json"),
            r#"{"plugin": ["other", "sp"]}"#,
        )
        .unwrap();
        assert!(opencode_plugin_listed(
            tmp.path(),
            PluginScope::Project,
            "sp"
        ));
        assert!(!opencode_plugin_listed(
            tmp.path(),
            PluginScope::Project,
            "s"
        ));
        std::fs::write(tmp.path().join("opencode.json"), "not json").unwrap();
        assert!(!opencode_plugin_listed(
            tmp.path(),
            PluginScope::Project,
            "sp"
        ));
        std::fs::write(tmp.path().join("opencode.json"), r#"{"mcp": {}}"#).unwrap();
        assert!(!opencode_plugin_listed(
            tmp.path(),
            PluginScope::Project,
            "sp"
        ));
    }

    #[test]
    fn write_opencode_plugin_uri_is_idempotent() {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::write(
            tmp.path().join("opencode.json"),
            r#"{"plugins": ["sp@git+https://example.com"]}"#,
        )
        .unwrap();
        let outcome = write_opencode_plugin_uri(
            tmp.path(),
            PluginScope::Project,
            "sp@git+https://example.com",
        );
        assert_eq!(outcome, crate::plugin::PluginOutcome::Success);
        let content: serde_json::Value = serde_json::from_str(
            &std::fs::read_to_string(tmp.path().join("opencode.json")).unwrap(),
        )
        .unwrap();
        let plugins = content["plugins"].as_array().unwrap();
        assert_eq!(plugins.len(), 1);
    }

    #[test]
    fn write_opencode_plugin_uri_fails_on_non_array_plugins_key() {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::write(
            tmp.path().join("opencode.json"),
            r#"{"plugins": "not-an-array"}"#,
        )
        .unwrap();
        let outcome = write_opencode_plugin_uri(
            tmp.path(),
            PluginScope::Project,
            "sp@git+https://example.com",
        );
        assert!(matches!(
            outcome,
            crate::plugin::PluginOutcome::Failed { .. }
        ));
    }

    #[test]
    fn remove_opencode_plugin_uri_removes_entry() {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::write(
            tmp.path().join("opencode.json"),
            r#"{"plugin": ["sp@git+https://example.com", "other@foo"]}"#,
        )
        .unwrap();
        remove_opencode_plugin_uri(
            tmp.path(),
            PluginScope::Project,
            "sp@git+https://example.com",
        )
        .unwrap();
        let content: serde_json::Value = serde_json::from_str(
            &std::fs::read_to_string(tmp.path().join("opencode.json")).unwrap(),
        )
        .unwrap();
        let plugins = content["plugin"].as_array().unwrap();
        assert_eq!(plugins.len(), 1);
        assert_eq!(plugins[0], "other@foo");
    }

    #[test]
    fn remove_opencode_plugin_uri_noop_when_absent() {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::write(
            tmp.path().join("opencode.json"),
            r#"{"plugin": ["other@foo"]}"#,
        )
        .unwrap();
        remove_opencode_plugin_uri(
            tmp.path(),
            PluginScope::Project,
            "sp@git+https://example.com",
        )
        .unwrap();
        let content: serde_json::Value = serde_json::from_str(
            &std::fs::read_to_string(tmp.path().join("opencode.json")).unwrap(),
        )
        .unwrap();
        let plugins = content["plugin"].as_array().unwrap();
        assert_eq!(plugins.len(), 1);
    }

    #[test]
    fn write_opencode_plugin_uri_treats_a_legacy_plugin_entry_as_present() {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::write(
            tmp.path().join("opencode.json"),
            r#"{"plugin": ["sp@git+https://example.com"]}"#,
        )
        .unwrap();
        let outcome = write_opencode_plugin_uri(
            tmp.path(),
            PluginScope::Project,
            "sp@git+https://example.com",
        );
        assert_eq!(outcome, crate::plugin::PluginOutcome::Success);
        let content: serde_json::Value = serde_json::from_str(
            &std::fs::read_to_string(tmp.path().join("opencode.json")).unwrap(),
        )
        .unwrap();
        assert_eq!(content["plugin"].as_array().unwrap().len(), 1);
        assert!(content.get("plugins").is_none(), "{content}");
    }

    #[test]
    fn write_opencode_plugin_uri_adds_to_plugins_when_the_legacy_key_holds_other_entries() {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::write(
            tmp.path().join("opencode.json"),
            r#"{"plugin": ["other@foo"]}"#,
        )
        .unwrap();
        let outcome = write_opencode_plugin_uri(
            tmp.path(),
            PluginScope::Project,
            "sp@git+https://example.com",
        );
        assert_eq!(outcome, crate::plugin::PluginOutcome::Success);
        let content: serde_json::Value = serde_json::from_str(
            &std::fs::read_to_string(tmp.path().join("opencode.json")).unwrap(),
        )
        .unwrap();
        assert_eq!(
            content["plugins"],
            serde_json::json!(["sp@git+https://example.com"])
        );
        assert_eq!(content["plugin"], serde_json::json!(["other@foo"]));
    }

    #[test]
    fn write_opencode_plugin_uri_fails_on_a_non_array_plugins_key_next_to_a_legacy_entry() {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::write(
            tmp.path().join("opencode.json"),
            r#"{"plugin": ["sp@git+https://example.com"], "plugins": "x"}"#,
        )
        .unwrap();
        let outcome = write_opencode_plugin_uri(
            tmp.path(),
            PluginScope::Project,
            "sp@git+https://example.com",
        );
        assert!(matches!(
            outcome,
            crate::plugin::PluginOutcome::Failed { .. }
        ));
    }

    #[test]
    fn opencode_plugin_listed_accepts_the_plugins_key() {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::write(tmp.path().join("opencode.json"), r#"{"plugins": ["sp"]}"#).unwrap();
        assert!(opencode_plugin_listed(
            tmp.path(),
            PluginScope::Project,
            "sp"
        ));
    }

    #[test]
    fn remove_opencode_plugin_uri_removes_from_both_keys() {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::write(
            tmp.path().join("opencode.json"),
            r#"{"plugin": ["sp", "a"], "plugins": ["sp", "b"]}"#,
        )
        .unwrap();
        remove_opencode_plugin_uri(tmp.path(), PluginScope::Project, "sp").unwrap();
        let content: serde_json::Value = serde_json::from_str(
            &std::fs::read_to_string(tmp.path().join("opencode.json")).unwrap(),
        )
        .unwrap();
        assert_eq!(content["plugin"], serde_json::json!(["a"]));
        assert_eq!(content["plugins"], serde_json::json!(["b"]));
    }

    #[test]
    fn remove_opencode_plugin_uri_writes_the_legacy_removal_next_to_a_plugins_array() {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::write(
            tmp.path().join("opencode.json"),
            r#"{"plugin": ["sp"], "plugins": ["b"]}"#,
        )
        .unwrap();
        remove_opencode_plugin_uri(tmp.path(), PluginScope::Project, "sp").unwrap();
        let content: serde_json::Value = serde_json::from_str(
            &std::fs::read_to_string(tmp.path().join("opencode.json")).unwrap(),
        )
        .unwrap();
        assert_eq!(content["plugin"], serde_json::json!([]));
        assert_eq!(content["plugins"], serde_json::json!(["b"]));
    }

    #[test]
    fn remove_opencode_plugin_uri_removes_from_plugins_then_reports_a_non_array_legacy_key() {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::write(
            tmp.path().join("opencode.json"),
            r#"{"plugin": "x", "plugins": ["sp", "b"]}"#,
        )
        .unwrap();
        let err = remove_opencode_plugin_uri(tmp.path(), PluginScope::Project, "sp")
            .expect_err("non-array legacy key");
        assert!(
            err.to_string().contains("`plugin` must be an array"),
            "{err}"
        );
        let content: serde_json::Value = serde_json::from_str(
            &std::fs::read_to_string(tmp.path().join("opencode.json")).unwrap(),
        )
        .unwrap();
        assert_eq!(content["plugins"], serde_json::json!(["b"]));
        assert_eq!(content["plugin"], serde_json::json!("x"));
    }

    #[test]
    fn opencode_config_dir_is_the_root_in_the_project_scope() {
        let root = Path::new("/work/proj");
        let xdg = Some(std::ffi::OsString::from("/xdg"));
        assert_eq!(
            opencode_config_dir_with(PluginScope::Project, root, xdg),
            root
        );
    }

    #[test]
    fn opencode_config_dir_in_the_global_scope_follows_xdg_config_home() {
        let home = Path::new("/home/u");
        let dir = |xdg: Option<&str>| {
            opencode_config_dir_with(PluginScope::User, home, xdg.map(Into::into))
        };
        assert_eq!(dir(None), Path::new("/home/u/.config/opencode"));
        assert_eq!(dir(Some("")), Path::new("/home/u/.config/opencode"));
        assert_eq!(
            dir(Some("relative/x")),
            Path::new("/home/u/.config/opencode")
        );
        // `/xdg` is not absolute on Windows (no drive), so use a path that
        // is absolute on every platform.
        let xdg = std::env::temp_dir().join("xdg");
        assert_eq!(dir(Some(xdg.to_str().unwrap())), xdg.join("opencode"));
    }

    fn names(list: &[&str]) -> BTreeSet<String> {
        list.iter().map(|n| (*n).to_string()).collect()
    }

    /// Applies the global rules sync to the file at `cfg`, with the global
    /// root `/home/u`.
    fn sync_at(cfg: &Path, add: &[&str], remove: &[&str]) -> Result<AncillaryAction> {
        apply_pending(opencode_global_rules_pending(
            cfg,
            Path::new("/home/u"),
            &names(add),
            &names(remove),
        )?)
    }

    fn instructions(cfg: &Path) -> Vec<String> {
        let doc: Value = serde_json::from_str(&std::fs::read_to_string(cfg).unwrap()).unwrap();
        doc["instructions"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_str().unwrap().to_string())
            .collect()
    }

    /// The entry of the rule `name` under the root `/home/u`, as a literal
    /// path of the platform: the entry is built from separate components, so
    /// a Windows path has a backslash after `/home/u`.
    fn lit(name: &str) -> String {
        #[cfg(unix)]
        {
            format!("/home/u/.agents/rules/{name}/RULE.md")
        }
        #[cfg(not(unix))]
        {
            format!("/home/u\\.agents\\rules\\{name}\\RULE.md")
        }
    }

    #[test]
    fn global_rule_entry_is_the_literal_absolute_path_of_the_generated_file() {
        assert_eq!(
            opencode_global_rule_entry(Path::new("/home/u"), "a"),
            lit("a")
        );
    }

    #[test]
    fn global_rules_sync_removing_from_a_file_without_instructions_leaves_it_as_it_is() {
        let tmp = tempfile::tempdir().unwrap();
        let cfg = tmp.path().join("opencode.json");
        let raw = r#"{"theme": "dark"}"#;
        std::fs::write(&cfg, raw).unwrap();
        assert_eq!(
            sync_at(&cfg, &[], &["a"]).unwrap(),
            AncillaryAction::Preserved
        );
        assert_eq!(std::fs::read_to_string(&cfg).unwrap(), raw);
    }

    #[test]
    fn global_rules_sync_keeps_instructions_entries_that_are_not_strings() {
        let tmp = tempfile::tempdir().unwrap();
        let cfg = tmp.path().join("opencode.json");
        let doc = json!({"instructions": [{"file": "x.md"}, 7, lit("a")]});
        std::fs::write(&cfg, doc.to_string()).unwrap();
        assert_eq!(
            sync_at(&cfg, &[], &["a"]).unwrap(),
            AncillaryAction::Updated
        );
        let after: Value = serde_json::from_str(&std::fs::read_to_string(&cfg).unwrap()).unwrap();
        assert_eq!(after["instructions"], json!([{"file": "x.md"}, 7]));
    }

    #[test]
    fn global_rules_sync_creates_the_file_with_one_absolute_entry_per_rule() {
        let tmp = tempfile::tempdir().unwrap();
        let cfg = tmp.path().join("cfg/opencode.json");
        assert_eq!(
            sync_at(&cfg, &["b", "a"], &[]).unwrap(),
            AncillaryAction::Created
        );
        assert_eq!(instructions(&cfg), vec![lit("a"), lit("b"),]);
    }

    #[test]
    fn global_rules_sync_with_nothing_to_do_does_not_read_the_file() {
        let tmp = tempfile::tempdir().unwrap();
        let cfg = tmp.path().join("opencode.json");
        assert_eq!(sync_at(&cfg, &[], &[]).unwrap(), AncillaryAction::Preserved);
        assert!(!cfg.exists());
        // JSONC: a read would fail to parse.
        std::fs::write(&cfg, "{ // comment\n \"theme\": \"x\" }").unwrap();
        assert_eq!(sync_at(&cfg, &[], &[]).unwrap(), AncillaryAction::Preserved);
    }

    #[test]
    fn global_rules_sync_removing_from_an_absent_file_creates_nothing() {
        let tmp = tempfile::tempdir().unwrap();
        let cfg = tmp.path().join("opencode.json");
        assert_eq!(
            sync_at(&cfg, &[], &["a"]).unwrap(),
            AncillaryAction::Preserved
        );
        assert!(!cfg.exists());
    }

    #[test]
    fn global_rules_sync_is_idempotent_and_keeps_other_entries_and_keys() {
        let tmp = tempfile::tempdir().unwrap();
        let cfg = tmp.path().join("opencode.json");
        std::fs::write(
            &cfg,
            r#"{"theme": "dark", "instructions": ["/x/foreign.md", ".agents/rules/**/RULE.md"]}"#,
        )
        .unwrap();
        assert_eq!(
            sync_at(&cfg, &["a"], &[]).unwrap(),
            AncillaryAction::Updated
        );
        assert_eq!(
            sync_at(&cfg, &["a"], &[]).unwrap(),
            AncillaryAction::Preserved
        );
        assert_eq!(
            instructions(&cfg),
            vec![
                "/x/foreign.md".to_string(),
                ".agents/rules/**/RULE.md".to_string(),
                lit("a"),
            ]
        );
        let doc: Value = serde_json::from_str(&std::fs::read_to_string(&cfg).unwrap()).unwrap();
        assert_eq!(doc["theme"], "dark");
    }

    #[test]
    fn global_rules_sync_removes_only_the_entries_of_the_named_rules() {
        let tmp = tempfile::tempdir().unwrap();
        let cfg = tmp.path().join("opencode.json");
        let entry = lit;
        let doc = json!({"instructions": [
            "/x/foreign.md", entry("a"), entry("b"), entry("mine"), "/other/.agents/rules/c/RULE.md"
        ]});
        std::fs::write(&cfg, doc.to_string()).unwrap();
        assert_eq!(
            sync_at(&cfg, &[], &["a", "gone"]).unwrap(),
            AncillaryAction::Updated
        );
        assert_eq!(
            instructions(&cfg),
            vec![
                "/x/foreign.md".to_string(),
                entry("b"),
                entry("mine"),
                "/other/.agents/rules/c/RULE.md".to_string(),
            ]
        );
    }

    #[test]
    fn global_rules_sync_errors_on_a_non_array_and_leaves_the_file() {
        let tmp = tempfile::tempdir().unwrap();
        let cfg = tmp.path().join("opencode.json");
        std::fs::write(&cfg, r#"{"instructions": "x"}"#).unwrap();
        let err = sync_at(&cfg, &["a"], &[]).expect_err("must reject");
        assert!(err.to_string().contains("instructions"));
        assert_eq!(
            std::fs::read_to_string(&cfg).unwrap(),
            r#"{"instructions": "x"}"#
        );
    }

    #[test]
    fn global_rule_names_lists_only_entries_of_the_exact_form() {
        let tmp = tempfile::tempdir().unwrap();
        let cfg = tmp.path().join("opencode.json");
        let root = Path::new("/home/u");
        assert!(rule_names_in(&cfg, root).is_empty());
        sync_at(&cfg, &["a"], &[]).unwrap();
        let mut doc: Value = serde_json::from_str(&std::fs::read_to_string(&cfg).unwrap()).unwrap();
        let arr = doc["instructions"].as_array_mut().unwrap();
        arr.push(json!(format!("{}/", opencode_global_rule_entry(root, "b"))));
        arr.push(json!("/elsewhere/c/RULE.md"));
        arr.push(json!("/home/u/.agents/rules/RULE.md"));
        std::fs::write(&cfg, doc.to_string()).unwrap();
        assert_eq!(rule_names_in(&cfg, root), BTreeSet::from(["a".to_string()]));
    }

    #[test]
    fn pending_handshake_changes_in_the_global_scope_lists_the_config_for_new_entries() {
        let tmp = tempfile::tempdir().unwrap();
        let list = |xdg: Option<&Path>| {
            pending_handshake_changes_with(
                tmp.path(),
                PluginScope::User,
                true,
                &names(&["a"]),
                &BTreeSet::new(),
                xdg.map(|p| p.as_os_str().to_owned()),
            )
            .unwrap()
        };
        // Without `XDG_CONFIG_HOME` the config file is inside the target, so
        // the path is relative to it. The list is sorted.
        assert_eq!(
            list(None),
            vec![PathBuf::from(".config/opencode/opencode.json")]
        );
        // An absolute `XDG_CONFIG_HOME` outside the target gives an absolute
        // path.
        let xdg = std::env::temp_dir().join("upskill-xdg-literal");
        assert_eq!(list(Some(&xdg)), vec![xdg.join("opencode/opencode.json")]);
        let none = pending_handshake_changes(
            tmp.path(),
            PluginScope::User,
            true,
            &names(&[]),
            &BTreeSet::new(),
        )
        .unwrap();
        assert!(none.is_empty(), "{none:?}");
    }

    #[test]
    fn remove_opencode_plugin_uri_noop_when_no_file() {
        let tmp = tempfile::tempdir().unwrap();
        remove_opencode_plugin_uri(
            tmp.path(),
            PluginScope::Project,
            "sp@git+https://example.com",
        )
        .unwrap();
        assert!(!tmp.path().join("opencode.json").exists());
    }

    #[test]
    fn write_claude_mcp_json_adds_local_server() {
        use crate::model::bundle::McpLocal;
        use std::collections::BTreeMap;

        let tmp = tempfile::tempdir().unwrap();
        let mut env = BTreeMap::new();
        env.insert("TOK".to_string(), "${TOK}".to_string());
        let local = McpLocal {
            command: "npx".into(),
            args: vec!["-y".into(), "srv".into()],
            env,
        };

        let outcome = write_claude_mcp_local(tmp.path(), "drawio", &local);
        assert!(outcome.is_success());

        let raw = std::fs::read_to_string(tmp.path().join(".mcp.json")).unwrap();
        let doc: serde_json::Value = serde_json::from_str(&raw).unwrap();
        assert_eq!(doc["mcpServers"]["drawio"]["command"], "npx");
        assert_eq!(doc["mcpServers"]["drawio"]["args"][1], "srv");
        assert_eq!(doc["mcpServers"]["drawio"]["env"]["TOK"], "${TOK}");
    }

    #[test]
    fn write_claude_mcp_json_preserves_existing_servers() {
        use crate::model::bundle::McpLocal;
        use std::collections::BTreeMap;

        let tmp = tempfile::tempdir().unwrap();
        std::fs::write(
            tmp.path().join(".mcp.json"),
            r#"{"mcpServers":{"existing":{"command":"foo"}}}"#,
        )
        .unwrap();

        let local = McpLocal {
            command: "npx".into(),
            args: vec![],
            env: BTreeMap::new(),
        };
        write_claude_mcp_local(tmp.path(), "drawio", &local);

        let raw = std::fs::read_to_string(tmp.path().join(".mcp.json")).unwrap();
        let doc: serde_json::Value = serde_json::from_str(&raw).unwrap();
        assert_eq!(doc["mcpServers"]["existing"]["command"], "foo");
        assert_eq!(doc["mcpServers"]["drawio"]["command"], "npx");
    }

    #[test]
    fn write_claude_mcp_json_adds_remote_server() {
        use crate::model::bundle::McpRemote;
        use std::collections::BTreeMap;

        let tmp = tempfile::tempdir().unwrap();
        let mut headers = BTreeMap::new();
        headers.insert("Authorization".to_string(), "Bearer ${TOKEN}".to_string());
        let remote = McpRemote {
            transport_type: "http".into(),
            url: "https://example.com/mcp".into(),
            headers,
        };

        let outcome = write_claude_mcp_remote(tmp.path(), "example", &remote);
        assert!(outcome.is_success());

        let raw = std::fs::read_to_string(tmp.path().join(".mcp.json")).unwrap();
        let doc: serde_json::Value = serde_json::from_str(&raw).unwrap();
        assert_eq!(doc["mcpServers"]["example"]["type"], "http");
        assert_eq!(
            doc["mcpServers"]["example"]["url"],
            "https://example.com/mcp"
        );
        assert_eq!(
            doc["mcpServers"]["example"]["headers"]["Authorization"],
            "Bearer ${TOKEN}"
        );
    }

    #[test]
    fn remove_claude_mcp_removes_server() {
        use crate::model::bundle::McpLocal;
        use std::collections::BTreeMap;

        let tmp = tempfile::tempdir().unwrap();
        let local = McpLocal {
            command: "npx".into(),
            args: vec![],
            env: BTreeMap::new(),
        };
        write_claude_mcp_local(tmp.path(), "drawio", &local);
        write_claude_mcp_local(tmp.path(), "other", &local);

        remove_claude_mcp(tmp.path(), "drawio").unwrap();

        let raw = std::fs::read_to_string(tmp.path().join(".mcp.json")).unwrap();
        let doc: serde_json::Value = serde_json::from_str(&raw).unwrap();
        assert!(doc["mcpServers"]["drawio"].is_null());
        assert_eq!(doc["mcpServers"]["other"]["command"], "npx");
    }

    #[test]
    fn remove_claude_mcp_noop_when_no_file() {
        let tmp = tempfile::tempdir().unwrap();
        remove_claude_mcp(tmp.path(), "drawio").unwrap();
        assert!(!tmp.path().join(".mcp.json").exists());
    }

    #[test]
    fn write_vscode_mcp_uses_servers_root_and_stdio_type() {
        use crate::model::bundle::McpLocal;
        use std::collections::BTreeMap;

        let tmp = tempfile::tempdir().unwrap();
        let mut env = BTreeMap::new();
        env.insert("TOK".to_string(), "${TOK}".to_string());
        let local = McpLocal {
            command: "npx".into(),
            args: vec!["-y".into(), "srv".into()],
            env,
        };

        assert!(write_vscode_mcp_local(tmp.path(), "drawio", &local).is_success());

        let raw = std::fs::read_to_string(tmp.path().join(".vscode/mcp.json")).unwrap();
        let doc: serde_json::Value = serde_json::from_str(&raw).unwrap();
        // Root key MUST be `servers`, not `mcpServers` (AC for issue #237).
        assert!(doc.get("mcpServers").is_none());
        assert_eq!(doc["servers"]["drawio"]["type"], "stdio");
        assert_eq!(doc["servers"]["drawio"]["command"], "npx");
        assert_eq!(doc["servers"]["drawio"]["env"]["TOK"], "${TOK}");
    }

    #[test]
    fn write_vscode_mcp_remote_types_by_transport() {
        use crate::model::bundle::McpRemote;
        use std::collections::BTreeMap;

        let tmp = tempfile::tempdir().unwrap();
        let remote = McpRemote {
            transport_type: "sse".into(),
            url: "https://example.com/mcp".into(),
            headers: BTreeMap::new(),
        };
        assert!(write_vscode_mcp_remote(tmp.path(), "ex", &remote).is_success());

        let raw = std::fs::read_to_string(tmp.path().join(".vscode/mcp.json")).unwrap();
        let doc: serde_json::Value = serde_json::from_str(&raw).unwrap();
        assert_eq!(doc["servers"]["ex"]["type"], "sse");
        assert_eq!(doc["servers"]["ex"]["url"], "https://example.com/mcp");
    }

    #[test]
    fn write_opencode_mcp_uses_array_command_and_environment() {
        use crate::model::bundle::McpLocal;
        use std::collections::BTreeMap;

        let tmp = tempfile::tempdir().unwrap();
        let mut env = BTreeMap::new();
        env.insert("TOK".to_string(), "${TOK}".to_string());
        let local = McpLocal {
            command: "npx".into(),
            args: vec!["-y".into(), "srv".into()],
            env,
        };

        assert!(
            write_opencode_mcp_local(tmp.path(), PluginScope::Project, "drawio", &local)
                .is_success()
        );

        let raw = std::fs::read_to_string(tmp.path().join("opencode.json")).unwrap();
        let doc: serde_json::Value = serde_json::from_str(&raw).unwrap();
        assert_eq!(doc["mcp"]["drawio"]["type"], "local");
        // command is a single array combining command + args.
        assert_eq!(
            doc["mcp"]["drawio"]["command"],
            serde_json::json!(["npx", "-y", "srv"])
        );
        // env is named `environment`; values pass through verbatim.
        assert_eq!(doc["mcp"]["drawio"]["environment"]["TOK"], "${TOK}");
        assert!(doc["mcp"]["drawio"].get("env").is_none());
    }

    #[test]
    fn write_opencode_mcp_preserves_existing_keys() {
        use crate::model::bundle::McpRemote;
        use std::collections::BTreeMap;

        let tmp = tempfile::tempdir().unwrap();
        // opencode.json commonly already carries instructions / plugin keys.
        std::fs::write(
            tmp.path().join("opencode.json"),
            r#"{"instructions":[".agents/rules/**/RULE.md"],"plugin":["p@git"]}"#,
        )
        .unwrap();

        let remote = McpRemote {
            transport_type: "http".into(),
            url: "https://example.com/mcp".into(),
            headers: BTreeMap::new(),
        };
        assert!(
            write_opencode_mcp_remote(tmp.path(), PluginScope::Project, "ex", &remote).is_success()
        );

        let raw = std::fs::read_to_string(tmp.path().join("opencode.json")).unwrap();
        let doc: serde_json::Value = serde_json::from_str(&raw).unwrap();
        assert_eq!(doc["instructions"][0], ".agents/rules/**/RULE.md");
        assert_eq!(doc["plugin"][0], "p@git");
        assert_eq!(doc["mcp"]["ex"]["type"], "remote");
        assert_eq!(doc["mcp"]["ex"]["url"], "https://example.com/mcp");
    }

    #[test]
    fn remove_vscode_and_opencode_mcp_drop_only_the_named_server() {
        use crate::model::bundle::McpLocal;
        use std::collections::BTreeMap;

        let tmp = tempfile::tempdir().unwrap();
        let local = McpLocal {
            command: "npx".into(),
            args: vec![],
            env: BTreeMap::new(),
        };
        write_vscode_mcp_local(tmp.path(), "a", &local);
        write_vscode_mcp_local(tmp.path(), "b", &local);
        write_opencode_mcp_local(tmp.path(), PluginScope::Project, "a", &local);
        write_opencode_mcp_local(tmp.path(), PluginScope::Project, "b", &local);

        remove_vscode_mcp(tmp.path(), "a").unwrap();
        remove_opencode_mcp(tmp.path(), PluginScope::Project, "a").unwrap();

        let vscode: serde_json::Value = serde_json::from_str(
            &std::fs::read_to_string(tmp.path().join(".vscode/mcp.json")).unwrap(),
        )
        .unwrap();
        assert!(vscode["servers"]["a"].is_null());
        assert_eq!(vscode["servers"]["b"]["command"], "npx");

        let opencode: serde_json::Value = serde_json::from_str(
            &std::fs::read_to_string(tmp.path().join("opencode.json")).unwrap(),
        )
        .unwrap();
        assert!(opencode["mcp"]["a"].is_null());
        assert_eq!(opencode["mcp"]["b"]["type"], "local");
    }
}
