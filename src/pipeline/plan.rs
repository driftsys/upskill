//! Install plan: every output file of every item, computed in memory before
//! anything is written. [`super::apply::apply_plan`] writes a plan.

use std::collections::BTreeMap;
use std::path::PathBuf;

use super::ItemKind;
use crate::generate::Client;

/// One file to write, relative to the install target root.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct PlannedFile {
    pub client: Client,
    pub rel: PathBuf,
    pub bytes: Vec<u8>,
    /// Unix permission bits of a copied resource; `None` for generated files.
    pub mode: Option<u32>,
}

/// Every file of one item, for every targeted client.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct PlannedItem {
    pub kind: ItemKind,
    /// Installed name: the alias when the user passed `--as`.
    pub name: String,
    /// Name in the source when `name` is an alias; `None` otherwise.
    pub source_name: Option<String>,
    pub files: Vec<PlannedFile>,
    pub dropped_tools: Option<super::AgentToolWarning>,
}

/// Consumer naming choices applied at plan time.
#[derive(Debug, Clone, Default)]
pub(crate) struct PlanNames {
    /// Source name to installed name (`--as`). The key `""` applies to
    /// every item.
    pub aliases: BTreeMap<String, String>,
    /// Source names to skip (`--exclude`).
    pub excludes: Vec<String>,
    /// Item kinds to include; an empty list includes every kind.
    pub kinds: Vec<ItemKind>,
    /// Clients of each item, by kind and installed name; an item with an
    /// entry is generated only for the clients that the entry targets
    /// (`AddOptions::item_clients`).
    pub clients: BTreeMap<(ItemKind, String), crate::select::ClientSelection>,
}

impl PlanNames {
    /// Whether the kind is included by the kind restriction.
    pub fn takes(&self, kind: ItemKind) -> bool {
        self.kinds.is_empty() || self.kinds.contains(&kind)
    }

    /// The alias of the item named `name` in the source, if any.
    pub fn alias_for(&self, name: &str) -> Option<&String> {
        self.aliases.get(name).or_else(|| self.aliases.get(""))
    }
}

/// Keeps one copy of planned items that come from the same source item
/// under the same installed name, for example an item that is named on
/// the command line and is also a member of a named bundle. Two items are
/// such copies when they are equal: same kind, installed name, source
/// name and planned files. Warning data does not affect this comparison.
/// The first copy keeps its position.
pub(crate) fn merge_duplicates(planned: &mut Vec<PlannedItem>) {
    let mut kept: Vec<PlannedItem> = Vec::with_capacity(planned.len());
    for item in planned.drain(..) {
        if !kept.iter().any(|other| {
            other.kind == item.kind
                && other.name == item.name
                && other.source_name == item.source_name
                && other.files == item.files
        }) {
            kept.push(item);
        }
    }
    *planned = kept;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(name: &str, source_name: Option<&str>, body: &[u8]) -> PlannedItem {
        PlannedItem {
            kind: ItemKind::Skill,
            name: name.to_string(),
            source_name: source_name.map(str::to_string),
            dropped_tools: None,
            files: vec![PlannedFile {
                client: Client::Claude,
                rel: PathBuf::from(format!(".claude/skills/{name}/SKILL.md")),
                bytes: body.to_vec(),
                mode: None,
            }],
        }
    }

    #[test]
    fn merges_copies_of_one_source_item_only() {
        let mut planned = vec![
            item("a", None, b"a"),
            item("z", Some("x"), b"x"),
            item("a", None, b"a"),
            item("z", Some("y"), b"y"),
        ];
        merge_duplicates(&mut planned);
        assert_eq!(planned.len(), 3);
        assert_eq!(planned[0].name, "a");
        assert_eq!(planned[1].source_name.as_deref(), Some("x"));
        assert_eq!(planned[2].source_name.as_deref(), Some("y"));
    }

    #[test]
    fn merges_copies_that_differ_only_in_their_dropped_tools() {
        let mut with_warning = item("a", None, b"a");
        with_warning.dropped_tools = Some(super::super::AgentToolWarning {
            name: "a".to_string(),
            dropped: crate::generate::copilot::DroppedTools {
                tools: vec![crate::model::ToolCap::Read],
                all_dropped: true,
            },
            entry_path: PathBuf::from(".github/agents/a.agent.md"),
        });
        let mut planned = vec![with_warning, item("a", None, b"a")];
        merge_duplicates(&mut planned);
        assert_eq!(planned.len(), 1);
    }

    #[test]
    fn keeps_two_items_that_differ_only_in_their_files() {
        let mut planned = vec![item("a", None, b"one"), item("a", None, b"two")];
        merge_duplicates(&mut planned);
        assert_eq!(planned.len(), 2);
        assert!(super::super::apply::check_installed_names(&planned).is_err());
    }
}
