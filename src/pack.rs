//! Build and write Claude Code, GitHub Copilot CLI and Codex plugin directories from a source bundle.

mod hooks;
mod rules;

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use serde::Serialize;

use crate::generate::Client;
use crate::model::bundle::{
    ClaudePluginDescriptor, CopilotPluginDescriptor, LspEntry, McpTransport,
};
use crate::model::{Bundle, Skill};
use crate::pipeline::plan_bundle_output;

/// A client whose plugin directory can be built.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PackClient {
    Claude,
    Copilot,
    Codex,
}

/// One file relative to the plugin directory.
pub struct PackFile {
    pub rel: PathBuf,
    pub bytes: Vec<u8>,
    pub mode: Option<u32>,
}

/// A plugin directory and its planned files.
pub struct PluginDir {
    pub dir_name: String,
    pub files: Vec<PackFile>,
    /// Rules with a path scope, which the plugin does not hold.
    pub scoped_rules: Vec<String>,
    /// Agents and LSP servers omitted from the Codex plugin.
    pub agents: Vec<String>,
    pub lsp_servers: Vec<String>,
    /// MCP servers retained in the plugin despite Codex limitations.
    pub ignored_mcp_servers: Vec<String>,
    pub mcp_servers_with_variables: Vec<String>,
    pub mcp_servers_with_authorization: Vec<String>,
}

impl PluginDir {
    /// Whether the directory holds a file other than its manifest. A bundle
    /// that only declares third-party plugins gives a directory without one:
    /// plugin formats have no field to install another plugin (#658).
    pub fn has_content(&self) -> bool {
        has_content(&self.files)
    }
}

fn has_content(files: &[PackFile]) -> bool {
    files.iter().any(|file| {
        file.rel != Path::new(CLAUDE_MANIFEST) && file.rel != Path::new(COPILOT_MANIFEST)
    })
}

const CLAUDE_MANIFEST: &str = ".claude-plugin/plugin.json";
const COPILOT_MANIFEST: &str = "plugin.json";

/// A named bundle whose plugin directory would hold only its manifest for
/// every selected client; the CLI maps it to exit code 2 (#658).
#[derive(Debug, thiserror::Error)]
#[error(
    "bundle `{bundle}` has nothing to pack for {clients}: {cause}",
    cause = if *.declares_plugins {
        "a plugin cannot install the third-party plugins that the bundle declares"
    } else {
        "its plugin would hold only its manifest"
    }
)]
pub struct NothingToPack {
    pub bundle: String,
    pub clients: String,
    /// Whether the bundle declares third-party plugins (#678).
    pub declares_plugins: bool,
}

/// A bundle that `pack` builds, with the description of its manifest.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SelectedBundle {
    pub name: String,
    pub description: String,
    /// Whether the bundle declares third-party plugins.
    pub declares_plugins: bool,
}

/// Select named bundles once in name order, or every bundle of the registry.
pub fn select_bundles(
    registry_root: &Path,
    names: &[String],
    all: bool,
) -> Result<Vec<SelectedBundle>> {
    let bundles = crate::parse::bundle::discover(registry_root)?;
    let mut paths: BTreeMap<&str, &Path> = BTreeMap::new();
    for (path, bundle) in &bundles {
        if let Some(first) = paths.insert(&bundle.name, path) {
            bail!(
                "two bundle files declare the name '{}': {} and {}",
                bundle.name,
                first.display(),
                path.display()
            );
        }
    }
    if all {
        if bundles.is_empty() {
            bail!("no bundle in {}", registry_root.display());
        }
        return bundles
            .into_iter()
            .map(|(_, bundle)| {
                validate_bundle_name(&bundle.name)
                    .with_context(|| format!("bundle '{}'", bundle.name))?;
                Ok(SelectedBundle {
                    declares_plugins: !bundle.plugins.is_empty(),
                    name: bundle.name,
                    description: bundle.description,
                })
            })
            .collect();
    }

    let mut names = names.to_vec();
    names.sort();
    names.dedup();
    names
        .into_iter()
        .map(|name| {
            let (_, bundle) = bundles
                .iter()
                .find(|(_, bundle)| bundle.name == name)
                .with_context(|| {
                    format!("no bundle named '{name}' in {}", registry_root.display())
                })?;
            Ok(SelectedBundle {
                name: bundle.name.clone(),
                description: bundle.description.clone(),
                declares_plugins: !bundle.plugins.is_empty(),
            })
        })
        .collect()
}

/// Validate a bundle name for use in the name of the plugin directory and of
/// the plugins skill.
pub fn validate_bundle_name(name: &str) -> Result<()> {
    if name.is_empty()
        || name.starts_with('-')
        || !name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
    {
        bail!(
            "bundle name must be nonempty, must not start with a hyphen, and must contain only ASCII letters, digits and - _ ."
        );
    }
    Ok(())
}

#[derive(Serialize)]
struct Manifest<'a> {
    name: &'a str,
    description: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    version: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    license: Option<&'a str>,
}

fn manifest(bundle: &Bundle) -> Result<Vec<u8>> {
    let mut bytes = serde_json::to_vec_pretty(&Manifest {
        name: &bundle.name,
        description: &bundle.description,
        version: bundle.metadata.as_ref().and_then(|m| m.version.as_deref()),
        license: bundle.license.as_ref().map(|l| l.0.as_str()),
    })?;
    bytes.push(b'\n');
    Ok(bytes)
}

/// Build the MCP configuration of a plugin from the MCP servers of `bundles`, or
/// `None` when no bundle declares a server. Two declarations of one name
/// conflict when their written JSON objects differ, so a difference only in
/// `requires-env`, which is not written, is not a conflict.
fn mcp_json(bundles: &[Bundle], client: PackClient) -> Result<Option<Vec<u8>>> {
    let mut servers: BTreeMap<&str, (&str, serde_json::Value)> = BTreeMap::new();
    for bundle in bundles {
        for (name, entry) in &bundle.mcps {
            let value = match &entry.transport {
                McpTransport::Local(local) => crate::ancillary::mcp_servers_local_value(local),
                McpTransport::Remote(remote) => crate::ancillary::mcp_servers_remote_value(remote),
            };
            if let Some((first, previous)) = servers.get(name.as_str()) {
                anyhow::ensure!(
                    previous == &value,
                    "MCP server `{name}` is declared with different content by the bundles `{first}` and `{}`",
                    bundle.name
                );
            } else {
                servers.insert(name, (&bundle.name, value));
            }
        }
    }
    if servers.is_empty() {
        return Ok(None);
    }
    let servers: BTreeMap<_, _> = servers
        .into_iter()
        .map(|(name, (_, mut value))| {
            if client == PackClient::Codex {
                if value.get("command").is_some() {
                    value["type"] = "stdio".into();
                } else if value["type"] == "http" {
                    value["type"] = "streamable-http".into();
                }
            }
            (name, value)
        })
        .collect();
    let mut value = serde_json::json!({ "mcpServers": servers });
    if client == PackClient::Codex {
        value["$schema"] = "https://agent-plugins.org/schemas/1.0.0/mcp.schema.json".into();
    }
    let mut bytes = serde_json::to_vec_pretty(&value)?;
    bytes.push(b'\n');
    Ok(Some(bytes))
}

fn codex_ignores_mcp(transport: &McpTransport) -> bool {
    match transport {
        McpTransport::Local(local) => {
            local.command.contains(['/', '\\']) && !local.command.starts_with("./")
        }
        McpTransport::Remote(remote) => remote.transport_type == "sse",
    }
}

fn has_unreplaced_variable(value: &str, replaces_plugin_variables: bool) -> bool {
    value.split("${").skip(1).any(|rest| {
        rest.split_once('}').is_some_and(|(name, _)| {
            !replaces_plugin_variables || !matches!(name, "PLUGIN_ROOT" | "PLUGIN_DATA")
        })
    })
}

fn codex_mcp_has_variables(transport: &McpTransport) -> bool {
    match transport {
        McpTransport::Local(local) => {
            has_unreplaced_variable(&local.command, false)
                || local
                    .args
                    .iter()
                    .chain(local.env.values())
                    .any(|value| has_unreplaced_variable(value, true))
        }
        McpTransport::Remote(remote) => std::iter::once(&remote.url)
            .chain(remote.headers.values())
            .any(|value| has_unreplaced_variable(value, false)),
    }
}

fn codex_policy_files(files: &[crate::pipeline::BundleFile]) -> Result<Vec<PackFile>> {
    let mut policies = Vec::new();
    for file in files {
        let root = Path::new("skills").join(&file.name);
        if file.kind != crate::pipeline::ItemKind::Skill || file.rel != root.join("SKILL.md") {
            continue;
        }
        let (fields, _) = crate::parse::frontmatter::parse::<serde_yaml_ng::Value>(
            std::str::from_utf8(&file.bytes)?,
        )?;
        if fields["disable-model-invocation"].as_bool() != Some(true) {
            continue;
        }
        let path = root.join("agents/openai.yaml");
        if let Some(author) = files.iter().find(|file| file.rel == path) {
            let valid = serde_yaml_ng::from_slice::<serde_yaml_ng::Value>(&author.bytes).is_ok_and(
                |value| value["policy"]["allow_implicit_invocation"].as_bool() == Some(false),
            );
            anyhow::ensure!(
                valid,
                "skill `{}`: agents/openai.yaml must contain policy.allow_implicit_invocation: false",
                file.name
            );
        } else {
            policies.push(PackFile {
                rel: path,
                bytes: b"policy:\n  allow_implicit_invocation: false\n".to_vec(),
                mode: None,
            });
        }
    }
    Ok(policies)
}

/// Build the LSP configuration of a plugin, joining equal declarations.
fn lsp_json(bundles: &[Bundle], client: PackClient) -> Result<Option<Vec<u8>>> {
    if client == PackClient::Codex {
        return Ok(None);
    }
    let mut servers: BTreeMap<&str, (&str, &LspEntry)> = BTreeMap::new();
    for bundle in bundles {
        for (name, entry) in &bundle.lsps {
            if let Some((first, previous)) = servers.get(name.as_str()) {
                anyhow::ensure!(
                    *previous == entry,
                    "LSP server `{name}` is declared with different content by the bundles `{first}` and `{}`",
                    bundle.name
                );
            } else {
                servers.insert(name, (&bundle.name, entry));
            }
        }
    }
    if servers.is_empty() {
        return Ok(None);
    }
    let extension_key = match client {
        PackClient::Claude => "extensionToLanguage",
        PackClient::Copilot => "fileExtensions",
        PackClient::Codex => unreachable!(),
    };
    let servers: BTreeMap<_, _> = servers
        .into_iter()
        .map(|(name, (_, entry))| {
            let mut value = serde_json::json!({
                "command": entry.command,
                extension_key: entry.extensions,
            });
            if !entry.args.is_empty() {
                value["args"] = serde_json::json!(entry.args);
            }
            if !entry.env.is_empty() {
                value["env"] = serde_json::json!(entry.env);
            }
            (name, value)
        })
        .collect();
    let value = match client {
        PackClient::Claude => serde_json::json!(servers),
        PackClient::Copilot => serde_json::json!({ "lspServers": servers }),
        PackClient::Codex => unreachable!(),
    };
    let mut bytes = serde_json::to_vec_pretty(&value)?;
    bytes.push(b'\n');
    Ok(Some(bytes))
}

/// The third-party plugins that `bundles` declare for `client`, in name order,
/// each with its URL when the descriptor has one.
fn third_party_plugins(bundles: &[Bundle], client: PackClient) -> BTreeMap<&str, Option<&str>> {
    let mut plugins = BTreeMap::new();
    for bundle in bundles {
        for (name, entry) in &bundle.plugins {
            match client {
                PackClient::Claude => {
                    if let Some(descriptor) = &entry.claude {
                        let url = match descriptor {
                            ClaudePluginDescriptor::Install { install_url, .. } => {
                                install_url.as_deref()
                            }
                            ClaudePluginDescriptor::Instructions {
                                instructions_url, ..
                            } => Some(instructions_url.as_str()),
                        };
                        plugins.insert(name.as_str(), url);
                    }
                }
                PackClient::Codex => {}
                PackClient::Copilot => {
                    if let Some(descriptor) = &entry.copilot {
                        let url = match descriptor {
                            CopilotPluginDescriptor::Install { install_url, .. } => {
                                install_url.as_deref()
                            }
                            CopilotPluginDescriptor::Instructions {
                                instructions_url, ..
                            } => Some(instructions_url.as_str()),
                        };
                        plugins.insert(name.as_str(), url);
                    }
                }
            }
        }
    }
    plugins
}

fn plugins_body(bundle: &str, plugins: &BTreeMap<&str, Option<&str>>) -> String {
    let mut text = format!(
        "The plugin `{bundle}` does not install the following plugins. Give this list to the user:\n\n"
    );
    for (name, url) in plugins {
        text.push_str(&format!("- plugin `{name}`"));
        if let Some(url) = url {
            text.push_str(&format!(": <{url}>"));
        }
        text.push('\n');
    }
    text
}

/// Build a Claude Code, GitHub Copilot CLI or Codex plugin directory.
/// The caller validates the bundle name first; Codex has an additional name rule.
pub fn build(registry_root: &Path, bundle: &str, client: PackClient) -> Result<PluginDir> {
    if client == PackClient::Codex {
        let alphanumeric = |b: u8| b.is_ascii_lowercase() || b.is_ascii_digit();
        anyhow::ensure!(
            (1..=64).contains(&bundle.len())
                && bundle
                    .bytes()
                    .all(|b| alphanumeric(b) || b".-".contains(&b))
                && bundle.bytes().next().is_some_and(alphanumeric)
                && bundle.bytes().last().is_some_and(alphanumeric)
                && !bundle.contains("--")
                && !bundle.contains(".."),
            "bundle `{bundle}`: a Codex plugin name must have 1 to 64 lowercase ASCII letters, digits, '.' and '-', start and end with a letter or digit, and not contain '--' or '..'"
        );
    }
    let (generator, suffix, manifest_path) = match client {
        PackClient::Claude => (Client::Claude, "claude", CLAUDE_MANIFEST),
        PackClient::Copilot => (Client::Copilot, "copilot", COPILOT_MANIFEST),
        PackClient::Codex => (Client::Codex, "codex", COPILOT_MANIFEST),
    };
    let output = plan_bundle_output(registry_root, bundle, generator)?;
    hooks::check_hook_names(&output.bundles)?;
    let hooks = hooks::read_pack_hooks(&output.hooks)?;
    let entry = output
        .bundles
        .last()
        .expect("bundle closure includes its entry");
    let mut agents = BTreeSet::new();
    let mut lsp_servers = BTreeSet::new();
    let mut ignored_mcp_servers = BTreeSet::new();
    let mut mcp_servers_with_variables = BTreeSet::new();
    let mut mcp_servers_with_authorization = BTreeSet::new();
    let policies = if client == PackClient::Codex {
        for file in &output.files {
            if file.kind == crate::pipeline::ItemKind::Agent {
                agents.insert(file.name.clone());
            }
        }
        for bundle in &output.bundles {
            lsp_servers.extend(bundle.lsps.keys().cloned());
            for (name, entry) in &bundle.mcps {
                if let McpTransport::Local(local) = &entry.transport {
                    for reserved in ["PLUGIN_ROOT", "PLUGIN_DATA"] {
                        anyhow::ensure!(
                            !local.env.contains_key(reserved),
                            "MCP server `{name}` sets `{reserved}` in `env`: the Codex plugin format reserves this name, and Codex sets it itself; remove it from `env` or use another name"
                        );
                    }
                }
                if codex_ignores_mcp(&entry.transport) {
                    ignored_mcp_servers.insert(name.clone());
                }
                if codex_mcp_has_variables(&entry.transport) {
                    mcp_servers_with_variables.insert(name.clone());
                }
                if let McpTransport::Remote(remote) = &entry.transport {
                    if remote
                        .headers
                        .keys()
                        .any(|key| key.eq_ignore_ascii_case("Authorization"))
                    {
                        mcp_servers_with_authorization.insert(name.clone());
                    }
                }
            }
        }
        codex_policy_files(&output.files)?
    } else {
        Vec::new()
    };
    let mut files: Vec<PackFile> = output
        .files
        .into_iter()
        .filter(|file| client != PackClient::Codex || file.kind != crate::pipeline::ItemKind::Agent)
        .map(|file| PackFile {
            rel: file.rel,
            bytes: file.bytes,
            mode: file.mode,
        })
        .collect();
    files.extend(policies);
    if let Some(bytes) = mcp_json(&output.bundles, client)? {
        files.push(PackFile {
            rel: if client == PackClient::Codex {
                "mcp.json".into()
            } else {
                ".mcp.json".into()
            },
            bytes,
            mode: None,
        });
    }
    if let Some(bytes) = lsp_json(&output.bundles, client)? {
        files.push(PackFile {
            rel: match client {
                PackClient::Claude => ".lsp.json".into(),
                PackClient::Copilot => "lsp.json".into(),
                PackClient::Codex => unreachable!(),
            },
            bytes,
            mode: None,
        });
    }
    let rules = rules::read_pack_rules(&output.rules, client)?;
    files.extend(rules::rule_files(&rules.rendered, client)?);
    files.extend(hooks::hook_files(&hooks, &rules.rendered, client)?);
    let bytes = if client == PackClient::Codex {
        let mut value: serde_json::Value = serde_json::from_slice(&manifest(entry)?)?;
        value["$schema"] = "https://agent-plugins.org/schemas/1.0.0/plugin.schema.json".into();
        if files
            .iter()
            .any(|file| file.rel == Path::new("hooks/hooks.json"))
        {
            value["extensions"] =
                serde_json::json!({"com.openai": {"hooks": "./hooks/hooks.json"}});
        }
        let mut bytes = serde_json::to_vec_pretty(&value)?;
        bytes.push(b'\n');
        bytes
    } else {
        manifest(entry)?
    };
    files.push(PackFile {
        rel: manifest_path.into(),
        bytes,
        mode: None,
    });
    // The list alone is no content: a bundle that only declares third-party
    // plugins still has nothing to pack (#658).
    let plugins = third_party_plugins(&output.bundles, client);
    if !plugins.is_empty() && has_content(&files) {
        let name = format!("{bundle}-plugins");
        let item = Skill {
            schema: Default::default(),
            name: None,
            description: format!("List the third-party plugins that the {bundle} bundle needs"),
            audience: None,
            license: None,
            metadata: None,
            requires: Default::default(),
            ignore: vec![],
            claude: None,
            copilot: None,
            opencode: None,
            extra: BTreeMap::from([("disable-model-invocation".into(), true.into())]),
        };
        let skill = PackFile {
            rel: Path::new("skills").join(&name).join("SKILL.md"),
            bytes: crate::generate::render_skill(
                &item,
                &name,
                &plugins_body(bundle, &plugins),
                generator,
            )?
            .into_bytes(),
            mode: None,
        };
        if files.iter().any(|file| file.rel == skill.rel) {
            bail!(
                "a skill of the bundle closure has the name `{bundle}-plugins`: `pack` writes the list of third-party plugins to skills/{bundle}-plugins/SKILL.md"
            );
        }
        files.push(skill);
    }
    Ok(PluginDir {
        dir_name: format!("{bundle}-{suffix}"),
        files,
        scoped_rules: rules.scoped,
        agents: agents.into_iter().collect(),
        lsp_servers: lsp_servers.into_iter().collect(),
        ignored_mcp_servers: ignored_mcp_servers.into_iter().collect(),
        mcp_servers_with_variables: mcp_servers_with_variables.into_iter().collect(),
        mcp_servers_with_authorization: mcp_servers_with_authorization.into_iter().collect(),
    })
}

/// Check all target directories, then write each plugin directory.
/// Return the path and file count of each written directory.
///
/// Each directory is first written in full to a staging directory next to
/// its target (`.<name>.upskill-stage`). When all are written, each existing
/// target is renamed to `.<name>.upskill-old` and its staging directory is
/// renamed into place; then the `.upskill-old` directories are removed. A
/// failure while writing or renaming tries to undo the renames already made
/// and to remove the staging directories, so every target keeps its earlier
/// content unless an undo rename also fails (then the earlier content is at
/// `.<name>.upskill-old`). A `.upskill-old` directory that cannot be removed
/// after a successful run is left in place. An existing empty target is also
/// replaced.
pub fn write_plugin_dirs(
    out: &Path,
    dirs: &[PluginDir],
    force: bool,
) -> Result<Vec<(PathBuf, usize)>> {
    let mut names = BTreeSet::new();
    for directory in dirs {
        anyhow::ensure!(
            names.insert(directory.dir_name.as_str()),
            "two plugin directories have the name {}",
            directory.dir_name
        );
    }
    for directory in dirs {
        let target = out.join(&directory.dir_name);
        match std::fs::symlink_metadata(&target) {
            Ok(metadata) => {
                anyhow::ensure!(metadata.is_dir(), "{} is not a directory", target.display());
                if !force && std::fs::read_dir(&target)?.next().transpose()?.is_some() {
                    anyhow::bail!(
                        "{} is not empty; use --force to replace it",
                        target.display()
                    );
                }
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(error.into()),
        }
    }
    let stages: Vec<PathBuf> = dirs
        .iter()
        .map(|directory| out.join(format!(".{}.upskill-stage", directory.dir_name)))
        .collect();
    let staged = dirs
        .iter()
        .zip(&stages)
        .try_for_each(|(directory, stage)| write_stage(stage, directory));
    if let Err(error) = staged {
        for stage in &stages {
            let _ = std::fs::remove_dir_all(stage);
        }
        return Err(error);
    }
    let targets: Vec<PathBuf> = dirs.iter().map(|d| out.join(&d.dir_name)).collect();
    let backups: Vec<PathBuf> = dirs
        .iter()
        .map(|directory| out.join(format!(".{}.upskill-old", directory.dir_name)))
        .collect();
    // Swap: each existing target is renamed aside, then its stage is renamed
    // into place. On a failure every swap already made is undone.
    let mut swapped: Vec<(usize, bool)> = Vec::new();
    let swap = (0..dirs.len()).try_for_each(|i| -> Result<()> {
        let (target, stage, backup) = (&targets[i], &stages[i], &backups[i]);
        remove_leftover(backup)?;
        let had_target = std::fs::symlink_metadata(target).is_ok();
        if had_target {
            std::fs::rename(target, backup).with_context(|| {
                format!("renaming {} to {}", target.display(), backup.display())
            })?;
        }
        swapped.push((i, had_target));
        #[cfg(test)]
        tests::fail_point(i)?;
        std::fs::rename(stage, target)
            .with_context(|| format!("renaming {} to {}", stage.display(), target.display()))
    });
    if let Err(error) = swap {
        for &(i, had_target) in swapped.iter().rev() {
            let target = &targets[i];
            if std::fs::symlink_metadata(&stages[i]).is_err() {
                // The stage is in place: move it back to its staging path.
                let _ = std::fs::rename(target, &stages[i]);
            }
            if had_target {
                let _ = std::fs::rename(&backups[i], target);
            }
        }
        for stage in &stages {
            let _ = std::fs::remove_dir_all(stage);
        }
        return Err(error);
    }
    // Every target is in place; the earlier directories are removed. A
    // failure here leaves a `.<name>.upskill-old` directory and is not an
    // error of the run.
    for backup in &backups {
        if std::fs::symlink_metadata(backup).is_ok() {
            let _ = std::fs::remove_dir_all(backup);
        }
    }
    Ok(targets
        .into_iter()
        .zip(dirs)
        .map(|(target, directory)| (target, directory.files.len()))
        .collect())
}

/// Remove what an earlier run left at `path`: a directory with its content,
/// or a file or symbolic link. Nothing at `path` is not an error.
fn remove_leftover(path: &Path) -> Result<()> {
    let removed = match std::fs::symlink_metadata(path) {
        Ok(metadata) if metadata.is_dir() => std::fs::remove_dir_all(path),
        Ok(_) => std::fs::remove_file(path),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(error) => Err(error),
    };
    removed.with_context(|| format!("removing {}", path.display()))
}

/// Write the files of `directory` under `stage`, after the removal of what
/// an earlier run left at that path (a directory, a file or a link).
fn write_stage(stage: &Path, directory: &PluginDir) -> Result<()> {
    remove_leftover(stage)?;
    std::fs::create_dir_all(stage).with_context(|| format!("creating {}", stage.display()))?;
    for file in &directory.files {
        let path = stage.join(&file.rel);
        std::fs::create_dir_all(path.parent().expect("output file has a parent"))
            .with_context(|| format!("creating the directory of {}", path.display()))?;
        std::fs::write(&path, &file.bytes)
            .with_context(|| format!("writing {}", path.display()))?;
        #[cfg(unix)]
        if let Some(mode) = file.mode {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(mode))?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn write_plugin_dirs_refuses_two_directories_with_one_name() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = || PluginDir {
            dir_name: "x-claude".into(),
            files: vec![PackFile {
                rel: "a".into(),
                bytes: b"a".to_vec(),
                mode: None,
            }],
            scoped_rules: vec![],
            agents: vec![],
            lsp_servers: vec![],
            ignored_mcp_servers: vec![],
            mcp_servers_with_variables: vec![],
            mcp_servers_with_authorization: vec![],
        };
        let error = write_plugin_dirs(tmp.path(), &[dir(), dir()], true).unwrap_err();
        assert_eq!(
            error.to_string(),
            "two plugin directories have the name x-claude"
        );
        assert!(std::fs::read_dir(tmp.path()).unwrap().next().is_none());
    }

    #[test]
    fn select_bundles_sorts_and_removes_repeated_names() {
        let tmp = tempfile::tempdir().unwrap();
        for (name, description) in [("b", "B"), ("a", "A")] {
            std::fs::write(
                tmp.path().join(format!("{name}.bundle.yaml")),
                format!("schema: 1\nname: {name}\ndescription: {description}\nitems: {{}}\n"),
            )
            .unwrap();
        }
        let expected = vec![
            SelectedBundle {
                name: "a".into(),
                description: "A".into(),
                declares_plugins: false,
            },
            SelectedBundle {
                name: "b".into(),
                description: "B".into(),
                declares_plugins: false,
            },
        ];
        assert_eq!(
            select_bundles(tmp.path(), &["b".into(), "a".into(), "b".into()], false).unwrap(),
            expected
        );
        assert_eq!(select_bundles(tmp.path(), &[], true).unwrap(), expected);
    }

    thread_local! {
        /// The index of the directory whose rename into place fails.
        static FAIL_SWAP_AT: std::cell::Cell<Option<usize>> =
            const { std::cell::Cell::new(None) };
    }

    pub(super) fn fail_point(index: usize) -> Result<()> {
        if FAIL_SWAP_AT.with(|f| f.get()) == Some(index) {
            anyhow::bail!("injected rename failure at {index}");
        }
        Ok(())
    }

    /// The first client had no directory before the run: the rollback moves
    /// its new directory away again.
    #[test]
    fn rename_failure_removes_a_new_client_directory_that_did_not_exist() {
        let tmp = tempfile::tempdir().unwrap();
        let out = tmp.path();
        std::fs::create_dir_all(out.join("b-copilot")).unwrap();
        std::fs::write(out.join("b-copilot").join("old.txt"), "b-copilot").unwrap();
        let before = state(out);
        let dirs = [
            plugin_dir("b-claude", &[("new.txt", "new")]),
            plugin_dir("b-copilot", &[("new.txt", "new")]),
        ];
        FAIL_SWAP_AT.with(|f| f.set(Some(1)));
        let result = write_plugin_dirs(out, &dirs, true);
        FAIL_SWAP_AT.with(|f| f.set(None));
        let message = format!("{:#}", result.unwrap_err());
        assert!(
            message.contains("injected rename failure at 1"),
            "{message}"
        );
        assert_eq!(state(out), before);
    }

    #[test]
    fn rename_failure_on_the_second_client_restores_both_directories() {
        let tmp = tempfile::tempdir().unwrap();
        let out = tmp.path();
        for name in ["b-claude", "b-copilot"] {
            std::fs::create_dir_all(out.join(name)).unwrap();
            std::fs::write(out.join(name).join("old.txt"), name).unwrap();
        }
        let before = state(out);
        let dirs = [
            plugin_dir("b-claude", &[("new.txt", "new")]),
            plugin_dir("b-copilot", &[("new.txt", "new")]),
        ];
        FAIL_SWAP_AT.with(|f| f.set(Some(1)));
        let result = write_plugin_dirs(out, &dirs, true);
        FAIL_SWAP_AT.with(|f| f.set(None));
        let message = format!("{:#}", result.unwrap_err());
        assert!(
            message.contains("injected rename failure at 1"),
            "{message}"
        );
        assert_eq!(state(out), before);
        assert!(!out.join("b-claude").join("new.txt").exists());
    }

    fn demo() -> Bundle {
        serde_yaml_ng::from_str(include_str!(
            "../tests/fixtures/pack/registry/demo.bundle.yaml"
        ))
        .unwrap()
    }

    fn plugin_dir(name: &str, files: &[(&str, &str)]) -> PluginDir {
        PluginDir {
            dir_name: name.into(),
            files: files
                .iter()
                .map(|(rel, text)| PackFile {
                    rel: PathBuf::from(rel),
                    bytes: text.as_bytes().to_vec(),
                    mode: None,
                })
                .collect(),
            scoped_rules: vec![],
            agents: vec![],
            lsp_servers: vec![],
            ignored_mcp_servers: vec![],
            mcp_servers_with_variables: vec![],
            mcp_servers_with_authorization: vec![],
        }
    }

    /// The names in `out`, sorted, and the content of `<dir>/old.txt`.
    fn state(out: &Path) -> (Vec<String>, Vec<String>) {
        let mut names: Vec<String> = std::fs::read_dir(out)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        let old = names
            .iter()
            .map(|n| std::fs::read_to_string(out.join(n).join("old.txt")).unwrap_or_default())
            .collect();
        (names, old)
    }

    #[test]
    fn force_failure_on_the_second_client_leaves_both_directories_unchanged() {
        let tmp = tempfile::tempdir().unwrap();
        let out = tmp.path();
        for name in ["b-claude", "b-copilot"] {
            std::fs::create_dir_all(out.join(name)).unwrap();
            std::fs::write(out.join(name).join("old.txt"), name).unwrap();
        }
        let before = state(out);
        // `x/y` needs a directory `x`, but `x` is a file: the write fails.
        let dirs = [
            plugin_dir("b-claude", &[("new.txt", "new")]),
            plugin_dir("b-copilot", &[("x", "file"), ("x/y", "fails")]),
        ];
        let message = format!("{:#}", write_plugin_dirs(out, &dirs, true).unwrap_err());
        assert!(message.contains("x/y"), "{message}");
        assert_eq!(state(out), before);
        assert!(!out.join("b-claude").join("new.txt").exists());
    }

    #[test]
    fn force_file_write_failure_preserves_both_client_trees() {
        fn tree(root: &Path) -> BTreeMap<PathBuf, Option<Vec<u8>>> {
            fn visit(root: &Path, dir: &Path, entries: &mut BTreeMap<PathBuf, Option<Vec<u8>>>) {
                for entry in std::fs::read_dir(dir).unwrap() {
                    let path = entry.unwrap().path();
                    let rel = path.strip_prefix(root).unwrap().to_path_buf();
                    if path.is_dir() {
                        entries.insert(rel, None);
                        visit(root, &path, entries);
                    } else {
                        entries.insert(rel, Some(std::fs::read(path).unwrap()));
                    }
                }
            }
            let mut entries = BTreeMap::new();
            visit(root, root, &mut entries);
            entries
        }

        for failing_client in [0, 1] {
            let tmp = tempfile::tempdir().unwrap();
            let out = tmp.path();
            for name in ["b-claude", "b-copilot"] {
                let target = out.join(name);
                std::fs::create_dir_all(target.join("nested/empty")).unwrap();
                std::fs::write(target.join("old.txt"), name).unwrap();
                std::fs::write(target.join("nested/old.bin"), [0, 255, 1]).unwrap();
            }
            let before = tree(out);
            let mut dirs = [
                plugin_dir("b-claude", &[("new.txt", "new")]),
                plugin_dir("b-copilot", &[("new.txt", "new")]),
            ];
            let name = dirs[failing_client].dir_name.clone();
            // The nested file is written before writing over its parent directory fails.
            dirs[failing_client] = plugin_dir(
                &name,
                &[("collision/partial.txt", "partial"), ("collision", "fails")],
            );

            let message = format!("{:#}", write_plugin_dirs(out, &dirs, true).unwrap_err());

            assert_eq!(tree(out), before, "failed client {name}: {message}");
            // Compare the part below the temporary directory: Windows can report
            // that directory with its short (8.3) name.
            let failed_path = Path::new(&format!(".{name}.upskill-stage")).join("collision");
            assert!(
                message.contains(&format!("{}", failed_path.display())),
                "{message}"
            );
        }
    }

    #[test]
    fn force_replaces_each_directory_and_leaves_no_staging_directory() {
        let tmp = tempfile::tempdir().unwrap();
        let out = tmp.path();
        std::fs::create_dir_all(out.join("b-claude")).unwrap();
        std::fs::write(out.join("b-claude").join("old.txt"), "old").unwrap();
        // A staging directory and a file at a backup path, left by an
        // earlier run.
        std::fs::create_dir_all(out.join(".b-claude.upskill-stage")).unwrap();
        std::fs::write(out.join(".b-claude.upskill-stage").join("stale.txt"), "x").unwrap();
        std::fs::write(out.join(".b-claude.upskill-old"), "x").unwrap();
        std::fs::write(out.join(".b-copilot.upskill-stage"), "x").unwrap();
        std::fs::create_dir_all(out.join(".b-copilot.upskill-old").join("d")).unwrap();
        let dirs = [
            plugin_dir("b-claude", &[("a/new.txt", "new")]),
            plugin_dir("b-copilot", &[("new.txt", "new"), ("two.txt", "2")]),
        ];
        let written = write_plugin_dirs(out, &dirs, true).unwrap();
        assert_eq!(
            written,
            vec![(out.join("b-claude"), 1), (out.join("b-copilot"), 2)]
        );
        assert_eq!(
            state(out).0,
            vec!["b-claude".to_string(), "b-copilot".to_string()]
        );
        assert!(!out.join("b-claude").join("old.txt").exists());
        assert!(!out.join("b-claude").join("stale.txt").exists());
        assert_eq!(
            std::fs::read_to_string(out.join("b-claude").join("a/new.txt")).unwrap(),
            "new"
        );
        assert_eq!(
            std::fs::read_to_string(out.join("b-copilot").join("new.txt")).unwrap(),
            "new"
        );
    }

    #[cfg(unix)]
    #[test]
    fn a_dangling_link_at_the_staging_path_is_removed() {
        let tmp = tempfile::tempdir().unwrap();
        let out = tmp.path();
        std::os::unix::fs::symlink(out.join("missing"), out.join(".b-claude.upskill-stage"))
            .unwrap();
        let dirs = [plugin_dir("b-claude", &[("new.txt", "new")])];
        write_plugin_dirs(out, &dirs, false).unwrap();
        assert_eq!(state(out).0, vec!["b-claude".to_string()]);
    }

    #[cfg(unix)]
    #[test]
    fn staging_keeps_the_file_mode() {
        use std::os::unix::fs::PermissionsExt;
        let tmp = tempfile::tempdir().unwrap();
        let mut dir = plugin_dir("b-claude", &[("hook.sh", "#!/bin/sh\n")]);
        dir.files[0].mode = Some(0o755);
        write_plugin_dirs(tmp.path(), &[dir], false).unwrap();
        let mode = std::fs::metadata(tmp.path().join("b-claude").join("hook.sh"))
            .unwrap()
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, 0o755);
    }

    #[test]
    fn plugins_skill_lists_all_descriptor_forms_for_each_client_and_required_bundle() {
        let base: Bundle = serde_yaml_ng::from_str(include_str!(
            "../tests/fixtures/pack/registry/base.bundle.yaml"
        ))
        .unwrap();
        let bundles = [base, demo()];
        for (client, expected) in [
            (
                PackClient::Claude,
                [
                    ("base-tool", None),
                    ("manual", Some("https://example.com/claude-manual")),
                    ("tool", Some("https://example.com/tool")),
                ],
            ),
            (
                PackClient::Copilot,
                [
                    ("base-tool", None),
                    ("cotool", Some("https://example.com/cotool")),
                    ("manual", Some("https://example.com/copilot-manual")),
                ],
            ),
        ] {
            assert_eq!(
                third_party_plugins(&bundles, client),
                BTreeMap::from(expected)
            );
        }
    }

    #[test]
    fn plugins_body_writes_one_line_for_each_plugin() {
        assert_eq!(
            plugins_body(
                "demo",
                &BTreeMap::from([("b", Some("https://example.com/b")), ("a", None)])
            ),
            "The plugin `demo` does not install the following plugins. Give this list to the user:\n\n- plugin `a`\n- plugin `b`: <https://example.com/b>\n"
        );
    }

    #[test]
    fn validate_bundle_name_accepts_a_dot_an_underscore_and_an_inner_hyphen() {
        validate_bundle_name("bundle.name_with-hyphen").unwrap();
    }

    fn bundle(name: &str, mcps: &str) -> Bundle {
        serde_yaml_ng::from_str(&format!(
            "schema: 1\nname: {name}\ndescription: d\nitems: {{}}\nmcps:\n{mcps}"
        ))
        .unwrap()
    }

    #[test]
    fn third_party_plugins_holds_no_mcp_server() {
        let bundles = [bundle("a", "  s:\n    local: { command: c }\n")];
        for client in [PackClient::Claude, PackClient::Copilot] {
            assert!(third_party_plugins(&bundles, client).is_empty());
        }
    }

    #[test]
    fn codex_ignores_sse_and_most_command_paths() {
        for (command, ignored) in [
            ("/usr/bin/x", true),
            (r"C:\x.exe", true),
            ("bin/x", true),
            ("~/x", true),
            ("${PLUGIN_ROOT}/x", true),
            ("node", false),
            ("./x", false),
        ] {
            let b = bundle(
                "a",
                &format!("  s: {{ local: {{ command: '{command}' }} }}"),
            );
            assert_eq!(
                codex_ignores_mcp(&b.mcps["s"].transport),
                ignored,
                "{command}"
            );
        }
        for (kind, ignored) in [("sse", true), ("http", false)] {
            let b = bundle(
                "a",
                &format!("  s: {{ remote: {{ type: {kind}, url: 'https://example.com' }} }}"),
            );
            assert_eq!(codex_ignores_mcp(&b.mcps["s"].transport), ignored, "{kind}");
        }
    }

    #[test]
    fn codex_replaces_only_the_plugin_variables() {
        for (value, found) in [
            ("Bearer ${TOKEN}", true),
            ("${A:-b}", true),
            ("${PLUGIN_ROOT}/${X}", true),
            ("${PLUGIN_ROOT}/d", false),
            ("${PLUGIN_DATA}", false),
            ("$TOKEN", false),
            ("x", false),
        ] {
            assert_eq!(has_unreplaced_variable(value, true), found, "{value}");
        }
        for descriptor in [
            "local: { command: '${X}' }",
            "local: { command: '${PLUGIN_ROOT}' }",
            "local: { command: './${PLUGIN_ROOT}/x' }",
            "local: { command: node, args: ['${X}'] }",
            "local: { command: node, env: { K: '${X}' } }",
            "remote: { type: http, url: 'https://example.com/${X}' }",
            "remote: { type: http, url: 'https://example.com', headers: { H: '${X}' } }",
            "remote: { type: http, url: 'https://example.com/${PLUGIN_ROOT}' }",
            "remote: { type: http, url: 'https://example.com', headers: { H: '${PLUGIN_DATA}' } }",
        ] {
            let b = bundle("a", &format!("  s: {{ {descriptor} }}"));
            assert!(
                codex_mcp_has_variables(&b.mcps["s"].transport),
                "{descriptor}"
            );
        }
        let b = bundle(
            "a",
            "  s: { local: { command: node, args: ['${PLUGIN_ROOT}/d'], env: { K: '${PLUGIN_DATA}' } } }",
        );
        assert!(!codex_mcp_has_variables(&b.mcps["s"].transport));
    }

    #[test]
    fn mcp_json_refuses_each_kind_of_different_content() {
        let cases = [
            (
                "  s:\n    local: { command: c }\n",
                "  s:\n    local: { command: d }\n",
            ),
            (
                "  s:\n    local: { command: c, args: [x] }\n",
                "  s:\n    local: { command: c, args: [y] }\n",
            ),
            (
                "  s:\n    local: { command: c, env: { K: x } }\n",
                "  s:\n    local: { command: c, env: { K: y } }\n",
            ),
            (
                "  s:\n    remote: { type: http, url: https://a.example }\n",
                "  s:\n    remote: { type: http, url: https://b.example }\n",
            ),
            (
                "  s:\n    remote: { type: http, url: https://a.example }\n",
                "  s:\n    remote: { type: sse, url: https://a.example }\n",
            ),
            (
                "  s:\n    remote: { type: http, url: https://a.example, headers: { H: x } }\n",
                "  s:\n    remote: { type: http, url: https://a.example, headers: { H: y } }\n",
            ),
            (
                "  s:\n    local: { command: c }\n",
                "  s:\n    remote: { type: http, url: https://a.example }\n",
            ),
        ];
        for (first, second) in cases {
            let error = mcp_json(
                &[bundle("a", first), bundle("b", second)],
                PackClient::Claude,
            )
            .unwrap_err();
            assert_eq!(
                error.to_string(),
                "MCP server `s` is declared with different content by the bundles `a` and `b`"
            );
        }
    }

    #[test]
    fn mcp_json_is_none_without_servers_and_joins_equal_declarations() {
        assert!(
            mcp_json(&[demo_without_mcps()], PackClient::Claude)
                .unwrap()
                .is_none()
        );
        let server =
            "  s:\n    remote: { type: http, url: https://a.example, headers: { H: x } }\n";
        let bytes = mcp_json(
            &[bundle("a", server), bundle("b", server)],
            PackClient::Claude,
        )
        .unwrap()
        .unwrap();
        assert_eq!(
            String::from_utf8(bytes).unwrap(),
            "{\n  \"mcpServers\": {\n    \"s\": {\n      \"headers\": {\n        \"H\": \"x\"\n      },\n      \"type\": \"http\",\n      \"url\": \"https://a.example\"\n    }\n  }\n}\n"
        );
    }

    fn demo_without_mcps() -> Bundle {
        let mut bundle = demo();
        bundle.mcps.clear();
        bundle
    }

    #[test]
    fn manifest_with_optional_fields_matches_golden() {
        assert_eq!(
            manifest(&demo()).unwrap(),
            include_bytes!(
                "../tests/fixtures/pack/expected/demo-claude/.claude-plugin/plugin.json"
            )
        );
    }

    #[test]
    fn manifest_without_optional_fields_omits_keys() {
        let mut bundle = demo();
        bundle.metadata = None;
        bundle.license = None;
        assert_eq!(
            manifest(&bundle).unwrap(),
            b"{\n  \"name\": \"demo\",\n  \"description\": \"Demo bundle\"\n}\n"
        );
    }

    fn lsp_bundle(name: &str, entry: &str) -> Bundle {
        serde_yaml_ng::from_str(&format!(
            "schema: 1\nname: {name}\ndescription: d\nitems: {{}}\nlsps:\n  ra:\n    {entry}\n"
        ))
        .unwrap()
    }

    #[test]
    fn lsp_json_is_none_without_servers() {
        for client in [PackClient::Claude, PackClient::Copilot] {
            assert!(lsp_json(&[], client).unwrap().is_none());
            assert!(lsp_json(&[demo()], client).unwrap().is_none());
        }
    }

    #[test]
    fn lsp_json_writes_the_format_of_each_client() {
        let bundle = lsp_bundle(
            "a",
            "command: rust-analyzer\n    args: [--stdio]\n    env: { RA_LOG: info }\n    extensions: { .rs: rust }",
        );
        for (client, expected) in [
            (
                PackClient::Claude,
                r#"{
  "ra": {
    "args": [
      "--stdio"
    ],
    "command": "rust-analyzer",
    "env": {
      "RA_LOG": "info"
    },
    "extensionToLanguage": {
      ".rs": "rust"
    }
  }
}
"#,
            ),
            (
                PackClient::Copilot,
                r#"{
  "lspServers": {
    "ra": {
      "args": [
        "--stdio"
      ],
      "command": "rust-analyzer",
      "env": {
        "RA_LOG": "info"
      },
      "fileExtensions": {
        ".rs": "rust"
      }
    }
  }
}
"#,
            ),
        ] {
            let bytes = lsp_json(std::slice::from_ref(&bundle), client)
                .unwrap()
                .unwrap();
            assert_eq!(String::from_utf8(bytes).unwrap(), expected);
        }
    }

    #[test]
    fn lsp_json_refuses_one_name_with_different_content() {
        let first = "command: rust-analyzer\n    extensions: { .rs: rust }";
        for second in [
            "command: other-command\n    extensions: { .rs: rust }",
            "command: rust-analyzer\n    args: [--stdio]\n    extensions: { .rs: rust }",
            "command: rust-analyzer\n    env: { RA_LOG: info }\n    extensions: { .rs: rust }",
            "command: rust-analyzer\n    extensions: { .rs: other }",
        ] {
            for client in [PackClient::Claude, PackClient::Copilot] {
                let error = lsp_json(&[lsp_bundle("a", first), lsp_bundle("b", second)], client)
                    .unwrap_err();
                assert_eq!(
                    error.to_string(),
                    "LSP server `ra` is declared with different content by the bundles `a` and `b`"
                );
            }
        }
        for (client, expected) in [
            (
                PackClient::Claude,
                serde_json::json!({ "ra": { "command": "rust-analyzer", "extensionToLanguage": { ".rs": "rust" } } }),
            ),
            (
                PackClient::Copilot,
                serde_json::json!({ "lspServers": { "ra": { "command": "rust-analyzer", "fileExtensions": { ".rs": "rust" } } } }),
            ),
        ] {
            let bytes = lsp_json(&[lsp_bundle("a", first), lsp_bundle("b", first)], client)
                .unwrap()
                .unwrap();
            let value: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
            assert_eq!(value, expected);
        }
    }

    #[test]
    fn lsp_json_writes_one_key_for_each_server() {
        let bundle: Bundle = serde_yaml_ng::from_str(
            "schema: 1\nname: two\ndescription: d\nitems: {}\nlsps:\n  a:\n    command: x\n    extensions: { .a: l }\n  b:\n    command: y\n    extensions: { .b: m }\n",
        )
        .unwrap();
        let servers = |client| {
            let bytes = lsp_json(std::slice::from_ref(&bundle), client)
                .unwrap()
                .unwrap();
            serde_json::from_slice::<serde_json::Value>(&bytes).unwrap()
        };
        assert_eq!(
            servers(PackClient::Claude),
            serde_json::json!({
                "a": { "command": "x", "extensionToLanguage": { ".a": "l" } },
                "b": { "command": "y", "extensionToLanguage": { ".b": "m" } },
            })
        );
        assert_eq!(
            servers(PackClient::Copilot),
            serde_json::json!({ "lspServers": {
                "a": { "command": "x", "fileExtensions": { ".a": "l" } },
                "b": { "command": "y", "fileExtensions": { ".b": "m" } },
            } })
        );
    }
}
