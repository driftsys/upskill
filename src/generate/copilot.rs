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

    let tools: Vec<Value> = agent
        .tools
        .iter()
        .filter_map(|t| map_tool(*t))
        .map(Value::from)
        .collect();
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

/// Neutral tools omitted from the generated Copilot frontmatter.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DroppedTools {
    pub tools: Vec<ToolCap>,
    pub all_dropped: bool,
}

/// The tools of `agent` that the Copilot output drops, in source order and each
/// once. `None` when no tool is dropped, or when the `copilot:` block has a
/// `tools` key, because that value replaces the generated one.
pub fn dropped_tools(agent: &Agent) -> Option<DroppedTools> {
    if matches!(&agent.copilot, Some(Value::Mapping(map)) if map.contains_key("tools")) {
        return None;
    }
    let mut tools = Vec::new();
    for &tool in &agent.tools {
        if map_tool(tool).is_none() && !tools.contains(&tool) {
            tools.push(tool);
        }
    }
    (!tools.is_empty()).then(|| DroppedTools {
        tools,
        all_dropped: agent.tools.iter().all(|&tool| map_tool(tool).is_none()),
    })
}

/// Map a capability-level tool name to Copilot's form.
///
/// Per spec §4, Copilot only has documented mappings for `bash → shell`,
/// `web-fetch → fetch`, and `web-search → web_search`. Capabilities
/// without a documented mapping (`read`, `write`, `edit`, `grep`, `glob`)
/// return `None` and are dropped — emitting them as kebab-case
/// would produce fields Copilot does not consume. Authors needing
/// Copilot-specific tool names can use the `copilot:` passthrough block.
fn map_tool(t: ToolCap) -> Option<&'static str> {
    match t {
        ToolCap::Bash => Some("shell"),
        ToolCap::WebFetch => Some("fetch"),
        ToolCap::WebSearch => Some("web_search"),
        ToolCap::Read | ToolCap::Write | ToolCap::Edit | ToolCap::Grep | ToolCap::Glob => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dropped_tools_follow_source_order_and_override() {
        for (fields, expected, all_dropped) in [
            (
                "tools: [grep, bash, read, grep, glob]",
                vec![ToolCap::Grep, ToolCap::Read, ToolCap::Glob],
                false,
            ),
            (
                "tools: [write, edit, read]",
                vec![ToolCap::Write, ToolCap::Edit, ToolCap::Read],
                true,
            ),
            (
                "tools: [read]\ncopilot:\n  model: x",
                vec![ToolCap::Read],
                true,
            ),
            ("tools: [bash, web-fetch, web-search]", vec![], false),
            ("tools: [read]\ncopilot:\n  tools: []", vec![], false),
            ("tools: [read]\ncopilot:\n  tools: null", vec![], false),
            ("", vec![], false),
        ] {
            let agent: Agent =
                serde_yaml_ng::from_str(&format!("description: Test\n{fields}")).unwrap();
            let dropped = dropped_tools(&agent);
            assert_eq!(
                dropped
                    .as_ref()
                    .map(|d| d.tools.clone())
                    .unwrap_or_default(),
                expected
            );
            assert_eq!(dropped.is_some_and(|d| d.all_dropped), all_dropped);
        }
    }
}
