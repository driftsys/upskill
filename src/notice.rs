//! The session notice: when to print one line about available updates.
//!
//! The cache file records, for each scope root, the time of the last check
//! (a check that reached no source also sets it), the updates that check
//! found, and the set that the last printed notice reported. Time-dependent
//! functions take the time as an argument; run lock acquisition uses it as a
//! lower bound and also reads the clock after it observes a lock. Cache loading and saving, run lock
//! acquisition, run lock cleanup, and [`mark_current_in_file`] perform file I/O.
//!
//! Runs sharing a cache directory share a run lock. A run that finds a lock
//! dated less than 60 seconds before or after the current time exits without
//! printing a notice or changing the cache, also with `--repeat` and when it
//! handles a different repository. It can print its notice at a later session
//! start. Locks dated at least 60 seconds before or after the current time
//! can be replaced. If the observed token changes or another run creates the
//! lock before the retry, the run exits silently. When the lock cannot be
//! acquired for another reason, a run continues without it. A completed run
//! removes its lock only when its ownership token still matches; an interrupted
//! run leaves the file until it expires. Checking the token and removing the
//! file are separate operations, so simultaneous replacements can still race.
//!
//! Before it saves, a notice run
//! loads the file again and applies only its own roots with [`merge_roots`],
//! which leaves the entries of the other run in place. For a root that the run
//! did not look up, the saved `reported` is the part of the reloaded `updates`
//! that either run had reported. An `update` saves
//! through [`mark_current_in_file`], which loads and saves without a lookup
//! between them. Applying `update` does not take the notice run lock. These
//! cases remain with an applying `update`, or between notice runs that continue
//! without a lock:
//!
//! - A run saves between the second load and the rename of another run. Its
//!   save is lost. A lost check of a notice run is made again at the next
//!   session start, because the root is still due. A lost removal by `update`
//!   is not: the root is not due, so the removed entries stay until the next
//!   check in which every source of the scope answers.
//! - A notice run looks up a root while an `update` of that root saves. The
//!   notice run writes its own state of the root, so the removed entries come
//!   back until the next check in which every source of the scope answers.
//!
//! The recommendations of a project (`upskill.toml`) have their own state in
//! the `recommend` map, keyed by project root like `scopes`: the time of the
//! last plugin presence check, the plugin ids that check found missing, and the
//! ids that the last printed recommendation reported. [`merge_recommend`]
//! applies that state of a root on save: the plugin check fields come from the
//! later check, `reported` from the saving run. A saving run whose state lacks
//! the root removes the root's entry, which can erase the entry that another
//! run just wrote; the next run recomputes it. Between two notice runs that
//! continue without the run lock, the `reported` of one run can replace or
//! erase the `reported` of the other, so a recommendation line can be printed
//! a second time, or be left out once (#741).
//!
//! Besides the per-root checks, a run looks up the latest upskill release (see
//! [`refresh_release`]): one `git ls-remote --tags` of the upskill repository
//! at most once in 24 hours, limited to 3 seconds, skipped when
//! `UPSKILL_NO_UPDATE_CHECK` is set to a nonempty value. It fetches no content.
//!
//! A check that reaches only some sources keeps every stored entry that it did
//! not find (see [`record_check`]), so it does not remove such an entry.

use std::collections::BTreeMap;
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

use crate::pipeline::{ScopedCheck, SourceStatus, UpdateReport, UpdateStatus};
use crate::recommend::Missing;
use crate::release::Version;
use crate::scope::Scope;

/// The shortest time in seconds between two checks that contact the sources.
pub const NETWORK_PERIOD_SECS: u64 = 24 * 60 * 60;
/// The name of the cache file in the upskill cache directory.
pub const CACHE_FILE_NAME: &str = "notice.json";

/// The name of the run lock file in the upskill cache directory.
pub const LOCK_FILE_NAME: &str = "notice.lock";
/// The minimum difference in seconds between the current time and a lock's
/// modification time that permits replacement.
pub const LOCK_MAX_AGE_SECS: u64 = 60;

/// Removes the lock file on drop if its ownership token still matches.
pub struct RunLock {
    path: PathBuf,
    token: Vec<u8>,
}

impl Drop for RunLock {
    fn drop(&mut self) {
        let _ = remove_lock_if_matches(&self.path, &self.token);
    }
}

fn remove_lock_if_matches(path: &Path, token: &[u8]) -> std::io::Result<bool> {
    if fs::read(path)? != token {
        return Ok(false);
    }
    fs::remove_file(path)?;
    Ok(true)
}

fn create_run_lock(path: &Path) -> std::io::Result<RunLock> {
    #[cfg(test)]
    tests::LOCK_CREATION_ATTEMPTS.with(|attempts| attempts.set(attempts.get() + 1));
    static NEXT_TOKEN: AtomicU64 = AtomicU64::new(0);
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)?;
    let timestamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let token = format!(
        "{}:{timestamp}:{}",
        std::process::id(),
        NEXT_TOKEN.fetch_add(1, Ordering::Relaxed)
    )
    .into_bytes();
    // A failed write can leave a partial token, which expires like any lock.
    file.write_all(&token)?;
    Ok(RunLock {
        path: path.into(),
        token,
    })
}

pub enum LockAttempt {
    /// This run created the lock file.
    Held(RunLock),
    /// The lock is dated less than `LOCK_MAX_AGE_SECS` seconds from the current
    /// time, its token changed before removal, or another run created a lock
    /// between the removal of a stale lock and the retry.
    Busy,
    /// The lock file cannot be created for another reason.
    Unavailable,
}

/// Create a run lock, replacing a lock dated at least `LOCK_MAX_AGE_SECS`
/// seconds before or after the current time once.
///
/// `now` is a lower bound: the comparison uses the later of
/// `now` and a clock reading taken after the lock is observed.
pub fn acquire_run_lock(path: &Path, now: std::time::SystemTime) -> LockAttempt {
    let dir = path.parent().unwrap_or_else(|| Path::new("."));
    if fs::create_dir_all(dir).is_err() {
        return LockAttempt::Unavailable;
    }
    match create_run_lock(path) {
        Ok(lock) => return LockAttempt::Held(lock),
        Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {}
        Err(_) => return LockAttempt::Unavailable,
    }
    #[cfg(test)]
    tests::BEFORE_LOCK_OBSERVATION.with(|hook| {
        let hook = hook.borrow_mut().take();
        if let Some(hook) = hook {
            hook(path);
        }
    });
    // Read the token and timestamp from the same file, even if the path changes.
    let observed = (|| -> std::io::Result<_> {
        let mut file = fs::File::open(path)?;
        let modified = file.metadata()?.modified()?;
        let mut token = Vec::new();
        file.read_to_end(&mut token)?;
        Ok((modified, token))
    })();
    let (modified, token) = match observed {
        Ok(observed) => observed,
        Err(_) => return LockAttempt::Unavailable,
    };
    // Another run can create the lock after the caller reads the clock.
    // Use a clock reading taken after observing the lock to count it as young.
    let now = now.max(std::time::SystemTime::now());
    let difference = now
        .duration_since(modified)
        .unwrap_or_else(|skew| skew.duration());
    if difference < std::time::Duration::from_secs(LOCK_MAX_AGE_SECS) {
        return LockAttempt::Busy;
    }
    #[cfg(test)]
    tests::BEFORE_STALE_LOCK_REMOVAL.with(|hook| {
        let hook = hook.borrow_mut().take();
        if let Some(hook) = hook {
            hook(path);
        }
    });
    match remove_lock_if_matches(path, &token) {
        Ok(true) => {}
        Ok(false) => return LockAttempt::Busy,
        Err(_) => return LockAttempt::Unavailable,
    }
    #[cfg(test)]
    tests::AFTER_STALE_LOCK_REMOVAL.with(|hook| {
        let hook = hook.borrow_mut().take();
        if let Some(hook) = hook {
            hook(path);
        }
    });
    match create_run_lock(path) {
        Ok(lock) => LockAttempt::Held(lock),
        Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => LockAttempt::Busy,
        Err(_) => LockAttempt::Unavailable,
    }
}

/// State of one scope root in the cache file. A missing field of a file reads
/// as its default value.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ScopeState {
    /// Unix time in seconds of the last check. A check that reached no source
    /// also sets it, so the next attempt waits for the period.
    pub checked_at: u64,
    /// The available updates found by the checks, sorted. A check that
    /// reached only some of the sources of the scope keeps every earlier entry
    /// whose `<kind>:<name>` is not in the set that it found (see
    /// [`record_check`]).
    pub updates: Vec<String>,
    /// The set that the last printed notice reported, sorted.
    pub reported: Vec<String>,
}

/// State of the CLI release check. It is global: one per cache file.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ReleaseState {
    /// Unix time in seconds of the last lookup, also one that failed.
    pub checked_at: u64,
    /// The latest release version found, as `X.Y.Z`.
    pub latest: Option<String>,
    /// The version that the last printed release line named.
    pub reported: Option<String>,
}

/// State of the recommendations of one project root in the cache file.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct RecommendState {
    /// Unix time in seconds of the last plugin presence check.
    pub plugins_checked_at: u64,
    /// The ids (`plugin:<client>:<name>`) that the last plugin check found
    /// missing, sorted. Bundle misses are not cached: they are computed at
    /// every run.
    pub missing_plugins: Vec<String>,
    /// The ids that the last printed recommendation reported, sorted.
    pub reported: Vec<String>,
}

/// The cache file: scope root path to state, the recommendation state by
/// project root (the `recommend` map; [`merge_recommend`] merges it on save),
/// and the release check state.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct NoticeCache {
    pub scopes: BTreeMap<String, ScopeState>,
    /// Recommendation state by project root, keyed like `scopes`.
    pub recommend: BTreeMap<String, RecommendState>,
    pub release: ReleaseState,
}

/// True when the release lookup is due: the period has passed since the last
/// one, or the clock is earlier than the recorded time.
pub fn needs_release_check(cache: &NoticeCache, now: u64) -> bool {
    now < cache.release.checked_at
        || now >= cache.release.checked_at.saturating_add(NETWORK_PERIOD_SECS)
}

/// Record the latest release found at `now`.
pub fn record_release(cache: &mut NoticeCache, latest: Version, now: u64) {
    cache.release.checked_at = now;
    cache.release.latest = Some(latest.to_string());
}

/// Looks up the latest upskill release when it is due and records it in
/// `cache`. The opt-out variable leaves the cache as it is. A failed lookup
/// and a reply without a release tag set only `checked_at`, so the next
/// attempt waits for the period, and keep the last known `latest`.
pub fn refresh_release(cache: &mut NoticeCache, now: u64) {
    use crate::release::{OPT_OUT_ENV, RELEASE_URL, TIME_LIMIT, latest_tag};
    let opted_out = std::env::var_os(OPT_OUT_ENV).is_some_and(|v| !v.is_empty());
    if opted_out || !needs_release_check(cache, now) {
        return;
    }
    let deadline = std::time::Instant::now() + TIME_LIMIT;
    let latest = crate::fetch::ls_remote_tags(RELEASE_URL, deadline)
        .ok()
        .and_then(|tags| latest_tag(&tags));
    match latest {
        Some(latest) => record_release(cache, latest, now),
        // Record the attempt, so a failed lookup is not repeated before the
        // next period; the last known `latest` is kept.
        None => cache.release.checked_at = now,
    }
}

/// The release line when the cached latest version is greater than `current`
/// and has not been printed yet (or `repeat` is set). Printing sets
/// `reported`.
pub fn decide_release(cache: &mut NoticeCache, current: Version, repeat: bool) -> Option<String> {
    let latest_text = cache.release.latest.clone()?;
    let latest = crate::release::parse_version(&latest_text)?;
    if latest <= current {
        return None;
    }
    if !repeat && cache.release.reported.as_deref() == Some(latest_text.as_str()) {
        return None;
    }
    cache.release.reported = Some(latest_text);
    Some(format!(
        "upskill {latest} is available (you have {current}): {INSTALL_COMMAND}"
    ))
}

/// The command that installs the latest release on this platform.
const INSTALL_COMMAND: &str = if cfg!(windows) {
    "irm https://raw.githubusercontent.com/driftsys/upskill/main/install.ps1 | iex"
} else {
    "curl -fsSL https://raw.githubusercontent.com/driftsys/upskill/main/install.sh | sh"
};

impl NoticeCache {
    /// An absent, unreadable or invalid file is an empty cache.
    pub fn load(path: &Path) -> NoticeCache {
        fs::read_to_string(path)
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default()
    }

    /// Write to a temporary file in the same directory, then rename. Creates
    /// the directory when it is absent.
    pub fn save(&self, path: &Path) -> Result<()> {
        let dir = path.parent().unwrap_or_else(|| Path::new("."));
        fs::create_dir_all(dir).with_context(|| format!("failed to create {}", dir.display()))?;
        let mut tmp_name = path
            .file_name()
            .map(|n| n.to_os_string())
            .unwrap_or_else(|| CACHE_FILE_NAME.into());
        tmp_name.push(format!(".{}.tmp", std::process::id()));
        let tmp = dir.join(tmp_name);
        let text = serde_json::to_string_pretty(self).context("failed to serialize the cache")?;
        fs::write(&tmp, text).with_context(|| {
            let _ = fs::remove_file(&tmp);
            format!("failed to write {}", tmp.display())
        })?;
        fs::rename(&tmp, path).with_context(|| {
            let _ = fs::remove_file(&tmp);
            format!("failed to replace {}", path.display())
        })
    }
}

fn key(root: &Path) -> String {
    root.display().to_string()
}

/// True when the state of `root` is older than the period, absent, or dated
/// after `now` (the clock moved back).
pub fn needs_check(cache: &NoticeCache, root: &Path, now: u64) -> bool {
    match cache.scopes.get(&key(root)) {
        None => true,
        Some(state) => state.checked_at > now || now - state.checked_at >= NETWORK_PERIOD_SECS,
    }
}

/// The identity of each available update of a scope, sorted:
/// `<kind>:<name>@<to>` for a git source and `<kind>:<name>` for a local path
/// source. Only sources with status `UpdateAvailable` contribute.
pub fn update_set(check: &ScopedCheck) -> Vec<String> {
    let mut set: Vec<String> = check
        .sources
        .iter()
        .filter_map(|s| match &s.status {
            SourceStatus::UpdateAvailable { to, .. } => Some((s, to)),
            _ => None,
        })
        .flat_map(|(s, to)| {
            s.items.iter().map(move |(kind, name)| match to {
                Some(to) => format!("{kind}:{name}@{to}"),
                None => format!("{kind}:{name}"),
            })
        })
        .collect();
    set.sort();
    set.dedup();
    set
}

/// How many sources of a scope answered a check.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reached {
    /// The scope has at least one source and every source is `NotReachable`
    /// or `NotChecked`.
    Nothing,
    /// At least one source answered and at least one is `NotReachable` or
    /// `NotChecked`.
    Partly,
    /// Every source answered. A scope without sources counts as fully
    /// reached.
    Fully,
}

/// How many sources of the scope answered `check`.
pub fn reached(check: &ScopedCheck) -> Reached {
    let missing = |s: &&crate::pipeline::CheckedSource| {
        matches!(
            s.status,
            SourceStatus::NotReachable { .. } | SourceStatus::NotChecked
        )
    };
    let missing_count = check.sources.iter().filter(missing).count();
    if missing_count == 0 {
        Reached::Fully
    } else if missing_count == check.sources.len() {
        Reached::Nothing
    } else {
        Reached::Partly
    }
}

/// The `<kind>:<name>` part of an entry of an update set.
fn item_of(entry: &str) -> &str {
    entry.split_once('@').map_or(entry, |(item, _)| item)
}

/// Store the result of a check: `checked_at = now` and the updates.
///
/// - [`Reached::Fully`]: `updates` replaces the stored set.
/// - [`Reached::Partly`]: `updates` is added, and each stored entry whose
///   `<kind>:<name>` part is not in `updates` stays. The check cannot tell
///   which source an earlier entry came from, so it keeps every such entry,
///   also one of a source that answered.
/// - [`Reached::Nothing`]: the stored set stays.
pub fn record_check(
    cache: &mut NoticeCache,
    root: &Path,
    updates: Vec<String>,
    reached: Reached,
    now: u64,
) {
    let state = cache.scopes.entry(key(root)).or_default();
    state.checked_at = now;
    let mut merged = match reached {
        Reached::Nothing => return,
        Reached::Fully => Vec::new(),
        Reached::Partly => state
            .updates
            .iter()
            .filter(|old| !updates.iter().any(|new| item_of(new) == item_of(old)))
            .cloned()
            .collect(),
    };
    merged.extend(updates);
    merged.sort();
    merged.dedup();
    state.updates = merged;
}

/// Remove the state of `root`.
pub fn forget(cache: &mut NoticeCache, root: &Path) {
    cache.scopes.remove(&key(root));
}

/// The greater of two versions as `X.Y.Z`. A value that does not parse loses
/// to one that does.
fn newer_version(a: &Option<String>, b: &Option<String>) -> Option<String> {
    let parsed = |v: &Option<String>| v.as_deref().and_then(crate::release::parse_version);
    match (parsed(a), parsed(b)) {
        (Some(x), Some(y)) if y > x => b.clone(),
        (Some(_), _) => a.clone(),
        (None, Some(_)) => b.clone(),
        (None, None) => a.clone().or_else(|| b.clone()),
    }
}

/// Apply the state of each of `roots` in `mine` to `fresh`, and return the
/// result. A root that `mine` does not hold is removed from `fresh`. The states
/// of all other roots stay as `fresh` holds them, so that a run that overlapped
/// another run does not drop the entries of the other run.
///
/// A root of `roots` that is not in `checked` was not looked up by this run,
/// so this run changed only its `reported`. When `fresh` holds that root, its
/// `checked_at` and `updates` stay as `fresh` holds them, and `reported`
/// becomes the entries of the `updates` of `fresh` that the `reported` of
/// `fresh` or of `mine` holds (in the order of `updates`, so sorted and
/// without duplicates). An entry that is no longer in `updates` is dropped:
/// a removal by [`mark_current_in_file`] stays removed, and an entry of an
/// older set cannot keep `reported` different from `updates`. When `fresh`
/// does not hold that root, the state of `mine` is inserted.
///
/// The release state is not per root: the result keeps the one with the greater
/// `checked_at`, and `mine` when both are equal.
pub fn merge_roots(
    mut fresh: NoticeCache,
    mine: &NoticeCache,
    roots: &[PathBuf],
    checked: &[PathBuf],
) -> NoticeCache {
    // `reported` is merged on its own, so a line that either run printed is
    // not printed again (issue #651).
    let reported = newer_version(&fresh.release.reported, &mine.release.reported);
    if mine.release.checked_at >= fresh.release.checked_at {
        fresh.release = mine.release.clone();
    }
    fresh.release.reported = reported;
    for root in roots {
        match mine.scopes.get(&key(root)) {
            Some(state) => {
                let only_reported = !checked.contains(root);
                match fresh.scopes.get_mut(&key(root)) {
                    Some(current) if only_reported => {
                        current.reported = current
                            .updates
                            .iter()
                            .filter(|entry| {
                                current.reported.contains(entry) || state.reported.contains(entry)
                            })
                            .cloned()
                            .collect();
                    }
                    _ => {
                        fresh.scopes.insert(key(root), state.clone());
                    }
                }
            }
            None => forget(&mut fresh, root),
        }
    }
    fresh
}

/// The `<kind>:<name>` of each item that an applied `update` left at the
/// version of its source: the statuses that count as a change and
/// `UpToDate`. An item that was skipped, not
/// applied, or whose source was skipped is not current. The old name of
/// an applied rename is also current, so its cached notice is cleared.
pub fn current_items(report: &UpdateReport) -> Vec<String> {
    report
        .items
        .iter()
        .filter(|item| item.status.is_change() || item.status == UpdateStatus::UpToDate)
        .map(|item| format!("{}:{}", item.kind, item.name))
        .chain(
            report
                .details
                .renames
                .iter()
                .map(|rename| format!("{}:{}", rename.kind, rename.old_name)),
        )
        .collect()
}

/// Load the cache file at `path`, apply [`mark_current`] for `root`, and save
/// the file at once when it changed. The load and the save follow one another
/// without a lookup between them. A failed read is an empty cache and a failed
/// write is ignored: the caller is an `update` whose result does not depend on
/// the notice.
pub fn mark_current_in_file(path: &Path, root: &Path, current: &[String]) {
    if current.is_empty() {
        return;
    }
    let mut cache = NoticeCache::load(path);
    if mark_current(&mut cache, root, current) {
        let _ = cache.save(path);
    }
}

/// Remove each scope state whose root path `has_lockfile` rejects, and each
/// recommendation state whose root path `has_manifest` rejects.
pub fn prune(
    cache: &mut NoticeCache,
    has_lockfile: impl Fn(&Path) -> bool,
    has_manifest: impl Fn(&Path) -> bool,
) {
    cache.scopes.retain(|root, _| has_lockfile(Path::new(root)));
    cache
        .recommend
        .retain(|root, _| has_manifest(Path::new(root)));
}

/// True when the plugin presence check of `root` is due: no state, the period
/// has passed, or the clock is earlier than the recorded time.
pub fn needs_plugin_check(cache: &NoticeCache, root: &Path, now: u64) -> bool {
    match cache.recommend.get(&key(root)) {
        None => true,
        Some(state) => {
            state.plugins_checked_at > now || now - state.plugins_checked_at >= NETWORK_PERIOD_SECS
        }
    }
}

/// The plugin ids that the last plugin check of `root` found missing.
pub fn cached_missing_plugins(cache: &NoticeCache, root: &Path) -> Vec<String> {
    cache
        .recommend
        .get(&key(root))
        .map(|state| state.missing_plugins.clone())
        .unwrap_or_default()
}

/// Store the result of a plugin check: the time and the missing ids, sorted.
pub fn record_plugin_check(
    cache: &mut NoticeCache,
    root: &Path,
    mut missing_ids: Vec<String>,
    now: u64,
) {
    missing_ids.sort();
    missing_ids.dedup();
    let state = cache.recommend.entry(key(root)).or_default();
    state.plugins_checked_at = now;
    state.missing_plugins = missing_ids;
}

/// The result of one plugin presence check.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PluginProbe {
    Present,
    Missing,
    /// The CLI failed or timed out: the answer is unknown.
    Unknown,
    /// The client CLI is not installed.
    CliNotFound,
}

/// True when at least one result of a plugin check is an answer: a check
/// whose results are all `Unknown` (the deadline passed, or every CLI failed)
/// did not run, and is not recorded, so the next run tries again.
pub fn plugin_check_answered(results: &[(String, PluginProbe)]) -> bool {
    results
        .iter()
        .any(|(_, probe)| *probe != PluginProbe::Unknown)
}

/// The ids to cache after a plugin check, from the previously cached ids and
/// the result for each target id. `Missing` is cached. `Unknown` keeps the
/// previous state of the id (cached if it was, absent if it was not).
/// `Present` and `CliNotFound` drop the id, as does an id without a result.
pub fn plugin_ids_after_check(
    previous: &[String],
    results: &[(String, PluginProbe)],
) -> Vec<String> {
    results
        .iter()
        .filter(|(id, probe)| match probe {
            PluginProbe::Missing => true,
            PluginProbe::Unknown => previous.contains(id),
            PluginProbe::Present | PluginProbe::CliNotFound => false,
        })
        .map(|(id, _)| id.clone())
        .collect()
}

/// Apply the recommendation state of `root` in `mine` to `fresh`. The plugin
/// check fields come from the state with the later check, `mine` when equal;
/// `reported` comes from `mine`. A `mine` without the root removes it.
pub fn merge_recommend(fresh: &mut NoticeCache, mine: &NoticeCache, root: &Path) {
    let Some(state) = mine.recommend.get(&key(root)) else {
        fresh.recommend.remove(&key(root));
        return;
    };
    let merged = match fresh.recommend.get(&key(root)) {
        Some(current) if current.plugins_checked_at > state.plugins_checked_at => RecommendState {
            reported: state.reported.clone(),
            ..current.clone()
        },
        _ => state.clone(),
    };
    fresh.recommend.insert(key(root), merged);
}

/// The lines to print for the missing recommended entries of `root`. Returns
/// no line when `missing` is empty (and clears `reported`), and when the
/// sorted ids equal `reported` and `repeat` is false. Otherwise sets
/// `reported` and returns one line for each entry.
pub fn decide_recommend(
    cache: &mut NoticeCache,
    root: &Path,
    missing: &[Missing],
    repeat: bool,
) -> Vec<String> {
    if missing.is_empty() {
        if let Some(state) = cache.recommend.get_mut(&key(root)) {
            state.reported.clear();
        }
        return Vec::new();
    }
    let mut ids: Vec<String> = missing.iter().map(|m| m.id.clone()).collect();
    ids.sort();
    ids.dedup();
    let state = cache.recommend.entry(key(root)).or_default();
    if state.reported == ids && !repeat {
        return Vec::new();
    }
    state.reported = ids;
    missing
        .iter()
        .map(|m| {
            format!(
                "upskill: this project recommends {}. Run \"{}\".",
                m.label, m.command
            )
        })
        .collect()
}

/// Remove from `updates` and `reported` of `root` each entry whose
/// `<kind>:<name>` part is in `current`, the items that an applied `update`
/// left at the version of their source. Returns true when the cache changed.
pub fn mark_current(cache: &mut NoticeCache, root: &Path, current: &[String]) -> bool {
    let Some(state) = cache.scopes.get_mut(&key(root)) else {
        return false;
    };
    let before = (state.updates.len(), state.reported.len());
    let keep = |entry: &String| !current.iter().any(|item| item == item_of(entry));
    state.updates.retain(keep);
    state.reported.retain(keep);
    before != (state.updates.len(), state.reported.len())
}

/// The line to print for `root`, and the cache change that goes with it.
/// Returns `None` when `updates` is empty (and clears `reported`), when
/// `updates` equals `reported` and `repeat` is false, and when `root` has no
/// state. Otherwise sets `reported = updates` and returns the line.
pub fn decide(cache: &mut NoticeCache, scope: Scope, root: &Path, repeat: bool) -> Option<String> {
    let state = cache.scopes.get_mut(&key(root))?;
    if state.updates.is_empty() {
        state.reported.clear();
        return None;
    }
    if state.updates == state.reported && !repeat {
        return None;
    }
    state.reported = state.updates.clone();
    let count = state.updates.len();
    let noun = if count == 1 { "update" } else { "updates" };
    let command = match scope {
        Scope::Project => "upskill update",
        Scope::Global => "upskill update --global",
    };
    Some(format!(
        "upskill: {count} {noun} available ({scope}). Run \"{command}\"."
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pipeline::{CheckedSource, ItemKind};
    use crate::release::Version;
    use std::path::PathBuf;

    use std::time::{Duration, SystemTime};

    type LockRemovalHook = Box<dyn FnOnce(&Path)>;

    thread_local! {
        pub(super) static BEFORE_STALE_LOCK_REMOVAL: std::cell::RefCell<Option<LockRemovalHook>> =
            const { std::cell::RefCell::new(None) };
        pub(super) static BEFORE_LOCK_OBSERVATION: std::cell::RefCell<Option<LockRemovalHook>> =
            const { std::cell::RefCell::new(None) };
        pub(super) static AFTER_STALE_LOCK_REMOVAL: std::cell::RefCell<Option<LockRemovalHook>> =
            const { std::cell::RefCell::new(None) };
        pub(super) static LOCK_CREATION_ATTEMPTS: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
    }

    #[test]
    fn acquiring_a_stale_lock_stops_when_the_observed_token_changes() {
        let dir = tempfile::tempdir().unwrap();
        let path = lock_path(&dir);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, "expired owner").unwrap();
        let now = future_now();
        set_age(&path, now, 60);
        BEFORE_STALE_LOCK_REMOVAL.with(|hook| {
            *hook.borrow_mut() = Some(Box::new(|path| {
                fs::remove_file(path).unwrap();
                fs::write(path, "replacement owner").unwrap();
            }));
        });
        let attempts_before = LOCK_CREATION_ATTEMPTS.with(|attempts| attempts.get());

        let attempt = acquire_run_lock(&path, now);

        assert!(
            matches!(attempt, LockAttempt::Busy),
            "a changed token must be busy"
        );
        assert_eq!(fs::read(&path).unwrap(), b"replacement owner");
        LOCK_CREATION_ATTEMPTS.with(|attempts| {
            assert_eq!(
                attempts.get() - attempts_before,
                1,
                "a changed token must stop before another creation attempt"
            );
        });
    }

    #[test]
    fn acquiring_a_stale_lock_is_unavailable_when_the_token_check_cannot_read_it() {
        let dir = tempfile::tempdir().unwrap();
        let path = lock_path(&dir);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, "expired owner").unwrap();
        let now = future_now();
        set_age(&path, now, 60);
        // The lock disappears after it was read, so the token check cannot
        // read it again.
        BEFORE_STALE_LOCK_REMOVAL.with(|hook| {
            *hook.borrow_mut() = Some(Box::new(|path| fs::remove_file(path).unwrap()));
        });

        let attempt = acquire_run_lock(&path, now);

        assert!(
            matches!(attempt, LockAttempt::Unavailable),
            "a failed token check must be unavailable"
        );
    }

    #[test]
    fn acquiring_a_stale_lock_is_busy_when_another_run_creates_the_lock_first() {
        let dir = tempfile::tempdir().unwrap();
        let path = lock_path(&dir);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, "expired owner").unwrap();
        let now = future_now();
        set_age(&path, now, 60);
        AFTER_STALE_LOCK_REMOVAL.with(|hook| {
            *hook.borrow_mut() = Some(Box::new(|path| fs::write(path, "other run").unwrap()));
        });

        let attempt = acquire_run_lock(&path, now);

        assert!(
            matches!(attempt, LockAttempt::Busy),
            "a lock created before the retry must be busy"
        );
        assert_eq!(fs::read(&path).unwrap(), b"other run");
    }

    #[test]
    fn lock_hooks_allow_nested_acquisition() {
        for hook in [
            &BEFORE_LOCK_OBSERVATION,
            &BEFORE_STALE_LOCK_REMOVAL,
            &AFTER_STALE_LOCK_REMOVAL,
        ] {
            let dir = tempfile::tempdir().unwrap();
            let outer = dir.path().join("outer.lock");
            let inner = dir.path().join("inner.lock");
            let now = future_now();
            for path in [&outer, &inner] {
                fs::write(path, "expired owner").unwrap();
                set_age(path, now, 60);
            }
            hook.with(|hook| {
                *hook.borrow_mut() = Some(Box::new(move |_| {
                    assert!(matches!(
                        acquire_run_lock(&inner, now),
                        LockAttempt::Held(_)
                    ));
                }));
            });
            assert!(matches!(
                acquire_run_lock(&outer, now),
                LockAttempt::Held(_)
            ));
        }
    }

    #[cfg(unix)]
    fn read_only_lock_dir(dir: &Path) -> Option<impl Drop + '_> {
        use std::os::unix::fs::PermissionsExt;

        struct Restore<'a>(&'a Path);
        impl Drop for Restore<'_> {
            fn drop(&mut self) {
                let _ = fs::set_permissions(self.0, fs::Permissions::from_mode(0o700));
            }
        }

        fs::set_permissions(dir, fs::Permissions::from_mode(0o500)).unwrap();
        let restore = Restore(dir);
        // A privileged user may still be able to write to the directory.
        match fs::write(dir.join("probe"), "") {
            Ok(()) => None,
            Err(error) => {
                assert_eq!(error.kind(), std::io::ErrorKind::PermissionDenied);
                Some(restore)
            }
        }
    }

    #[cfg(unix)]
    #[test]
    fn removing_a_matching_lock_returns_the_removal_error() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("notice.lock");
        fs::write(&path, "owner").unwrap();
        let Some(_restore) = read_only_lock_dir(dir.path()) else {
            return;
        };
        let error = remove_lock_if_matches(&path, b"owner").unwrap_err();
        assert_eq!(error.kind(), std::io::ErrorKind::PermissionDenied);
        assert_eq!(fs::read(&path).unwrap(), b"owner");
    }

    #[cfg(unix)]
    #[test]
    fn a_failed_initial_lock_creation_is_unavailable() {
        let dir = tempfile::tempdir().unwrap();
        let Some(_restore) = read_only_lock_dir(dir.path()) else {
            return;
        };
        let path = dir.path().join("notice.lock");
        let attempts_before = LOCK_CREATION_ATTEMPTS.with(|attempts| attempts.get());
        assert!(matches!(
            acquire_run_lock(&path, SystemTime::now()),
            LockAttempt::Unavailable
        ));
        LOCK_CREATION_ATTEMPTS.with(|attempts| {
            assert_eq!(attempts.get() - attempts_before, 1);
        });
        assert!(!path.exists());
    }

    #[test]
    fn a_failed_lock_creation_after_removal_is_unavailable() {
        let dir = tempfile::tempdir().unwrap();
        let path = lock_path(&dir);
        let cache_dir = path.parent().unwrap();
        fs::create_dir(cache_dir).unwrap();
        fs::write(&path, "expired owner").unwrap();
        let now = future_now();
        set_age(&path, now, 60);
        AFTER_STALE_LOCK_REMOVAL.with(|hook| {
            *hook.borrow_mut() = Some(Box::new(|path| {
                let cache_dir = path.parent().unwrap();
                fs::remove_dir(cache_dir).unwrap();
                fs::write(cache_dir, "no longer a directory").unwrap();
            }));
        });
        let attempts_before = LOCK_CREATION_ATTEMPTS.with(|attempts| attempts.get());
        assert!(matches!(
            acquire_run_lock(&path, now),
            LockAttempt::Unavailable
        ));
        LOCK_CREATION_ATTEMPTS.with(|attempts| {
            assert_eq!(attempts.get() - attempts_before, 2);
        });
    }

    fn lock_path(dir: &tempfile::TempDir) -> PathBuf {
        dir.path().join("cache").join(LOCK_FILE_NAME)
    }

    /// A time after the clock, so the lock age uses this value exactly and does
    /// not grow with the elapsed test time.
    fn future_now() -> SystemTime {
        SystemTime::now() + Duration::from_secs(3600)
    }

    fn set_age(path: &Path, now: SystemTime, secs: u64) {
        fs::File::options()
            .write(true)
            .open(path)
            .unwrap()
            .set_modified(now - Duration::from_secs(secs))
            .unwrap();
    }

    #[test]
    fn the_first_run_holds_the_lock_and_creates_the_directory() {
        let dir = tempfile::tempdir().unwrap();
        let path = lock_path(&dir);
        let attempt = acquire_run_lock(&path, SystemTime::now());
        assert!(matches!(attempt, LockAttempt::Held(_)));
        assert!(path.is_file());
    }

    #[test]
    fn dropping_the_lock_deletes_the_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = lock_path(&dir);
        let LockAttempt::Held(lock) = acquire_run_lock(&path, SystemTime::now()) else {
            panic!("expected a held lock");
        };
        drop(lock);
        assert!(!path.exists());
    }

    #[test]
    fn dropping_a_replaced_run_lock_preserves_the_new_lock() {
        let dir = tempfile::tempdir().unwrap();
        let path = lock_path(&dir);
        let now = SystemTime::now();
        let LockAttempt::Held(first) = acquire_run_lock(&path, now) else {
            panic!("expected the first run to hold the lock");
        };
        set_age(&path, now, 60);
        let LockAttempt::Held(second) = acquire_run_lock(&path, now) else {
            panic!("expected the second run to replace the expired lock");
        };

        drop(first);
        assert!(
            path.is_file(),
            "the first run deleted the second run's lock"
        );
        assert!(matches!(
            acquire_run_lock(&path, now + Duration::from_secs(1)),
            LockAttempt::Busy
        ));

        set_age(&path, now, 60);
        let LockAttempt::Held(third) = acquire_run_lock(&path, now) else {
            panic!("expected the third run to replace the expired lock");
        };
        drop(second);
        assert!(
            path.is_file(),
            "the second run deleted the third run's lock"
        );
        drop(third);
        assert!(!path.exists(), "the third run did not remove its own lock");
    }

    #[test]
    fn a_stale_lock_snapshot_cannot_remove_a_replacement() {
        let dir = tempfile::tempdir().unwrap();
        let path = lock_path(&dir);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, "expired owner").unwrap();
        let now = SystemTime::now();
        set_age(&path, now, 60);
        let observed_token = fs::read(&path).unwrap();

        let LockAttempt::Held(replacement) = acquire_run_lock(&path, now) else {
            panic!("expected a replacement lock");
        };
        assert!(!remove_lock_if_matches(&path, &observed_token).unwrap());
        assert!(matches!(
            acquire_run_lock(&path, now + Duration::from_secs(1)),
            LockAttempt::Busy
        ));
        drop(replacement);
        assert!(!path.exists());
    }

    #[test]
    fn a_lock_younger_than_60_seconds_is_busy() {
        let dir = tempfile::tempdir().unwrap();
        let path = lock_path(&dir);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, "").unwrap();
        let now = future_now();
        set_age(&path, now, 59);
        assert!(matches!(acquire_run_lock(&path, now), LockAttempt::Busy));
        assert!(path.is_file());
    }

    #[test]
    fn a_lock_of_60_seconds_is_replaced() {
        let dir = tempfile::tempdir().unwrap();
        let path = lock_path(&dir);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, "").unwrap();
        let now = future_now();
        set_age(&path, now, 60);
        let attempt = acquire_run_lock(&path, now);
        assert!(matches!(attempt, LockAttempt::Held(_)));
        assert!(path.is_file());
    }

    #[test]
    fn a_lock_created_after_the_caller_read_the_clock_is_busy() {
        let dir = tempfile::tempdir().unwrap();
        let path = lock_path(&dir);
        // The caller read the clock, then another run created the lock.
        let now = SystemTime::now() - Duration::from_secs(2);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, "other run").unwrap();
        let attempt = acquire_run_lock(&path, now);
        assert!(
            matches!(attempt, LockAttempt::Busy),
            "a lock of another run that started at the same time must be busy"
        );
        assert_eq!(fs::read(&path).unwrap(), b"other run");
    }

    #[test]
    fn a_lock_replaced_between_the_failed_creation_and_the_observation_is_busy() {
        let dir = tempfile::tempdir().unwrap();
        let path = lock_path(&dir);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, "expired owner").unwrap();
        let now = SystemTime::now();
        set_age(&path, now, 3600);
        // Another run replaces the stale lock after this run read the clock
        // and failed to create the lock, before this run observes it.
        BEFORE_LOCK_OBSERVATION.with(|hook| {
            *hook.borrow_mut() = Some(Box::new(|path| {
                std::thread::sleep(Duration::from_millis(20));
                fs::remove_file(path).unwrap();
                fs::write(path, "other run").unwrap();
            }));
        });
        let attempt = acquire_run_lock(&path, now);
        assert!(
            matches!(attempt, LockAttempt::Busy),
            "a lock created after the clock reading must be busy"
        );
        assert_eq!(fs::read(&path).unwrap(), b"other run");
    }

    #[test]
    fn a_now_later_than_the_clock_sets_the_age() {
        let dir = tempfile::tempdir().unwrap();
        let path = lock_path(&dir);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, "owner").unwrap();
        let attempt = acquire_run_lock(&path, SystemTime::now() + Duration::from_secs(61));
        assert!(matches!(attempt, LockAttempt::Held(_)));
    }

    #[test]
    fn a_lock_dated_60_seconds_after_now_is_replaced() {
        let dir = tempfile::tempdir().unwrap();
        let path = lock_path(&dir);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        let now = future_now();
        fs::File::create(&path)
            .unwrap()
            .set_modified(now + Duration::from_secs(60))
            .unwrap();
        let attempt = acquire_run_lock(&path, now);
        assert!(matches!(attempt, LockAttempt::Held(_)));
        assert!(path.is_file());
    }

    #[test]
    fn a_directory_that_cannot_be_created_is_unavailable() {
        let dir = tempfile::tempdir().unwrap();
        let path = lock_path(&dir);
        fs::write(path.parent().unwrap(), "").unwrap();
        assert!(matches!(
            acquire_run_lock(&path, SystemTime::now()),
            LockAttempt::Unavailable
        ));
    }

    fn root() -> PathBuf {
        PathBuf::from("/work/project")
    }

    fn set(items: &[&str]) -> Vec<String> {
        items.iter().map(|s| s.to_string()).collect()
    }

    fn source(status: SourceStatus, items: Vec<(ItemKind, &str)>) -> CheckedSource {
        CheckedSource {
            renames: Vec::new(),
            source: "owner/repo".into(),
            status,
            items: items.into_iter().map(|(k, n)| (k, n.to_string())).collect(),
        }
    }

    fn update(to: Option<&str>) -> SourceStatus {
        SourceStatus::UpdateAvailable {
            from: None,
            to: to.map(String::from),
        }
    }

    fn check(sources: Vec<CheckedSource>) -> ScopedCheck {
        ScopedCheck {
            scope: Scope::Project,
            root: root(),
            sources,
        }
    }

    fn recorded(updates: &[&str]) -> NoticeCache {
        let mut cache = NoticeCache::default();
        record_check(&mut cache, &root(), set(updates), Reached::Fully, 1_000);
        cache
    }

    #[test]
    fn an_absent_cache_needs_a_check() {
        assert!(needs_check(&NoticeCache::default(), &root(), 5));
    }

    #[test]
    fn a_state_younger_than_the_period_needs_no_check() {
        let cache = recorded(&[]);
        assert!(!needs_check(&cache, &root(), 1_000 + 86_399));
        assert!(needs_check(&cache, &root(), 1_000 + 86_400));
    }

    #[test]
    fn a_new_set_prints_once() {
        let mut cache = recorded(&["skill:a@c1", "rule:b@c1", "agent:c@c1"]);
        assert_eq!(
            decide(&mut cache, Scope::Project, &root(), false).as_deref(),
            Some("upskill: 3 updates available (project). Run \"upskill update\".")
        );
        assert_eq!(decide(&mut cache, Scope::Project, &root(), false), None);
    }

    #[test]
    fn a_reported_set_prints_again_with_repeat() {
        let mut cache = recorded(&["skill:a@c1"]);
        assert!(decide(&mut cache, Scope::Project, &root(), true).is_some());
        assert!(decide(&mut cache, Scope::Project, &root(), true).is_some());
        assert_eq!(cache.scopes[&key(&root())].reported, set(&["skill:a@c1"]));
        assert_eq!(decide(&mut cache, Scope::Project, &root(), false), None);
    }

    #[test]
    fn mark_current_removes_the_named_items_from_both_sets() {
        let mut cache = recorded(&["agent:local", "skill:a@c1", "skill:b@c1"]);
        decide(&mut cache, Scope::Project, &root(), false);
        let current = set(&["skill:a", "agent:local", "rule:a"]);
        assert!(mark_current(&mut cache, &root(), &current));
        let state = &cache.scopes[&key(&root())];
        assert_eq!(state.updates, set(&["skill:b@c1"]));
        assert_eq!(state.reported, set(&["skill:b@c1"]));
        assert!(!mark_current(&mut cache, &root(), &current));
        assert!(!mark_current(&mut cache, &other_root(), &current));
    }

    #[test]
    fn a_changed_set_prints_again() {
        let mut cache = recorded(&["skill:a@c1"]);
        assert!(decide(&mut cache, Scope::Project, &root(), false).is_some());
        record_check(
            &mut cache,
            &root(),
            set(&["skill:a@c2"]),
            Reached::Fully,
            2_000,
        );
        assert!(decide(&mut cache, Scope::Project, &root(), false).is_some());
        assert_eq!(decide(&mut cache, Scope::Project, &root(), false), None);
    }

    #[test]
    fn an_empty_set_prints_nothing_and_clears_the_reported_set() {
        let mut cache = recorded(&["skill:a@c1"]);
        assert!(decide(&mut cache, Scope::Project, &root(), false).is_some());
        record_check(&mut cache, &root(), vec![], Reached::Fully, 2_000);
        assert_eq!(decide(&mut cache, Scope::Project, &root(), false), None);
        assert!(cache.scopes[&key(&root())].reported.is_empty());
        record_check(
            &mut cache,
            &root(),
            set(&["skill:a@c1"]),
            Reached::Fully,
            3_000,
        );
        assert!(decide(&mut cache, Scope::Project, &root(), false).is_some());
    }

    #[test]
    fn an_equal_set_leaves_the_cache_unchanged() {
        let mut cache = recorded(&["skill:a@c1"]);
        decide(&mut cache, Scope::Project, &root(), false);
        let before = cache.clone();
        assert_eq!(decide(&mut cache, Scope::Project, &root(), false), None);
        assert_eq!(cache, before);
    }

    #[test]
    fn a_check_that_reached_no_source_keeps_the_updates_and_sets_checked_at() {
        let mut cache = recorded(&["skill:a@c1"]);
        record_check(&mut cache, &root(), vec![], Reached::Nothing, 5_000);
        let state = &cache.scopes[&key(&root())];
        assert_eq!(state.updates, set(&["skill:a@c1"]));
        assert_eq!(state.checked_at, 5_000);
    }

    #[test]
    fn reached_tells_whether_no_some_or_every_source_answered() {
        let failed = || {
            source(
                SourceStatus::NotReachable {
                    reason: "offline".into(),
                },
                vec![],
            )
        };
        let skipped = || source(SourceStatus::NotChecked, vec![]);
        let fine = || source(SourceStatus::UpToDate, vec![]);
        assert_eq!(reached(&check(vec![])), Reached::Fully);
        assert_eq!(reached(&check(vec![failed()])), Reached::Nothing);
        assert_eq!(reached(&check(vec![failed(), skipped()])), Reached::Nothing);
        assert_eq!(reached(&check(vec![failed(), fine()])), Reached::Partly);
        assert_eq!(reached(&check(vec![skipped(), fine()])), Reached::Partly);
        assert_eq!(reached(&check(vec![fine(), fine()])), Reached::Fully);
        assert_eq!(
            reached(&check(vec![source(update(Some("c1")), vec![])])),
            Reached::Fully
        );
    }

    #[test]
    fn a_partly_reached_check_keeps_the_earlier_entries_that_it_did_not_find() {
        let mut cache = recorded(&["rule:b@c1", "skill:a@c1", "skill:b@c1"]);
        record_check(
            &mut cache,
            &root(),
            set(&["skill:a@c2", "skill:z@c2"]),
            Reached::Partly,
            2_000,
        );
        let state = &cache.scopes[&key(&root())];
        // `skill:a` is in the new set, so its earlier entry is replaced.
        // `skill:b` has the kind of `skill:a` and another name: it stays.
        assert_eq!(
            state.updates,
            set(&["rule:b@c1", "skill:a@c2", "skill:b@c1", "skill:z@c2"])
        );
        assert_eq!(state.checked_at, 2_000);
    }

    #[test]
    fn a_fully_reached_check_replaces_the_set() {
        let mut cache = recorded(&["rule:b@c1", "skill:a@c1"]);
        record_check(
            &mut cache,
            &root(),
            set(&["skill:a@c2"]),
            Reached::Fully,
            2_000,
        );
        assert_eq!(cache.scopes[&key(&root())].updates, set(&["skill:a@c2"]));
    }

    #[test]
    fn an_entry_without_a_commit_is_matched_by_kind_and_name() {
        let mut cache = recorded(&["agent:local", "agent:other", "skill:local@c1"]);
        record_check(
            &mut cache,
            &root(),
            set(&["agent:local@c2"]),
            Reached::Partly,
            2_000,
        );
        // The new entry replaces `agent:local`; the other name and the other
        // kind with the same name stay.
        assert_eq!(
            cache.scopes[&key(&root())].updates,
            set(&["agent:local@c2", "agent:other", "skill:local@c1"])
        );
    }

    #[test]
    fn a_subset_from_a_partly_reached_check_does_not_print_a_second_line() {
        let full = ["rule:b@c1", "skill:a@c1"];
        let mut cache = recorded(&full);
        assert!(decide(&mut cache, Scope::Project, &root(), false).is_some());
        record_check(
            &mut cache,
            &root(),
            set(&["skill:a@c1"]),
            Reached::Partly,
            2_000,
        );
        assert_eq!(decide(&mut cache, Scope::Project, &root(), false), None);
        record_check(&mut cache, &root(), set(&full), Reached::Fully, 3_000);
        assert_eq!(decide(&mut cache, Scope::Project, &root(), false), None);
    }

    fn other_root() -> PathBuf {
        PathBuf::from("/work/other")
    }

    fn cache_of(entries: &[(&Path, &[&str])]) -> NoticeCache {
        let mut cache = NoticeCache::default();
        for (root, updates) in entries {
            record_check(&mut cache, root, set(updates), Reached::Fully, 1_000);
        }
        cache
    }

    #[test]
    fn merge_roots_applies_only_the_handled_roots_to_the_fresh_cache() {
        let fresh = cache_of(&[
            (&root(), &["skill:old@c0"]),
            (&other_root(), &["skill:o@c9"]),
        ]);
        let mine = cache_of(&[
            (&root(), &["skill:new@c1"]),
            (&other_root(), &["skill:o@c1"]),
        ]);
        let merged = merge_roots(fresh, &mine, &[root()], &[root()]);
        assert_eq!(merged.scopes[&key(&root())].updates, set(&["skill:new@c1"]));
        assert_eq!(
            merged.scopes[&key(&other_root())].updates,
            set(&["skill:o@c9"])
        );
    }

    #[test]
    fn merge_roots_removes_a_handled_root_that_is_absent_from_my_cache() {
        let fresh = cache_of(&[(&root(), &["skill:a@c1"]), (&other_root(), &["skill:o@c1"])]);
        let merged = merge_roots(fresh, &NoticeCache::default(), &[root()], &[]);
        assert!(!merged.scopes.contains_key(&key(&root())));
        assert!(merged.scopes.contains_key(&key(&other_root())));
    }

    #[test]
    fn merge_roots_adds_a_handled_root_that_the_fresh_cache_lacks() {
        let mine = cache_of(&[(&root(), &["skill:a@c1"])]);
        let merged = merge_roots(NoticeCache::default(), &mine, &[root()], &[]);
        assert_eq!(merged, mine);
    }

    #[test]
    fn merge_roots_keeps_the_updates_of_fresh_for_a_root_that_was_not_checked() {
        // `mine` loaded the cache before an `update` removed `skill:a` from
        // the file, and printed both entries without a lookup.
        let mut mine = cache_of(&[(&root(), &["skill:a@c1", "skill:b@c1"])]);
        decide(&mut mine, Scope::Project, &root(), true);
        let mut fresh = cache_of(&[(&root(), &["skill:a@c1", "skill:b@c1"])]);
        mark_current(&mut fresh, &root(), &set(&["skill:a"]));
        let merged = merge_roots(fresh, &mine, &[root()], &[]);
        let state = &merged.scopes[&key(&root())];
        assert_eq!(state.updates, set(&["skill:b@c1"]));
        assert_eq!(state.reported, set(&["skill:b@c1"]));
    }

    #[test]
    fn merge_roots_keeps_the_set_that_another_run_printed_after_a_lookup() {
        // Run A loaded the old set and did not look up the root. Run B looked
        // it up, found a new set, printed it and saved. A then saves.
        let mut mine = cache_of(&[(&root(), &["skill:a@c1"])]);
        decide(&mut mine, Scope::Project, &root(), false);
        let mut fresh = cache_of(&[(&root(), &["skill:a@c2", "skill:b@c2"])]);
        decide(&mut fresh, Scope::Project, &root(), false);
        let mut merged = merge_roots(fresh, &mine, &[root()], &[]);
        assert_eq!(
            merged.scopes[&key(&root())].reported,
            set(&["skill:a@c2", "skill:b@c2"])
        );
        assert_eq!(decide(&mut merged, Scope::Project, &root(), false), None);
    }

    /// `runs` plain notice runs in sequence, each loading the file that the
    /// previous one saved. No run looks up the root, so `checked` is empty in
    /// every run.
    fn plain_runs(mut file: NoticeCache, runs: usize) -> (NoticeCache, usize) {
        let mut printed = 0;
        for _ in 0..runs {
            let mut mine = file.clone();
            if decide(&mut mine, Scope::Project, &root(), false).is_some() {
                printed += 1;
            }
            file = merge_roots(file, &mine, &[root()], &[]);
        }
        (file, printed)
    }

    #[test]
    fn a_plain_run_after_a_quiet_check_of_a_changed_set_prints_once() {
        // A quiet check recorded `skill:a@c2`; `reported` still names `c1`.
        let mut file = recorded(&["skill:a@c1"]);
        decide(&mut file, Scope::Project, &root(), false);
        record_check(
            &mut file,
            &root(),
            set(&["skill:a@c2"]),
            Reached::Fully,
            2_000,
        );
        let (file, printed) = plain_runs(file, 3);
        assert_eq!(printed, 1);
        assert_eq!(file.scopes[&key(&root())].reported, set(&["skill:a@c2"]));
    }

    #[test]
    fn a_run_that_overlapped_a_run_that_printed_a_new_set_causes_no_second_print() {
        let mut mine = recorded(&["skill:a@c1"]);
        decide(&mut mine, Scope::Project, &root(), false);
        let mut fresh = recorded(&["skill:a@c2", "skill:b@c2"]);
        decide(&mut fresh, Scope::Project, &root(), false);
        let merged = merge_roots(fresh, &mine, &[root()], &[]);
        let (_, printed) = plain_runs(merged, 2);
        assert_eq!(printed, 0);
    }

    #[test]
    fn a_run_that_overlapped_an_update_does_not_bring_back_the_removed_items() {
        let mut mine = recorded(&["skill:a@c1", "skill:b@c1"]);
        decide(&mut mine, Scope::Project, &root(), false);
        let mut fresh = mine.clone();
        mark_current(&mut fresh, &root(), &set(&["skill:a"]));
        let merged = merge_roots(fresh, &mine, &[root()], &[]);
        let state = &merged.scopes[&key(&root())];
        assert_eq!(state.updates, set(&["skill:b@c1"]));
        assert_eq!(state.reported, set(&["skill:b@c1"]));
    }

    #[test]
    fn a_quiet_run_on_a_root_that_was_not_checked_leaves_the_set_unreported() {
        // A plain run printed `skill:a@c1`, then a quiet check stored the new
        // set `skill:a@c2`, so `reported` holds the stale entry. A quiet run
        // does not call `decide`, so its `reported` equals the one it loaded.
        let mut file = recorded(&["skill:a@c1"]);
        decide(&mut file, Scope::Project, &root(), false);
        record_check(
            &mut file,
            &root(),
            set(&["skill:a@c2"]),
            Reached::Fully,
            2_000,
        );
        let mine = file.clone();
        let merged = merge_roots(file, &mine, &[root()], &[]);
        assert!(merged.scopes[&key(&root())].reported.is_empty());
        let (_, printed) = plain_runs(merged, 2);
        assert_eq!(printed, 1);
    }

    #[test]
    fn the_merged_reported_set_follows_the_order_of_the_updates() {
        let mut fresh = recorded(&["agent:a", "rule:b@c1", "skill:c@c1"]);
        fresh.scopes.get_mut(&key(&root())).unwrap().reported = set(&["rule:b@c1"]);
        let mut mine = fresh.clone();
        mine.scopes.get_mut(&key(&root())).unwrap().reported = set(&["agent:a", "skill:c@c1"]);
        let merged = merge_roots(fresh, &mine, &[root()], &[]);
        let state = &merged.scopes[&key(&root())];
        assert_eq!(state.reported, state.updates);
    }

    #[test]
    fn three_plain_sessions_without_overlap_print_a_set_once() {
        let (file, printed) = plain_runs(recorded(&["skill:b@c1", "rule:a@c1", "agent:z"]), 3);
        assert_eq!(printed, 1);
        let state = &file.scopes[&key(&root())];
        assert_eq!(state.reported, state.updates);
    }

    #[test]
    fn mark_current_matches_the_kind_and_the_whole_name() {
        let mut cache = recorded(&["rule:a@c1", "skill:a@c1", "skill:ab@c1"]);
        assert!(mark_current(&mut cache, &root(), &set(&["skill:a"])));
        assert_eq!(
            cache.scopes[&key(&root())].updates,
            set(&["rule:a@c1", "skill:ab@c1"])
        );
    }

    #[test]
    fn mark_current_in_file_saves_the_removal_and_ignores_an_absent_root() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(CACHE_FILE_NAME);
        recorded(&["skill:a@c1", "skill:b@c1"]).save(&path).unwrap();
        mark_current_in_file(&path, &root(), &set(&["skill:a"]));
        assert_eq!(
            NoticeCache::load(&path).scopes[&key(&root())].updates,
            set(&["skill:b@c1"])
        );
        mark_current_in_file(&path, &other_root(), &set(&["skill:b"]));
        assert_eq!(
            NoticeCache::load(&path).scopes[&key(&root())].updates,
            set(&["skill:b@c1"])
        );
    }

    #[test]
    fn current_items_takes_the_statuses_that_leave_an_item_current() {
        use crate::pipeline::{PreviewAction, SkipCause, UpdatedItem};
        let item = |name: &str, status| UpdatedItem {
            kind: ItemKind::Skill,
            name: name.into(),
            source: "owner/repo".into(),
            status,
        };
        let report = UpdateReport {
            items: vec![
                item("up-to-date", UpdateStatus::UpToDate),
                item(
                    "updated",
                    UpdateStatus::Updated {
                        old_hash: None,
                        new_hash: None,
                    },
                ),
                item("completed", UpdateStatus::CompletedInterrupted),
                item(
                    "moved",
                    UpdateStatus::MovedToCurrentLayout {
                        kept_old_copy: true,
                    },
                ),
                UpdatedItem {
                    kind: ItemKind::Agent,
                    name: "removed".into(),
                    source: "owner/repo".into(),
                    status: UpdateStatus::Removed,
                },
                item("skipped", UpdateStatus::SkippedModified { files: vec![] }),
                item(
                    "not-applied",
                    UpdateStatus::NotApplied {
                        action: PreviewAction::Skip,
                    },
                ),
                item(
                    "source-skipped",
                    UpdateStatus::SourceSkipped {
                        cause: SkipCause::Unreachable,
                    },
                ),
            ],
            ..UpdateReport::default()
        };
        assert_eq!(
            current_items(&report),
            set(&[
                "skill:up-to-date",
                "skill:updated",
                "skill:completed",
                "skill:moved",
                "agent:removed"
            ])
        );
    }

    #[test]
    fn current_items_clears_the_old_name_of_an_applied_rename_from_the_notice() {
        let report = UpdateReport {
            details: crate::pipeline::UpdateDetails {
                renames: vec![crate::pipeline::ItemRename {
                    kind: ItemKind::Rule,
                    old_name: "Guard".into(),
                    name: "Warden".into(),
                }],
                ..Default::default()
            },
            items: vec![crate::pipeline::UpdatedItem {
                kind: ItemKind::Rule,
                name: "Warden".into(),
                source: "local:/source".into(),
                status: UpdateStatus::Updated {
                    old_hash: None,
                    new_hash: None,
                },
            }],
            ..Default::default()
        };
        let mut cache = recorded(&["rule:Guard@c1"]);
        mark_current(&mut cache, &root(), &current_items(&report));
        assert!(cache.scopes[&key(&root())].updates.is_empty());
    }

    #[test]
    fn forget_removes_the_state_of_a_root() {
        let mut cache = cache_of(&[(&root(), &["skill:a@c1"]), (&other_root(), &[])]);
        forget(&mut cache, &root());
        assert_eq!(cache, cache_of(&[(&other_root(), &[])]));
    }

    #[test]
    fn prune_drops_the_roots_that_the_predicate_rejects() {
        let mut cache = cache_of(&[(&root(), &["skill:a@c1"]), (&other_root(), &[])]);
        prune(&mut cache, |r| r == other_root(), |_| false);
        assert_eq!(cache, cache_of(&[(&other_root(), &[])]));
    }

    #[test]
    fn one_update_uses_the_singular_form() {
        let mut cache = recorded(&["skill:a@c1"]);
        assert_eq!(
            decide(&mut cache, Scope::Project, &root(), false).as_deref(),
            Some("upskill: 1 update available (project). Run \"upskill update\".")
        );
    }

    #[test]
    fn the_global_line_names_the_global_flag() {
        let mut cache = recorded(&["skill:a@c1"]);
        assert_eq!(
            decide(&mut cache, Scope::Global, &root(), false).as_deref(),
            Some("upskill: 1 update available (global). Run \"upskill update --global\".")
        );
    }

    #[test]
    fn an_invalid_cache_file_loads_as_empty() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(CACHE_FILE_NAME);
        assert_eq!(NoticeCache::load(&path), NoticeCache::default());
        fs::write(&path, "not json {").unwrap();
        assert_eq!(NoticeCache::load(&path), NoticeCache::default());
    }

    #[test]
    fn save_then_load_returns_the_same_cache() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("nested/cache").join(CACHE_FILE_NAME);
        let mut cache = recorded(&["skill:a@c1", "rule:b"]);
        decide(&mut cache, Scope::Project, &root(), false);
        cache.save(&path).unwrap();
        assert_eq!(NoticeCache::load(&path), cache);
        let names: Vec<_> = fs::read_dir(path.parent().unwrap())
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .collect();
        assert_eq!(names.len(), 1, "no temporary file stays: {names:?}");
    }

    #[test]
    fn update_set_is_sorted_and_names_the_target_commit() {
        let check = check(vec![
            source(
                update(Some("c9")),
                vec![(ItemKind::Skill, "zeta"), (ItemKind::Rule, "alpha")],
            ),
            source(update(None), vec![(ItemKind::Agent, "local")]),
            source(SourceStatus::UpToDate, vec![(ItemKind::Skill, "ignored")]),
            source(SourceStatus::PinnedToCommit, vec![]),
        ]);
        assert_eq!(
            update_set(&check),
            set(&["agent:local", "rule:alpha@c9", "skill:zeta@c9"])
        );
    }

    #[test]
    fn a_check_time_in_the_future_needs_a_check() {
        let cache = recorded(&[]);
        assert!(needs_check(&cache, &root(), 999));
    }

    #[test]
    fn a_file_of_the_wrong_shape_loads_as_empty() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(CACHE_FILE_NAME);
        for text in ["[]", "{\"scopes\": 3}", "3", "null"] {
            fs::write(&path, text).unwrap();
            assert_eq!(NoticeCache::load(&path), NoticeCache::default(), "{text}");
        }
    }

    #[test]
    fn a_scope_without_the_reported_field_keeps_the_other_data() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(CACHE_FILE_NAME);
        fs::write(
            &path,
            r#"{"scopes": {"/work/project": {"checked_at": 7, "updates": ["skill:a@c1"]}}}"#,
        )
        .unwrap();
        let cache = NoticeCache::load(&path);
        let state = &cache.scopes["/work/project"];
        assert_eq!(state.checked_at, 7);
        assert_eq!(state.updates, set(&["skill:a@c1"]));
        assert!(state.reported.is_empty());
    }

    #[test]
    fn a_root_without_state_prints_nothing() {
        let mut cache = NoticeCache::default();
        assert_eq!(decide(&mut cache, Scope::Project, &root(), false), None);
        assert_eq!(cache, NoticeCache::default());
    }

    #[test]
    fn record_check_stores_the_updates_sorted() {
        let cache = recorded(&["skill:b@c1", "rule:a@c1"]);
        assert_eq!(
            cache.scopes[&key(&root())].updates,
            set(&["rule:a@c1", "skill:b@c1"])
        );
    }

    #[test]
    fn two_orders_of_one_set_print_once() {
        let mut cache = recorded(&["skill:b@c1", "rule:a@c1"]);
        assert!(decide(&mut cache, Scope::Project, &root(), false).is_some());
        record_check(
            &mut cache,
            &root(),
            set(&["rule:a@c1", "skill:b@c1"]),
            Reached::Fully,
            2_000,
        );
        assert_eq!(decide(&mut cache, Scope::Project, &root(), false), None);
    }

    #[test]
    fn the_same_item_listed_twice_counts_once() {
        let check = check(vec![
            source(update(Some("c9")), vec![(ItemKind::Skill, "a")]),
            source(update(Some("c9")), vec![(ItemKind::Skill, "a")]),
        ]);
        assert_eq!(update_set(&check), set(&["skill:a@c9"]));
    }

    fn ver(major: u64, minor: u64, patch: u64) -> Version {
        Version {
            major,
            minor,
            patch,
        }
    }

    fn cache_with_latest(latest: Version) -> NoticeCache {
        let mut cache = NoticeCache::default();
        record_release(&mut cache, latest, 1_000);
        cache
    }

    #[test]
    fn old_cache_without_release_key_loads() {
        let cache: NoticeCache = serde_json::from_str(r#"{"scopes":{}}"#).unwrap();
        assert_eq!(cache.release, ReleaseState::default());
    }

    #[test]
    fn release_check_due_after_24h_and_on_clock_skew() {
        let cache = cache_with_latest(ver(0, 9, 4));
        assert!(!needs_release_check(
            &cache,
            1_000 + NETWORK_PERIOD_SECS - 1
        ));
        assert!(needs_release_check(&cache, 1_000 + NETWORK_PERIOD_SECS));
        assert!(needs_release_check(&cache, 999));
        assert!(needs_release_check(
            &NoticeCache::default(),
            NETWORK_PERIOD_SECS
        ));
    }

    #[test]
    fn decide_release_prints_once_then_silent() {
        let mut cache = cache_with_latest(ver(0, 10, 0));
        let line = decide_release(&mut cache, ver(0, 9, 4), false);
        let expected = if cfg!(windows) {
            "upskill 0.10.0 is available (you have 0.9.4): irm https://raw.githubusercontent.com/driftsys/upskill/main/install.ps1 | iex"
        } else {
            "upskill 0.10.0 is available (you have 0.9.4): curl -fsSL https://raw.githubusercontent.com/driftsys/upskill/main/install.sh | sh"
        };
        assert_eq!(line.as_deref(), Some(expected));
        assert_eq!(decide_release(&mut cache, ver(0, 9, 4), false), None);
    }

    #[test]
    fn decide_release_repeat_prints_again() {
        let mut cache = cache_with_latest(ver(0, 10, 0));
        assert!(decide_release(&mut cache, ver(0, 9, 4), true).is_some());
        assert!(decide_release(&mut cache, ver(0, 9, 4), true).is_some());
    }

    #[test]
    fn current_newer_than_latest_prints_nothing() {
        let mut cache = cache_with_latest(ver(0, 9, 4));
        assert_eq!(decide_release(&mut cache, ver(0, 10, 0), true), None);
    }

    #[test]
    fn equal_versions_print_nothing() {
        let mut cache = cache_with_latest(ver(0, 9, 4));
        assert_eq!(decide_release(&mut cache, ver(0, 9, 4), true), None);
    }

    #[test]
    fn merge_roots_keeps_the_reported_release_of_either_run() {
        // Run B printed the line for 0.9.6 and saved. Run A, with the newer
        // `checked_at`, then saves state where 0.9.6 is not reported yet.
        let mut printed = NoticeCache::default();
        record_release(&mut printed, ver(0, 9, 6), 1_000);
        assert!(decide_release(&mut printed, ver(0, 9, 5), false).is_some());
        let mut mine = NoticeCache::default();
        record_release(&mut mine, ver(0, 9, 6), 2_000);
        let mut merged = merge_roots(printed.clone(), &mine, &[], &[]);
        assert_eq!(merged.release.checked_at, 2_000);
        assert_eq!(merged.release.reported.as_deref(), Some("0.9.6"));
        assert_eq!(decide_release(&mut merged, ver(0, 9, 5), false), None);

        // The other order: the run that printed has the newer `checked_at`
        // and is merged into a file with an older reported version.
        let mut old = NoticeCache::default();
        record_release(&mut old, ver(0, 9, 4), 500);
        old.release.reported = Some("0.9.4".into());
        let merged = merge_roots(old, &printed, &[], &[]);
        assert_eq!(merged.release.reported.as_deref(), Some("0.9.6"));
    }

    #[test]
    fn merge_roots_keeps_newer_release_state() {
        let mut fresh = NoticeCache::default();
        record_release(&mut fresh, ver(0, 9, 4), 2_000);
        let mut mine = NoticeCache::default();
        record_release(&mut mine, ver(0, 9, 3), 1_000);
        let merged = merge_roots(fresh.clone(), &mine, &[], &[]);
        assert_eq!(merged.release.latest.as_deref(), Some("0.9.4"));

        let mut mine = NoticeCache::default();
        record_release(&mut mine, ver(0, 9, 5), 3_000);
        let merged = merge_roots(fresh.clone(), &mine, &[], &[]);
        assert_eq!(merged.release.latest.as_deref(), Some("0.9.5"));

        let mut tie = NoticeCache::default();
        record_release(&mut tie, ver(0, 9, 6), 2_000);
        let merged = merge_roots(fresh, &tie, &[], &[]);
        assert_eq!(merged.release.latest.as_deref(), Some("0.9.6"));
    }

    fn recommend_state(checked_at: u64, missing: &[&str], reported: &[&str]) -> RecommendState {
        RecommendState {
            plugins_checked_at: checked_at,
            missing_plugins: set(missing),
            reported: set(reported),
        }
    }

    fn cache_with(state: Option<RecommendState>) -> NoticeCache {
        let mut cache = NoticeCache::default();
        if let Some(state) = state {
            cache.recommend.insert(key(&root()), state);
        }
        cache
    }

    #[test]
    fn merge_recommend_keeps_the_later_plugin_check_and_my_reported() {
        let mut fresh = cache_with(Some(recommend_state(200, &["plugin:claude:b"], &["old"])));
        let mine = cache_with(Some(recommend_state(100, &["plugin:claude:a"], &["mine"])));
        merge_recommend(&mut fresh, &mine, &root());
        assert_eq!(
            fresh.recommend[&key(&root())],
            recommend_state(200, &["plugin:claude:b"], &["mine"])
        );
    }

    #[test]
    fn merge_recommend_takes_my_state_when_my_check_is_not_older() {
        let mut fresh = cache_with(Some(recommend_state(100, &["plugin:claude:b"], &["old"])));
        let mine = cache_with(Some(recommend_state(100, &["plugin:claude:a"], &["mine"])));
        merge_recommend(&mut fresh, &mine, &root());
        assert_eq!(
            fresh.recommend[&key(&root())],
            recommend_state(100, &["plugin:claude:a"], &["mine"])
        );
    }

    #[test]
    fn merge_recommend_inserts_into_a_cache_without_the_root() {
        let mut fresh = cache_with(None);
        let mine = cache_with(Some(recommend_state(100, &[], &["mine"])));
        merge_recommend(&mut fresh, &mine, &root());
        assert_eq!(
            fresh.recommend[&key(&root())],
            recommend_state(100, &[], &["mine"])
        );
    }

    #[test]
    fn merge_recommend_removes_the_root_that_mine_lacks() {
        let mut fresh = cache_with(Some(recommend_state(100, &[], &["old"])));
        merge_recommend(&mut fresh, &cache_with(None), &root());
        assert!(fresh.recommend.is_empty());
    }

    fn missing(id: &str) -> Missing {
        Missing {
            id: id.into(),
            label: format!("label {id}"),
            command: format!("cmd {id}"),
        }
    }

    #[test]
    fn recommend_prints_once() {
        let mut cache = NoticeCache::default();
        let m = [missing("bundle:a#b")];
        let lines = decide_recommend(&mut cache, &root(), &m, false);
        assert_eq!(
            lines,
            vec!["upskill: this project recommends label bundle:a#b. Run \"cmd bundle:a#b\"."]
        );
        assert!(decide_recommend(&mut cache, &root(), &m, false).is_empty());
    }

    #[test]
    fn recommend_prints_again_when_set_changes() {
        let mut cache = NoticeCache::default();
        decide_recommend(&mut cache, &root(), &[missing("a")], false);
        let lines = decide_recommend(&mut cache, &root(), &[missing("a"), missing("b")], false);
        assert_eq!(
            lines,
            vec![
                "upskill: this project recommends label a. Run \"cmd a\".",
                "upskill: this project recommends label b. Run \"cmd b\"."
            ]
        );
    }

    #[test]
    fn recommend_repeat_prints_every_time() {
        let mut cache = NoticeCache::default();
        let m = [missing("a")];
        let line = "upskill: this project recommends label a. Run \"cmd a\".";
        assert_eq!(decide_recommend(&mut cache, &root(), &m, true), vec![line]);
        assert_eq!(decide_recommend(&mut cache, &root(), &m, true), vec![line]);
    }

    #[test]
    fn recommend_empty_clears_reported() {
        let mut cache = NoticeCache::default();
        let m = [missing("a")];
        decide_recommend(&mut cache, &root(), &m, false);
        assert!(decide_recommend(&mut cache, &root(), &[], false).is_empty());
        assert!(cache.recommend[&key(&root())].reported.is_empty());
        assert_eq!(
            decide_recommend(&mut cache, &root(), &m, false),
            vec!["upskill: this project recommends label a. Run \"cmd a\"."]
        );
    }

    #[test]
    fn plugin_check_due_after_period_or_clock_back() {
        let mut cache = NoticeCache::default();
        assert!(needs_plugin_check(&cache, &root(), 1000));
        record_plugin_check(&mut cache, &root(), vec!["b".into(), "a".into()], 1000);
        assert_eq!(cache.recommend[&key(&root())].missing_plugins, ["a", "b"]);
        assert!(!needs_plugin_check(
            &cache,
            &root(),
            1000 + NETWORK_PERIOD_SECS - 1
        ));
        assert!(needs_plugin_check(
            &cache,
            &root(),
            1000 + NETWORK_PERIOD_SECS
        ));
        assert!(needs_plugin_check(&cache, &root(), 999));
    }

    #[test]
    fn prune_removes_recommend_roots_without_a_manifest() {
        let mut cache = NoticeCache::default();
        record_plugin_check(&mut cache, &root(), vec![], 1);
        prune(&mut cache, |_| true, |_| false);
        assert!(cache.recommend.is_empty());
    }

    #[test]
    fn a_plugin_check_with_only_unknown_results_is_not_an_answer() {
        let unknown = ("plugin:claude:a".to_string(), PluginProbe::Unknown);
        assert!(!plugin_check_answered(&[]));
        assert!(!plugin_check_answered(&[unknown.clone(), unknown.clone()]));
        for probe in [
            PluginProbe::Present,
            PluginProbe::Missing,
            PluginProbe::CliNotFound,
        ] {
            assert!(plugin_check_answered(&[
                unknown.clone(),
                ("plugin:claude:b".to_string(), probe)
            ]));
            assert!(plugin_check_answered(&[
                ("plugin:claude:b".to_string(), probe),
                unknown.clone()
            ]));
        }
    }

    #[test]
    fn failed_plugin_check_keeps_cached_id_and_not_found_drops_it() {
        let previous = vec![
            "plugin:claude:a".to_string(),
            "plugin:copilot:a".to_string(),
        ];
        let results = vec![
            ("plugin:claude:a".to_string(), PluginProbe::Unknown),
            ("plugin:copilot:a".to_string(), PluginProbe::CliNotFound),
            ("plugin:claude:b".to_string(), PluginProbe::Unknown),
            ("plugin:claude:c".to_string(), PluginProbe::Missing),
            ("plugin:claude:d".to_string(), PluginProbe::Present),
        ];
        assert_eq!(
            plugin_ids_after_check(&previous, &results),
            ["plugin:claude:a", "plugin:claude:c"]
        );
    }
}
