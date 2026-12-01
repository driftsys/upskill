//! Match missing source names to unrecorded items in the recorded folder.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use anyhow::Result;

use super::discovery::{iter_item_dirs_strict, probe_effective_name};
use super::{ItemKind, ItemRename};
use crate::lockfile::{LockedItem, Lockfile};

#[derive(Default)]
pub(super) struct SourceChanges {
    pub renames: Vec<ItemRename>,
    pub unrecorded: Vec<(ItemKind, String)>,
    /// Still-present items, keyed by kind and installed name, with their source names.
    pub present: BTreeMap<(ItemKind, String), String>,
}

impl SourceChanges {
    /// Groups are folder leaf names, as in the lockfile, not relative paths.
    pub fn detect(root: &Path, lock: &Lockfile, entries: &[LockedItem]) -> Result<Self> {
        if super::discovery::is_bundle_file(root) {
            return Ok(Self::default());
        }
        let mut available = Vec::new();
        for (folder, dir) in iter_item_dirs_strict(root)? {
            for kind in [ItemKind::Rule, ItemKind::Skill, ItemKind::Agent] {
                let path = dir.join(kind.entrypoint_filename());
                if path.is_file() {
                    available.push((
                        kind,
                        probe_effective_name(&path, kind, &folder),
                        folder.clone(),
                    ));
                }
            }
        }
        let unrecorded: Vec<_> = available
            .iter()
            .filter(|(kind, name, _)| {
                !lock.excludes.contains(name)
                    && !lock.items.iter().any(|entry| {
                        entry.kind == *kind
                            && (entry.name == *name
                                || (entries.iter().any(|e| e.source == entry.source)
                                    && entry.source_name.as_deref() == Some(name.as_str())))
                    })
            })
            .collect();
        let mut renames = Vec::new();
        for entry in entries {
            if entry.source_name.is_some()
                || available
                    .iter()
                    .any(|(kind, name, _)| *kind == entry.kind && name == &entry.name)
            {
                continue;
            }
            let Some(group) = &entry.group else { continue };
            let candidates: Vec<_> = unrecorded
                .iter()
                .filter(|(kind, _, folder)| {
                    *kind == entry.kind && folder.to_lowercase() == group.to_lowercase()
                })
                .collect();
            if let [candidate] = candidates.as_slice() {
                renames.push(ItemRename {
                    kind: entry.kind,
                    old_name: entry.name.clone(),
                    name: candidate.1.clone(),
                });
            }
        }
        // A target cannot replace two missing entries of a shared group.
        let ambiguous: BTreeSet<_> = renames
            .iter()
            .filter(|rename| {
                renames
                    .iter()
                    .filter(|other| other.kind == rename.kind && other.name == rename.name)
                    .count()
                    > 1
            })
            .map(|rename| (rename.kind, rename.name.clone()))
            .collect();
        renames.retain(|rename| !ambiguous.contains(&(rename.kind, rename.name.clone())));
        let mut unrecorded: Vec<_> = unrecorded
            .into_iter()
            .map(|(kind, name, _)| (*kind, name.clone()))
            .collect();
        unrecorded.sort();
        unrecorded.dedup();
        let present = entries
            .iter()
            .filter_map(|entry| {
                let source_name = entry.source_name.as_ref().unwrap_or(&entry.name);
                available
                    .iter()
                    .any(|(kind, name, _)| *kind == entry.kind && name == source_name)
                    .then(|| ((entry.kind, entry.name.clone()), source_name.clone()))
            })
            .collect();
        Ok(Self {
            renames,
            unrecorded,
            present,
        })
    }
}
