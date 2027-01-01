//! Core install pipeline: walk SSOT layout → parse → render → plan.
//!
//! These functions own the "for each item: parse its frontmatter,
//! render per-client, plan the output files" loop. They write nothing;
//! [`super::apply::apply_plan`] writes the plan and deletes stale
//! outputs. The consumer-facing entry point
//! [`super::install_with_lockfile`] coordinates this module with the
//! lockfile and ancillary writes.
//!
//! Plugin orchestration ([`install_plugins_from_bundles`], ADR-0008)
//! also lives here because it is logically part of "what the install
//! pipeline does for a bundle".

use anyhow::{Context, Result};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use super::discovery::{
    detect_item_entrypoint, find_bundle_by_name, find_registry_root, has_matching_items,
    is_bundle_file, iter_item_dirs, iter_item_resources, probe_effective_name,
};
use super::hash::hash_item_dir;
use super::output::{SourceItem, is_dir_backed, output_path, resource_base_path};
use super::plan::{PlanNames, PlannedFile, PlannedItem};
use super::{
    ALL_CLIENTS, InstallReport, InstalledItem, ItemKind, McpResult, PluginResult, TemporaryClone,
};
use crate::generate::{self, Client};
use crate::lockfile::LockedItem;
use crate::model::{Agent, Audience, RequireRef, Rule, Skill};
use crate::parse::frontmatter;
use crate::scope::Scope;
use crate::select::ClientSelection;
use crate::source::{InstallSource, parse_install_source};

/// Install every item under `source` into `target`, generating per-client
/// output for each client unless filtered by the item's `audience` field.
///
/// Bundle dispatch: when `source` is a `*.bundle.yaml` file (not a
/// directory), discovers sibling bundles in the registry root walked up
/// from the file, resolves transitively (per [`crate::bundle::resolve`]),
/// and installs only the resolved items. The reached bundles are
/// surfaced via [`InstallReport::bundles`] so the lockfile slice can
/// record them.
///
/// Plans every output, then writes the plan with no previous ownership
/// record (a new empty [`crate::lockfile::Lockfile`]); the computed record
/// is discarded. Existing files at the planned paths are replaced
/// (`overwrite` is true). A reinstall through this function deletes no
/// file: not the files that the new version no longer produces, and not
/// the output of a client that the item's `audience:` excludes.
pub fn install_from_local_path(
    source: &Path,
    target: &Path,
    filter: Option<&crate::bundle::ResolvedItems>,
) -> Result<InstallReport> {
    let mut report = install_from_local_path_selective(
        source,
        filter,
        &ClientSelection::all(),
        &PlanNames::default(),
        Scope::Project,
    )?;
    let outcome = super::apply::apply_plan(
        target,
        &mut crate::lockfile::Lockfile::new(),
        &report.planned,
        true,
        None,
        false,
    )?;
    report.written_files = outcome.written_files;
    Ok(report)
}

/// Plan one schema-1 item in the project layout. Resolve its source directory
/// first, since another item with the same name can have different resources.
pub(super) fn plan_item_for_adoption(
    source: &Path,
    item: &LockedItem,
) -> Result<Option<PlannedItem>> {
    let name = item.source_name.as_ref().unwrap_or(&item.name);
    let entrypoint = item.kind.entrypoint_filename();
    let mut candidates = iter_item_dirs(source)?.into_iter().filter(|(folder, dir)| {
        if item.group.as_ref().is_some_and(|group| group != folder) {
            return false;
        }
        let entry = dir.join(entrypoint);
        entry.is_file() && probe_effective_name(&entry, item.kind, folder) == *name
    });
    let Some(candidate) = candidates.next() else {
        return Ok(None);
    };
    if candidates.next().is_some() {
        return Ok(None);
    }

    let mut names = PlanNames::default();
    if name != &item.name {
        names.aliases.insert(name.clone(), item.name.clone());
    }
    let mut report = InstallReport::default();
    plan_item_dirs(
        item.kind,
        [candidate],
        &mut report,
        None,
        &ClientSelection::all(),
        &names,
        Scope::Project,
    )?;
    Ok(report.planned.pop().filter(|plan| plan.name == item.name))
}

/// Plans [`install_from_local_path`] with an explicit consumer-side client
/// selection (ADR-0012), `--as` aliases and `--exclude` names (see
/// [`PlanNames`]). Writes nothing: the outputs are in
/// [`InstallReport::planned`].
pub(super) fn install_from_local_path_selective(
    source: &Path,
    filter: Option<&crate::bundle::ResolvedItems>,
    selection: &ClientSelection,
    names: &PlanNames,
    scope: Scope,
) -> Result<InstallReport> {
    if is_bundle_file(source) {
        return install_bundle_file(source, selection, names, scope);
    }
    let mut report = InstallReport::default();
    for kind in [ItemKind::Skill, ItemKind::Rule, ItemKind::Agent] {
        install_items_of_kind(kind, source, &mut report, filter, selection, names, scope)?;
    }
    Ok(report)
}

/// Push to `out` every item directory under `source` (see
/// [`SourceItem`]). An item that `filter` selects (all items when `filter`
/// is `None`) gets its installed name: the alias that `names` gives
/// (`--as`, through [`PlanNames::alias_for`], the mapping the plan uses),
/// else its source name. An item that `filter` does not select is pushed
/// without an installed name, so that its directory is still protected. The
/// item `audience` is not applied, so an item that the install skips for
/// the selected clients is still checked as installed. An item whose source
/// name is in `names.excludes` is marked as excluded (the plan matches
/// `--exclude` the same way).
pub(super) fn collect_source_items(
    source: &Path,
    filter: Option<&crate::bundle::ResolvedItems>,
    names: &PlanNames,
    out: &mut Vec<SourceItem>,
) -> Result<()> {
    for kind in [ItemKind::Skill, ItemKind::Rule, ItemKind::Agent] {
        for (folder, dir) in iter_item_dirs(source)? {
            let entry_path = dir.join(kind.entrypoint_filename());
            if !entry_path.exists() {
                continue;
            }
            let name = probe_effective_name(&entry_path, kind, &folder);
            let installed =
                if !names.takes(kind) || filter.is_some_and(|items| !items.contains(kind, &name)) {
                    None
                } else {
                    Some(names.alias_for(&name).unwrap_or(&name).clone())
                };
            out.push(SourceItem {
                kind,
                excluded: names.excludes.contains(&name),
                name,
                installed,
                dir,
                root: source.to_path_buf(),
            });
        }
    }
    Ok(())
}

/// Find the registry root of `bundle_path` and resolve the bundle against
/// its sibling bundles. Fails when a resolved bundle lists a name that no
/// item directory of the registry root provides and that `excludes` does not
/// hold (see [`check_bundle_items`]).
fn resolve_bundle_file(
    bundle_path: &Path,
    excludes: &[String],
) -> Result<(PathBuf, crate::bundle::Resolved)> {
    let registry_root = find_registry_root(bundle_path).with_context(|| {
        format!(
            "find SSOT registry root containing skills/, rules/, agents/, or bundles/ \
             above {}",
            bundle_path.display()
        )
    })?;

    let entry = crate::parse::bundle::load(bundle_path)
        .with_context(|| format!("load entry bundle {}", bundle_path.display()))?;

    let available: Vec<crate::model::Bundle> = crate::parse::bundle::discover(&registry_root)
        .with_context(|| {
            format!(
                "discover sibling bundles under registry root {}",
                registry_root.display()
            )
        })?
        .into_iter()
        .map(|(_, b)| b)
        .collect();

    let resolved = crate::bundle::resolve(&entry, &available)?;
    check_bundle_items(
        &registry_root,
        &resolved.bundles,
        &registry_root.display().to_string(),
        &|item| excludes.iter().any(|e| e == item),
    )?;
    Ok((registry_root, resolved))
}

/// Fail when a bundle of `bundles` lists a name, of any kind, that no item
/// directory under `root` provides and that `excludes` does not hold
/// (issue #642). The message names the bundle, the source `label` and each
/// unresolved name.
fn check_bundle_items(
    root: &Path,
    bundles: &[crate::model::Bundle],
    label: &str,
    excludes: &dyn Fn(&str) -> bool,
) -> Result<()> {
    for bundle in bundles {
        let unresolved: Vec<String> =
            super::discovery::unresolved_bundle_items(root, &bundle.items)?
                .into_iter()
                .filter(|(_, item)| !excludes(item))
                .map(|(kind, item)| format!("{kind} `{item}`"))
                .collect();
        if !unresolved.is_empty() {
            anyhow::bail!(
                "bundle `{}` lists items that no item directory of source `{label}` provides: {}",
                bundle.name,
                unresolved.join(", ")
            );
        }
    }
    Ok(())
}

/// Plans the items of the bundle at `bundle_path` and its resolved
/// dependencies. Writes nothing.
pub(super) fn install_bundle_file(
    bundle_path: &Path,
    selection: &ClientSelection,
    names: &PlanNames,
    scope: Scope,
) -> Result<InstallReport> {
    let (registry_root, resolved) = resolve_bundle_file(bundle_path, &names.excludes)?;

    let mut report = InstallReport {
        bundles: resolved.bundles.clone(),
        ..InstallReport::default()
    };
    for kind in [ItemKind::Skill, ItemKind::Rule, ItemKind::Agent] {
        install_items_of_kind(
            kind,
            &registry_root,
            &mut report,
            Some(&resolved.items),
            selection,
            names,
            scope,
        )?;
    }
    Ok(report)
}

/// Run [`collect_source_items`] for the sources that
/// [`install_with_name_resolution_from_local`] reads for `names`, with the
/// items of each named bundle and each named item as installed items.
pub(super) fn collect_name_resolution_items(
    local_source: &Path,
    names: &[String],
    plan_names: &PlanNames,
    out: &mut Vec<SourceItem>,
) -> Result<()> {
    let mut item_names = Vec::new();
    for name in names {
        if let Some(bundle_path) = find_bundle_by_name(local_source, name) {
            let (registry_root, resolved) =
                resolve_bundle_file(&bundle_path, &plan_names.excludes)?;
            collect_source_items(&registry_root, Some(&resolved.items), plan_names, out)?;
        } else {
            item_names.push(name.clone());
        }
    }
    let filter = crate::bundle::ResolvedItems {
        rules: item_names.clone(),
        skills: item_names.clone(),
        agents: item_names,
    };
    collect_source_items(local_source, Some(&filter), plan_names, out)
}

/// The name-resolution branch of `prepared::prepare_install`: resolves
/// `items` as item or bundle names in an already-fetched local source path
/// (`prepare_install` has already called `fetch_ssot`).
/// Writes nothing: the outputs are in [`InstallReport::planned`].
pub(super) fn install_with_name_resolution_from_local(
    local_source: &Path,
    names: &[String],
    selection: &ClientSelection,
    plan_names: &PlanNames,
    scope: Scope,
) -> Result<InstallReport> {
    let mut bundle_paths: Vec<std::path::PathBuf> = Vec::new();
    let mut item_names: Vec<String> = Vec::new();

    for name in names {
        let has_items = has_matching_items(local_source, name);
        let bundle_path = find_bundle_by_name(local_source, name);

        match (has_items, bundle_path) {
            (true, Some(bp)) => {
                let rel = bp
                    .strip_prefix(local_source)
                    .unwrap_or(&bp)
                    .display()
                    .to_string();
                anyhow::bail!(
                    "'{}' matches both an item and a bundle\n\n  \
                     item:   {}/{}\n  \
                     bundle: {}\n\n\
                     Disambiguate by using the full path to the bundle:\n  \
                     upskill add <source>:{}",
                    name,
                    name,
                    detect_item_entrypoint(local_source, name),
                    rel,
                    rel,
                );
            }
            (false, Some(bp)) => bundle_paths.push(bp),
            (true, None) => item_names.push(name.clone()),
            (false, None) => {
                anyhow::bail!("no matching items or bundles in source for: {}", name);
            }
        }
    }

    let mut report = InstallReport::default();

    for bp in &bundle_paths {
        let bundle_report = install_bundle_file(bp, selection, plan_names, scope)?;
        report.items.extend(bundle_report.items);
        report.planned.extend(bundle_report.planned);
        report.bundles.extend(bundle_report.bundles);
        report
            .selection_skipped
            .extend(bundle_report.selection_skipped);
    }

    if !item_names.is_empty() {
        let filter = crate::bundle::ResolvedItems {
            rules: item_names.clone(),
            skills: item_names.clone(),
            agents: item_names.clone(),
        };
        let item_report = install_from_local_path_selective(
            local_source,
            Some(&filter),
            selection,
            plan_names,
            scope,
        )?;
        report.items.extend(item_report.items);
        report.planned.extend(item_report.planned);
        report
            .selection_skipped
            .extend(item_report.selection_skipped);
    }

    Ok(report)
}

// ---------------------------------------------------------------------------
// Same-source `requires` transitive closure
// ---------------------------------------------------------------------------

/// The transitive closure of items reached by expanding a requested set
/// along `requires` edges — possibly spanning multiple sources.
#[derive(Debug, Default)]
pub(super) struct DependencyClosure {
    /// Per canonical source label: the fetched root, its pinned ref, and
    /// the items to install from it (in dependency order).
    pub by_source: BTreeMap<String, SourceInstall>,
    /// Canonical source label each resolved `(kind, name)` came from.
    /// `(kind, name)` is globally unique within a valid closure (a clash
    /// across sources is a conflict error), so this maps cleanly.
    pub item_source: BTreeMap<(ItemKind, String), String>,
    /// Per canonical source label: the fetched root of every source that the
    /// resolution visited, also a source that contributes no item (for
    /// example an entry source that only declares `requires`). The overlap
    /// check protects the item directories of all of them.
    pub source_roots: BTreeMap<String, PathBuf>,
    /// `(kind, name) -> { "<requirer-kind>:<requirer-name>", .. }`. Empty
    /// for directly-requested items. Drives the lockfile's `required_by`.
    pub required_by: BTreeMap<(ItemKind, String), BTreeSet<String>>,
    /// Dependencies and bundle members that the run's excludes left out of
    /// the closure. A directly-requested item is never in this set.
    pub skipped: BTreeSet<(ItemKind, String)>,
    /// Tempdir guards for cross-source fetches. Held here so the clones
    /// outlive the per-source install calls in `prepared::prepare_install`;
    /// a `PreparedInstall` keeps the closure until its `commit` returns or
    /// it is dropped.
    #[allow(dead_code)]
    pub guards: Vec<TemporaryClone>,
}

impl DependencyClosure {
    /// Merge an item closure into a bundle closure, retaining fetch guards.
    pub(super) fn merge(&mut self, other: Self) -> Result<()> {
        for (item, source) in other.item_source {
            if let Some(existing) = self.item_source.get(&item) {
                anyhow::ensure!(
                    existing == &source,
                    "{} '{}' resolves from both {} and {}",
                    item.0,
                    item.1,
                    existing,
                    source
                );
            }
            self.item_source.insert(item, source);
        }
        for (label, source) in other.by_source {
            if let Some(existing) = self.by_source.get_mut(&label) {
                for (target, incoming) in [
                    (&mut existing.items.rules, source.items.rules),
                    (&mut existing.items.skills, source.items.skills),
                    (&mut existing.items.agents, source.items.agents),
                ] {
                    for name in incoming {
                        if !target.contains(&name) {
                            target.push(name);
                        }
                    }
                }
            } else {
                self.by_source.insert(label, source);
            }
        }
        // Keep the roots of the bundle closure for shared sources. Each source's
        // planned items then use the same root as its overlap check.
        for (label, root) in other.source_roots {
            self.source_roots.entry(label).or_insert(root);
        }
        for (item, requirers) in other.required_by {
            self.required_by.entry(item).or_default().extend(requirers);
        }
        self.skipped.extend(other.skipped);
        self.guards.extend(other.guards);
        Ok(())
    }

    /// Remove every item whose kind is not in `kinds` from `by_source`,
    /// `item_source` and the keys of `required_by`. No-op for an empty slice.
    /// A source with an entry in `by_label` keeps the kinds of that entry
    /// instead (#655).
    pub(super) fn retain_kinds(
        &mut self,
        kinds: &[ItemKind],
        by_label: &BTreeMap<String, Vec<ItemKind>>,
    ) {
        if kinds.is_empty() {
            return;
        }
        let kinds_of =
            |label: &str| -> &[ItemKind] { by_label.get(label).map_or(kinds, Vec::as_slice) };
        for (label, source) in &mut self.by_source {
            let kinds = kinds_of(label);
            if !kinds.contains(&ItemKind::Rule) {
                source.items.rules.clear();
            }
            if !kinds.contains(&ItemKind::Skill) {
                source.items.skills.clear();
            }
            if !kinds.contains(&ItemKind::Agent) {
                source.items.agents.clear();
            }
        }
        let mut narrowed = BTreeSet::new();
        self.item_source.retain(|key, label| {
            let keep = kinds_of(label).contains(&key.0);
            if !keep {
                narrowed.insert(key.clone());
            }
            keep
        });
        self.required_by
            .retain(|key, _| kinds.contains(&key.0) && !narrowed.contains(key));
    }
}

/// One source's contribution to a [`DependencyClosure`].
#[derive(Debug)]
pub(super) struct SourceInstall {
    pub root: PathBuf,
    pub git_ref: Option<String>,
    /// The commit that the fetch of this source resolved; `None` for a local
    /// path source.
    pub commit: Option<String>,
    pub items: crate::bundle::ResolvedItems,
}

/// A fetched-and-indexed source, cached by canonical label during DFS.
struct FetchedItemSource {
    root: PathBuf,
    git_ref: Option<String>,
    commit: Option<String>,
    index: BTreeMap<(ItemKind, String), PathBuf>,
}

/// Index every item in `source` by its effective `(kind, name)` identity.
fn index_source(source: &Path) -> Result<BTreeMap<(ItemKind, String), PathBuf>> {
    let mut idx = BTreeMap::new();
    for (folder, dir) in iter_item_dirs(source)? {
        for kind in [ItemKind::Skill, ItemKind::Rule, ItemKind::Agent] {
            let entry = dir.join(kind.entrypoint_filename());
            if entry.is_file() {
                let name = super::discovery::probe_effective_name(&entry, kind, &folder);
                idx.insert((kind, name), dir.clone());
            }
        }
    }
    Ok(idx)
}

/// Parse an item's `requires` block. For agents, fold `preload_skills` into
/// `requires.skills` softly (a preloaded skill present in the SAME source is
/// implicitly required; an absent one is a runtime hint, skipped).
fn read_item_requires(
    dir: &Path,
    kind: ItemKind,
    index: &BTreeMap<(ItemKind, String), PathBuf>,
) -> Result<crate::model::ItemRequires> {
    let entry = dir.join(kind.entrypoint_filename());
    let raw = fs::read_to_string(&entry).with_context(|| format!("read {}", entry.display()))?;
    let req = match kind {
        ItemKind::Skill => frontmatter::parse::<Skill>(&raw).map(|(skill, _)| skill.requires),
        ItemKind::Rule => frontmatter::parse::<Rule>(&raw).map(|(rule, _)| rule.requires),
        ItemKind::Agent => frontmatter::parse::<Agent>(&raw).map(|(agent, _)| {
            let mut req = agent.requires;
            for s in &agent.preload_skills {
                let present = index.contains_key(&(ItemKind::Skill, s.clone()));
                if present && !req.skills.iter().any(|r| r.name() == s) {
                    req.skills.push(RequireRef::Name(s.clone()));
                }
            }
            req
        }),
    }
    .with_context(|| format!("parse {}", entry.display()))?;
    Ok(req)
}

/// DFS state for [`resolve_requires_closure`]. Carries the fetch cache so a
/// source pulled by two edges is fetched once, and the visited/on-path sets
/// keyed for cross-source cycle and conflict detection.
struct Resolver {
    /// Canonical label -> fetched-and-indexed source.
    sources: BTreeMap<String, FetchedItemSource>,
    /// Tempdir guards for cross-source clones (drained into the closure).
    guards: Vec<TemporaryClone>,
    /// Fully-resolved identities (dedup).
    resolved: BTreeSet<(ItemKind, String)>,
    /// The label each identity resolved under — second visit under a
    /// different label is a cross-source conflict.
    item_label: BTreeMap<(ItemKind, String), String>,
    /// Dependency-order accumulation.
    order: Vec<(ItemKind, String)>,
    /// On-path set keyed by `(label, kind, name)` for cycle detection (§2.5).
    on_path: BTreeSet<(String, ItemKind, String)>,
    /// Dependency provenance keyed by identity.
    required_by: BTreeMap<(ItemKind, String), BTreeSet<String>>,
    /// Names that the run excludes. A dependency with one of these names is
    /// not resolved and gets no `required_by` link.
    excludes: BTreeSet<String>,
    /// Dependencies left out because their name is in `excludes`.
    skipped: BTreeSet<(ItemKind, String)>,
}

impl Resolver {
    /// Ensure `src_dsl` (an `add`-DSL locator) is fetched and indexed;
    /// return its canonical label.
    fn ensure_source(&mut self, src_dsl: &str) -> Result<String> {
        let install_source = parse_install_source(src_dsl)
            .map_err(|e| anyhow::anyhow!("parse requires source `{src_dsl}`: {e}"))?;
        let label = install_source.to_string();
        if !self.sources.contains_key(&label) {
            let fetched = super::git::fetch_ssot(&install_source)
                .with_context(|| format!("fetch requires source `{label}`"))?;
            let index = index_source(&fetched.root)?;
            if let Some(g) = fetched.guard {
                self.guards.push(g);
            }
            self.sources.insert(
                label.clone(),
                FetchedItemSource {
                    root: fetched.root,
                    git_ref: source_git_ref(&install_source),
                    commit: fetched.commit,
                    index,
                },
            );
        }
        Ok(label)
    }

    fn visit(
        &mut self,
        label: &str,
        node: (ItemKind, String),
        requirer: Option<&(ItemKind, String)>,
    ) -> Result<()> {
        let (kind, name) = node.clone();

        // An excluded dependency is left out before any lookup, so it is not
        // checked for conflicts and gets no `required_by` link. The caller
        // skips an excluded dependency of another source before the fetch.
        // A directly-requested item (no requirer) is never checked here.
        if requirer.is_some() && self.excludes.contains(&name) {
            self.skipped.insert(node);
            return Ok(());
        }

        // Cross-source identity conflict: the same (kind, name) reached from
        // two different sources (format-spec §3.7).
        if let Some(prev) = self.item_label.get(&node).filter(|prev| *prev != label) {
            anyhow::bail!(
                "{kind} `{name}` is required from two different sources: `{prev}` and `{label}`"
            );
        }

        let dir = self
            .sources
            .get(label)
            .expect("source fetched before visit")
            .index
            .get(&node)
            .cloned()
            .ok_or_else(|| {
                anyhow::anyhow!("{kind} `{name}` is required but not found in source `{label}`")
            })?;

        if let Some((rk, rn)) = requirer {
            self.required_by
                .entry(node.clone())
                .or_default()
                .insert(format!("{rk}:{rn}"));
        }

        if self.resolved.contains(&node) {
            return Ok(());
        }
        let path_key = (label.to_string(), kind, name.clone());
        if self.on_path.contains(&path_key) {
            anyhow::bail!("circular dependency detected including {kind} `{name}`");
        }
        self.on_path.insert(path_key.clone());
        self.item_label.insert(node.clone(), label.to_string());

        let requires = {
            let index = &self.sources.get(label).expect("source present").index;
            read_item_requires(&dir, kind, index)?
        };
        for (dep_kind, refs) in [
            (ItemKind::Rule, &requires.rules),
            (ItemKind::Skill, &requires.skills),
            (ItemKind::Agent, &requires.agents),
        ] {
            for r in refs {
                let dep = (dep_kind, r.name().to_string());
                match r.source() {
                    None => self.visit(label, dep, Some(&node))?,
                    // An excluded dependency from another source is
                    // skipped before its source is fetched.
                    Some(_) if self.excludes.contains(&dep.1) => {
                        self.skipped.insert(dep);
                    }
                    Some(src_dsl) => {
                        let dep_label = self.ensure_source(src_dsl)?;
                        self.visit(&dep_label, dep, Some(&node))?;
                    }
                }
            }
        }

        self.on_path.remove(&path_key);
        self.resolved.insert(node.clone());
        self.order.push(node);
        Ok(())
    }
}

fn source_git_ref(s: &InstallSource) -> Option<String> {
    match s {
        InstallSource::Github(r) => r.git_ref.clone(),
        InstallSource::Git(r) => r.git_ref.clone(),
        InstallSource::LocalPath(_) => None,
    }
}

/// Expand `initial` (identities in the already-fetched entry source) along
/// `requires` edges into the full cross-source closure.
///
/// `entry_label` is the entry source's canonical label, `entry_root` its
/// already-fetched root (seeded into the fetch cache so it is not re-fetched),
/// `entry_git_ref` its pinned ref and `entry_commit` the commit that its
/// fetch resolved. Cross-source `{ name, source }` entries
/// are fetched via [`fetch_ssot`](super::git::fetch_ssot), cached by canonical label. Cycles
/// (keyed `(label, kind, name)`) and same-`(kind,name)`-different-source
/// clashes are errors; a required item missing from its source is an error.
/// A dependency whose name is in `excludes` is left out and recorded in
/// [`DependencyClosure::skipped`]; the items of `initial` are never excluded
/// here.
/// Callers pass `excludes` with the names of the run's by-name requests
/// already removed, as [`super::effective_excludes`] does.
pub(super) fn resolve_requires_closure(
    entry_label: &str,
    entry_root: &Path,
    entry_git_ref: Option<&str>,
    entry_commit: Option<&str>,
    initial: &[(ItemKind, String)],
    excludes: &[String],
) -> Result<DependencyClosure> {
    let mut resolver = Resolver {
        sources: BTreeMap::new(),
        guards: Vec::new(),
        resolved: BTreeSet::new(),
        item_label: BTreeMap::new(),
        order: Vec::new(),
        on_path: BTreeSet::new(),
        required_by: BTreeMap::new(),
        excludes: excludes.iter().cloned().collect(),
        skipped: BTreeSet::new(),
    };
    resolver.sources.insert(
        entry_label.to_string(),
        FetchedItemSource {
            root: entry_root.to_path_buf(),
            git_ref: entry_git_ref.map(str::to_string),
            commit: entry_commit.map(str::to_string),
            index: index_source(entry_root)?,
        },
    );

    for node in initial {
        resolver.visit(entry_label, node.clone(), None)?;
    }

    let mut by_source: BTreeMap<String, SourceInstall> = BTreeMap::new();
    let mut item_source: BTreeMap<(ItemKind, String), String> = BTreeMap::new();
    for node in &resolver.order {
        let label = resolver
            .item_label
            .get(node)
            .cloned()
            .expect("resolved item has a source");
        let group = by_source.entry(label.clone()).or_insert_with(|| {
            let fs = resolver.sources.get(&label).expect("source present");
            SourceInstall {
                root: fs.root.clone(),
                git_ref: fs.git_ref.clone(),
                commit: fs.commit.clone(),
                items: crate::bundle::ResolvedItems::default(),
            }
        });
        match node.0 {
            ItemKind::Rule => group.items.rules.push(node.1.clone()),
            ItemKind::Skill => group.items.skills.push(node.1.clone()),
            ItemKind::Agent => group.items.agents.push(node.1.clone()),
        }
        item_source.insert(node.clone(), label);
    }

    let source_roots = resolver
        .sources
        .iter()
        .map(|(label, fs)| (label.clone(), fs.root.clone()))
        .collect();
    Ok(DependencyClosure {
        by_source,
        item_source,
        source_roots,
        required_by: resolver.required_by,
        skipped: resolver.skipped,
        guards: resolver.guards,
    })
}

// ---------------------------------------------------------------------------
// Bundle-level `requires` transitive closure (cross-source) — ADR-0009
// ---------------------------------------------------------------------------

/// One resolved bundle tagged with the source it was reached from. Drives the
/// per-bundle lockfile `bundles[]` recording and plugin/MCP installation.
#[derive(Debug, Clone)]
pub(super) struct ResolvedBundle {
    pub bundle: crate::model::Bundle,
    pub source_label: String,
    pub git_ref: Option<String>,
    /// The bundles of this resolution whose `requires` reached this bundle,
    /// as `bundle:<name>`. Empty for a bundle that the run requested.
    pub required_by: Vec<String>,
}

/// A fetched-and-discovered source, cached by canonical label during the
/// bundle DFS.
struct FetchedBundleSource {
    root: PathBuf,
    git_ref: Option<String>,
    commit: Option<String>,
    bundles: BTreeMap<String, crate::model::Bundle>,
}

/// The `(kind, name)` items a single bundle directly declares.
fn bundle_item_identities(bundle: &crate::model::Bundle) -> Vec<(ItemKind, String)> {
    let mut out = Vec::new();
    out.extend(
        bundle
            .items
            .rules
            .iter()
            .map(|n| (ItemKind::Rule, n.clone())),
    );
    out.extend(
        bundle
            .items
            .skills
            .iter()
            .map(|n| (ItemKind::Skill, n.clone())),
    );
    out.extend(
        bundle
            .items
            .agents
            .iter()
            .map(|n| (ItemKind::Agent, n.clone())),
    );
    out
}

/// Discover every bundle in `root`, keyed by name. A later bundle with a
/// duplicate name wins (malformed registry; not expected in practice).
fn discover_bundles(root: &Path) -> Result<BTreeMap<String, crate::model::Bundle>> {
    Ok(crate::parse::bundle::discover(root)?
        .into_iter()
        .map(|(_, b)| (b.name.clone(), b))
        .collect())
}

/// DFS state for the bundle closure. Mirrors [`Resolver`] (item-level) but
/// walks bundle `requires` edges and accumulates per-source item sets.
struct BundleResolver {
    sources: BTreeMap<String, FetchedBundleSource>,
    guards: Vec<TemporaryClone>,
    /// Bundles fully resolved (dedup), keyed `(label, bundle-name)`.
    resolved: BTreeSet<(String, String)>,
    /// The label each bundle name resolved under; a second visit under a
    /// different label is a cross-source bundle conflict.
    bundle_label: BTreeMap<String, String>,
    /// On-path set keyed `(label, bundle-name)` for cycle detection.
    on_path: BTreeSet<(String, String)>,
    /// Post-order accumulation (dependencies before dependents).
    order: Vec<ResolvedBundle>,
    /// Per source: union of items across reached bundles, in dependency order.
    items_by_source: BTreeMap<String, crate::bundle::ResolvedItems>,
    /// Owning `(label, bundle)` of each item identity — a second owner is an
    /// item conflict (the same-source `union_items` rule, extended across
    /// sources).
    item_owner: BTreeMap<(ItemKind, String), (String, String)>,
    /// Canonical source label each resolved item identity came from.
    item_source: BTreeMap<(ItemKind, String), String>,
    /// Names that the run excludes. A bundle member with one of these names
    /// is not added to the closure.
    excludes: BTreeSet<String>,
    /// Bundle members left out because their name is in `excludes`.
    skipped: BTreeSet<(ItemKind, String)>,
    /// The requirers (`bundle:<name>`) of each bundle reached through
    /// `requires`, keyed by bundle name.
    requirers: BTreeMap<String, BTreeSet<String>>,
}

impl BundleResolver {
    /// Ensure `src_dsl` is fetched and its bundles discovered; return its label.
    fn ensure_source(&mut self, src_dsl: &str) -> Result<String> {
        let install_source = parse_install_source(src_dsl)
            .map_err(|e| anyhow::anyhow!("parse requires source `{src_dsl}`: {e}"))?;
        let label = install_source.to_string();
        if !self.sources.contains_key(&label) {
            let fetched = super::git::fetch_ssot(&install_source)
                .with_context(|| format!("fetch requires source `{label}`"))?;
            if let Some(g) = fetched.guard {
                self.guards.push(g);
            }
            let bundles = discover_bundles(&fetched.root)?;
            self.sources.insert(
                label.clone(),
                FetchedBundleSource {
                    root: fetched.root,
                    git_ref: source_git_ref(&install_source),
                    commit: fetched.commit,
                    bundles,
                },
            );
        }
        Ok(label)
    }

    fn visit(&mut self, label: &str, name: &str) -> Result<()> {
        // Cross-source bundle conflict: same bundle name from two sources.
        if let Some(prev) = self.bundle_label.get(name).filter(|prev| *prev != label) {
            anyhow::bail!(
                "bundle `{name}` is required from two different sources: `{prev}` and `{label}`"
            );
        }

        let bundle = self
            .sources
            .get(label)
            .expect("source fetched before visit")
            .bundles
            .get(name)
            .cloned()
            .ok_or_else(|| {
                anyhow::anyhow!("bundle `{name}` is required but not found in source `{label}`")
            })?;

        let path_key = (label.to_string(), name.to_string());
        if self.resolved.contains(&path_key) {
            return Ok(());
        }
        if self.on_path.contains(&path_key) {
            anyhow::bail!("bundle dependency cycle detected including `{name}`");
        }
        self.on_path.insert(path_key.clone());
        self.bundle_label
            .insert(name.to_string(), label.to_string());

        // Every listed item that is not excluded must resolve to an item
        // directory of the bundle's source (issue #642).
        let root = &self.sources.get(label).expect("source present").root;
        check_bundle_items(root, std::slice::from_ref(&bundle), label, &|item| {
            self.excludes.contains(item)
        })?;

        // Accumulate this bundle's items into its source, detecting conflicts.
        for (kind, item_name) in bundle_item_identities(&bundle) {
            let id = (kind, item_name.clone());
            if self.excludes.contains(&item_name) {
                self.skipped.insert(id);
                continue;
            }
            match self.item_owner.get(&id) {
                Some((ol, ob)) if (ol.as_str(), ob.as_str()) != (label, name) => {
                    anyhow::bail!(
                        "item conflict: {kind} `{item_name}` is provided by bundles `{ob}` (`{ol}`) and `{name}` (`{label}`)"
                    );
                }
                Some(_) => {}
                None => {
                    self.item_owner
                        .insert(id.clone(), (label.to_string(), name.to_string()));
                    self.item_source.insert(id.clone(), label.to_string());
                    let items = self.items_by_source.entry(label.to_string()).or_default();
                    match kind {
                        ItemKind::Rule => items.rules.push(item_name),
                        ItemKind::Skill => items.skills.push(item_name),
                        ItemKind::Agent => items.agents.push(item_name),
                    }
                }
            }
        }

        // Walk requires: bare → same source; `{ name, source }` → cross-source.
        for req in &bundle.requires {
            self.requirers
                .entry(req.name.clone())
                .or_default()
                .insert(format!("bundle:{name}"));
            match &req.source {
                None => self.visit(label, &req.name)?,
                Some(src_dsl) => {
                    let dep_label = self.ensure_source(src_dsl)?;
                    self.visit(&dep_label, &req.name)?;
                }
            }
        }

        self.on_path.remove(&path_key);
        self.resolved.insert(path_key);
        let git_ref = self.sources.get(label).and_then(|s| s.git_ref.clone());
        self.order.push(ResolvedBundle {
            bundle,
            source_label: label.to_string(),
            git_ref,
            required_by: Vec::new(),
        });
        Ok(())
    }
}

/// Resolve the cross-source bundle closure for `entry_bundles` (names present
/// in the already-fetched entry source). Returns the item-level
/// [`DependencyClosure`] — so the existing per-source install and item lockfile
/// machinery is reused verbatim — plus the ordered resolved bundles for
/// plugin/MCP install and per-bundle lockfile recording. A member item whose
/// name is in `excludes` is left out and recorded in
/// [`DependencyClosure::skipped`].
/// Callers pass `excludes` with the names of the run's by-name requests
/// already removed, as [`super::effective_excludes`] does.
pub(super) fn resolve_bundle_closure(
    entry_label: &str,
    entry_root: &Path,
    entry_git_ref: Option<&str>,
    entry_commit: Option<&str>,
    entry_bundles: &[String],
    excludes: &[String],
) -> Result<(DependencyClosure, Vec<ResolvedBundle>)> {
    let mut resolver = BundleResolver {
        sources: BTreeMap::new(),
        guards: Vec::new(),
        resolved: BTreeSet::new(),
        bundle_label: BTreeMap::new(),
        on_path: BTreeSet::new(),
        order: Vec::new(),
        items_by_source: BTreeMap::new(),
        item_owner: BTreeMap::new(),
        item_source: BTreeMap::new(),
        excludes: excludes.iter().cloned().collect(),
        skipped: BTreeSet::new(),
        requirers: BTreeMap::new(),
    };
    resolver.sources.insert(
        entry_label.to_string(),
        FetchedBundleSource {
            root: entry_root.to_path_buf(),
            git_ref: entry_git_ref.map(str::to_string),
            commit: entry_commit.map(str::to_string),
            bundles: discover_bundles(entry_root)?,
        },
    );

    for name in entry_bundles {
        resolver.visit(entry_label, name)?;
    }
    // A requested bundle is a root, also when another bundle requires it.
    for rb in &mut resolver.order {
        if !entry_bundles.contains(&rb.bundle.name) {
            rb.required_by = resolver
                .requirers
                .get(&rb.bundle.name)
                .map(|set| set.iter().cloned().collect())
                .unwrap_or_default();
        }
    }

    let mut by_source: BTreeMap<String, SourceInstall> = BTreeMap::new();
    for (lbl, items) in &resolver.items_by_source {
        let fs = resolver.sources.get(lbl).expect("source present");
        by_source.insert(
            lbl.clone(),
            SourceInstall {
                root: fs.root.clone(),
                git_ref: fs.git_ref.clone(),
                commit: fs.commit.clone(),
                items: items.clone(),
            },
        );
    }
    let source_roots = resolver
        .sources
        .iter()
        .map(|(label, fs)| (label.clone(), fs.root.clone()))
        .collect();
    let closure = DependencyClosure {
        by_source,
        item_source: resolver.item_source,
        source_roots,
        // Bundle items carry no item-level `required_by`; each bundle's own
        // lockfile entry records which items it provides.
        required_by: BTreeMap::new(),
        skipped: resolver.skipped,
        guards: resolver.guards,
    };
    Ok((closure, resolver.order))
}

/// The registry root of the entry bundle file `bundle_path`: the directory
/// whose items and sibling bundles the bundle resolves against. Only the path
/// and its existing ancestors are read, so `update` also uses it for a
/// recorded bundle file that no longer exists.
///
/// This is [`find_registry_root`] (the directory of the bundle file when no
/// directory above it holds an item), also when that search went up to an
/// ancestor directory that holds items, unless bundle discovery from that
/// root cannot reach `bundle_path` because a directory between them starts
/// with a dot (discovery skips such directories). This happens, for example,
/// when the directory tree of the bundle holds no item, so that the search
/// continued into a parent directory. A bundle that selects no item and only
/// declares `requires` is valid there, so the root is then the parent of the
/// `bundles` directory that holds the bundle file, or the directory of the
/// bundle file when that directory is not named `bundles`.
///
/// The search result is kept when it is reachable, because an ancestor that
/// holds items can be the intended registry root (items in `<root>/skills/`
/// and the bundle in `<root>/<group>/bundles/`), and this function cannot
/// tell that layout from an unrelated ancestor.
pub(crate) fn bundle_file_root(bundle_path: &Path) -> Result<PathBuf> {
    let root = find_registry_root(bundle_path)?;
    let reachable = bundle_path.strip_prefix(&root).is_ok_and(|rel| {
        !rel.components()
            .any(|c| c.as_os_str().to_string_lossy().starts_with('.'))
    });
    if reachable {
        return Ok(root);
    }
    Ok(bundle_file_dir(bundle_path))
}

/// The directory that holds the bundle file `bundle_path` without a search:
/// the parent of its `bundles` directory when it is in one, else the
/// directory of the bundle file. The file does not need to exist.
pub(super) fn bundle_file_dir(bundle_path: &Path) -> PathBuf {
    let parent = bundle_path.parent().unwrap_or(bundle_path);
    match parent.parent() {
        Some(grandparent) if parent.file_name().is_some_and(|n| n == "bundles") => {
            grandparent.to_path_buf()
        }
        _ => parent.to_path_buf(),
    }
}

/// Detect a bundle-shaped `add` — a `*.bundle.yaml` source, or positional
/// `names` that all resolve to bundles — and resolve its cross-source closure.
/// Returns `None` when the request is not bundle-shaped (the caller keeps the
/// item-closure / direct-install path), including ambiguous names that match
/// both an item and a bundle (left to the name-resolution path to report).
pub(super) fn resolve_bundle_request(
    label: &str,
    local_source: &Path,
    git_ref: Option<&str>,
    commit: Option<&str>,
    names: &[String],
    excludes: &[String],
) -> Result<Option<(DependencyClosure, Vec<ResolvedBundle>)>> {
    if is_bundle_file(local_source) {
        let registry_root = bundle_file_root(local_source)?;
        let entry = crate::parse::bundle::load(local_source)?;
        return resolve_bundle_closure(
            label,
            &registry_root,
            git_ref,
            commit,
            std::slice::from_ref(&entry.name),
            excludes,
        )
        .map(Some);
    }
    if names.is_empty() {
        return Ok(None);
    }
    let all_bundles = names
        .iter()
        .all(|n| find_bundle_by_name(local_source, n).is_some());
    let any_item = names.iter().any(|n| has_matching_items(local_source, n));
    if !all_bundles || any_item {
        return Ok(None);
    }
    resolve_bundle_closure(label, local_source, git_ref, commit, names, excludes).map(Some)
}

// ---------------------------------------------------------------------------
// Plugin installation orchestration (ADR-0008)
// ---------------------------------------------------------------------------

/// Iterate all resolved bundles, attempt to install each declared plugin for
/// each of its client(s) that `selection_for(<bundle name>)` selects (#743),
/// and return
/// structured results. Follows the warn-skip policy: if a client CLI is not
/// on PATH, records `PluginOutcome::CliNotFound` but does not fail the
/// overall install.
pub(super) fn install_plugins_from_bundles(
    bundles: &[crate::model::Bundle],
    scope: crate::plugin::PluginScope,
    target: &Path,
    selection_for: &dyn Fn(&str) -> ClientSelection,
) -> Vec<PluginResult> {
    use crate::model::bundle::{
        ClaudePluginDescriptor, CopilotPluginDescriptor, OpencodePluginDescriptor,
        VscodePluginDescriptor,
    };
    use crate::select::SelectedClient;

    let mut results = Vec::new();

    for bundle in bundles {
        let selection = selection_for(&bundle.name);
        for (plugin_name, entry) in &bundle.plugins {
            let mut entry = entry.clone();
            if !selection.selects(SelectedClient::Claude) {
                entry.claude = None;
            }
            if !selection.selects(SelectedClient::Copilot) {
                entry.copilot = None;
            }
            if !selection.selects(SelectedClient::VsCode) {
                entry.vscode = None;
            }
            if !selection.selects(SelectedClient::OpenCode) {
                entry.opencode = None;
            }
            // Claude
            if let Some(claude) = &entry.claude {
                match claude {
                    ClaudePluginDescriptor::Install {
                        source,
                        marketplace,
                        plugin,
                        install_url,
                    } => {
                        let outcome = crate::plugin::install_claude_plugin(
                            source,
                            marketplace,
                            plugin,
                            scope,
                        );
                        let identifier = format!("{plugin}@{marketplace}");
                        results.push(PluginResult {
                            config_write: false,
                            name: plugin_name.clone(),
                            client: "claude".into(),
                            outcome,
                            identifier,
                            bundle: bundle.name.clone(),
                            install_url: install_url.clone(),
                            instructions_url: None,
                            summary: None,
                        });
                    }
                    ClaudePluginDescriptor::Instructions {
                        instructions_url,
                        summary,
                    } => {
                        results.push(PluginResult {
                            config_write: false,
                            name: plugin_name.clone(),
                            client: "claude".into(),
                            outcome: crate::plugin::PluginOutcome::ManualInstructions,
                            identifier: String::new(),
                            bundle: bundle.name.clone(),
                            install_url: None,
                            instructions_url: Some(instructions_url.clone()),
                            summary: summary.clone(),
                        });
                    }
                }
            }

            // VS Code
            if let Some(vscode) = &entry.vscode {
                match vscode {
                    VscodePluginDescriptor::Install {
                        extension,
                        install_url,
                    } => {
                        let outcome = crate::plugin::install_vscode_extension(extension);
                        results.push(PluginResult {
                            config_write: false,
                            name: plugin_name.clone(),
                            client: "vscode".into(),
                            outcome,
                            identifier: extension.clone(),
                            bundle: bundle.name.clone(),
                            install_url: install_url.clone(),
                            instructions_url: None,
                            summary: None,
                        });
                    }
                    VscodePluginDescriptor::Instructions {
                        instructions_url,
                        summary,
                    } => {
                        results.push(PluginResult {
                            config_write: false,
                            name: plugin_name.clone(),
                            client: "vscode".into(),
                            outcome: crate::plugin::PluginOutcome::ManualInstructions,
                            identifier: String::new(),
                            bundle: bundle.name.clone(),
                            install_url: None,
                            instructions_url: Some(instructions_url.clone()),
                            summary: summary.clone(),
                        });
                    }
                }
            }

            // opencode
            if let Some(opencode) = &entry.opencode {
                match opencode {
                    OpencodePluginDescriptor::Install {
                        module,
                        install_url,
                    } => {
                        let outcome = crate::plugin::install_opencode_plugin(module);
                        results.push(PluginResult {
                            config_write: false,
                            name: plugin_name.clone(),
                            client: "opencode".into(),
                            outcome,
                            identifier: module.clone(),
                            bundle: bundle.name.clone(),
                            install_url: install_url.clone(),
                            instructions_url: None,
                            summary: None,
                        });
                    }
                    OpencodePluginDescriptor::Instructions {
                        instructions_url,
                        summary,
                    } => {
                        results.push(PluginResult {
                            config_write: false,
                            name: plugin_name.clone(),
                            client: "opencode".into(),
                            outcome: crate::plugin::PluginOutcome::ManualInstructions,
                            identifier: String::new(),
                            bundle: bundle.name.clone(),
                            install_url: None,
                            instructions_url: Some(instructions_url.clone()),
                            summary: summary.clone(),
                        });
                    }
                    OpencodePluginDescriptor::ConfigWrite {
                        plugin_uri,
                        install_url,
                    } => {
                        let outcome =
                            crate::ancillary::write_opencode_plugin_uri(target, scope, plugin_uri);
                        results.push(PluginResult {
                            config_write: true,
                            name: plugin_name.clone(),
                            client: "opencode".into(),
                            outcome,
                            identifier: plugin_uri.clone(),
                            bundle: bundle.name.clone(),
                            install_url: install_url.clone(),
                            instructions_url: None,
                            summary: None,
                        });
                    }
                }
            }

            // Copilot CLI
            if let Some(copilot) = &entry.copilot {
                match copilot {
                    CopilotPluginDescriptor::Install {
                        source,
                        marketplace,
                        plugin,
                        install_url,
                    } => {
                        let outcome =
                            crate::plugin::install_copilot_plugin(source, marketplace, plugin);
                        let identifier = format!("{plugin}@{marketplace}");
                        results.push(PluginResult {
                            config_write: false,
                            name: plugin_name.clone(),
                            client: "copilot".into(),
                            outcome,
                            identifier,
                            bundle: bundle.name.clone(),
                            install_url: install_url.clone(),
                            instructions_url: None,
                            summary: None,
                        });
                    }
                    CopilotPluginDescriptor::Instructions {
                        instructions_url,
                        summary,
                    } => {
                        results.push(PluginResult {
                            config_write: false,
                            name: plugin_name.clone(),
                            client: "copilot".into(),
                            outcome: crate::plugin::PluginOutcome::ManualInstructions,
                            identifier: String::new(),
                            bundle: bundle.name.clone(),
                            install_url: None,
                            instructions_url: Some(instructions_url.clone()),
                            summary: summary.clone(),
                        });
                    }
                }
            }
        }
    }

    results
}

// ---------------------------------------------------------------------------
// MCP server configuration orchestration (ADR-0010)
// ---------------------------------------------------------------------------

/// Iterate all resolved bundles and configure each declared MCP server for
/// every [`McpTarget`](crate::mcp::McpTarget): Claude, Copilot, VS Code, and
/// opencode (ADR-0010, issue #237). Per target, CLI-first; on `CliNotFound`,
/// fall back to the target's config-write file. Warn-skip preserved: a single
/// target's failure or skip never aborts the overall install. One `McpResult`
/// is recorded per `(name, target)`.
///
/// Covered by the `tests/pipeline_mcp.rs` integration test, which clears
/// PATH so the config-write fallback runs deterministically into a tempdir
/// (an in-process unit test cannot safely force the client CLIs off PATH).
pub(super) fn install_mcps_from_bundles(
    bundles: &[crate::model::Bundle],
    scope: crate::plugin::PluginScope,
    target: &Path,
    selection: &ClientSelection,
) -> Vec<McpResult> {
    use crate::mcp::McpTarget;

    let mut results = Vec::new();
    for bundle in bundles {
        for (name, entry) in &bundle.mcps {
            for mcp_target in McpTarget::ALL {
                if !selection.targets_mcp(mcp_target) {
                    // Deselected targets are skipped, not cleaned up:
                    // re-running `add` under a narrower selection leaves any
                    // previously-written MCP config in place. This is
                    // deliberate and asymmetric with generation cleanup — MCP
                    // removal is explicit-only via `remove-mcp`, matching the
                    // never-auto-delete stance for client-native config
                    // (ADR-0010, ADR-0012).
                    continue;
                }
                let outcome = configure_mcp_for_target(mcp_target, name, entry, scope, target);
                results.push(McpResult {
                    name: name.clone(),
                    client: mcp_target.name().into(),
                    outcome,
                    bundle: bundle.name.clone(),
                    requires_env: entry.requires_env.clone(),
                });
            }
        }
    }
    results
}

/// Configure one MCP server into one target: CLI-first, then the target's
/// config-write fallback when the CLI is absent. opencode has no `mcp add`
/// verb, so it goes straight to config-write.
fn configure_mcp_for_target(
    mcp_target: crate::mcp::McpTarget,
    name: &str,
    entry: &crate::model::bundle::McpEntry,
    scope: crate::plugin::PluginScope,
    target: &Path,
) -> crate::plugin::PluginOutcome {
    use crate::mcp::McpTarget;
    use crate::model::bundle::McpTransport;
    use crate::plugin::PluginOutcome;

    // CLI-first. opencode is config-only — treat as CliNotFound so the match
    // below routes it to config-write.
    let cli_outcome = match (mcp_target, &entry.transport) {
        (McpTarget::Claude, McpTransport::Local(l)) => {
            crate::mcp::install_claude_local(name, l, scope)
        }
        (McpTarget::Claude, McpTransport::Remote(r)) => {
            crate::mcp::install_claude_remote(name, r, scope)
        }
        (McpTarget::Copilot, McpTransport::Local(l)) => crate::mcp::install_copilot_local(name, l),
        (McpTarget::Copilot, McpTransport::Remote(r)) => {
            crate::mcp::install_copilot_remote(name, r)
        }
        (McpTarget::VsCode, McpTransport::Local(l)) => crate::mcp::install_vscode_local(name, l),
        (McpTarget::VsCode, McpTransport::Remote(r)) => crate::mcp::install_vscode_remote(name, r),
        (McpTarget::OpenCode, _) => PluginOutcome::CliNotFound,
    };

    match cli_outcome {
        PluginOutcome::CliNotFound => {
            config_write_mcp_for_target(mcp_target, name, entry, scope, target)
        }
        other => other,
    }
}

/// Config-write fallback dispatch — one writer per target/transport. Copilot
/// writes its user-scope `~/.copilot/mcp-config.json` (no project file).
fn config_write_mcp_for_target(
    mcp_target: crate::mcp::McpTarget,
    name: &str,
    entry: &crate::model::bundle::McpEntry,
    scope: crate::plugin::PluginScope,
    target: &Path,
) -> crate::plugin::PluginOutcome {
    use crate::ancillary;
    use crate::mcp::McpTarget;
    use crate::model::bundle::McpTransport;

    match (mcp_target, &entry.transport) {
        (McpTarget::Claude, McpTransport::Local(l)) => {
            ancillary::write_claude_mcp_local(target, name, l)
        }
        (McpTarget::Claude, McpTransport::Remote(r)) => {
            ancillary::write_claude_mcp_remote(target, name, r)
        }
        (McpTarget::Copilot, McpTransport::Local(l)) => ancillary::write_copilot_mcp_local(name, l),
        (McpTarget::Copilot, McpTransport::Remote(r)) => {
            ancillary::write_copilot_mcp_remote(name, r)
        }
        (McpTarget::VsCode, McpTransport::Local(l)) => {
            ancillary::write_vscode_mcp_local(target, name, l)
        }
        (McpTarget::VsCode, McpTransport::Remote(r)) => {
            ancillary::write_vscode_mcp_remote(target, name, r)
        }
        (McpTarget::OpenCode, McpTransport::Local(l)) => {
            ancillary::write_opencode_mcp_local(target, scope, name, l)
        }
        (McpTarget::OpenCode, McpTransport::Remote(r)) => {
            ancillary::write_opencode_mcp_remote(target, scope, name, r)
        }
    }
}

/// The per-kind frontmatter fields the install loop needs after parsing,
/// plus the rendered per-client output. Groups what would otherwise be a
/// `clippy::type_complexity`-flagged tuple out of the `match kind` arms.
struct ParsedItem {
    /// Effective identity name (§2.1): the folder for skills, the
    /// frontmatter `name` (else folder) for rules/agents. The installed
    /// name is its alias, if it has one.
    name: String,
    ignore: Vec<String>,
    renders: Vec<(Client, String)>,
    dropped_tools: Option<generate::copilot::DroppedTools>,
}

/// Removes `name` from the client passthrough blocks of an aliased item. The
/// renderer merges a block over the common fields, so its `name` would replace
/// the alias.
fn drop_block_names(blocks: [&mut Option<serde_yaml_ng::Value>; 3]) {
    for block in blocks {
        if let Some(serde_yaml_ng::Value::Mapping(map)) = block {
            map.remove("name");
        }
    }
}

/// Plans every item of `kind` under `source`: pushes one [`PlannedItem`]
/// to `report.planned` and one [`InstalledItem`] per client to
/// `report.items`. Writes nothing. An item whose source name is in
/// `names.excludes` is skipped. `names.aliases` gives the installed name,
/// which drives the generated `name:`, the output paths and the resource
/// link rewrite.
fn install_items_of_kind(
    kind: ItemKind,
    source: &Path,
    report: &mut InstallReport,
    filter: Option<&crate::bundle::ResolvedItems>,
    selection: &ClientSelection,
    names: &PlanNames,
    scope: Scope,
) -> Result<()> {
    if !names.takes(kind) {
        return Ok(());
    }
    plan_item_dirs(
        kind,
        iter_item_dirs(source)?,
        report,
        filter,
        selection,
        names,
        scope,
    )
}

fn plan_item_dirs(
    kind: ItemKind,
    dirs: impl IntoIterator<Item = (String, PathBuf)>,
    report: &mut InstallReport,
    filter: Option<&crate::bundle::ResolvedItems>,
    selection: &ClientSelection,
    names: &PlanNames,
    scope: Scope,
) -> Result<()> {
    let entrypoint = kind.entrypoint_filename();
    for (folder, dir) in dirs {
        let entry_path = dir.join(entrypoint);
        if !entry_path.exists() {
            continue;
        }
        let raw = fs::read_to_string(&entry_path)
            .with_context(|| format!("read {}", entry_path.display()))?;

        // Parse frontmatter, resolve the effective identity name, extract
        // audience + ignore, and render per client. Each kind has its own
        // model type, so we dispatch here.
        let selection_for = |name: &str| {
            let installed = names.alias_for(name).map_or(name, String::as_str);
            names
                .clients
                .get(&(kind, installed.to_string()))
                .unwrap_or(selection)
        };
        let ParsedItem {
            name,
            ignore,
            renders,
            dropped_tools,
        } = match kind {
            ItemKind::Skill => {
                let (mut skill, body) = frontmatter::parse::<Skill>(&raw)
                    .with_context(|| format!("parse {}", entry_path.display()))?;
                let name = super::discovery::effective_name(kind, skill.name.as_deref(), &folder);
                let selection = selection_for(&name);
                let installed = names.alias_for(&name).unwrap_or(&name);
                if names.alias_for(&name).is_some() {
                    drop_block_names([&mut skill.claude, &mut skill.copilot, &mut skill.opencode]);
                }
                let aud = skill.audience.clone();
                let ignore = skill.ignore.clone();
                let mut out = Vec::new();
                for client in ALL_CLIENTS {
                    if !targets(client, aud.as_deref()) || !selection.targets_generation(client) {
                        continue;
                    }
                    let rendered = generate::render_skill(&skill, installed, body, client)
                        .with_context(|| format!("render skill {} for {:?}", name, client))?;
                    out.push((client, rendered));
                }
                ParsedItem {
                    name,
                    ignore,
                    renders: out,
                    dropped_tools: None,
                }
            }
            ItemKind::Rule => {
                let (mut rule, body) = frontmatter::parse::<Rule>(&raw)
                    .with_context(|| format!("parse {}", entry_path.display()))?;
                let name = super::discovery::effective_name(kind, rule.name.as_deref(), &folder);
                let selection = selection_for(&name);
                let installed = names.alias_for(&name).unwrap_or(&name);
                if names.alias_for(&name).is_some() {
                    drop_block_names([&mut rule.claude, &mut rule.copilot, &mut rule.opencode]);
                }
                let aud = rule.audience.clone();
                let ignore = rule.ignore.clone();
                let mut out = Vec::new();
                for client in ALL_CLIENTS {
                    if !targets(client, aud.as_deref()) || !selection.targets_generation(client) {
                        continue;
                    }
                    let rendered = generate::render_rule(&rule, installed, body, client)
                        .with_context(|| format!("render rule {} for {:?}", name, client))?;
                    out.push((client, rendered));
                }
                ParsedItem {
                    name,
                    ignore,
                    renders: out,
                    dropped_tools: None,
                }
            }
            ItemKind::Agent => {
                let (mut agent, body) = frontmatter::parse::<Agent>(&raw)
                    .with_context(|| format!("parse {}", entry_path.display()))?;
                let name = super::discovery::effective_name(kind, agent.name.as_deref(), &folder);
                let selection = selection_for(&name);
                let installed = names.alias_for(&name).unwrap_or(&name);
                if names.alias_for(&name).is_some() {
                    drop_block_names([&mut agent.claude, &mut agent.copilot, &mut agent.opencode]);
                }
                let aud = agent.audience.clone();
                let ignore = agent.ignore.clone();
                let mut out = Vec::new();
                for client in ALL_CLIENTS {
                    if !targets(client, aud.as_deref()) || !selection.targets_generation(client) {
                        continue;
                    }
                    let rendered = generate::render_agent(&agent, installed, body, client)
                        .with_context(|| format!("render agent {} for {:?}", name, client))?;
                    out.push((client, rendered));
                }
                ParsedItem {
                    name,
                    ignore,
                    renders: out,
                    dropped_tools: generate::copilot::dropped_tools(&agent),
                }
            }
        };

        // Audience/identity filtering keys on the effective name, not the
        // folder, so a filter referencing a divergent rule/agent name
        // resolves correctly.
        if filter.is_some_and(|items| !items.contains(kind, &name)) {
            continue;
        }
        // `--exclude` matches the source name, before any alias.
        if names.excludes.contains(&name) {
            continue;
        }
        let mut renders = renders;
        let installed_name = names.alias_for(&name).unwrap_or(&name);
        if let Some(clients) = names.clients.get(&(kind, installed_name.clone())) {
            renders.retain(|(client, _)| clients.targets_generation(*client));
        }

        // Warn-skip: a restrictive consumer selection (ADR-0012) that shares
        // no client with this item's author `audience:` yields zero renders.
        // Record the item so `main.rs` can warn; a plain audience filter under
        // the default (all-clients) selection is not a skip and stays silent.
        if renders.is_empty() && !selection_for(&name).is_all() {
            report.selection_skipped.push(name.clone());
            continue;
        }

        let source_hash = hash_item_dir(&dir);
        let resources = super::ignore::filter_ignored(iter_item_resources(&dir), &ignore);
        let copied: std::collections::HashSet<std::path::PathBuf> =
            resources.iter().cloned().collect();

        let alias = names.alias_for(&name);
        let installed = alias.cloned().unwrap_or_else(|| name.clone());
        let source_name = alias.map(|_| name.clone());

        // Read each resource once; every client gets a copy.
        let mut resource_bytes = Vec::with_capacity(resources.len());
        for rel in &resources {
            let from = dir.join(rel);
            let bytes = fs::read(&from).with_context(|| format!("read {}", from.display()))?;
            resource_bytes.push((rel, bytes, source_mode(&from)?));
        }

        let mut files = Vec::new();
        for (client, rendered) in &renders {
            // Flat-kind entrypoints (Claude/Copilot rules, all agents) live
            // beside a `<name>/` resource directory; rewrite their relative
            // resource links to point into it. Directory-backed kinds need
            // no rewrite (entrypoint and resources share the directory).
            let body = if !copied.is_empty() && !is_dir_backed(kind, *client) {
                crate::generate::link_rewrite::rewrite_resource_links(rendered, &installed, &copied)
                    .with_context(|| {
                        format!("rewrite resource links for {installed} ({client:?})")
                    })?
            } else {
                rendered.clone()
            };
            let rel = output_path(scope, kind, *client, &installed);
            files.push(PlannedFile {
                client: *client,
                rel: rel.clone(),
                bytes: body.into_bytes(),
                mode: None,
            });
            let base = resource_base_path(scope, kind, *client, &installed);
            for (res_rel, bytes, mode) in &resource_bytes {
                files.push(PlannedFile {
                    client: *client,
                    rel: base.join(res_rel),
                    bytes: bytes.clone(),
                    mode: *mode,
                });
            }
            report.items.push(InstalledItem {
                kind,
                name: installed.clone(),
                client: *client,
                output_path: rel,
                source_hash: source_hash.clone(),
                group: Some(folder.clone()),
            });
        }

        let dropped_tools = dropped_tools
            .filter(|_| renders.iter().any(|(client, _)| *client == Client::Copilot))
            .map(|dropped| super::AgentToolWarning {
                name: installed.clone(),
                dropped,
                entry_path: output_path(scope, kind, Client::Copilot, &installed),
            });
        report.planned.push(PlannedItem {
            kind,
            name: installed,
            source_name,
            files,
            dropped_tools,
        });
    }
    Ok(())
}

/// Unix permission bits of the source file at `path`; `None` on other
/// platforms.
#[cfg(unix)]
pub(super) fn source_mode(path: &Path) -> Result<Option<u32>> {
    use std::os::unix::fs::PermissionsExt;
    let meta = fs::metadata(path).with_context(|| format!("inspecting {}", path.display()))?;
    Ok(Some(meta.permissions().mode() & 0o7777))
}

#[cfg(not(unix))]
pub(super) fn source_mode(_path: &Path) -> Result<Option<u32>> {
    Ok(None)
}

fn targets(client: Client, audience: Option<&[Audience]>) -> bool {
    match audience {
        None => true,
        Some(list) => list.iter().any(|a| audience_matches(client, *a)),
    }
}

fn audience_matches(client: Client, a: Audience) -> bool {
    matches!(
        (client, a),
        (Client::Claude, Audience::Claude)
            | (Client::Copilot, Audience::Copilot)
            | (Client::OpenCode, Audience::OpenCode)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn merge_rejects_the_same_item_from_different_sources() {
        let first = tempfile::tempdir().unwrap();
        let second = tempfile::tempdir().unwrap();
        for root in [first.path(), second.path()] {
            write_item(root, ItemKind::Skill, "s", "");
        }
        let items = [(ItemKind::Skill, "s".to_string())];
        let mut closure =
            resolve_requires_closure("local:first", first.path(), None, None, &items, &[]).unwrap();
        let other =
            resolve_requires_closure("local:second", second.path(), None, None, &items, &[])
                .unwrap();
        assert_eq!(
            closure.merge(other).unwrap_err().to_string(),
            "skill 's' resolves from both local:first and local:second"
        );
    }

    #[test]
    fn merge_keeps_one_copy_of_each_shared_item_in_by_source() {
        let root = tempfile::tempdir().unwrap();
        let later_root = tempfile::tempdir().unwrap();
        let items = [
            (ItemKind::Rule, "r".to_string()),
            (ItemKind::Skill, "s".to_string()),
            (ItemKind::Agent, "a".to_string()),
        ];
        for (kind, name) in &items {
            write_item(root.path(), *kind, name, "");
            write_item(later_root.path(), *kind, name, "");
        }
        let mut closure =
            resolve_requires_closure("local:shared", root.path(), None, None, &items, &[]).unwrap();
        let other =
            resolve_requires_closure("local:shared", later_root.path(), None, None, &items, &[])
                .unwrap();
        closure.merge(other).unwrap();
        let source = &closure.by_source["local:shared"];
        assert_eq!(source.root, root.path());
        assert_eq!(closure.source_roots["local:shared"], root.path());
        assert_eq!(source.items.rules, ["r"]);
        assert_eq!(source.items.skills, ["s"]);
        assert_eq!(source.items.agents, ["a"]);
    }

    #[test]
    fn retain_kinds_removes_other_kinds_from_items_and_provenance() {
        let root = tempfile::tempdir().unwrap();
        write_item(
            root.path(),
            ItemKind::Rule,
            "r",
            "requires:\n  skills: [s]\n",
        );
        write_item(
            root.path(),
            ItemKind::Skill,
            "s",
            "requires:\n  agents: [a]\n",
        );
        write_item(
            root.path(),
            ItemKind::Agent,
            "a",
            "requires:\n  rules: [base]\n",
        );
        write_item(root.path(), ItemKind::Rule, "base", "");
        let mut closure = resolve_requires_closure(
            "local:source",
            root.path(),
            None,
            None,
            &[(ItemKind::Rule, "r".to_string())],
            &[],
        )
        .unwrap();
        closure.retain_kinds(&[ItemKind::Rule], &BTreeMap::new());
        let source = &closure.by_source["local:source"];
        assert_eq!(source.items.rules, ["base", "r"]);
        assert!(source.items.skills.is_empty());
        assert!(source.items.agents.is_empty());
        assert_eq!(
            closure.item_source.keys().cloned().collect::<Vec<_>>(),
            [
                (ItemKind::Rule, "base".into()),
                (ItemKind::Rule, "r".into())
            ]
        );
        assert_eq!(
            closure.required_by,
            BTreeMap::from([(
                (ItemKind::Rule, "base".into()),
                BTreeSet::from(["agent:a".into()])
            )])
        );
    }

    #[test]
    fn merge_keeps_the_fetch_guards_of_both_closures() {
        let first = TemporaryClone::new().unwrap();
        let second = TemporaryClone::new().unwrap();
        let paths = [first.path().to_path_buf(), second.path().to_path_buf()];
        let mut closure = DependencyClosure {
            guards: vec![first],
            ..DependencyClosure::default()
        };
        let other = DependencyClosure {
            guards: vec![second],
            ..DependencyClosure::default()
        };
        closure.merge(other).unwrap();
        assert_eq!(closure.guards.len(), 2);
        assert!(paths.iter().all(|path| path.exists()));
    }

    #[test]
    fn audience_none_targets_all_clients() {
        for c in ALL_CLIENTS {
            assert!(targets(c, None));
        }
    }

    #[test]
    fn audience_subset_filters_other_clients() {
        let only_claude = vec![Audience::Claude];
        assert!(targets(Client::Claude, Some(&only_claude)));
        assert!(!targets(Client::Copilot, Some(&only_claude)));
        assert!(!targets(Client::OpenCode, Some(&only_claude)));
    }

    fn write_item(root: &Path, kind: ItemKind, name: &str, frontmatter_extra: &str) {
        let dir = root.join(name);
        fs::create_dir_all(&dir).unwrap();
        let body = format!(
            "---\nschema: 1\nname: {name}\ndescription: test {name}\n{frontmatter_extra}---\n# {name}\n"
        );
        fs::write(dir.join(kind.entrypoint_filename()), body).unwrap();
    }

    #[test]
    fn closure_skips_an_excluded_dependency_but_not_a_requested_item() {
        let tmp = tempfile::tempdir().unwrap();
        let src = tmp.path();
        write_item(
            src,
            ItemKind::Agent,
            "code-review",
            "requires:\n  skills: [sarif]\n",
        );
        write_item(src, ItemKind::Skill, "sarif", "");
        let excludes = ["sarif".to_string(), "code-review".to_string()];

        let closure = resolve_requires_closure(
            "local:test",
            src,
            None,
            None,
            &[(ItemKind::Agent, "code-review".to_string())],
            &excludes,
        )
        .expect("closure");

        let sarif = (ItemKind::Skill, "sarif".to_string());
        assert!(!closure.item_source.contains_key(&sarif));
        assert!(!closure.required_by.contains_key(&sarif));
        assert_eq!(closure.skipped, BTreeSet::from([sarif]));
        assert!(
            closure
                .item_source
                .contains_key(&(ItemKind::Agent, "code-review".to_string()))
        );
    }

    #[test]
    fn closure_pulls_same_source_dependency() {
        let tmp = tempfile::tempdir().unwrap();
        let src = tmp.path();
        write_item(
            src,
            ItemKind::Agent,
            "code-review",
            "requires:\n  skills: [sarif]\n",
        );
        write_item(src, ItemKind::Skill, "sarif", "");

        let closure = resolve_requires_closure(
            "local:test",
            src,
            None,
            None,
            &[(ItemKind::Agent, "code-review".to_string())],
            &[],
        )
        .expect("closure");

        assert!(
            closure
                .item_source
                .contains_key(&(ItemKind::Agent, "code-review".to_string()))
        );
        assert!(
            closure
                .item_source
                .contains_key(&(ItemKind::Skill, "sarif".to_string()))
        );
        let prov = closure
            .required_by
            .get(&(ItemKind::Skill, "sarif".to_string()))
            .expect("sarif provenance");
        assert!(prov.contains("agent:code-review"), "{prov:?}");
    }

    #[test]
    fn closure_pulls_cross_source_dependency() {
        let tmp = tempfile::tempdir().unwrap();
        let src_a = tmp.path().join("a");
        let src_b = tmp.path().join("b");
        std::fs::create_dir_all(&src_a).unwrap();
        std::fs::create_dir_all(&src_b).unwrap();
        write_item(&src_b, ItemKind::Skill, "sarif", "");
        write_item(
            &src_a,
            ItemKind::Agent,
            "code-review",
            &format!(
                "requires:\n  skills: [{{ name: sarif, source: {} }}]\n",
                src_b.display()
            ),
        );

        let a_label = format!("local:{}", src_a.display());
        let b_label = format!("local:{}", src_b.display());
        let closure = resolve_requires_closure(
            &a_label,
            &src_a,
            None,
            None,
            &[(ItemKind::Agent, "code-review".to_string())],
            &[],
        )
        .expect("closure");

        assert_eq!(
            closure
                .item_source
                .get(&(ItemKind::Agent, "code-review".to_string())),
            Some(&a_label)
        );
        assert_eq!(
            closure
                .item_source
                .get(&(ItemKind::Skill, "sarif".to_string())),
            Some(&b_label)
        );
        assert!(
            closure.by_source[&b_label]
                .items
                .skills
                .contains(&"sarif".to_string())
        );
        let prov = closure
            .required_by
            .get(&(ItemKind::Skill, "sarif".to_string()))
            .expect("sarif provenance");
        assert!(prov.contains("agent:code-review"), "{prov:?}");
    }

    #[test]
    fn closure_rejects_cycle() {
        let tmp = tempfile::tempdir().unwrap();
        let src = tmp.path();
        write_item(src, ItemKind::Rule, "a", "requires:\n  rules: [b]\n");
        write_item(src, ItemKind::Rule, "b", "requires:\n  rules: [a]\n");

        let err = resolve_requires_closure(
            "local:test",
            src,
            None,
            None,
            &[(ItemKind::Rule, "a".to_string())],
            &[],
        )
        .expect_err("cycle");
        assert!(err.to_string().contains("circular"), "{err}");
    }

    #[test]
    fn closure_errors_on_missing_cross_source_item() {
        let tmp = tempfile::tempdir().unwrap();
        let src_a = tmp.path().join("a");
        let src_b = tmp.path().join("b");
        std::fs::create_dir_all(&src_a).unwrap();
        std::fs::create_dir_all(&src_b).unwrap(); // exists but holds no `x`
        write_item(
            &src_a,
            ItemKind::Rule,
            "a",
            &format!(
                "requires:\n  skills: [{{ name: x, source: {} }}]\n",
                src_b.display()
            ),
        );

        let err = resolve_requires_closure(
            &format!("local:{}", src_a.display()),
            &src_a,
            None,
            None,
            &[(ItemKind::Rule, "a".to_string())],
            &[],
        )
        .expect_err("missing cross-source item");
        assert!(err.to_string().contains("not found in source"), "{err}");
    }

    #[test]
    fn closure_rejects_cross_source_cycle() {
        let tmp = tempfile::tempdir().unwrap();
        let src_a = tmp.path().join("a");
        let src_b = tmp.path().join("b");
        std::fs::create_dir_all(&src_a).unwrap();
        std::fs::create_dir_all(&src_b).unwrap();
        write_item(
            &src_a,
            ItemKind::Rule,
            "alpha",
            &format!(
                "requires:\n  rules: [{{ name: beta, source: {} }}]\n",
                src_b.display()
            ),
        );
        write_item(
            &src_b,
            ItemKind::Rule,
            "beta",
            &format!(
                "requires:\n  rules: [{{ name: alpha, source: {} }}]\n",
                src_a.display()
            ),
        );

        let err = resolve_requires_closure(
            &format!("local:{}", src_a.display()),
            &src_a,
            None,
            None,
            &[(ItemKind::Rule, "alpha".to_string())],
            &[],
        )
        .expect_err("cross-source cycle");
        assert!(err.to_string().contains("circular"), "{err}");
    }

    #[test]
    fn closure_rejects_same_item_from_two_sources() {
        let tmp = tempfile::tempdir().unwrap();
        let entry = tmp.path().join("entry");
        let src_b = tmp.path().join("b");
        let src_c = tmp.path().join("c");
        std::fs::create_dir_all(&entry).unwrap();
        std::fs::create_dir_all(&src_b).unwrap();
        std::fs::create_dir_all(&src_c).unwrap();
        write_item(&src_b, ItemKind::Skill, "sarif", "");
        write_item(&src_c, ItemKind::Skill, "sarif", "");
        write_item(
            &entry,
            ItemKind::Rule,
            "wants-b",
            &format!(
                "requires:\n  skills: [{{ name: sarif, source: {} }}]\n",
                src_b.display()
            ),
        );
        write_item(
            &entry,
            ItemKind::Rule,
            "wants-c",
            &format!(
                "requires:\n  skills: [{{ name: sarif, source: {} }}]\n",
                src_c.display()
            ),
        );

        let err = resolve_requires_closure(
            &format!("local:{}", entry.display()),
            &entry,
            None,
            None,
            &[
                (ItemKind::Rule, "wants-b".to_string()),
                (ItemKind::Rule, "wants-c".to_string()),
            ],
            &[],
        )
        .expect_err("conflict");
        assert!(err.to_string().contains("two different sources"), "{err}");
    }

    #[test]
    fn closure_folds_preload_skills() {
        let tmp = tempfile::tempdir().unwrap();
        let src = tmp.path();
        write_item(
            src,
            ItemKind::Agent,
            "code-review",
            "preload-skills: [sarif]\n",
        );
        write_item(src, ItemKind::Skill, "sarif", "");

        let closure = resolve_requires_closure(
            "local:test",
            src,
            None,
            None,
            &[(ItemKind::Agent, "code-review".to_string())],
            &[],
        )
        .expect("closure");

        assert!(
            closure
                .item_source
                .contains_key(&(ItemKind::Skill, "sarif".to_string()))
        );
        let prov = closure
            .required_by
            .get(&(ItemKind::Skill, "sarif".to_string()))
            .expect("sarif provenance");
        assert!(prov.contains("agent:code-review"), "{prov:?}");
    }

    #[test]
    fn closure_skips_absent_preload_skill() {
        let tmp = tempfile::tempdir().unwrap();
        let src = tmp.path();
        write_item(
            src,
            ItemKind::Agent,
            "reviewer",
            "preload-skills: [missing-skill]\n",
        );

        let closure = resolve_requires_closure(
            "local:test",
            src,
            None,
            None,
            &[(ItemKind::Agent, "reviewer".to_string())],
            &[],
        )
        .expect("closure");

        assert!(
            closure
                .item_source
                .contains_key(&(ItemKind::Agent, "reviewer".to_string()))
        );
        assert!(
            !closure
                .item_source
                .contains_key(&(ItemKind::Skill, "missing-skill".to_string()))
        );
        assert!(
            !closure
                .required_by
                .contains_key(&(ItemKind::Skill, "missing-skill".to_string()))
        );
    }

    fn write_root_item(dir: &Path) {
        std::fs::create_dir_all(dir).unwrap();
        std::fs::write(dir.join("SKILL.md"), "---\nschema: 1\nname: x\n---\n").unwrap();
    }

    fn write_bundle_file(path: &Path) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, "schema: 1\nname: m\ndescription: d\nitems: {}\n").unwrap();
    }

    #[test]
    fn bundle_file_root_keeps_a_reachable_registry_root() {
        // `<base>/skills/x` and `<base>/grp/bundles/m.bundle.yaml`: the
        // search goes up past `<base>/grp` to `<base>`, from which discovery
        // reaches the bundle file, so `<base>` is kept.
        let tmp = tempfile::tempdir().unwrap();
        let base = tmp.path().join("base");
        write_root_item(&base.join("skills/x"));
        let bundle = base.join("grp/bundles/m.bundle.yaml");
        write_bundle_file(&bundle);
        assert_eq!(bundle_file_root(&bundle).unwrap(), base);
    }

    #[test]
    fn bundle_file_root_uses_the_parent_of_bundles_when_the_root_is_not_reachable() {
        // `.agents/skills` holds no item: the search goes up to `<base>`,
        // which holds `x`, but discovery from `<base>` skips `.agents`.
        let tmp = tempfile::tempdir().unwrap();
        let base = tmp.path().join("base");
        write_root_item(&base.join("x"));
        let bundle = base.join(".agents/skills/bundles/m.bundle.yaml");
        write_bundle_file(&bundle);
        assert_eq!(
            bundle_file_root(&bundle).unwrap(),
            base.join(".agents/skills")
        );
    }

    #[test]
    fn bundle_file_root_uses_the_bundle_directory_when_it_is_not_named_bundles() {
        let tmp = tempfile::tempdir().unwrap();
        let base = tmp.path().join("base");
        write_root_item(&base.join("x"));
        let bundle = base.join(".hidden/m.bundle.yaml");
        write_bundle_file(&bundle);
        assert_eq!(bundle_file_root(&bundle).unwrap(), base.join(".hidden"));
    }

    #[test]
    fn bundle_file_root_finds_a_dot_directory_after_the_first_component() {
        // `<base>/skills/x` and `<base>/grp/.hidden/bundles/m.bundle.yaml`:
        // the search returns `<base>`, and discovery skips `.hidden`.
        let tmp = tempfile::tempdir().unwrap();
        let base = tmp.path().join("base");
        write_root_item(&base.join("skills/x"));
        let bundle = base.join("grp/.hidden/bundles/m.bundle.yaml");
        write_bundle_file(&bundle);
        assert_eq!(bundle_file_root(&bundle).unwrap(), base.join("grp/.hidden"));
    }
}
