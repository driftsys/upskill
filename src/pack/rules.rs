//! Always-on rules as hook texts of the plugin output.

use anyhow::{Context, Result, bail};
use serde_yaml_ng::Value;

use super::hooks::context_bytes;
use super::{PackClient, PackFile};
use crate::model::HookEvent;
use crate::parse::frontmatter;
use crate::pipeline::{BundleRule, ItemResource, sha256_hex};

/// The events that deliver the text of a rule.
pub(super) const RULE_EVENTS: [HookEvent; 2] = [HookEvent::SessionStart, HookEvent::SubagentStart];

/// `rule.sh` replaces this token with the absolute path of the directory
/// `rules` of the plugin. The rendered links of a rule start there.
const RULE_DIR_TOKEN: &str = "@UPSKILL_RULE_DIR@";
const MAX_OUTPUT_BYTES: usize = 10_000;
/// Bytes counted for the path that replaces the token.
const RULE_DIR_BYTES: usize = 256;

pub(super) struct PackRule {
    pub name: String,
    /// Text with the note about the resources when the rule has resources.
    pub text: String,
    /// First 16 hexadecimal characters of the SHA-256 of `text`.
    pub hash: String,
    pub resources: Vec<ItemResource>,
}

pub(super) struct PackRules {
    pub rendered: Vec<PackRule>,
    /// Names of the rules with a path scope, sorted.
    pub scoped: Vec<String>,
}

/// Separate the always-on rules from the rules with a path scope, and check
/// each always-on rule. `rules` is sorted by name. A rule without text is in
/// neither list.
pub(super) fn read_pack_rules(rules: &[BundleRule], client: PackClient) -> Result<PackRules> {
    let mut rendered = Vec::new();
    let mut scoped = Vec::new();
    for rule in rules {
        let (fields, body) = frontmatter::parse::<Value>(&rule.rendered)
            .with_context(|| format!("rule `{}`", rule.name))?;
        let body = body.trim();
        if body.is_empty() {
            continue;
        }
        if has_path_scope(&fields, client) {
            scoped.push(rule.name.clone());
            continue;
        }
        check_rule_name(&rule.name)?;
        if body.contains(RULE_DIR_TOKEN) {
            bail!(
                "rule `{}` holds the text {RULE_DIR_TOKEN}, which `pack` reserves for the directory `rules` of the plugin",
                rule.name
            );
        }
        let text = if rule.resources.is_empty() {
            body.to_string()
        } else {
            format!("{body}\n\n{}", resource_note(&rule.name))
        };
        let mut hash = sha256_hex(text.as_bytes());
        hash.truncate(16);
        let rule = PackRule {
            name: rule.name.clone(),
            text,
            hash,
            resources: rule.resources.clone(),
        };
        check_output_size(&rule, client)?;
        rendered.push(rule);
    }
    Ok(PackRules { rendered, scoped })
}

fn resource_note(name: &str) -> String {
    format!(
        "Relative links in this rule start at the directory {RULE_DIR_TOKEN}. The resource files of this rule are in its subdirectory `{name}`."
    )
}

fn has_path_scope(fields: &Value, client: PackClient) -> bool {
    match client {
        PackClient::Claude | PackClient::Codex => fields.get("paths").is_some(),
        PackClient::Copilot => fields
            .get("applyTo")
            .is_some_and(|value| value.as_str() != Some("**")),
    }
}

/// The name is an unquoted word of the hook command and a part of a file name.
fn check_rule_name(name: &str) -> Result<()> {
    if name.is_empty()
        || name.starts_with('-')
        || !name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_".contains(&b))
    {
        bail!(
            "rule `{name}` cannot be packed: the name must contain only ASCII letters, digits, - and _, and must not start with a hyphen"
        );
    }
    Ok(())
}

fn check_output_size(rule: &PackRule, client: PackClient) -> Result<()> {
    let mut size = 0;
    for event in RULE_EVENTS {
        size = size.max(context_bytes(event, &rule.text, client)?.len());
    }
    if !rule.resources.is_empty() {
        size += RULE_DIR_BYTES;
    }
    if size > MAX_OUTPUT_BYTES {
        bail!(
            "rule `{}` gives a hook output of {size} bytes; the limit is {MAX_OUTPUT_BYTES} bytes: shorten the rule or divide it into several rules",
            rule.name
        );
    }
    Ok(())
}

/// `hooks/rule.sh`, the two text files of each rule, and the resources.
pub(super) fn rule_files(rules: &[PackRule], client: PackClient) -> Result<Vec<PackFile>> {
    if rules.is_empty() {
        return Ok(Vec::new());
    }
    let mut files = vec![PackFile {
        rel: "hooks/rule.sh".into(),
        bytes: include_str!("rule.sh").into(),
        mode: Some(0o755),
    }];
    for rule in rules {
        for event in RULE_EVENTS {
            files.push(PackFile {
                rel: format!("rules/{}.{}.json", rule.name, event.name()).into(),
                bytes: context_bytes(event, &rule.text, client)?,
                mode: None,
            });
        }
        let dir = std::path::Path::new("rules").join(&rule.name);
        files.extend(rule.resources.iter().map(|resource| PackFile {
            rel: dir.join(&resource.rel),
            bytes: resource.bytes.clone(),
            mode: resource.mode,
        }));
    }
    Ok(files)
}

#[cfg(test)]
mod tests {
    use super::*;

    const CLIENTS: [PackClient; 2] = [PackClient::Claude, PackClient::Copilot];

    fn rule(fields: &str, body: &str) -> BundleRule {
        BundleRule {
            name: "r".into(),
            rendered: format!("---\nname: r\n{fields}---\n\n{body}\n"),
            resources: Vec::new(),
        }
    }

    fn read(rule: BundleRule, client: PackClient) -> Result<PackRules> {
        read_pack_rules(&[rule], client)
    }

    #[test]
    fn a_rule_is_scoped_by_paths_for_claude_and_by_apply_to_for_copilot() {
        for (fields, claude, copilot) in [
            ("", false, false),
            ("applyTo: \"**\"\n", false, false),
            ("applyTo: src/**\n", false, true),
            ("paths: [src/**]\n", true, false),
        ] {
            for (client, scoped) in CLIENTS.into_iter().zip([claude, copilot]) {
                let rules = read(rule(fields, "Text."), client).unwrap();
                assert_eq!(rules.scoped.len(), usize::from(scoped), "{fields}");
                assert_eq!(rules.rendered.len(), usize::from(!scoped), "{fields}");
            }
        }
    }

    #[test]
    fn a_codex_rule_is_scoped_by_paths() {
        for (fields, scoped) in [
            ("", false),
            ("applyTo: src/**\n", false),
            ("paths: [src/**]\n", true),
        ] {
            let rules = read(rule(fields, "Text."), PackClient::Codex).unwrap();
            assert_eq!(rules.scoped.len(), usize::from(scoped), "{fields}");
            assert_eq!(rules.rendered.len(), usize::from(!scoped), "{fields}");
        }
    }

    #[test]
    fn a_rule_without_text_is_neither_rendered_nor_scoped() {
        for fields in ["", "paths: [src/**]\napplyTo: src/**\n"] {
            for client in CLIENTS {
                let rules = read(rule(fields, " \n"), client).unwrap();
                assert!(rules.rendered.is_empty());
                assert!(rules.scoped.is_empty());
            }
        }
    }

    #[test]
    fn the_hash_changes_with_the_text() {
        let hash = |body| {
            read(rule("", body), PackClient::Claude)
                .unwrap()
                .rendered
                .remove(0)
                .hash
        };
        // The first 16 characters of the SHA-256 of `abc`.
        assert_eq!(hash("abc"), "ba7816bf8f01cfea");
        assert_ne!(hash("abc"), hash("abd"));
    }

    #[test]
    fn the_size_check_adds_256_bytes_for_a_rule_with_resources() {
        for client in CLIENTS {
            let empty = context_bytes(HookEvent::SubagentStart, "", client)
                .unwrap()
                .len();
            // With the note, the file has 9,745 bytes; 256 more is 10,001.
            let suffix = format!("\n\n{}", resource_note("r"));
            // Each line break is two bytes in JSON.
            let added = suffix.len() + 2;
            let body = "x".repeat(9_745 - empty - added);
            assert!(read(rule("", &format!("{body}{}", "x".repeat(added))), client).is_ok());

            let with_resource = |body: &str| {
                let mut rule = rule("", body);
                rule.resources.push(ItemResource {
                    rel: "check.sh".into(),
                    bytes: Vec::new(),
                    mode: None,
                });
                read(rule, client)
            };
            let error = with_resource(&body).err().unwrap().to_string();
            assert!(
                error.starts_with("rule `r` gives a hook output of 10001 bytes"),
                "{error}"
            );
            assert!(with_resource(&body[1..]).is_ok());
        }
    }

    #[test]
    fn a_rule_name_with_a_leading_hyphen_is_refused_only_when_it_is_rendered() {
        let named = |fields| {
            let mut rule = rule(fields, "Text.");
            rule.name = "-r".into();
            read(rule, PackClient::Claude)
        };
        assert!(named("").is_err());
        assert_eq!(named("paths: [src/**]\n").unwrap().scoped, ["-r"]);
    }
}
