//! Item entry files and their kinds (format-spec §2.1).
//!
//! An item directory holds one entry file per item kind that it defines.
//! This module holds the one list of entry files ([`ENTRY_FILES`]) and the
//! one function that maps an entry file name to its kind
//! ([`EntryKind::from_file_name`]). Other literals of these names in the
//! crate name one file for one purpose, or the subset of kinds that `add`
//! installs.

/// The kind of item that an entry file defines.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntryKind {
    Rule,
    Skill,
    Agent,
    Command,
    Hook,
}

impl EntryKind {
    /// Every kind, in the order of [`ENTRY_FILES`].
    pub const ALL: [EntryKind; 5] = [
        EntryKind::Rule,
        EntryKind::Skill,
        EntryKind::Agent,
        EntryKind::Command,
        EntryKind::Hook,
    ];

    /// The entry file name of this kind, for example `SKILL.md`.
    pub const fn file_name(self) -> &'static str {
        match self {
            Self::Rule => "RULE.md",
            Self::Skill => "SKILL.md",
            Self::Agent => "AGENT.md",
            Self::Command => "COMMAND.md",
            Self::Hook => "HOOK.md",
        }
    }

    /// The kind whose entry file is named `name`, or `None` when `name` is
    /// not an entry file name. The match is case-sensitive.
    pub fn from_file_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.file_name() == name)
    }
}

/// Every entry file name: `RULE.md`, `SKILL.md`, `AGENT.md`, `COMMAND.md`,
/// `HOOK.md`, in this order.
pub const ENTRY_FILES: [&str; EntryKind::ALL.len()] = {
    let mut names = [""; EntryKind::ALL.len()];
    let mut i = 0;
    while i < names.len() {
        names[i] = EntryKind::ALL[i].file_name();
        i += 1;
    }
    names
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_entry_file_maps_to_its_kind() {
        let expected = [
            ("RULE.md", EntryKind::Rule),
            ("SKILL.md", EntryKind::Skill),
            ("AGENT.md", EntryKind::Agent),
            ("COMMAND.md", EntryKind::Command),
            ("HOOK.md", EntryKind::Hook),
        ];
        for (name, kind) in expected {
            assert_eq!(EntryKind::from_file_name(name), Some(kind), "{name}");
            assert_eq!(kind.file_name(), name);
        }
    }

    #[test]
    fn a_non_entry_name_maps_to_no_kind() {
        for name in [
            "",
            "README.md",
            "skill.md",
            "Skill.md",
            "SKILL",
            "x/SKILL.md",
            "demo.bundle.yaml",
        ] {
            assert_eq!(EntryKind::from_file_name(name), None, "{name}");
        }
    }

    #[test]
    fn list_and_mapping_agree() {
        assert_eq!(
            ENTRY_FILES,
            ["RULE.md", "SKILL.md", "AGENT.md", "COMMAND.md", "HOOK.md"]
        );
        for (name, kind) in ENTRY_FILES.into_iter().zip(EntryKind::ALL) {
            assert_eq!(EntryKind::from_file_name(name), Some(kind), "{name}");
        }
    }
}
