//! Codex plugin generation.

use anyhow::{Context, Result};
use serde_yaml_ng::{Mapping, Value};

use crate::model::{Agent, Rule, Skill};

/// Common skill fields without client passthrough.
pub fn skill_frontmatter(skill: &Skill, name: &str) -> Result<String> {
    super::build_skill_frontmatter(skill, name, None)
}

/// Rule identity and optional path scope, used by the pack planner.
pub fn rule_frontmatter(rule: &Rule, name: &str) -> Result<String> {
    let mut map = Mapping::new();
    map.insert(Value::from("name"), Value::from(name));
    map.insert(
        Value::from("description"),
        Value::from(rule.description.clone()),
    );
    if let Some(scope) = rule.scope.as_ref().filter(|scope| !scope.paths.is_empty()) {
        map.insert(
            Value::from("paths"),
            Value::Sequence(scope.paths.iter().cloned().map(Value::from).collect()),
        );
    }
    serde_yaml_ng::to_string(&map).context("serializing codex rule frontmatter")
}

/// Agent identity for planning; Codex plugins omit agent files.
pub fn agent_frontmatter(agent: &Agent, name: &str) -> Result<String> {
    let mut map = Mapping::new();
    map.insert(Value::from("name"), Value::from(name));
    map.insert(
        Value::from("description"),
        Value::from(agent.description.clone()),
    );
    serde_yaml_ng::to_string(&map).context("serializing codex agent frontmatter")
}
