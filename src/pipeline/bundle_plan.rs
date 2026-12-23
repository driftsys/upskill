//! Bundle output planning without consumer state or filesystem writes.

use std::path::{Component, Path, PathBuf};

use anyhow::{Context, Result, bail};

use super::discovery::{find_command_dir, find_hook_dir, iter_item_resources};
use super::ignore::filter_ignored;
use crate::model::{Command, Hook};
use crate::parse::frontmatter;

use super::install::{install_from_local_path_selective, resolve_bundle_closure, source_mode};
use super::output::{output_path, resource_base_path};
use super::plan::{PlanNames, PlannedItem};
use super::{ItemKind, TemporaryClone};
use crate::generate::Client;
use crate::scope::Scope;
use crate::select::{ClientSelection, SelectedClient};
use crate::source::InstallSource;

pub struct BundleFile {
    pub kind: ItemKind,
    pub name: String,
    /// Relative to the client root: the planned path without its first
    /// component (`.claude/skills/a/SKILL.md` -> `skills/a/SKILL.md`).
    pub rel: PathBuf,
    pub bytes: Vec<u8>,
    pub mode: Option<u32>,
}

/// A command declaration with the command read from its bundle's source.
pub struct BundleCommand {
    pub name: String,
    pub bundle: String,
    pub source: CommandSource,
}

/// A resource file of a command, hook or rule item directory.
#[derive(Clone)]
pub struct CommandResource {
    pub rel: PathBuf,
    pub bytes: Vec<u8>,
    pub mode: Option<u32>,
}

/// The parsed command, its body and the resources that its ignore list keeps.
pub struct CommandSource {
    pub command: Command,
    pub body: String,
    pub resources: Vec<CommandResource>,
}

/// Read a named command without writing consumer state or generated files.
pub fn read_command(root: &Path, name: &str) -> Result<CommandSource> {
    let dir = find_command_dir(root, name)?.with_context(|| {
        format!(
            "no directory `{name}` with a COMMAND.md in {}",
            root.display()
        )
    })?;
    let path = dir.join("COMMAND.md");
    let raw = std::fs::read_to_string(&path).with_context(|| format!("read {}", path.display()))?;
    let (command, body) =
        frontmatter::parse::<Command>(&raw).with_context(|| format!("parse {}", path.display()))?;
    if command.name != name {
        bail!(
            "{}: `name: {}` must equal the directory name `{name}`",
            path.display(),
            command.name
        );
    }
    let mut resources = Vec::new();
    for rel in filter_ignored(iter_item_resources(&dir), &command.ignore) {
        let from = dir.join(&rel);
        resources.push(CommandResource {
            rel,
            bytes: std::fs::read(&from).with_context(|| format!("read {}", from.display()))?,
            mode: source_mode(&from)?,
        });
    }
    Ok(CommandSource {
        command,
        body: body.to_string(),
        resources,
    })
}

/// A hook declaration and the root of its bundle's source.
pub struct BundleHook {
    pub name: String,
    pub bundle: String,
    pub root: PathBuf,
}

/// A parsed hook, its source paths, body and resources kept by its ignore list.
pub struct HookSource {
    pub hook: Hook,
    pub resources: Vec<CommandResource>,
    pub path: PathBuf,
    pub dir: PathBuf,
    pub body: String,
}

/// Read a named hook without writing consumer state or generated files.
pub fn read_hook(root: &Path, name: &str) -> Result<HookSource> {
    let dir = find_hook_dir(root, name)?.with_context(|| {
        format!(
            "no directory with a HOOK.md for the hook `{name}` in {}",
            root.display()
        )
    })?;
    let path = dir.join("HOOK.md");
    let raw =
        std::fs::read_to_string(&path).with_context(|| format!("reading {}", path.display()))?;
    let (hook, body) =
        frontmatter::parse::<Hook>(&raw).with_context(|| format!("reading {}", path.display()))?;
    let mut resources = Vec::new();
    for rel in filter_ignored(iter_item_resources(&dir), &hook.ignore) {
        let from = dir.join(&rel);
        resources.push(CommandResource {
            rel,
            bytes: std::fs::read(&from).with_context(|| format!("read {}", from.display()))?,
            mode: source_mode(&from)?,
        });
    }
    Ok(HookSource {
        hook,
        resources,
        path,
        dir,
        body: body.to_string(),
    })
}

/// One rule that generates output for the client.
pub struct BundleRule {
    pub name: String,
    /// The rule file that `add` writes for the client, with frontmatter.
    pub rendered: String,
    /// Files beside the rule, relative to its resource directory.
    pub resources: Vec<CommandResource>,
}

/// Files and pack-only declarations of the bundle closure for one client.
pub struct BundleOutput {
    /// The closure, dependencies before dependents; the last is the entry.
    pub bundles: Vec<crate::model::Bundle>,
    /// Skill and agent files for the client. No rule, command or hook file.
    pub files: Vec<BundleFile>,
    /// Commands in closure order, then in each bundle list order.
    pub commands: Vec<BundleCommand>,
    /// Hooks in closure order, then in each bundle list order.
    pub hooks: Vec<BundleHook>,
    /// Keep fetched sources alive until pack has read their hooks.
    _source_guards: Vec<TemporaryClone>,
    /// Rules that generate output for the client, sorted by name.
    pub rules: Vec<BundleRule>,
}

pub fn plan_bundle_output(
    registry_root: &Path,
    bundle: &str,
    client: Client,
) -> Result<BundleOutput> {
    if !crate::parse::bundle::discover(registry_root)?
        .iter()
        .any(|(_, found)| found.name == bundle)
    {
        bail!("no bundle named '{bundle}' in {}", registry_root.display());
    }
    let label = InstallSource::LocalPath(registry_root.to_path_buf()).to_string();
    let (closure, bundles) = resolve_bundle_closure(
        &label,
        registry_root,
        None,
        None,
        &[bundle.to_string()],
        &[],
    )?;
    let selected = match client {
        Client::Claude => SelectedClient::Claude,
        Client::Copilot => SelectedClient::Copilot,
        Client::OpenCode => SelectedClient::OpenCode,
    };
    let selection = ClientSelection::restrict(&[selected]);
    let mut files = Vec::new();
    let mut rules = Vec::new();
    let mut planned = Vec::new();
    for si in closure.by_source.values() {
        let report = install_from_local_path_selective(
            &si.root,
            Some(&si.items),
            &selection,
            &PlanNames::default(),
            Scope::Project,
        )?;
        planned.extend(report.planned);
    }
    super::apply::check_installed_names(&planned)?;
    for item in planned {
        if item.kind == ItemKind::Rule {
            rules.extend(bundle_rule(item, client)?);
            continue;
        }
        for file in item.files {
            if file.client != client {
                continue;
            }
            let rel = plugin_relative_path(&file.rel)?;
            files.push(BundleFile {
                kind: item.kind,
                name: item.name.clone(),
                rel,
                bytes: file.bytes,
                mode: file.mode,
            });
        }
    }
    rules.sort_by(|a, b| a.name.cmp(&b.name));
    // Read commands here; retain fetched sources for the later hook validation.
    let mut commands = Vec::new();
    let mut hooks = Vec::new();
    for resolved in &bundles {
        for name in &resolved.bundle.items.hooks {
            hooks.push(BundleHook {
                name: name.clone(),
                bundle: resolved.bundle.name.clone(),
                root: closure.source_roots[&resolved.source_label].clone(),
            });
        }
        for name in &resolved.bundle.items.commands {
            let root = &closure.source_roots[&resolved.source_label];
            let source = read_command(root, name).with_context(|| {
                format!("command `{name}` of bundle `{}`", resolved.bundle.name)
            })?;
            commands.push(BundleCommand {
                name: name.clone(),
                bundle: resolved.bundle.name.clone(),
                source,
            });
        }
    }
    Ok(BundleOutput {
        bundles: bundles
            .into_iter()
            .map(|resolved| resolved.bundle)
            .collect(),
        files,
        commands,
        hooks,
        _source_guards: closure.guards,
        rules,
    })
}

/// The rule file and resources of a planned rule item for `client`, or
/// `None` when the item has no rule file for that client.
fn bundle_rule(item: PlannedItem, client: Client) -> Result<Option<BundleRule>> {
    let entry = output_path(Scope::Project, ItemKind::Rule, client, &item.name);
    let base = resource_base_path(Scope::Project, ItemKind::Rule, client, &item.name);
    let mut rendered = None;
    let mut resources = Vec::new();
    for file in item.files.into_iter().filter(|file| file.client == client) {
        if file.rel == entry {
            rendered = Some(
                String::from_utf8(file.bytes)
                    .with_context(|| format!("rule `{}` is not UTF-8", item.name))?,
            );
        } else {
            let rel = file.rel.strip_prefix(&base).with_context(|| {
                format!(
                    "rule `{}`: {} is not below {}",
                    item.name,
                    file.rel.display(),
                    base.display()
                )
            })?;
            resources.push(CommandResource {
                rel: rel.to_path_buf(),
                bytes: file.bytes,
                mode: file.mode,
            });
        }
    }
    Ok(rendered.map(|rendered| BundleRule {
        name: item.name,
        rendered,
        resources,
    }))
}

fn plugin_relative_path(path: &Path) -> Result<PathBuf> {
    let rel: PathBuf = path.components().skip(1).collect();
    if rel
        .components()
        .any(|part| !matches!(part, Component::Normal(_)))
    {
        bail!("invalid plugin relative path: {}", rel.display());
    }
    Ok(rel)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plan_gives_a_rule_with_its_rendered_text_and_resources() {
        let registry = tempfile::tempdir().unwrap();
        let rule = registry.path().join("r");
        std::fs::create_dir_all(&rule).unwrap();
        std::fs::write(
            registry.path().join("b.bundle.yaml"),
            "schema: 1\nname: b\ndescription: B\nitems:\n  rules: [r]\n",
        )
        .unwrap();
        std::fs::write(
            rule.join("RULE.md"),
            "---\nschema: 1\nname: r\ndescription: R\n---\n\nUse tabs.\n",
        )
        .unwrap();
        std::fs::write(rule.join("check.sh"), "exit 0\n").unwrap();

        let output = plan_bundle_output(registry.path(), "b", Client::Claude).unwrap();

        assert_eq!(output.rules.len(), 1);
        let rule = &output.rules[0];
        assert_eq!(rule.name, "r");
        assert!(rule.rendered.starts_with("---"));
        assert!(rule.rendered.ends_with("Use tabs.\n"));
        assert_eq!(rule.resources.len(), 1);
        assert_eq!(rule.resources[0].rel, Path::new("check.sh"));
    }

    #[test]
    fn plugin_relative_path_refuses_parent_components_after_the_client_root() {
        for path in [
            ".claude/../outside.md",
            ".claude/skills/a/../../outside.md",
            ".github/agents/../outside.md",
        ] {
            let error = plugin_relative_path(Path::new(path)).unwrap_err();
            assert!(error.to_string().contains("invalid plugin relative path"));
        }
    }

    #[test]
    fn plugin_relative_path_keeps_normal_components_after_the_client_root() {
        for (path, relative) in [
            (".claude/skills/a/SKILL.md", "skills/a/SKILL.md"),
            (
                ".github/agents/reviewer.agent.md",
                "agents/reviewer.agent.md",
            ),
        ] {
            assert_eq!(
                plugin_relative_path(Path::new(path)).unwrap(),
                Path::new(relative)
            );
        }
    }
}
