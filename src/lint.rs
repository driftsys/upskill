//! `upskill lint` — validate SSOT files against the format spec.
//!
//! Per [ADR-0004](../../docs/adr/0004-cli-surface.md), `lint` is an
//! author command: it runs in source-registry trees only and refuses to
//! run inside a consumer project (detected by `.upskill-lock.json` at
//! the lint root). Each rule has a stable ID so a future
//! `--strict-rule` could opt into individual rules; today `--strict`
//! is global (warnings → errors).
//!
//! Rule set (initial — see format-spec for the canonical statements):
//!
//! | ID                | Severity | Source             |
//! | ----------------- | -------- | ------------------ |
//! | `frontmatter`     | error    | §3                 |
//! | `name-matches-dir`| error    | §2.1               |
//! | `body-h1`         | warning  | §5.1               |
//! | `fence-lang`      | warning  | §5.2               |
//! | `body-format`     | warning  | §3.8 (dprint canonical body) |
//! | `directive`       | error    | §6.3 (any imbalance, unknown client, nesting) |
//! | `command-with-skill` | error | §2.1 |
//! | `hook-event`      | error    | §3.10              |
//! | `hook-text`       | error    | §3.10              |
//! | `hook-heading`    | error    | §3.10              |
//! | `hook-run`        | error    | §3.10              |
//! | `hook-name`       | error    | §3.10              |
//! | `name-collision`  | error    | cross-file (bundle vs item name; command and hook items excluded) |
//! | `bundle-item`     | error    | §3.7, cross-file (bundle item name that resolves to no item) |
//!
//! Discovery: a path argument is either a file (lint that file) or a
//! directory. The directory walk checks entry files directly in the root, in
//! `<root>/<name>/`, and in `<root>/<category>/<name>/`.
//! It also checks bundle files through the shared bundle walk. With no paths,
//! the current directory is used.

use anyhow::{Context, Result, anyhow};
use std::fs;
use std::path::{Path, PathBuf};

use crate::generate::Client;
use crate::generate::directives;
use crate::model::{Agent, Command, ENTRY_FILES, EntryKind, Hook, Rule, Skill};
use crate::parse::frontmatter;
use crate::pipeline::{ItemKind, normalize_lexically};

/// Severity of a [`Finding`]. `--strict` promotes every `Warning` to
/// `Error` at the report level.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Severity {
    Warning,
    Error,
}

impl Severity {
    pub fn label(self) -> &'static str {
        match self {
            Severity::Warning => "warning",
            Severity::Error => "error",
        }
    }
}

/// One issue found in one file.
#[derive(Debug, Clone)]
pub struct Finding {
    pub rule_id: &'static str,
    pub severity: Severity,
    pub path: PathBuf,
    /// Line number when known (1-indexed). `None` for whole-file
    /// findings.
    pub line: Option<usize>,
    pub message: String,
}

/// Lint result for one or more files.
#[derive(Debug, Default, Clone)]
pub struct LintReport {
    pub findings: Vec<Finding>,
    pub files_checked: usize,
}

impl LintReport {
    /// True when the report contains an error finding (taking the
    /// strict promotion the lint runner already applied into account —
    /// the runner mutates findings in place when `strict`).
    pub fn has_errors(&self) -> bool {
        self.findings.iter().any(|f| f.severity == Severity::Error)
    }
}

/// Run lint over the given paths. With an empty `paths` slice, lints
/// the current working directory.
///
/// In strict mode, every warning finding is promoted to error before
/// the report is returned, so callers only have to check
/// [`LintReport::has_errors`].
pub fn lint(paths: &[PathBuf], strict: bool) -> Result<LintReport> {
    let owned_cwd: Vec<PathBuf>;
    let roots: &[PathBuf] = if paths.is_empty() {
        owned_cwd = vec![std::env::current_dir().context("get current directory")?];
        &owned_cwd
    } else {
        paths
    };

    for root in roots {
        if is_consumer_project(root) {
            return Err(anyhow!(
                "{}: refusing to lint — `.upskill-lock.json` indicates this is a consumer project, \
                 not a source registry. Run `upskill lint` inside the SSOT tree instead.",
                root.display()
            ));
        }
    }

    let mut report = LintReport::default();
    for root in roots {
        for file in discover(root)? {
            report.files_checked += 1;
            check_file(&file, &mut report.findings)?;
        }
    }

    // Cross-file checks: bundle-item name collisions and bundle items that
    // resolve to no item.
    for root in roots {
        if root.is_dir() {
            check_bundle_item_name_collisions(root, &mut report.findings)?;
        }
        check_bundle_items_resolve(root, &mut report.findings)?;
    }

    if strict {
        for finding in &mut report.findings {
            if finding.severity == Severity::Warning {
                finding.severity = Severity::Error;
            }
        }
    }

    Ok(report)
}

/// True when `root/.upskill-lock.json` (or `root` itself, if it is a
/// file in such a directory) exists. Used by author commands (`lint`,
/// `fmt`, `registry build`) to refuse running inside consumer projects.
pub(crate) fn is_consumer_project(root: &Path) -> bool {
    let dir = if root.is_dir() {
        root.to_path_buf()
    } else if let Some(parent) = root.parent() {
        parent.to_path_buf()
    } else {
        return false;
    };
    dir.join(crate::lockfile::LOCKFILE_NAME).is_file()
}

/// Inputs to [`check_file`] — the kind drives both the dir-name
/// validator and the frontmatter parser to use. Shared with `crate::fmt`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum FileKind {
    /// An item entry file (`RULE.md`, `SKILL.md`, ...).
    Entry(EntryKind),
    /// A `*.bundle.yaml` file.
    Bundle,
}

impl FileKind {
    /// The kind of the entry file or bundle file named `name`, or `None`
    /// when `name` is neither.
    pub(crate) fn from_filename(name: &str) -> Option<Self> {
        match EntryKind::from_file_name(name) {
            Some(kind) => Some(Self::Entry(kind)),
            None if name.ends_with(crate::parse::bundle::BUNDLE_SUFFIX) => Some(Self::Bundle),
            None => None,
        }
    }

    /// [`FileKind::from_filename`] of the file name of `path`; `None` when
    /// `path` has no file name or the name is not UTF-8.
    pub(crate) fn from_path(path: &Path) -> Option<Self> {
        path.file_name()
            .and_then(|n| n.to_str())
            .and_then(Self::from_filename)
    }
}

/// Walk `root` (file or directory) and return every entrypoint file
/// the lint should inspect. SSOT items are detected by the
/// `<root>/<name>/<KIND>.md` and `<root>/<category>/<name>/<KIND>.md`
/// layouts (see [`item_dirs`]); bundles by the `*.bundle.yaml` suffix at any
/// depth, with the walk of `parse::bundle::bundle_files`. Shared with
/// `crate::fmt`.
///
/// When `root` is itself an item directory (directly contains
/// `RULE.md`/`SKILL.md`/`AGENT.md`/`COMMAND.md`/`HOOK.md`), those files are
/// collected directly — fixing the silent false-pass described in issue #159.
pub(crate) fn discover(root: &Path) -> Result<Vec<PathBuf>> {
    let mut out = Vec::new();
    if root.is_file() {
        if FileKind::from_path(root).is_some() {
            out.push(root.to_path_buf());
        }
        return Ok(out);
    }

    if !root.is_dir() {
        return Err(anyhow!(
            "{}: not a file or directory — nothing to lint",
            root.display()
        ));
    }

    // Check if `root` itself is an item directory (contains entrypoint
    // files directly). This handles `upskill lint skills/my-rule/`.
    discover_self_entrypoints(root, &mut out);

    // If root is an item directory we already collected its entrypoints
    // above; still walk subdirectories so a mixed layout works (e.g. a
    // registry root that also happens to contain a bundle).
    discover_items(root, &mut out)?;
    out.extend(crate::parse::bundle::bundle_files(root)?);
    Ok(out)
}

/// Collect entrypoint files (`RULE.md`, `SKILL.md`, `AGENT.md`,
/// `COMMAND.md`, `HOOK.md`) that exist directly inside `dir`. This also handles
/// an item directory passed as the root.
fn discover_self_entrypoints(dir: &Path, out: &mut Vec<PathBuf>) {
    for entrypoint in ENTRY_FILES {
        let path = dir.join(entrypoint);
        if path.is_file() {
            out.push(path);
        }
    }
}

/// The item directories below `root`: `<root>/<item>/` and
/// `<root>/<category>/<item>/`, hidden directories included. This is the walk
/// that `pack` uses to find items (`pipeline::iter_item_dirs`), so `lint`
/// checks the items that `pack` would find (issue #663).
fn item_dirs(root: &Path) -> Result<Vec<(String, PathBuf)>> {
    crate::pipeline::iter_item_dirs(root)
}

/// Collect every `RULE.md`, `SKILL.md`, `AGENT.md`, `COMMAND.md`, and
/// `HOOK.md` of the directories of [`item_dirs`]. A single item directory
/// may contribute more than one entrypoint when it holds multiple co-located
/// kinds.
fn discover_items(root: &Path, out: &mut Vec<PathBuf>) -> Result<()> {
    for (_, dir) in item_dirs(root)? {
        discover_self_entrypoints(&dir, out);
    }
    Ok(())
}

/// Run every applicable rule against `file` and append findings to
/// `out`.
fn check_file(file: &Path, out: &mut Vec<Finding>) -> Result<()> {
    let raw = fs::read_to_string(file).with_context(|| format!("read {}", file.display()))?;
    let kind = FileKind::from_path(file)
        .ok_or_else(|| anyhow!("{}: unknown entrypoint filename", file.display()))?;

    if kind == FileKind::Entry(EntryKind::Command) && file.with_file_name("SKILL.md").is_file() {
        let dir = item_dir_name(file).unwrap_or_default();
        out.push(Finding {
            rule_id: "command-with-skill",
            severity: Severity::Error,
            path: file.to_path_buf(),
            line: None,
            message: format!(
                "a COMMAND.md and a SKILL.md cannot share the directory `{dir}`: both take its name"
            ),
        });
    }

    let body = match parse_kind(&raw, kind) {
        Ok((parsed_name, body)) => {
            check_name_matches_dir(file, parsed_name.as_deref(), kind, out);
            body
        }
        Err(err) => {
            out.push(Finding {
                rule_id: "frontmatter",
                severity: Severity::Error,
                path: file.to_path_buf(),
                line: None,
                message: format!("{:#}", err),
            });
            // Without a parse, skip body-only rules — they would just
            // double-report on the same file.
            return Ok(());
        }
    };

    if let FileKind::Entry(EntryKind::Hook) = kind {
        let (hook, _) = frontmatter::parse::<Hook>(&raw)?;
        let absolute =
            fs::canonicalize(file).with_context(|| format!("resolve {}", file.display()))?;
        let dir = absolute
            .parent()
            .context("hook entrypoint has no parent directory")?;
        for problem in crate::parse::hook::check_hook(&hook, body, dir) {
            out.push(Finding {
                rule_id: problem.rule_id,
                severity: Severity::Error,
                path: file.to_path_buf(),
                line: problem.line,
                message: problem.message,
            });
        }
    }

    check_body_h1(file, body, out);
    check_fence_lang(file, body, out);
    check_directives(file, body, out);
    // Bodyless entrypoints (bundles) have nothing to format. A non-empty
    // body implies `parse_kind` already split the frontmatter, so `split`
    // returns `Some` here — if it ever did not, skip rather than fabricate
    // an empty frontmatter (which would change the dprint prefix).
    let item_frontmatter = if body.is_empty() {
        None
    } else {
        frontmatter::split(&raw).map(|(fm, _)| fm)
    };
    if let Some(frontmatter) = item_frontmatter {
        check_body_format(file, frontmatter, body, out);
    }
    Ok(())
}

/// Parse the entrypoint for the kind, returning `(name, body)`. Items
/// are frontmatter+body; bundles are pure YAML with no body (§2.2,
/// ADR-0007), so the bundle arm returns an empty body so the
/// body-rules become no-ops.
fn parse_kind(raw: &str, kind: FileKind) -> Result<(Option<String>, &str)> {
    match kind {
        FileKind::Entry(EntryKind::Skill) => {
            let (item, body) = frontmatter::parse::<Skill>(raw)?;
            Ok((item.name, body))
        }
        FileKind::Entry(EntryKind::Rule) => {
            let (item, body) = frontmatter::parse::<Rule>(raw)?;
            Ok((item.name, body))
        }
        FileKind::Entry(EntryKind::Agent) => {
            let (item, body) = frontmatter::parse::<Agent>(raw)?;
            Ok((item.name, body))
        }
        FileKind::Entry(EntryKind::Command) => {
            let (item, body) = frontmatter::parse::<Command>(raw)?;
            Ok((Some(item.name), body))
        }
        FileKind::Entry(EntryKind::Hook) => {
            let (item, body) = frontmatter::parse::<Hook>(raw)?;
            Ok((item.name, body))
        }
        FileKind::Bundle => {
            let bundle: crate::model::Bundle = serde_yaml_ng::from_str(raw)?;
            bundle
                .validate_mcps()
                .map_err(|e| anyhow::anyhow!("{}", e))?;
            bundle
                .validate_lsps()
                .map_err(|e| anyhow::anyhow!("{}", e))?;
            Ok((Some(bundle.name), ""))
        }
    }
}

/// Name of the directory that holds an entrypoint file. The path is made
/// absolute and then normalized lexically (`.` removed, `..` resolved against
/// the previous component), because the parent of a bare relative path such
/// as `COMMAND.md` or `..` has no usable file name. Neither step reads the
/// disk or follows symbolic links, so a symlinked item directory is compared
/// by the name it has in the path as written.
fn item_dir_name(file: &Path) -> Option<String> {
    let abs = std::path::absolute(file).unwrap_or_else(|_| file.to_path_buf());
    let abs = normalize_lexically(&abs);
    abs.parent()?.file_name()?.to_str().map(str::to_owned)
}

/// Identity-name validation (§2.1, ADR-0006).
///
/// - Bundle: when `name` is present, the filename stem MUST equal it.
/// - Skill: the Agent Skills standard mandates `name == dir`. When a
///   `name` is present it MUST equal the directory; when absent the
///   directory name is used and there is nothing to check.
/// - Command: `name` is required and MUST equal the directory name.
/// - Rule / Agent / Hook: identity is layout-independent — the frontmatter
///   `name` may diverge from the folder, so no check is performed.
fn check_name_matches_dir(file: &Path, name: Option<&str>, kind: FileKind, out: &mut Vec<Finding>) {
    match kind {
        FileKind::Bundle => {
            let Some(name) = name else {
                return;
            };
            let Some(stem) = file
                .file_name()
                .and_then(|n| n.to_str())
                .and_then(|n| n.strip_suffix(crate::parse::bundle::BUNDLE_SUFFIX))
            else {
                return;
            };
            if stem != name {
                out.push(Finding {
                    rule_id: "name-matches-dir",
                    severity: Severity::Error,
                    path: file.to_path_buf(),
                    line: None,
                    message: format!(
                        "frontmatter `name: {name}` does not match filename stem `{stem}`"
                    ),
                });
            }
        }
        FileKind::Entry(EntryKind::Skill | EntryKind::Command) => {
            let Some(name) = name else {
                return;
            };
            let Some(dir) = item_dir_name(file) else {
                return;
            };
            if dir != name {
                out.push(Finding {
                    rule_id: "name-matches-dir",
                    severity: Severity::Error,
                    path: file.to_path_buf(),
                    line: None,
                    message: match kind {
                        FileKind::Entry(EntryKind::Command) => format!(
                            "command `name: {name}` must equal directory `{dir}`"
                        ),
                        _ => format!(
                            "skill `name: {name}` must equal directory `{dir}` (Agent Skills standard)"
                        ),
                    },
                });
            }
        }
        FileKind::Entry(EntryKind::Rule | EntryKind::Agent | EntryKind::Hook) => {}
    }
}

/// Flag any line that starts with `# ` (an H1) outside of fenced code
/// blocks. Per format-spec §5.1, generated output prepends an H1 from
/// the item name; an H1 in the body would produce two H1s.
fn check_body_h1(file: &Path, body: &str, out: &mut Vec<Finding>) {
    let mut in_fence = false;
    for (i, line) in body.split_inclusive('\n').enumerate() {
        let stripped = line.trim_end_matches(['\r', '\n']);
        if stripped.starts_with("```") {
            in_fence = !in_fence;
            continue;
        }
        if in_fence {
            continue;
        }
        if stripped.starts_with("# ") || stripped == "#" {
            out.push(Finding {
                rule_id: "body-h1",
                severity: Severity::Warning,
                path: file.to_path_buf(),
                line: Some(i + 1),
                message: "body MUST NOT contain H1 — generators derive it from `name`".into(),
            });
        }
    }
}

/// Flag fenced code blocks whose opening fence has no language hint.
/// Per format-spec §5.2, every fence MUST have a language tag (use
/// `text` when no language fits).
fn check_fence_lang(file: &Path, body: &str, out: &mut Vec<Finding>) {
    let mut in_fence = false;
    for (i, line) in body.split_inclusive('\n').enumerate() {
        let stripped = line.trim_end_matches(['\r', '\n']);
        let trimmed = stripped.trim_start();
        if !trimmed.starts_with("```") {
            continue;
        }
        if in_fence {
            in_fence = false;
            continue;
        }
        in_fence = true;
        let after_fence = trimmed.trim_start_matches('`').trim();
        if after_fence.is_empty() {
            out.push(Finding {
                rule_id: "fence-lang",
                severity: Severity::Warning,
                path: file.to_path_buf(),
                line: Some(i + 1),
                message: "fenced code block missing language hint (use `text` if none fits)".into(),
            });
        }
    }
}

/// Run the directive parser once over the body and surface any error
/// (unbalanced, nested, unknown client identifier) as a single
/// `directive` error finding. The parser already covers all three
/// per format-spec §6.3.
fn check_directives(file: &Path, body: &str, out: &mut Vec<Finding>) {
    if let Err(err) = directives::process(body, Client::Claude) {
        out.push(Finding {
            rule_id: "directive",
            severity: Severity::Error,
            path: file.to_path_buf(),
            line: None,
            message: format!("{:#}", err),
        });
    }
}

/// Compare the body against its canonical dprint-formatted form. A
/// mismatch means the author has not run `upskill fmt`. Uses the same
/// `fmt::canonical_body` helper that `fmt` writes with, so checker and
/// fixer never disagree. The on-disk frontmatter is passed through dprint
/// as an opaque prefix, so this is independent of frontmatter key order
/// (which `lint` does not check — only `fmt` reorders).
fn check_body_format(file: &Path, frontmatter: &str, body: &str, out: &mut Vec<Finding>) {
    let Ok(canonical) = crate::fmt::canonical_body(frontmatter, body) else {
        // A dprint failure is rare and surfaced by `fmt` itself; don't
        // double-report it here.
        return;
    };
    if canonical != body {
        out.push(Finding {
            rule_id: "body-format",
            severity: Severity::Warning,
            path: file.to_path_buf(),
            line: None,
            message: "body is not formatted — run `upskill fmt`".into(),
        });
    }
}

/// Cross-file lint: detect when a bundle's `name:` collides with an item
/// name in the same registry. Items are found with [`item_dirs`]; a rule or
/// agent is named by its frontmatter `name` when present, as `add` names it.
fn check_bundle_item_name_collisions(root: &Path, out: &mut Vec<Finding>) -> Result<()> {
    // Effective item names, with the kind used in the message. The first
    // item found keeps a name.
    let mut items: std::collections::BTreeMap<String, &'static str> =
        std::collections::BTreeMap::new();
    for (folder, dir) in item_dirs(root)? {
        for (file, kind, label) in [
            ("SKILL.md", ItemKind::Skill, "skill"),
            ("RULE.md", ItemKind::Rule, "rule"),
            ("AGENT.md", ItemKind::Agent, "agent"),
        ] {
            let entry = dir.join(file);
            if entry.is_file() {
                let name = crate::pipeline::probe_effective_name(&entry, kind, &folder);
                items.entry(name).or_insert(label);
            }
        }
    }

    if items.is_empty() {
        return Ok(());
    }

    for bundle_path in crate::parse::bundle::bundle_files(root)? {
        let raw = fs::read_to_string(&bundle_path)
            .with_context(|| format!("read {}", bundle_path.display()))?;
        if let Some((name, item_kind)) =
            extract_bundle_name(&raw).and_then(|name| items.get_key_value(&name))
        {
            out.push(Finding {
                rule_id: "name-collision",
                severity: Severity::Error,
                path: bundle_path,
                line: None,
                message: format!(
                    "bundle name '{}' collides with {} '{}'",
                    name, item_kind, name
                ),
            });
        }
    }

    Ok(())
}

/// Cross-file lint: report each name in `items` of a bundle under `root`
/// (or of `root` itself, when it is a bundle file) that resolves to no item
/// directory of the bundle's registry root (issue #642). The registry root
/// is the one that `add <bundle file>` uses (`pipeline::bundle_file_root`),
/// found from the absolute path of the bundle file. A bundle that does not
/// parse is skipped; the per-file checks report it.
fn check_bundle_items_resolve(root: &Path, out: &mut Vec<Finding>) -> Result<()> {
    let bundles = if root.is_dir() {
        crate::parse::bundle::bundle_files(root)?
    } else if matches!(FileKind::from_path(root), Some(FileKind::Bundle)) {
        vec![root.to_path_buf()]
    } else {
        Vec::new()
    };
    for bundle_path in bundles {
        let raw = fs::read_to_string(&bundle_path)
            .with_context(|| format!("read {}", bundle_path.display()))?;
        let Ok(bundle) = serde_yaml_ng::from_str::<crate::model::Bundle>(&raw) else {
            continue;
        };
        let absolute = std::path::absolute(&bundle_path)
            .with_context(|| format!("resolve {}", bundle_path.display()))?;
        let registry = crate::pipeline::bundle_file_root(&absolute)?;
        for (kind, item) in crate::pipeline::unresolved_bundle_items(&registry, &bundle.items)? {
            out.push(Finding {
                rule_id: "bundle-item",
                severity: Severity::Error,
                path: bundle_path.clone(),
                line: None,
                message: format!(
                    "bundle '{}' lists {kind} '{item}', which no item directory of {} provides",
                    bundle.name,
                    registry.display()
                ),
            });
        }
    }
    Ok(())
}

/// Extract the `name:` field from a bundle YAML without full parse.
fn extract_bundle_name(raw: &str) -> Option<String> {
    let parsed: Result<crate::model::Bundle, _> = serde_yaml_ng::from_str(raw);
    parsed.ok().map(|b| b.name)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write(path: &Path, contents: &str) {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).unwrap();
        }
        fs::write(path, contents).unwrap();
    }

    fn skill(name: &str, body: &str) -> String {
        format!(
            "---\nschema: 1\nname: {name}\ndescription: a test fixture for the lint module.\n---\n{body}"
        )
    }

    #[test]
    fn collision_check_propagates_an_item_walk_error() {
        let tmp = tempfile::tempdir().unwrap();
        let file = tmp.path().join("not-a-directory");
        write(&file, "");
        let mut findings = Vec::new();
        let error = check_bundle_item_name_collisions(&file, &mut findings).unwrap_err();
        assert_eq!(error.to_string(), format!("read_dir {}", file.display()));
        assert!(findings.is_empty());
    }

    #[test]
    fn lint_clean_skill_yields_no_findings() {
        let tmp = tempfile::tempdir().unwrap();
        write(
            &tmp.path().join("clean/SKILL.md"),
            &skill("clean", "\n## Body\n\nText.\n"),
        );
        let report = lint(&[tmp.path().to_path_buf()], false).unwrap();
        assert!(
            report.findings.is_empty(),
            "unexpected findings: {:?}",
            report.findings
        );
        assert_eq!(report.files_checked, 1);
    }

    #[test]
    fn lint_checks_hook_md_in_an_item_dir_passed_as_root() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("guard");
        write(
            &dir.join("HOOK.md"),
            "---\nschema: 1\nname: guard\ndescription: d\nevents:\n  session-start:\n---\nText.\n",
        );
        let report = lint(&[dir], false).unwrap();
        assert_eq!(report.files_checked, 1, "{:?}", report.findings);
    }

    #[test]
    fn lint_parses_rule_md_with_the_rule_model() {
        // `scope` must be a map for a rule; another model would keep the
        // integer as an unknown key.
        let tmp = tempfile::tempdir().unwrap();
        write(
            &tmp.path().join("r/RULE.md"),
            "---\nschema: 1\ndescription: a rule.\nscope: 5\n---\nText.\n",
        );
        let report = lint(&[tmp.path().to_path_buf()], false).unwrap();
        assert!(
            report.findings.iter().any(|f| f.rule_id == "frontmatter"),
            "{:?}",
            report.findings
        );
    }

    #[test]
    fn lint_parses_agent_md_with_the_agent_model() {
        // `mode` must be a known agent mode; another model would keep the
        // value as an unknown key.
        let tmp = tempfile::tempdir().unwrap();
        write(
            &tmp.path().join("a/AGENT.md"),
            "---\nschema: 1\ndescription: an agent.\nmode: bogus\n---\nText.\n",
        );
        let report = lint(&[tmp.path().to_path_buf()], false).unwrap();
        assert!(
            report.findings.iter().any(|f| f.rule_id == "frontmatter"),
            "{:?}",
            report.findings
        );
    }

    #[test]
    fn lint_detects_h1_in_body() {
        let tmp = tempfile::tempdir().unwrap();
        write(
            &tmp.path().join("has-h1/SKILL.md"),
            &skill("has-h1", "\n# Forbidden\n\n## ok\n"),
        );
        let report = lint(&[tmp.path().to_path_buf()], false).unwrap();
        let f = report.findings.iter().find(|f| f.rule_id == "body-h1");
        assert!(
            f.is_some(),
            "missing body-h1 finding: {:?}",
            report.findings
        );
        assert_eq!(f.unwrap().severity, Severity::Warning);
    }

    #[test]
    fn lint_detects_fence_without_language() {
        let tmp = tempfile::tempdir().unwrap();
        write(
            &tmp.path().join("no-lang/SKILL.md"),
            &skill("no-lang", "\n## ok\n\n```\nplain\n```\n"),
        );
        let report = lint(&[tmp.path().to_path_buf()], false).unwrap();
        let f = report.findings.iter().find(|f| f.rule_id == "fence-lang");
        assert!(
            f.is_some(),
            "missing fence-lang finding: {:?}",
            report.findings
        );
    }

    #[test]
    fn lint_skips_h1_inside_fence() {
        let tmp = tempfile::tempdir().unwrap();
        write(
            &tmp.path().join("in-fence/SKILL.md"),
            &skill(
                "in-fence",
                "\n## ok\n\n```sh\n# real comment in shell\n```\n",
            ),
        );
        let report = lint(&[tmp.path().to_path_buf()], false).unwrap();
        assert!(
            report.findings.iter().all(|f| f.rule_id != "body-h1"),
            "false-positive body-h1 inside fence: {:?}",
            report.findings
        );
    }

    #[test]
    fn lint_strict_promotes_warnings_to_errors() {
        let tmp = tempfile::tempdir().unwrap();
        write(
            &tmp.path().join("has-h1/SKILL.md"),
            &skill("has-h1", "\n# bad\n"),
        );
        let report = lint(&[tmp.path().to_path_buf()], true).unwrap();
        assert!(report.has_errors());
        assert!(
            report
                .findings
                .iter()
                .all(|f| f.severity == Severity::Error)
        );
    }

    #[test]
    fn lint_flags_name_directory_mismatch() {
        let tmp = tempfile::tempdir().unwrap();
        write(&tmp.path().join("foo/SKILL.md"), &skill("bar", "\n## ok\n"));
        let report = lint(&[tmp.path().to_path_buf()], false).unwrap();
        let f = report
            .findings
            .iter()
            .find(|f| f.rule_id == "name-matches-dir");
        assert!(
            f.is_some(),
            "missing name-matches-dir finding: {:?}",
            report.findings
        );
        assert_eq!(f.unwrap().severity, Severity::Error);
    }

    #[test]
    fn lint_flags_unbalanced_directive() {
        let tmp = tempfile::tempdir().unwrap();
        write(
            &tmp.path().join("dangling/SKILL.md"),
            &skill(
                "dangling",
                "\n## ok\n\n<!-- @client:claude -->\nnever closed\n",
            ),
        );
        let report = lint(&[tmp.path().to_path_buf()], false).unwrap();
        let f = report.findings.iter().find(|f| f.rule_id == "directive");
        assert!(
            f.is_some(),
            "missing directive finding: {:?}",
            report.findings
        );
    }

    #[test]
    fn lint_item_directory_discovers_entrypoint() {
        // Issue #159: pointing lint at a single item directory
        // (e.g., `skills/karpathy-guidelines/`) should discover the
        // entrypoint file inside it, not report "0 file(s) checked".
        let tmp = tempfile::tempdir().unwrap();
        write(
            &tmp.path().join("my-rule/RULE.md"),
            "---\nschema: 1\nname: my-rule\ndescription: a test rule.\n---\n\n## Body\n\nText.\n",
        );
        // Lint the item directory directly (not the parent registry root).
        let item_dir = tmp.path().join("my-rule");
        let report = lint(&[item_dir], false).unwrap();
        assert_eq!(
            report.files_checked, 1,
            "expected 1 file checked when pointing at an item directory; got {}",
            report.files_checked
        );
    }

    #[test]
    fn lint_item_directory_reports_findings() {
        // Issue #159: lint should actually validate the content when
        // given an item directory, not silently pass.
        let tmp = tempfile::tempdir().unwrap();
        write(
            &tmp.path().join("bad-rule/RULE.md"),
            "---\nschema: 1\nname: bad-rule\ndescription: has lint issues.\n---\n\n# Forbidden H1\n",
        );
        let item_dir = tmp.path().join("bad-rule");
        let report = lint(&[item_dir], false).unwrap();
        assert_eq!(report.files_checked, 1);
        let f = report.findings.iter().find(|f| f.rule_id == "body-h1");
        assert!(
            f.is_some(),
            "expected body-h1 finding when linting an item directory; got: {:?}",
            report.findings
        );
    }

    #[test]
    fn lint_item_directory_with_multiple_entrypoints() {
        // Format-spec §2.1: an item directory may hold multiple
        // co-located entrypoints. All should be discovered.
        let tmp = tempfile::tempdir().unwrap();
        write(
            &tmp.path().join("multi/SKILL.md"),
            &skill("multi", "\n## ok\n"),
        );
        write(
            &tmp.path().join("multi/AGENT.md"),
            "---\nschema: 1\nname: multi\ndescription: co-located agent.\n---\n\n## ok\n",
        );
        let item_dir = tmp.path().join("multi");
        let report = lint(&[item_dir], false).unwrap();
        assert_eq!(
            report.files_checked, 2,
            "expected 2 files checked for co-located item directory; got {}",
            report.files_checked
        );
    }

    #[test]
    fn lint_refuses_consumer_project() {
        let tmp = tempfile::tempdir().unwrap();
        fs::write(
            tmp.path().join(".upskill-lock.json"),
            r#"{"schema":2,"items":[]}"#,
        )
        .unwrap();
        let err = lint(&[tmp.path().to_path_buf()], false).expect_err("must refuse");
        assert!(format!("{err:#}").contains("consumer project"));
    }

    #[test]
    fn lint_skill_name_mismatch_is_flagged_but_rule_divergence_is_silent() {
        // §2.1, ADR-0006: a skill's `name:` MUST equal its directory
        // (Agent Skills standard). Rules and agents have
        // layout-independent identity — their `name:` may diverge from
        // the folder, which is legal and silent.
        let tmp = tempfile::tempdir().unwrap();
        write(
            &tmp.path().join("security/SKILL.md"),
            concat!(
                "---\n",
                "schema: 1\n",
                "name: wrong-name\n",
                "description: skill name diverges from the directory.\n",
                "---\n",
                "\n## ok\n",
            ),
        );
        write(
            &tmp.path().join("stuff/RULE.md"),
            concat!(
                "---\n",
                "schema: 1\n",
                "name: security-baseline\n",
                "description: rule name diverges from the directory.\n",
                "---\n",
                "\n## ok\n",
            ),
        );
        let report = lint(&[tmp.path().to_path_buf()], false).unwrap();
        // The skill (mismatch) is flagged; the rule (mismatch) is not.
        let skill_finding = report.findings.iter().find(|f| {
            f.rule_id == "name-matches-dir"
                && f.path.file_name().and_then(|n| n.to_str()) == Some("SKILL.md")
        });
        assert!(
            skill_finding.is_some(),
            "expected skill name mismatch to be flagged: {:?}",
            report.findings
        );
        assert!(
            skill_finding
                .unwrap()
                .message
                .contains("Agent Skills standard"),
            "skill mismatch message should reference the standard: {:?}",
            skill_finding
        );
        let rule_finding = report.findings.iter().find(|f| {
            f.rule_id == "name-matches-dir"
                && f.path.file_name().and_then(|n| n.to_str()) == Some("RULE.md")
        });
        assert!(
            rule_finding.is_none(),
            "rule name divergence must be silent: {:?}",
            report.findings
        );
    }

    #[test]
    fn lint_flags_bundle_filename_mismatch() {
        let tmp = tempfile::tempdir().unwrap();
        let body = concat!(
            "schema: 1\n",
            "name: foo\n",
            "description: filename stem says baseline.\n",
            "items:\n",
            "  rules: []\n",
            "  skills: []\n",
            "  agents: []\n",
        );
        write(&tmp.path().join("bundles/baseline.bundle.yaml"), body);
        let report = lint(&[tmp.path().to_path_buf()], false).unwrap();
        let f = report
            .findings
            .iter()
            .find(|f| f.rule_id == "name-matches-dir");
        assert!(
            f.is_some(),
            "missing name-matches-dir finding for bundle: {:?}",
            report.findings
        );
    }

    #[test]
    fn lint_flags_unformatted_body() {
        let tmp = tempfile::tempdir().unwrap();
        let item = tmp.path().join("dirty/SKILL.md");
        write(&item, &skill("dirty", "\n## Body\n\n* one\n* two\n"));
        let report = lint(&[tmp.path().to_path_buf()], false).unwrap();
        let f = report
            .findings
            .iter()
            .find(|f| f.rule_id == "body-format")
            .expect("expected a body-format finding");
        assert_eq!(f.severity, Severity::Warning);
    }

    #[test]
    fn lint_clean_body_has_no_body_format_finding() {
        let tmp = tempfile::tempdir().unwrap();
        let item = tmp.path().join("clean/SKILL.md");
        write(&item, &skill("clean", "\n## Body\n\n- one\n- two\n"));
        let report = lint(&[tmp.path().to_path_buf()], false).unwrap();
        assert!(
            report.findings.iter().all(|f| f.rule_id != "body-format"),
            "unexpected body-format finding: {:?}",
            report.findings
        );
    }

    #[test]
    fn lint_strict_promotes_body_format_to_error() {
        let tmp = tempfile::tempdir().unwrap();
        let item = tmp.path().join("dirty/SKILL.md");
        write(&item, &skill("dirty", "\n## Body\n\n* one\n* two\n"));
        let report = lint(&[tmp.path().to_path_buf()], true).unwrap();
        let f = report
            .findings
            .iter()
            .find(|f| f.rule_id == "body-format")
            .expect("expected a body-format finding");
        assert_eq!(f.severity, Severity::Error);
    }

    #[test]
    fn lint_flags_invalid_mcps_transport_in_bundle() {
        // Regression: lint's bundle path must call validate_mcps so an
        // unsupported transport type is surfaced as a frontmatter error,
        // not silently accepted.
        let tmp = tempfile::tempdir().unwrap();
        let body = concat!(
            "schema: 1\n",
            "name: bad-mcp\n",
            "description: bundle with an invalid MCP transport type.\n",
            "items:\n",
            "  skills: []\n",
            "mcps:\n",
            "  my-server:\n",
            "    remote:\n",
            "      type: ftp\n",
            "      url: https://example.com/mcp\n",
        );
        write(&tmp.path().join("bad-mcp.bundle.yaml"), body);
        let report = lint(&[tmp.path().to_path_buf()], false).unwrap();
        let f = report.findings.iter().find(|f| f.rule_id == "frontmatter");
        assert!(
            f.is_some(),
            "expected frontmatter error for invalid mcps transport; got: {:?}",
            report.findings
        );
        assert!(
            f.unwrap().message.contains("ftp"),
            "error message should mention the bad transport type; got: {:?}",
            report.findings
        );
    }

    #[test]
    fn lint_flags_an_lsp_extension_without_a_dot_in_bundle() {
        let tmp = tempfile::tempdir().unwrap();
        write(
            &tmp.path().join("bad-lsp.bundle.yaml"),
            concat!(
                "schema: 1\nname: bad-lsp\ndescription: Invalid LSP extension\nitems: {}\n",
                "lsps:\n  ra:\n    command: rust-analyzer\n    extensions: { rs: rust }\n",
            ),
        );
        let report = lint(&[tmp.path().to_path_buf()], false).unwrap();
        let finding = report
            .findings
            .iter()
            .find(|f| f.rule_id == "frontmatter")
            .expect("frontmatter error");
        assert_eq!(finding.severity, Severity::Error);
        assert!(
            finding
                .message
                .contains("lsp `ra`: extension `rs` must start with a dot")
        );
    }

    #[test]
    fn lint_flags_a_bare_dot_lsp_extension_in_bundle() {
        let tmp = tempfile::tempdir().unwrap();
        write(
            &tmp.path().join("bad-lsp.bundle.yaml"),
            concat!(
                "schema: 1\nname: bad-lsp\ndescription: Invalid LSP extension\nitems: {}\n",
                "lsps:\n  ra:\n    command: rust-analyzer\n    extensions: { '.': rust }\n",
            ),
        );
        let report = lint(&[tmp.path().to_path_buf()], false).unwrap();
        let finding = report
            .findings
            .iter()
            .find(|f| f.rule_id == "frontmatter")
            .expect("frontmatter error");
        assert_eq!(finding.severity, Severity::Error);
        assert!(
            finding
                .message
                .contains("extension `.` must have at least one character after the dot")
        );
    }
}
