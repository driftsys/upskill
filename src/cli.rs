//! Clap derive definition for the `upskill` CLI.
//!
//! Lives in the library crate so the man-page generator
//! (`examples/mangen.rs`) and integration tests can reach the same
//! `Command` tree the binary parses against. `main.rs` matches on
//! `Commands` and dispatches.

use std::path::PathBuf;

use clap::{Parser, Subcommand};

#[derive(Parser, Debug)]
#[command(name = "upskill")]
#[command(version)]
#[command(
    about = "Install and manage AI-assistance content (rules, skills, agents) for Claude Code, Copilot, and opencode"
)]
#[command(after_help = "QUICK START:\n  \
        upskill add owner/repo          Install from a GitHub repo\n  \
        upskill list                    See what's installed\n  \
        upskill update                  Pull latest versions\n  \
        upskill search <query>          Find skills in the public registry\n\n\
        DOCUMENTATION:\n  https://driftsys.github.io/upskill/\n\n\
        REPORT BUGS:\n  https://github.com/driftsys/upskill/issues")]
pub struct Cli {
    /// Disable colored output. Honored alongside `NO_COLOR`,
    /// `UPSKILL_NO_COLOR`, `TERM=dumb`, and TTY auto-detection.
    #[arg(long = "no-color", global = true)]
    pub no_color: bool,
    /// Suppress informational stdout. Errors on stderr and exit codes
    /// are unaffected. Useful for CI use of `lint`, `update`, etc.
    /// `update --dry-run --quiet` prints nothing on stdout; to see in CI what an update
    /// would change, run `update --dry-run` without `--quiet`, or
    /// `update --check`.
    #[arg(short = 'q', long = "quiet", global = true)]
    pub quiet: bool,
    #[command(subcommand)]
    pub command: Commands,
}

#[derive(clap::Args, Debug)]
pub struct PackArgs {
    /// Bundles to build. Repeated names are built once.
    #[arg(required_unless_present = "all", conflicts_with = "all")]
    pub bundles: Vec<String>,
    /// Build every bundle of the source registry in the current directory.
    #[arg(long)]
    pub all: bool,
    #[arg(long)]
    pub out: PathBuf,
    #[arg(long)]
    pub force: bool,
    /// Write the Claude Code plugin directory.
    #[arg(long)]
    pub claude: bool,
    /// Write the GitHub Copilot CLI plugin directory.
    #[arg(long)]
    pub copilot: bool,
    #[arg(
        long,
        help = "Write the Codex plugin directory (experimental). Only this flag selects it."
    )]
    pub codex: bool,
    /// Write the marketplace files below this root directory. `--out` must be
    /// inside it.
    #[arg(long, value_name = "ROOT")]
    pub catalog: Option<PathBuf>,
    /// The `name` of a marketplace file that does not exist yet.
    #[arg(long, value_name = "NAME", requires = "catalog",
        value_parser = clap::builder::NonEmptyStringValueParser::new())]
    pub catalog_name: Option<String>,
    /// The `owner.name` of a marketplace file that does not exist yet.
    #[arg(long, value_name = "NAME", requires = "catalog",
        value_parser = clap::builder::NonEmptyStringValueParser::new())]
    pub catalog_owner: Option<String>,
}

#[derive(Subcommand, Debug)]
pub enum Commands {
    /// Build bundles as client plugin directories.
    ///
    /// Author command: reads the source registry in the current directory and builds
    /// Claude Code, Copilot CLI and Codex plugin directories.
    /// Without a client flag, writes the Claude Code and Copilot CLI directories.
    /// Codex requires `--codex`.
    /// A `requires` entry with a `source` is fetched from that source.
    #[command(display_order = 13)]
    Pack(PackArgs),
    /// Install rules, skills, or agents from a git repo or local path.
    ///
    /// Parses each item from the source, renders per-client output, and
    /// records the install in `.upskill-lock.json`. Default scope is the
    /// current project when `cwd` is inside a git repo. Outside one, pass
    /// `--project` or `--global`. The project scope is refused when `cwd` is
    /// the home directory (the root of the global scope): pass `--global`.
    /// Hook items and LSP servers of a bundle are skipped and
    /// counted on stderr, except with `--quiet` or `--kind`; only
    /// `upskill pack` writes them.
    #[command(
        display_order = 1,
        after_help = "EXAMPLES:\n  \
            upskill add owner/repo\n  \
            upskill add owner/repo@v1.2\n  \
            upskill add owner/repo:skills/code-review\n  \
            upskill add owner/repo code-review secret-scanner\n  \
            upskill add https://gitlab.com/team/repo\n  \
            upskill add ./local-source\n  \
            upskill add owner/repo --global"
    )]
    Add {
        /// Source: `owner/repo[@ref][:subfolder]`, full https URL, or local path.
        source: String,
        /// Optional subset filter — only items whose name matches one of
        /// these is installed. Empty means install everything in the
        /// source (the default).
        items: Vec<String>,
        /// Install into `$HOME` instead of the current directory.
        #[arg(short = 'g', long = "global", conflicts_with = "project")]
        global: bool,
        /// Install into the current directory. Outside a git repo, `add` does
        /// not choose a scope: pass either `--project` or `--global`. Refused with exit code 2 when
        /// the current directory is the home directory; pass `--global`.
        #[arg(short = 'p', long = "project")]
        project: bool,
        /// Replace existing items from a different source without error,
        /// and replace files at the destinations that were modified after
        /// upskill wrote them or that upskill does not manage. Also deletes
        /// a modified file that the source no longer contains.
        #[arg(long = "force")]
        force: bool,
        /// Install under an alternate name to avoid conflicts.
        /// For direct installs: `--as alt-name`.
        /// For bundle installs: `--as original=alias` (repeatable).
        #[arg(long = "as", value_name = "ALIAS")]
        alias: Vec<String>,
        /// Skip specific items during install (repeatable).
        #[arg(long = "exclude", value_name = "NAME")]
        exclude: Vec<String>,
        /// Restrict installed item kinds to rule, skill, agent (repeatable); skip plugins and MCP servers.
        #[arg(short = 'k', long = "kind", value_name = "KIND")]
        kind: Vec<String>,
        /// Restrict output to Claude Code. Combine client flags to target
        /// several; no client flag emits for all clients (the default).
        #[arg(long = "claude", help_heading = "Client selection")]
        claude: bool,
        /// Restrict output to GitHub Copilot CLI.
        #[arg(long = "copilot", help_heading = "Client selection")]
        copilot: bool,
        /// Restrict output to VS Code (shares Copilot's rules/skills/agents;
        /// configures VS Code's own MCP servers).
        #[arg(long = "vscode", help_heading = "Client selection")]
        vscode: bool,
        /// Restrict output to opencode.
        #[arg(long = "opencode", help_heading = "Client selection")]
        opencode: bool,
    },
    /// Remove installed content.
    ///
    /// Either name one or more items, or pass `--source <label>` to
    /// remove every item that came from a single source. Bare
    /// `upskill remove` is rejected — be explicit. Ancillary files
    /// (`CLAUDE.md`, `opencode.json`, `.vscode/settings.json`) are not
    /// touched, except that removing an item of a bundle, or the source
    /// of a bundle with `--source`, deletes the installed opencode plugin
    /// entry of that bundle from the `plugin` and `plugins` arrays of the
    /// `opencode.json` of the scope.
    #[command(
        display_order = 4,
        after_help = "EXAMPLES:\n  \
            upskill remove code-review\n  \
            upskill remove rule-a skill-b agent-c\n  \
            upskill remove --source github:owner/repo\n  \
            upskill remove --global code-review\n  \
            upskill remove --force code-review"
    )]
    Remove {
        /// Item names to remove. Mutually exclusive with `--source`.
        names: Vec<String>,
        /// Remove every item whose lockfile `source` label matches this
        /// string. Use the value reported by the install or shown in
        /// `.upskill-lock.json` (e.g. `local:/path` or
        /// `github:owner/repo`).
        #[arg(short = 's', long = "source")]
        source: Option<String>,
        /// Operate on `$HOME` instead of the current directory.
        #[arg(short = 'g', long = "global", conflicts_with = "project")]
        global: bool,
        /// Operate on the current directory. Without a scope flag, the
        /// command uses the project scope inside a git repo and the global
        /// scope outside one.
        /// Refused with exit code 2 when the current directory is the home
        /// directory; pass `--global`.
        #[arg(short = 'p', long = "project")]
        project: bool,
        /// Skip the confirmation prompt that `--source` shows on a TTY.
        /// Already implicit when stdin is not a terminal (CI / pipes).
        #[arg(short = 'y', long = "yes")]
        yes: bool,
        /// Also delete recorded files that were modified after upskill
        /// wrote them. A recorded path that is not a regular file is kept.
        #[arg(long = "force")]
        force: bool,
    },
    /// Pull latest sources and regenerate changed items.
    ///
    /// Re-fetches the source for every (or just the named) lockfile
    /// entries and reinstalls those sources, one source at a time. With
    /// `--dry-run`, prints for each source the block of what applying it
    /// would change, computed from the files on disk and the lockfile,
    /// without writing.
    /// `update` always fetches; `update --check` and `update --notice` never
    /// do.
    #[command(
        display_order = 3,
        after_help = "EXAMPLES:\n  \
            upskill update\n  \
            upskill update code-review\n  \
            upskill update --dry-run\n  \
            upskill update --check\n  \
            upskill update --notice\n  \
            upskill update --notice --repeat\n  \
            upskill update --global"
    )]
    Update {
        /// Item names to update (omit to update everything).
        names: Vec<String>,
        /// Report what would change without writing.
        #[arg(short = 'n', long = "dry-run")]
        dry_run: bool,
        /// Report the sources that have a newer version, for both scopes,
        /// without changing a file and without a fetch. A git source is
        /// compared by the commit that `git ls-remote` reports; a local path
        /// source is compared by content. The lookups end after 10 seconds.
        #[arg(
            long = "check",
            conflicts_with_all = ["dry_run", "yes", "force", "claude", "copilot", "vscode", "opencode", "notice", "repeat"]
        )]
        check: bool,
        /// Print one line for each scope that has available updates, for a
        /// session-start hook of an AI client. A set of updates is printed
        /// once (see `--repeat`). The sources are contacted at most once in
        /// 24 hours, for 5 seconds at most, and without a fetch. After the arguments are
        /// parsed, it exits with code 0 in every case, also when a step fails
        /// or the process is interrupted. A failed step prints nothing; an
        /// interrupt during the lookups prints nothing and an interrupt after
        /// the line was written lets it print again in the next session.
        /// Accepts no other argument or flag except `--repeat`.
        #[arg(
            long = "notice",
            conflicts_with_all = ["names", "dry_run", "check", "global", "project", "yes", "force", "claude", "copilot", "vscode", "opencode"]
        )]
        notice: bool,
        /// With `--notice`: print the line at every run while the cache holds
        /// available updates for the scope, also when the set was printed
        /// before. For a hook whose client gives the line to the model and
        /// does not show it to the user. The set is still recorded as
        /// printed. An `upskill update` that applies and returns a report (exit
        /// code 0, 1 or 130) removes from the cached set of its scope the items
        /// that it reports as updated, moved to the current layout, up to
        /// date, completed after an interruption, or removed, and the old
        /// names of applied renames.
        /// An `update` that stops with an error
        /// removes nothing.
        #[arg(long = "repeat")]
        repeat: bool,
        /// Operate on `$HOME` instead of the current directory.
        #[arg(short = 'g', long = "global", conflicts_with = "project")]
        global: bool,
        /// Operate on the current directory. Without a scope flag, the
        /// command uses the project scope inside a git repo and the global
        /// scope outside one; `--check` and `--notice` report both scopes.
        /// Refused with exit code 2 when the current directory is the home
        /// directory; pass `--global`.
        #[arg(short = 'p', long = "project")]
        project: bool,
        /// Apply every source without a question. In a terminal without
        /// `--yes`, `update` prints one block per source and asks
        /// `Apply? [y/N/q]` for each source that would change a file, an
        /// item record or a hand-shake file; a source that would change
        /// nothing is not applied. Implicit when stdin is not a terminal
        /// (CI / pipes); not used with `--dry-run`.
        #[arg(short = 'y', long = "yes")]
        yes: bool,
        /// Replace files that were modified after upskill wrote them or
        /// that upskill does not manage, and delete modified files that the
        /// new version no longer contains. Without it, an item with a
        /// modified or unmanaged destination is not written. When its source
        /// did not change, it has no interrupted operation, every such file
        /// is a modified recorded file, and nothing else of the item would
        /// change, the file is kept with a note; otherwise the item is
        /// skipped and the command exits with code 1. A modified file that
        /// is no longer produced is kept.
        #[arg(long = "force")]
        force: bool,
        /// Restrict regenerated output to Claude Code. Combine client flags to
        /// target several; no client flag regenerates for all clients.
        #[arg(long = "claude", help_heading = "Client selection")]
        claude: bool,
        /// Restrict regenerated output to GitHub Copilot CLI.
        #[arg(long = "copilot", help_heading = "Client selection")]
        copilot: bool,
        /// Restrict regenerated output to VS Code.
        #[arg(long = "vscode", help_heading = "Client selection")]
        vscode: bool,
        /// Restrict regenerated output to opencode.
        #[arg(long = "opencode", help_heading = "Client selection")]
        opencode: bool,
    },
    /// List installed content recorded in `.upskill-lock.json`.
    ///
    /// Without a scope flag, both scopes are reported: the project scope
    /// (current directory), then the global scope (`$HOME`). When the
    /// current directory is the home directory, only the global scope is
    /// reported; when neither `HOME` nor `USERPROFILE` is set, only the
    /// project scope is reported. `--global` or `--project` limits the
    /// report to that scope. In each scope, items
    /// are grouped by kind (rules, skills, agents). Bundles, when present,
    /// are surfaced as a separate section. The command never
    /// fetches and never inspects per-client output files — for that, run
    /// `upskill doctor`.
    #[command(
        display_order = 2,
        after_help = "EXAMPLES:\n  \
            upskill list\n  \
            upskill list --global"
    )]
    List {
        /// Report only the global scope (`$HOME/.upskill-lock.json`).
        #[arg(short = 'g', long = "global", conflicts_with = "project")]
        global: bool,
        /// Report only the project scope (the current directory). Refused
        /// with exit code 2 when the current directory is the home directory.
        #[arg(short = 'p', long = "project")]
        project: bool,
        /// Emit a stable JSON document instead of the human-readable
        /// grouping. See `docs/book/commands.md` for the schema.
        #[arg(long = "json")]
        json: bool,
    },
    /// Verify installed-state consistency.
    ///
    /// Reports missing and modified recorded files, recorded files that
    /// cannot be inspected, SSOT hash drift on `local:` sources, lockfile
    /// entries with no recoverable source, orphaned dependencies, missing
    /// and skipped plugins, MCP server state, items whose last `add` or
    /// `update` did not complete, and, for the global scope, files at the
    /// earlier Copilot paths that `update --global` moves.
    ///
    /// Without a scope flag, both scopes are checked: the project scope
    /// (current directory), then the global scope (`$HOME`). When the
    /// current directory is the home directory, only the global scope is
    /// checked; when neither `HOME` nor `USERPROFILE` is set, only the
    /// project scope is checked. `--global` or `--project` limits the
    /// check to that scope. An item installed in both
    /// scopes is noted and does not change the exit code.
    ///
    /// Doctor never fetches; remote-source drift detection is
    /// `update --check` (no fetch) and `update --dry-run` (fetches). Exit 0
    /// when clean, 1 when any drift is found.
    #[command(
        display_order = 6,
        after_help = "EXAMPLES:\n  \
            upskill doctor\n  \
            upskill doctor --global"
    )]
    Doctor {
        /// Check only the global scope (`$HOME/.upskill-lock.json`).
        #[arg(short = 'g', long = "global", conflicts_with = "project")]
        global: bool,
        /// Check only the project scope (the current directory). Refused
        /// with exit code 2 when the current directory is the home directory.
        #[arg(short = 'p', long = "project")]
        project: bool,
        /// Emit every report bucket as a stable JSON document. Exit code is
        /// unchanged (0 clean, 1 drifted). See `docs/book/commands.md` for
        /// the schema.
        #[arg(long = "json")]
        json: bool,
    },
    /// Search the public skills registry and configured registries.
    #[command(
        display_order = 7,
        after_help = "EXAMPLES:\n  \
            upskill search code-review\n  \
            upskill search api --limit 5\n  \
            upskill search auth --registry corp\n  \
            upskill search auth --kind rule"
    )]
    Search {
        /// Search query.
        query: String,
        /// Maximum number of results (skills.sh only).
        #[arg(short = 'l', long, default_value = "10")]
        limit: usize,
        /// Search only a specific configured registry (skip skills.sh).
        #[arg(short = 'r', long)]
        registry: Option<String>,
        /// Filter results by item kind (skill, rule, agent).
        #[arg(short = 'k', long)]
        kind: Option<String>,
    },
    /// Validate SSOT files against the format spec.
    ///
    /// Author command — runs only inside a source registry. Refuses to
    /// run inside a consumer project (detected by `.upskill-lock.json`).
    /// Default mode emits warnings and exits 0 unless an error rule
    /// fires; `--strict` promotes warnings to errors (CI mode). With no
    /// paths, lints the current directory.
    #[command(
        display_order = 10,
        after_help = "EXAMPLES:\n  \
            upskill lint\n  \
            upskill lint rules/\n  \
            upskill lint --strict"
    )]
    Lint {
        /// Files or directories to lint. Empty = current directory.
        paths: Vec<PathBuf>,
        /// Promote warnings to errors. Use in CI.
        #[arg(short = 's', long)]
        strict: bool,
    },
    /// Canonicalise YAML frontmatter in SSOT files.
    ///
    /// Author command — runs only inside a source registry. Body
    /// markdown is left untouched (dprint's job). Refuses to run inside
    /// a consumer project (detected by `.upskill-lock.json`). With no
    /// paths, formats the current directory.
    #[command(
        display_order = 12,
        after_help = "EXAMPLES:\n  \
            upskill fmt\n  \
            upskill fmt rules/"
    )]
    Fmt {
        /// Files or directories to format. Empty = current directory.
        paths: Vec<PathBuf>,
    },
    /// Scaffold a new rule, skill, agent, or hook.
    ///
    /// Writes the minimum frontmatter required plus kind-specific
    /// defaults (e.g. `mode: subagent` / `model: sonnet` for agents)
    /// into `<cwd>/<kind>s/<name>/<KIND>.md`. Author command — refuses
    /// to run inside a consumer project.
    #[command(
        display_order = 11,
        after_help = "EXAMPLES:\n  \
            upskill new rule no-direct-database-access\n  \
            upskill new skill code-review\n  \
            upskill new agent security-reviewer\n  \
            upskill new hook team-reminder"
    )]
    New {
        /// One of `rule`, `skill`, `agent`, `hook`.
        kind: String,
        /// Item name. Lowercase letters, digits, hyphens; max 64 chars.
        name: String,
    },
    /// Remove an MCP server configured by a bundle install.
    ///
    /// Unregisters the named MCP server from the client (via `claude mcp
    /// remove` or the config file fallback) and drops the entry from the
    /// lockfile. Without `--bundle`, every record of the server is removed,
    /// for every client and every bundle.
    #[command(
        name = "remove-mcp",
        display_order = 5,
        after_help = "EXAMPLES:\n  \
            upskill remove-mcp drawio\n  \
            upskill remove-mcp drawio --global\n  \
            upskill remove-mcp drawio --bundle old --project"
    )]
    RemoveMcp {
        /// MCP server name to remove (as recorded in the lockfile).
        name: String,
        /// Remove only the records of the server whose bundle is this name,
        /// and unregister the server only from the clients of those records.
        /// The records of other bundles are kept. Exit code 1 when no record
        /// of the server has this bundle.
        #[arg(long = "bundle", value_name = "BUNDLE")]
        bundle: Option<String>,
        /// Operate on `$HOME` instead of the current directory.
        #[arg(short = 'g', long = "global", conflicts_with = "project")]
        global: bool,
        /// Operate on the current directory. Without a scope flag, the
        /// command uses the project scope inside a git repo and the global
        /// scope outside one.
        /// Refused with exit code 2 when the current directory is the home
        /// directory; pass `--global`.
        #[arg(short = 'p', long = "project")]
        project: bool,
    },
    /// Build or manage the local registry index cache.
    #[command(
        display_order = 8,
        after_help = "EXAMPLES:\n  \
            upskill index\n  \
            upskill index --registry corp\n  \
            upskill index --clear"
    )]
    Index {
        /// Rebuild only a specific registry.
        #[arg(short = 'r', long)]
        registry: Option<String>,
        /// Remove all cached indexes.
        #[arg(long, conflicts_with = "registry")]
        clear: bool,
    },
}
