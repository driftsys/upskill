//! GitHub Copilot generation (§7.2).

use crate::model::{Agent, Rule, Skill, ToolCap};
use anyhow::{Context, Result};
use serde_yaml_ng::{Mapping, Value};

/// Skill frontmatter per §7.2: `name`, `description`, follows Agent
/// Skills open standard.
pub fn skill_frontmatter(skill: &Skill, name: &str) -> Result<String> {
    super::build_skill_frontmatter(skill, name, skill.copilot.as_ref())
}

/// Rule frontmatter per §7.2: `name`, `description`, `applyTo:`
/// (comma-joined from `scope.paths`, default `"**"`).
pub fn rule_frontmatter(rule: &Rule, name: &str) -> Result<String> {
    let mut map = Mapping::new();
    map.insert(Value::from("name"), Value::from(name.to_string()));
    map.insert(
        Value::from("description"),
        Value::from(rule.description.clone()),
    );

    let apply_to = match &rule.scope {
        Some(scope) if !scope.paths.is_empty() => scope.paths.join(", "),
        _ => "**".to_string(),
    };
    map.insert(Value::from("applyTo"), Value::from(apply_to));

    if let Some(Value::Mapping(pt)) = rule.copilot.as_ref() {
        for (k, v) in pt {
            map.insert(k.clone(), v.clone());
        }
    }

    serde_yaml_ng::to_string(&map).context("serializing copilot rule frontmatter")
}

/// Agent frontmatter per §7.2: `name`, `description`, `model`, `tools`.
/// `preload-skills` has no Copilot equivalent and is dropped. `mode` is
/// not emitted (not in the §7.2 field list).
pub fn agent_frontmatter(agent: &Agent, name: &str) -> Result<String> {
    let mut map = Mapping::new();
    map.insert(Value::from("name"), Value::from(name.to_string()));
    map.insert(
        Value::from("description"),
        Value::from(agent.description.clone()),
    );

    if let Some(model) = &agent.model {
        map.insert(Value::from("model"), Value::from(model.clone()));
    }

    let mut tools: Vec<Value> = Vec::new();
    for tool in &agent.tools {
        let alias = Value::from(map_tool(*tool));
        if !tools.contains(&alias) {
            tools.push(alias);
        }
    }
    if !tools.is_empty() {
        map.insert(Value::from("tools"), Value::Sequence(tools));
    }

    if let Some(Value::Mapping(pt)) = agent.copilot.as_ref() {
        for (k, v) in pt {
            map.insert(k.clone(), v.clone());
        }
    }

    serde_yaml_ng::to_string(&map).context("serializing copilot agent frontmatter")
}

/// Map a capability-level tool name to Copilot's primary tool alias (spec §4).
///
/// Some aliases cover more than one capability, so two capabilities can map to
/// the same alias. Copilot ignores a name that it does not know.
fn map_tool(t: ToolCap) -> &'static str {
    match t {
        ToolCap::Read => "read",
        ToolCap::Write | ToolCap::Edit => "edit",
        ToolCap::Bash => "execute",
        ToolCap::Grep | ToolCap::Glob => "search",
        ToolCap::WebFetch | ToolCap::WebSearch => "web",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The generated `tools` value, or `None` when the key is absent.
    fn generated_tools(fields: &str) -> Option<Value> {
        let agent: Agent =
            serde_yaml_ng::from_str(&format!("description: Test\n{fields}")).unwrap();
        let yaml = agent_frontmatter(&agent, "test").unwrap();
        let map: Value = serde_yaml_ng::from_str(&yaml).unwrap();
        map.get("tools").cloned()
    }

    #[test]
    fn agent_tools_use_the_copilot_aliases_and_each_alias_once() {
        for (fields, expected) in [
            ("tools: [read]", "[read]"),
            ("tools: [write]", "[edit]"),
            ("tools: [edit]", "[edit]"),
            ("tools: [bash]", "[execute]"),
            ("tools: [grep]", "[search]"),
            ("tools: [glob]", "[search]"),
            ("tools: [web-fetch]", "[web]"),
            ("tools: [web-search]", "[web]"),
            (
                "tools: [glob, bash, write, grep, web-search, edit, read, web-fetch]",
                "[search, execute, edit, web, read]",
            ),
            ("tools: [read]\ncopilot:\n  model: x", "[read]"),
            ("tools: [read]\ncopilot:\n  tools: [view]", "[view]"),
            ("copilot:\n  tools: [view]", "[view]"),
            ("tools: [read]\ncopilot:\n  tools: []", "[]"),
            ("tools: [read]\ncopilot:\n  tools: null", "null"),
        ] {
            let expected: Value = serde_yaml_ng::from_str(expected).unwrap();
            assert_eq!(generated_tools(fields), Some(expected), "{fields}");
        }
        assert_eq!(generated_tools(""), None);
    }
}
