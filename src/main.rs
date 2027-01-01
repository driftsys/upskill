use anyhow::Context;
use clap::{Parser, error::ErrorKind};
use std::io::Write;
use std::path::PathBuf;
use std::str::FromStr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use upskill::cli::{Cli, Commands, PackArgs};
use upskill::config;
use upskill::fmt::{FmtReport, fmt};
use upskill::index;
use upskill::lint::{LintReport, lint};
use upskill::model::PackOnlyKind;
use upskill::notice;
use upskill::pipeline::{
    DoctorReport, DoctorScopes, GitRemote, InstallReport, ItemKind, ListedBundle, ListedItem,
    OrphanReason, PluginResult, PreviewAction, PreviewBundleChange, RemoveFilter, RemoveReport,
    ScopedCheck, ScopedList, SkippedSource, SourceDecision, SourcePreview, SourceResult,
    SourceStatus, UpdateObserver, UpdateReport, UpdateStatus, check_scopes, doctor_scopes,
    install_with_lockfile_cancellable, installed_names, list_scopes, remove,
    remove_temporary_clones, update,
};
use upskill::plugin::PluginScope;
use upskill::scaffold::{NewKind, ScaffoldReport, scaffold};
use upskill::scope::{Scope, ScopeRoot};
use upskill::search;
use upskill::select::{ClientSelection, SelectedClient};
use upskill::source::{InstallSource, home_dir, parse_install_source};
use upskill::style;

const EXIT_SUCCESS: i32 = 0;
const EXIT_ERROR: i32 = 1;
const EXIT_USAGE: i32 = 2;
const EXIT_INTERRUPTED: i32 = 130;

static INTERRUPTED: AtomicBool = AtomicBool::new(false);
/// True only while `update` in a terminal waits for the answer to
/// `Apply? [y/N/q]`. No write is in progress then, so SIGINT exits at once.
static WAITING_FOR_ANSWER: AtomicBool = AtomicBool::new(false);

fn main() {
    let cli = match Cli::try_parse() {
        Ok(cli) => cli,
        Err(err) => {
            let code = map_clap_error(&err);
            let _ = err.print();
            std::process::exit(code);
        }
    };

    // `--repeat` is valid only with `--notice`. The flag in `cli.rs` has no
    // `requires = "notice"`, because clap would not enforce it here: clap
    // accepts a missing required argument when a present argument conflicts
    // with it (`is_missing_required_ok` in clap_builder's validator), and
    // `--notice` conflicts with the names, `--yes`, `--global`, `--dry-run`
    // and the other flags. Such an attribute would reject only a bare
    // `--repeat`, so the rule is checked here.
    if matches!(
        cli.command,
        Commands::Update {
            repeat: true,
            notice: false,
            ..
        }
    ) {
        let err = <Cli as clap::CommandFactory>::command().error(
            ErrorKind::MissingRequiredArgument,
            "the argument '--repeat' requires '--notice'",
        );
        let code = map_clap_error(&err);
        let _ = err.print();
        std::process::exit(code);
    }

    style::init(cli.no_color);
    style::set_quiet(cli.quiet);

    if matches!(cli.command, Commands::Update { notice: true, .. }) {
        install_notice_signal_handler();
    } else if let Err(err) = install_signal_handlers() {
        print_error(&err);
        std::process::exit(EXIT_ERROR);
    }

    let mut exit_code = match cli.command {
        Commands::Add {
            source,
            items,
            global,
            project,
            force,
            alias,
            exclude,
            kind,
            claude,
            copilot,
            vscode,
            opencode,
        } => run_add(AddArgs {
            source: &source,
            items: &items,
            global,
            project,
            force,
            aliases: &alias,
            excludes: &exclude,
            kinds: &kind,
            flag_clients: client_flags(claude, copilot, vscode, opencode),
        }),
        Commands::Remove {
            names,
            source,
            global,
            project,
            yes,
            force,
        } => run_remove(&names, source.as_deref(), global, project, yes, force),
        Commands::Update {
            names,
            dry_run,
            check,
            notice,
            repeat,
            global,
            project,
            yes,
            force,
            claude,
            copilot,
            vscode,
            opencode,
        } => run_update(UpdateArgs {
            names: &names,
            dry_run,
            check,
            notice,
            repeat,
            yes,
            global,
            project,
            force,
            flag_clients: client_flags(claude, copilot, vscode, opencode),
        }),
        Commands::List {
            global,
            project,
            json,
        } => run_list(global, project, json),
        Commands::Doctor {
            global,
            project,
            json,
        } => run_doctor(global, project, json),
        Commands::Search {
            query,
            limit,
            registry,
            kind,
        } => run_search(&query, limit, registry.as_deref(), kind.as_deref()),
        Commands::Pack(args) => run_pack(&args),
        Commands::Lint { paths, strict } => run_lint(&paths, strict),
        Commands::Fmt { paths } => run_fmt(&paths),
        Commands::New { kind, name } => run_new(&kind, &name),
        Commands::Index { registry, clear } => run_index(registry.as_deref(), clear),
        Commands::RemoveMcp {
            name,
            bundle,
            global,
            project,
        } => run_remove_mcp(&name, bundle.as_deref(), global, project),
    };

    if was_interrupted() {
        exit_code = EXIT_INTERRUPTED;
    }

    std::process::exit(exit_code);
}

fn install_signal_handlers() -> anyhow::Result<()> {
    ctrlc::set_handler(|| {
        // Flag first, then notify. Setting INTERRUPTED before the print
        // ensures the `was_interrupted()` check in main() sees true even
        // if the eprintln races with process teardown.
        INTERRUPTED.store(true, Ordering::SeqCst);
        if WAITING_FOR_ANSWER.load(Ordering::SeqCst) {
            // End the question line; nothing is written, so exit now.
            eprintln!();
            remove_temporary_clones();
            std::process::exit(EXIT_INTERRUPTED);
        }
        eprintln!("\n{} cleaning up", style::warn("interrupted:"));
        eprintln!("  hint: run 'upskill doctor' to check for partial installs");
    })
    .context("failed to install signal handler")
}

/// The handler of `update --notice`: an interrupt ends the process at once
/// with exit code 0 and prints nothing itself. The notice has no write to
/// protect except the cache file, which `NoticeCache::save` replaces with a
/// rename. An interrupt after the line was written and before the save lets
/// the line print again in the next session, and a temporary file of the save
/// can remain. A failed installation is ignored, because the notice never
/// fails.
fn install_notice_signal_handler() {
    let _ = ctrlc::set_handler(|| std::process::exit(EXIT_SUCCESS));
}

fn was_interrupted() -> bool {
    INTERRUPTED.load(Ordering::SeqCst)
}

/// Print `error: <message>` to stderr, with the label colored when allowed
/// by the disable chain. Centralises the convention so every error site
/// uses the same shape.
fn print_error(err: impl std::fmt::Display) {
    eprintln!("{} {err}", style::error_label("error:"));
}

/// Like [`print_error`] but prints the full anyhow context chain (root
/// cause last), as the `:#` formatter does. The marker layers are left out:
/// the adoption context of `AdoptedBeforeFailure` (`print_adoption_after_error`
/// prints the adoption notice instead) and the context of
/// `SkippedBeforeFailure` (the skip lines are printed instead, unless the
/// terminal observer already printed them).
fn print_error_chain(err: &anyhow::Error) {
    eprintln!("{} {}", style::error_label("error:"), error_chain_text(err));
}

/// The context chain of `err` joined with `: `, without the marker layers.
/// anyhow hides the type of a context layer in `chain()`, so a layer is
/// recognised as a marker when `err` holds that marker type and the layer
/// prints the fixed text of that marker type.
fn error_chain_text(err: &anyhow::Error) -> String {
    let mut markers = Vec::new();
    if let Some(m) = err.downcast_ref::<upskill::pipeline::AdoptedBeforeFailure>() {
        markers.push(m.to_string());
    }
    if let Some(m) = err.downcast_ref::<upskill::pipeline::SkippedBeforeFailure>() {
        markers.push(m.to_string());
    }
    err.chain()
        .map(ToString::to_string)
        .filter(|layer| !markers.contains(layer))
        .collect::<Vec<_>>()
        .join(": ")
}

fn map_clap_error(err: &clap::Error) -> i32 {
    match err.kind() {
        ErrorKind::DisplayHelp | ErrorKind::DisplayVersion => EXIT_SUCCESS,
        _ => EXIT_USAGE,
    }
}

/// Positional-argument-heavy `add` inputs grouped into one struct to keep the
/// resolver call under clippy's `too_many_arguments` bar (AGENTS.md).
struct AddArgs<'a> {
    source: &'a str,
    items: &'a [String],
    global: bool,
    project: bool,
    force: bool,
    aliases: &'a [String],
    excludes: &'a [String],
    kinds: &'a [String],
    /// Clients named by `--claude`/`--copilot`/`--vscode`/`--opencode`.
    /// Empty means no client flag was passed (fall back to config / all).
    flag_clients: Vec<SelectedClient>,
}

/// Collect the per-client boolean flags into an ordered selection list.
fn client_flags(claude: bool, copilot: bool, vscode: bool, opencode: bool) -> Vec<SelectedClient> {
    let mut out = Vec::new();
    if claude {
        out.push(SelectedClient::Claude);
    }
    if copilot {
        out.push(SelectedClient::Copilot);
    }
    if vscode {
        out.push(SelectedClient::VsCode);
    }
    if opencode {
        out.push(SelectedClient::OpenCode);
    }
    out
}

/// Resolve the effective client selection from per-invocation flags and the
/// merged (global + project) config. Precedence: flags > config > all.
///
/// `project_root` is the directory whose `upskill.toml` is read as the
/// project layer — `None` for a global-scoped operation, so a `--global`
/// install is not steered by the unrelated project the shell happens to be in.
/// A config file that cannot be read or parsed is an error. With `dry_run`, an
/// old YAML config file that a real run would migrate is read in memory.
fn resolve_selection(
    flag_clients: &[SelectedClient],
    project_root: Option<&std::path::Path>,
    dry_run: bool,
) -> anyhow::Result<ClientSelection> {
    let config = if dry_run {
        config::migrate::load_config_previewing(home_dir().as_deref(), project_root)?
    } else {
        config::load_config(home_dir().as_deref(), project_root)?
    };
    Ok(config::resolve_client_selection(flag_clients, &config))
}

/// Convert the old YAML config files for the scope of an `add` or `update`
/// and print one stderr line for each file looked at. An error is printed and
/// returned as the exit code.
fn migrate_configs(is_global: bool, dry_run: bool) -> Result<(), i32> {
    use config::migrate::Migration;
    let home = home_dir();
    let project_root = project_config_root(is_global);
    let done = match config::migrate::migrate_yaml_configs(home.as_deref(), project_root, dry_run) {
        Ok(done) => done,
        Err(err) => {
            print_error_chain(&err);
            return Err(EXIT_ERROR);
        }
    };
    let shown = |path: &std::path::Path| -> String {
        if let Some(root) = project_root {
            if let Ok(rel) = path.strip_prefix(root) {
                return rel.display().to_string();
            }
        }
        if let Some(home) = &home {
            if let Ok(rel) = path.strip_prefix(home) {
                return format!("~/{}", rel.display());
            }
        }
        path.display().to_string()
    };
    for migration in done {
        match migration {
            Migration::Migrated { from, to } => {
                eprintln!("migrated {} to {}", shown(&from), shown(&to));
            }
            Migration::WouldMigrate { from, to } => {
                eprintln!("would migrate {} to {}", shown(&from), shown(&to));
            }
            Migration::BothExist { old, new } => {
                eprintln!(
                    "{} {} is no longer read; move its keys to {}",
                    style::warn("warning:"),
                    shown(&old),
                    shown(&new)
                );
            }
        }
    }
    Ok(())
}

/// The project-config root for a scope: the current directory unless the
/// operation resolved to global scope.
fn project_config_root(is_global: bool) -> Option<&'static std::path::Path> {
    if is_global {
        None
    } else {
        Some(std::path::Path::new("."))
    }
}

fn run_add(args: AddArgs) -> i32 {
    let AddArgs {
        source,
        items,
        global,
        project,
        force,
        aliases,
        excludes,
        kinds,
        flag_clients,
    } = args;
    let kinds = match kinds
        .iter()
        .map(|kind| ItemKind::from_str(kind))
        .collect::<anyhow::Result<Vec<_>>>()
    {
        Ok(kinds) => kinds,
        Err(err) => {
            print_error(&err);
            return EXIT_USAGE;
        }
    };
    let parsed = match parse_install_source(source) {
        Ok(s) => s,
        Err(err) => {
            print_error(&err);
            return EXIT_USAGE;
        }
    };

    let at = match resolve_scope(global, project, NoFlag::Refuse) {
        Ok(at) => at,
        Err(err) => {
            print_error(&err);
            return err.exit_code();
        }
    };

    let plugin_scope = PluginScope::of(at.scope);

    let is_global = at.scope == Scope::Global;

    if let Err(code) = migrate_configs(is_global, false) {
        return code;
    }
    let selection = match resolve_selection(&flag_clients, project_config_root(is_global), false) {
        Ok(selection) => selection,
        Err(err) => {
            print_error_chain(&err);
            return EXIT_ERROR;
        }
    };

    let options = upskill::pipeline::AddOptions {
        force,
        overwrite: force,
        aliases: parse_alias_args(aliases),
        excludes: excludes.to_vec(),
        bundles: Vec::new(),
        allow_vanished: false,
        bundle_members: Default::default(),
        direct_requests: Vec::new(),
        kinds,
        source_kinds: Default::default(),
        item_clients: Default::default(),
        plugin_selection: selection.clone(),
        bundle_plugin_selections: Default::default(),
        selection,
        keep_unwithheld_edits: false,
        keep_recorded_excludes: false,
        keep_recorded_requirers: false,
        scope: at.scope,
    };

    print_scope_line(&at);

    print_install_progress(&parsed);
    match install_with_lockfile_cancellable(
        &parsed,
        &at.root,
        items,
        plugin_scope,
        &options,
        was_interrupted,
    ) {
        Ok(report) => {
            print_install_report(&report, source);
            print_excluded(&report);
            print_pack_only_skipped(&report.pack_only_skipped);
            print_adoption_notice(report.adopted.as_deref());
            print_selection_skipped(&report.selection_skipped);
            print_agent_tool_warnings(&report.agent_tool_warnings);
            print_plugin_results(&report);
            print_mcp_results(&report);
            print_kept_modified(&report.kept_modified);
            print_kept_excluded(&report.kept_excluded);
            for warning in &report.exclusion_cleanup_warnings {
                eprintln!("{} {warning}", style::warn("warning:"));
            }
            print_forced(&report.forced);
            if report.conflicts.is_empty() {
                EXIT_SUCCESS
            } else {
                print_conflicts(&report.conflicts);
                EXIT_ERROR
            }
        }
        Err(err) => {
            if let Some(unknown) = err.downcast_ref::<upskill::pipeline::UnknownExclude>() {
                print_error(unknown);
                return EXIT_USAGE;
            }
            print_adoption_after_error(&err);
            print_error_chain(&err);
            eprintln!();
            eprintln!("  hint: run 'upskill doctor' to check for inconsistencies");
            EXIT_ERROR
        }
    }
}

/// One line per destination that stopped the write of an item, then the
/// hint. Printed to stderr, so `-q/--quiet` does not hide it.
fn print_conflicts(conflicts: &[upskill::pipeline::FileConflict]) {
    for conflict in conflicts {
        let reason = &conflict.state;
        eprintln!(
            "skipped {} {}: {} {reason}",
            conflict.kind,
            conflict.name,
            slash_path(&conflict.path)
        );
    }
    eprintln!("Use --force to replace.");
}

/// One line per modified file that was kept instead of deleted. Printed to
/// stderr, so `-q/--quiet` does not hide it.
fn print_kept_modified(paths: &[PathBuf]) {
    for path in paths {
        eprintln!("kept modified file: {}", slash_path(path));
    }
}

/// One line per modified file of an excluded item that `add` kept instead
/// of removing. Printed to stderr, so `-q/--quiet` does not hide it.
fn print_kept_excluded(items: &[upskill::pipeline::KeptItem]) {
    for item in items {
        for path in &item.modified {
            eprintln!(
                "kept — excluded {} {}: {} was modified",
                item.kind,
                item.name,
                slash_path(path)
            );
        }
    }
}

/// Parse `--as` arguments. Direct: `"alt-name"`. Bundle: `"original=alias"`.
fn parse_alias_args(args: &[String]) -> Vec<(String, String)> {
    args.iter()
        .map(|a| {
            if let Some((from, to)) = a.split_once('=') {
                (from.to_string(), to.to_string())
            } else {
                (String::new(), a.to_string())
            }
        })
        .collect()
}

/// Interactive y/n prompt for bulk removal by source label. Returns
/// `true` to proceed. When stdin is not a TTY (CI / pipes), returns
/// `true` without prompting — bulk removal in non-interactive contexts
/// is the script author's responsibility, and blocking forever on a
/// non-existent stdin would be worse than the footgun we're guarding.
/// `--yes` short-circuits this entirely (callers check it first).
fn confirm_bulk_remove(label: &str) -> bool {
    use std::io::{BufRead, IsTerminal, Write};

    if !std::io::stdin().is_terminal() {
        return true;
    }

    eprint!(
        "{} remove every item from {}? [y/N] ",
        style::warn("warning:"),
        style::name(label)
    );
    let _ = std::io::stderr().flush();

    let stdin = std::io::stdin();
    let mut line = String::new();
    if stdin.lock().read_line(&mut line).is_err() {
        return false;
    }
    matches!(line.trim().to_lowercase().as_str(), "y" | "yes")
}

/// Stderr progress line for git-backed installs. The clone happens deep
/// in `pipeline.rs`, which is silent by contract — without a marker the
/// CLI looks frozen for the seconds a clone takes. Local-path installs
/// stay silent (sub-second latency, nothing to wait on).
fn print_install_progress(source: &InstallSource) {
    if style::is_quiet() {
        return;
    }
    match source {
        InstallSource::LocalPath(_) => {}
        InstallSource::Github(repo) => {
            eprintln!(
                "{} {}",
                style::dim("Cloning"),
                style::name(&format!("github:{}/{}", repo.owner, repo.name))
            );
        }
        InstallSource::Git(repo) => {
            eprintln!("{} {}", style::dim("Cloning"), style::name(&repo.url));
        }
    }
}

/// What a command does outside a git repository when no scope flag is passed.
enum NoFlag {
    Refuse,
    Global,
}

/// Why a scope could not be resolved.
enum ScopeError {
    /// Outside a git repository, with no flag, for a command that refuses to
    /// choose. Reported as a usage error.
    NeedsFlag {
        cwd: PathBuf,
    },
    /// The project scope was asked for while the current directory is the home
    /// directory, which is the root of the global scope. Reported as a usage
    /// error.
    ProjectIsHome,
    Other(anyhow::Error),
}

impl std::fmt::Display for ScopeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ScopeError::NeedsFlag { cwd } => write!(
                f,
                "not inside a git repository: pass --project to install into {}, or --global to install for every project of this user",
                cwd.display()
            ),
            ScopeError::ProjectIsHome => write!(
                f,
                "the current directory is the home directory, which is the root of the global scope: pass --global"
            ),
            ScopeError::Other(err) => write!(f, "{err}"),
        }
    }
}

impl ScopeError {
    fn exit_code(&self) -> i32 {
        match self {
            ScopeError::NeedsFlag { .. } | ScopeError::ProjectIsHome => EXIT_USAGE,
            ScopeError::Other(_) => EXIT_ERROR,
        }
    }
}

/// Resolve the scope and its root from the `-g/--global` and `-p/--project`
/// flags. The two flags are mutually exclusive at the clap layer.
///
/// - `--project` gives the current directory, regardless of git state.
/// - `--global` gives `$HOME`.
/// - Neither gives the current directory inside a git repository. Outside one,
///   `no_flag` decides: refuse, or use `$HOME`. A refusal in the home directory
///   is [`ScopeError::ProjectIsHome`], because `--project` is refused there.
///
/// The project scope is refused with [`ScopeError::ProjectIsHome`] when the
/// current directory is the home directory, because both scopes would then
/// share one lockfile.
fn resolve_scope(global: bool, project: bool, no_flag: NoFlag) -> Result<ScopeRoot, ScopeError> {
    let scope = if project {
        Scope::Project
    } else if global {
        Scope::Global
    } else if is_inside_git_repo() {
        Scope::Project
    } else {
        match no_flag {
            NoFlag::Global => Scope::Global,
            NoFlag::Refuse => {
                // `--project` would be refused here, so do not suggest it.
                project_scope_root()?;
                let cwd = std::env::current_dir()
                    .context("failed to get current directory")
                    .map_err(ScopeError::Other)?;
                return Err(ScopeError::NeedsFlag { cwd });
            }
        }
    };
    match scope {
        Scope::Project => project_scope_root(),
        Scope::Global => scope_root(scope).map_err(ScopeError::Other),
    }
}

/// The root of the project scope: the current directory. Fails with
/// [`ScopeError::ProjectIsHome`] when that directory is the home directory.
/// When the home directory is not known, there is nothing to compare with and
/// the current directory is accepted.
fn project_scope_root() -> Result<ScopeRoot, ScopeError> {
    let at = scope_root(Scope::Project).map_err(ScopeError::Other)?;
    if home_dir().is_some_and(|home| same_directory(&at.root, &home)) {
        return Err(ScopeError::ProjectIsHome);
    }
    Ok(at)
}

/// The root directory of a scope: the current directory or `$HOME`.
fn scope_root(scope: Scope) -> anyhow::Result<ScopeRoot> {
    let root = match scope {
        Scope::Project => std::env::current_dir().context("failed to get current directory")?,
        Scope::Global => home_dir()
            .ok_or_else(|| anyhow::anyhow!("HOME (or USERPROFILE on Windows) is not set"))?,
    };
    Ok(ScopeRoot { scope, root })
}

/// Print `scope: <scope> (<root>)` to stderr, unless `--quiet` is set.
fn print_scope_line(at: &ScopeRoot) {
    if !style::is_quiet() {
        eprintln!("scope: {} ({})", at.scope, at.root.display());
    }
}

/// Walk up from `cwd` looking for a `.git` entry (file or directory). Returns
/// `false` on any I/O error, so an unreadable `cwd` counts as outside a git
/// repository instead of stopping the command.
fn is_inside_git_repo() -> bool {
    let mut dir = match std::env::current_dir() {
        Ok(d) => d,
        Err(_) => return false,
    };
    loop {
        if dir.join(".git").exists() {
            return true;
        }
        if !dir.pop() {
            return false;
        }
    }
}

fn print_install_report(report: &InstallReport, source: &str) {
    if style::is_quiet() {
        return;
    }
    use std::collections::BTreeMap;

    // Items skipped because of a conflict were not written.
    let written: Vec<_> = report
        .items
        .iter()
        .filter(|item| {
            !report
                .conflicts
                .iter()
                .any(|c| c.kind == item.kind && c.name == item.name)
        })
        .collect();
    if report.written_files > 0 {
        println!(
            "{} {} files from {}",
            style::success("Installed"),
            report.written_files,
            style::dim(source)
        );
    }

    let mut grouped: BTreeMap<(ItemKind, String), Vec<&'static str>> = BTreeMap::new();
    for item in written {
        grouped
            .entry((item.kind, item.name.clone()))
            .or_default()
            .push(item.client.name());
    }
    for ((kind, name), clients) in grouped {
        let kind_label = match kind {
            ItemKind::Rule => "rule ",
            ItemKind::Skill => "skill",
            ItemKind::Agent => "agent",
        };
        println!(
            "  {} {:<32} → {}",
            style::dim(kind_label),
            style::name(&name),
            clients.join(", ")
        );
    }
    for (kind, name) in &report.removed_excluded {
        println!(
            "{} {} {}",
            style::error_label("removed — excluded"),
            style::dim(kind_label_of(*kind)),
            style::name(name)
        );
    }
}

/// One stderr line for each item that an exclude kept out of the run.
fn print_excluded(report: &InstallReport) {
    print_excluded_items(&report.excluded);
}

fn print_excluded_items(excluded: &[(ItemKind, String)]) {
    if style::is_quiet() {
        return;
    }
    for (kind, name) in excluded {
        eprintln!(
            "excluded {} {}",
            style::dim(kind_label_of(*kind)),
            style::name(name)
        );
    }
}

/// One stderr line for the hooks and LSP servers that the run skips.
fn print_pack_only_skipped(items: &[(PackOnlyKind, String)]) {
    if items.is_empty() || style::is_quiet() {
        return;
    }
    let parts: Vec<_> = PackOnlyKind::ALL
        .into_iter()
        .filter_map(|kind| {
            let count = items
                .iter()
                .filter(|(item_kind, _)| *item_kind == kind)
                .count();
            (count > 0).then(|| format!("{count} {}", kind.label()))
        })
        .collect();
    eprintln!(
        "skipped {}: only `upskill pack` writes them",
        parts.join(", ")
    );
}

fn kind_label_of(kind: ItemKind) -> &'static str {
    match kind {
        ItemKind::Rule => "rule",
        ItemKind::Skill => "skill",
        ItemKind::Agent => "agent",
    }
}

/// Tell the user which files the adoption of a `schema: 1` lockfile
/// recorded as unchanged. Adoption cannot tell an edited file from one an
/// earlier version wrote, so manual edits to these files are not protected.
/// Printed to stderr, so `-q/--quiet` does not hide it.
fn print_adoption_notice(adopted: Option<&[String]>) {
    let Some(paths) = adopted.filter(|p| !p.is_empty()) else {
        return;
    };
    eprintln!(
        "note: adopted {} files installed by an earlier upskill version as unchanged.",
        paths.len()
    );
    eprintln!("Manual edits made to these files before now are not protected:");
    for path in paths {
        eprintln!("  {path}");
    }
    eprintln!(
        "The schema 1 lockfile is copied to {}, unless that file already exists.",
        upskill::lockfile::SCHEMA1_BACKUP_NAME
    );
}

/// Print the adoption notice when `err` carries the paths of an adoption
/// that was saved before the error.
fn print_adoption_after_error(err: &anyhow::Error) {
    if let Some(adopted) = err.downcast_ref::<upskill::pipeline::AdoptedBeforeFailure>() {
        print_adoption_notice(Some(&adopted.paths));
    }
}

/// Warn about items skipped because the consumer's client selection
/// (ADR-0012) shares no client with the item's author `audience:`. Printed to
/// stderr so `-q/--quiet` (which suppresses informational stdout only) does
/// not hide it.
fn print_selection_skipped(names: &[String]) {
    for name in names {
        eprintln!(
            "{} skipped {} — its audience shares no client with the selected client(s)",
            style::warn("warning:"),
            style::name(name)
        );
    }
}

fn agent_tool_warning(warning: &upskill::pipeline::AgentToolWarning, name: &str) -> String {
    let names = warning
        .dropped
        .tools
        .iter()
        .map(|tool| {
            let value = serde_json::to_value(tool).expect("serialize tool capability");
            value.as_str().expect("tool capability name").to_string()
        })
        .collect::<Vec<_>>();
    let noun = if names.len() == 1 { "tool" } else { "tools" };
    let suffix = if warning.dropped.all_dropped {
        "; no tools key is written, so Copilot may allow every tool"
    } else {
        ""
    };
    format!(
        "agent {name}: the Copilot output drops the {noun} {}{suffix}",
        names.join(", ")
    )
}

fn print_agent_tool_warnings(warnings: &[upskill::pipeline::AgentToolWarning]) {
    for warning in warnings {
        eprintln!(
            "{} {}",
            style::warn("warning:"),
            agent_tool_warning(warning, &style::name(&warning.name).to_string())
        );
    }
}

/// Print plugin install results (success, skipped, failed) after an install.
/// Follows the warn-skip policy: CLI-not-found prints a warning with an
/// optional install URL; failures print the stderr output.
fn print_plugin_results(report: &InstallReport) {
    print_plugin_result_list(&report.plugin_results);
}

/// Print plugin install results: successes to stdout, manual steps, skips
/// and failures to stderr.
fn print_plugin_result_list(results: &[PluginResult]) {
    if style::is_quiet() || results.is_empty() {
        return;
    }

    use upskill::plugin::PluginOutcome;

    let successes: Vec<&PluginResult> = results.iter().filter(|r| r.outcome.is_success()).collect();
    let skipped: Vec<&PluginResult> = results
        .iter()
        .filter(|r| r.outcome.is_cli_not_found())
        .collect();
    let instructions: Vec<&PluginResult> = results
        .iter()
        .filter(|r| r.outcome.is_manual_instructions())
        .collect();
    let failures: Vec<&PluginResult> = results
        .iter()
        .filter(|r| {
            !r.outcome.is_success()
                && !r.outcome.is_cli_not_found()
                && !r.outcome.is_manual_instructions()
                && !r.outcome.is_unsupported_version()
        })
        .collect();

    if !successes.is_empty() {
        println!(
            "{} {} plugin(s) installed",
            style::success("Plugins:"),
            successes.len()
        );
        for r in &successes {
            println!(
                "  {} {} ({})",
                style::dim("plugin"),
                style::name(&r.name),
                r.client
            );
        }
    }

    for r in &instructions {
        let url = r.instructions_url.as_deref().unwrap_or(&r.identifier);
        let summary_lines = r
            .summary
            .as_deref()
            .map(|s| format!("\n        {}", s.trim().replace('\n', "\n        ")))
            .unwrap_or_default();
        eprintln!(
            "{} plugin {} ({}) \u{2014} manual step required{}",
            style::info("info:"),
            style::name(&r.name),
            r.client,
            summary_lines
        );
        eprintln!("        Instructions: {url}");
    }

    for r in &skipped {
        let url_hint = r
            .install_url
            .as_deref()
            .map(|u| format!(" — install manually: {u}"))
            .unwrap_or_default();
        eprintln!(
            "{} plugin {} skipped — {} CLI not found{}",
            style::warn("warning:"),
            style::name(&r.name),
            r.client,
            url_hint
        );
    }

    for r in results {
        if let PluginOutcome::UnsupportedVersion { required, found } = &r.outcome {
            eprintln!(
                "{} plugin {} skipped — {} or later is needed, found: {}",
                style::warn("warning:"),
                style::name(&r.name),
                required,
                found.as_deref().unwrap_or("no version")
            );
        }
    }

    for r in &failures {
        if let PluginOutcome::Failed { exit_code, stderr } = &r.outcome {
            eprintln!(
                "{} plugin {} ({}) failed (exit {:?}): {}",
                style::warn("warning:"),
                style::name(&r.name),
                r.client,
                exit_code,
                stderr.trim()
            );
        }
    }
}

/// Print MCP server configuration results after an install.
/// Success entries go to stdout; warnings (CLI-not-found, failure) go to stderr.
/// Env-var warnings are emitted for any required vars not set in the environment.
fn print_mcp_results(report: &InstallReport) {
    if style::is_quiet() || report.mcp_results.is_empty() {
        return;
    }

    use upskill::plugin::PluginOutcome;

    // A single MCP server fans out to one result per target, so its
    // `requires-env` warnings would otherwise repeat once per target. Warn
    // once per (server, var) — the env var is set in the shell, not per client.
    let mut warned_env: std::collections::HashSet<(&str, &str)> = std::collections::HashSet::new();

    for mr in &report.mcp_results {
        match &mr.outcome {
            PluginOutcome::Success => {
                println!(
                    "  {} MCP server '{}' for {}",
                    style::success("configured"),
                    mr.name,
                    mr.client
                );
            }
            PluginOutcome::CliNotFound => {
                eprintln!(
                    "{} {} CLI not found and no config target; skipped MCP '{}'.",
                    style::warn("warning:"),
                    mr.client,
                    mr.name
                );
            }
            PluginOutcome::Failed { stderr, exit_code } => {
                eprintln!(
                    "{} failed to configure MCP '{}' for {} (exit {:?}): {}",
                    style::warn("warning:"),
                    mr.name,
                    mr.client,
                    exit_code,
                    stderr.trim()
                );
            }
            PluginOutcome::ManualInstructions | PluginOutcome::UnsupportedVersion { .. } => {}
        }
        for var in &mr.requires_env {
            if std::env::var_os(var).is_none() && warned_env.insert((&mr.name, var)) {
                eprintln!(
                    "{} MCP '{}' needs env var '{}'; it is not set in your environment.",
                    style::warn("warning:"),
                    mr.name,
                    var
                );
            }
        }
    }
}

fn run_remove(
    names: &[String],
    source: Option<&str>,
    global: bool,
    project: bool,
    yes: bool,
    force: bool,
) -> i32 {
    let filter = match (names.is_empty(), source) {
        (true, Some(s)) => RemoveFilter::BySource(s.to_string()),
        (false, None) => RemoveFilter::ByNames(names.to_vec()),
        (true, None) => {
            print_error("nothing to remove — pass one or more item names, or `--source <label>`");
            return EXIT_USAGE;
        }
        (false, Some(_)) => {
            print_error("`--source` and item names are mutually exclusive");
            return EXIT_USAGE;
        }
    };

    let at = match resolve_scope(global, project, NoFlag::Global) {
        Ok(at) => at,
        Err(err) => {
            print_error(&err);
            return err.exit_code();
        }
    };

    if let RemoveFilter::BySource(label) = &filter {
        if !yes && !confirm_bulk_remove(label) {
            eprintln!("aborted");
            return EXIT_SUCCESS;
        }
    }

    print_scope_line(&at);
    match remove(&at, filter, force) {
        Ok(report) => {
            print_adoption_notice(report.adopted.as_deref());
            print_remove_report(&report);
            for item in &report.items {
                print_kept_modified(&item.kept_modified);
            }
            for path in &report.kept_unrecorded {
                eprintln!("kept unrecorded file: {}", slash_path(path));
            }
            print_kept_opencode_modules(&report.kept_opencode_modules);
            EXIT_SUCCESS
        }
        Err(err) => {
            print_adoption_after_error(&err);
            print_error_chain(&err);
            print_failure_hints(&err, &at, names);
            EXIT_ERROR
        }
    }
}

fn print_kept_opencode_modules(modules: &std::collections::BTreeSet<String>) {
    for module in modules {
        eprintln!(
            "opencode plugin {module} stays in the global opencode config; run `opencode plugin remove {module}` if no other project uses it"
        );
    }
}

/// The hints after a failed `update` or `remove`. When the error is
/// `not in lockfile`, prints one line for each named item that the current
/// scope's lockfile does not hold and the other scope's lockfile holds. When
/// there is no such item, prints the `upskill doctor` hint.
fn print_failure_hints(err: &anyhow::Error, at: &ScopeRoot, names: &[String]) {
    let other = at.scope.other();
    let not_in_lockfile = err
        .chain()
        .any(|c| c.to_string().starts_with("not in lockfile:"));
    let found = match scope_root(other) {
        Ok(other_root) if not_in_lockfile && !same_directory(&other_root.root, &at.root) => {
            let here = installed_names(&at.root, names);
            let unknown: Vec<String> = names
                .iter()
                .filter(|n| !here.contains(n))
                .cloned()
                .collect();
            let held = installed_names(&other_root.root, &unknown);
            Some((other_root, held))
        }
        _ => None,
    };
    eprintln!();
    match found {
        Some((other_root, held)) if !held.is_empty() => {
            for name in held {
                eprintln!(
                    "  hint: '{name}' is installed in the {other} scope ({}); pass --{other}",
                    other_root.root.display()
                );
            }
        }
        _ => eprintln!("  hint: run 'upskill doctor' to check for inconsistencies"),
    }
}

fn print_remove_report(report: &RemoveReport) {
    if style::is_quiet() {
        return;
    }
    if report.items.is_empty() {
        println!("no matching items in lockfile");
        return;
    }
    println!(
        "{} {} item(s)",
        style::success("Removed"),
        report.items.len()
    );
    for item in &report.items {
        let kind_label = match item.kind {
            ItemKind::Rule => "rule ",
            ItemKind::Skill => "skill",
            ItemKind::Agent => "agent",
        };
        println!(
            "  {} {:<32} {}",
            style::dim(kind_label),
            style::name(&item.name),
            style::dim(&format!("({} file(s))", item.deleted_files.len())),
        );
    }
}

/// `update` inputs grouped into one struct to keep the call under
/// clippy's `too_many_arguments` bar (AGENTS.md).
struct UpdateArgs<'a> {
    names: &'a [String],
    dry_run: bool,
    /// `--check`: report the available updates and change nothing.
    check: bool,
    /// `--notice`: print the session notice of available updates.
    notice: bool,
    /// `--repeat`: with `--notice`, print a set also when it was printed.
    repeat: bool,
    yes: bool,
    global: bool,
    project: bool,
    /// `--force`: replace modified and unowned files.
    force: bool,
    flag_clients: Vec<SelectedClient>,
}

/// Exit code of an applied update: 1 when an item was skipped because of
/// modified or unowned files, 0 otherwise. Prints the kept files and the
/// skipped files to stderr.
fn finish_update(report: &UpdateReport) -> i32 {
    print_kept_modified(&report.kept_modified);
    if print_skipped(report) {
        eprintln!("Use --force to replace.");
        EXIT_ERROR
    } else {
        EXIT_SUCCESS
    }
}

/// Print to stderr one `skipped` line per file of each item with status
/// [`UpdateStatus::SkippedModified`]. Returns true when there is such an
/// item.
fn print_skipped(report: &UpdateReport) -> bool {
    let mut skipped = false;
    for item in &report.items {
        if let UpdateStatus::SkippedModified { files } = &item.status {
            skipped = true;
            for path in files {
                eprintln!(
                    "skipped {} {}: {} was modified or is not managed by upskill",
                    item.kind,
                    item.name,
                    slash_path(path)
                );
            }
        }
    }
    skipped
}

/// Print to stderr a diagnostic for each source that `update` skipped, with its
/// label and the cause, also with `--quiet`: ``source `<label>` could not be
/// fetched and was skipped: <error>`` for a source that could not be
/// fetched, and ``source `<label>` was skipped: <reason>`` for a source that
/// requires an item of a skipped source. Indent non-blank continuation lines.
fn print_skipped_sources(sources: &[SkippedSource]) {
    for skipped in sources {
        let what = match skipped.cause {
            upskill::pipeline::SkipCause::Unreachable => "could not be fetched and was skipped",
            upskill::pipeline::SkipCause::RequiresSkipped => "was skipped",
        };
        let mut lines = skipped.error.lines();
        eprintln!(
            "{} source `{}` {what}: {}",
            style::error_label("error:"),
            skipped.source,
            lines.next().unwrap_or_default()
        );
        for line in lines.filter(|line| !line.trim().is_empty()) {
            eprintln!("  {line}");
        }
    }
}

/// Print the count and paths of files written or deleted.
fn print_changed_files(paths: &[PathBuf]) {
    println!(
        "{} {} file(s) written or deleted",
        style::success("Changed"),
        paths.len()
    );
    for path in paths {
        println!("  {}", slash_path(path));
    }
}

/// The text of a path relative to the install root. On Windows, each `\` is
/// printed as `/` so that the line is the same on every platform. On Unix,
/// `\` can be part of a file name.
fn slash_path(path: &std::path::Path) -> String {
    let text = path.display().to_string();
    #[cfg(windows)]
    let text = text.replace('\\', "/");
    text
}

fn run_update(args: UpdateArgs) -> i32 {
    let UpdateArgs {
        names,
        dry_run,
        check,
        notice,
        repeat,
        yes,
        global,
        project,
        force,
        flag_clients,
    } = args;
    if notice {
        return run_update_notice(repeat);
    }
    if check {
        return run_update_check(names, global, project);
    }
    let at = match resolve_scope(global, project, NoFlag::Global) {
        Ok(at) => at,
        Err(err) => {
            print_error(&err);
            return err.exit_code();
        }
    };

    let plugin_scope = PluginScope::of(at.scope);
    let is_global = at.scope == Scope::Global;
    if let Err(code) = migrate_configs(is_global, dry_run) {
        return code;
    }
    let selection = match resolve_selection(&flag_clients, project_config_root(is_global), dry_run)
    {
        Ok(selection) => selection,
        Err(err) => {
            print_error_chain(&err);
            return EXIT_ERROR;
        }
    };

    print_scope_line(&at);

    let terminal = !dry_run && !yes && std::io::IsTerminal::is_terminal(&std::io::stdin());
    let mut apply_all = ApplyAll;
    let mut dry = DryRunObserver::default();
    let mut ask = TerminalObserver::default();
    let observer: &mut dyn UpdateObserver = if dry_run {
        &mut dry
    } else if terminal {
        &mut ask
    } else {
        &mut apply_all
    };
    let result = update(
        &at,
        names,
        plugin_scope,
        &selection,
        force,
        dry_run,
        observer,
    );
    match result {
        Ok(report) => {
            print_excluded_items(&report.excluded);
            print_pack_only_skipped(&report.pack_only_skipped);
            print_selection_skipped(&report.details.selection_skipped);
            if !dry_run {
                for warning in &report.details.agent_tool_warnings {
                    if !ask.previewed_tool_warnings.contains(warning) {
                        print_agent_tool_warnings(std::slice::from_ref(warning));
                    }
                }
            }
            // The plugin results of the run, with any outcome: the plugin step
            // of each applied source and the plugin repair (issue #229).
            print_plugin_result_list(&report.plugin_results);
            // A dry run writes no file, also not the notice cache.
            if !dry_run {
                print_kept_opencode_modules(&report.kept_opencode_modules);
                if let Some(path) = notice_cache_path() {
                    notice::mark_current_in_file(&path, &at.root, &notice::current_items(&report));
                }
            }
            let code = if dry_run {
                print_update_report(&report, true);
                EXIT_SUCCESS
            } else if terminal {
                finish_terminal_update(&report)
            } else {
                print_update_report(&report, false);
                print_adoption_notice(report.adopted.as_deref());
                finish_update(&report)
            };
            if !report.skipped_sources.is_empty() {
                if !ask.skipped_sources_printed {
                    print_skipped_sources(&report.skipped_sources);
                }
                EXIT_ERROR
            } else {
                code
            }
        }
        Err(err) => {
            // A terminal run prints the adoption notice before the block of
            // the source that adopted; it is not printed a second time.
            if !ask.notice_printed {
                print_adoption_after_error(&err);
            }
            if let Some(skipped) = err
                .downcast_ref::<upskill::pipeline::SkippedBeforeFailure>()
                .filter(|_| !ask.skipped_sources_printed)
            {
                print_skipped_sources(&skipped.sources);
            }
            print_error_chain(&err);
            print_failure_hints(&err, &at, names);
            EXIT_ERROR
        }
    }
}

/// The time that `update --check` spends on the lookups of all sources.
const CHECK_TIME_LIMIT: Duration = Duration::from_secs(10);

/// `update --check`: report the sources of the selected scopes that have a
/// newer version. Changes no file. A source that cannot be checked is
/// reported and does not change the exit code.
fn run_update_check(names: &[String], global: bool, project: bool) -> i32 {
    let roots = match report_scopes(global, project) {
        Ok(roots) => roots,
        Err(ScopeError::Other(err)) => {
            print_error_chain(&err);
            return EXIT_ERROR;
        }
        Err(err) => {
            print_error(&err);
            return err.exit_code();
        }
    };
    let deadline = Instant::now() + CHECK_TIME_LIMIT;
    match check_scopes(&roots, names, deadline, &mut GitRemote) {
        Ok(checks) => {
            print_check(&checks);
            EXIT_SUCCESS
        }
        Err(err) => {
            print_error_chain(&err);
            EXIT_ERROR
        }
    }
}

/// The time that `update --notice` spends on the lookups of all sources.
const NOTICE_TIME_LIMIT: Duration = Duration::from_secs(5);

/// `update --notice`: print one line for each scope whose set of available
/// updates was not reported yet, or, with `repeat`, that has available
/// updates. Exits with code 0 in every case after the
/// arguments are parsed, also on an interrupt (see
/// [`install_notice_signal_handler`]). A failed step prints nothing and writes
/// nothing to stderr. Under `--quiet`, the checks and the cache update run,
/// and no line is printed or marked as reported.
/// A run exits without output if it finds a lock dated less than 60 seconds
/// before or after the current time. For a lock dated at least 60 seconds
/// before or after the current time, it checks the observed token before
/// removing the lock, then retries creation once.
fn run_update_notice(repeat: bool) -> i32 {
    let _ = notice_lines(repeat);
    EXIT_SUCCESS
}

fn notice_lines(repeat: bool) -> Option<()> {
    let cache_path = notice_cache_path()?;
    let _run_lock = match notice::acquire_run_lock(
        &cache_path.with_file_name(notice::LOCK_FILE_NAME),
        std::time::SystemTime::now(),
    ) {
        notice::LockAttempt::Held(lock) => Some(lock),
        notice::LockAttempt::Busy => return Some(()),
        notice::LockAttempt::Unavailable => None,
    };
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .ok()?
        .as_secs();
    // When the scope roots cannot be determined or a due lockfile cannot be
    // parsed, the scopes are left out of this run: no scope line prints and no
    // scope entry changes. The release check still runs (issue #650).
    let mut roots: Vec<ScopeRoot> = report_scopes_with_note(false, false, false)
        .map(|roots| {
            roots
                .into_iter()
                .filter(|at| has_lockfile(&at.root))
                .collect()
        })
        .unwrap_or_default();
    let mut cache = notice::NoticeCache::load(&cache_path);
    let mut due: Vec<ScopeRoot> = roots
        .iter()
        .filter(|at| notice::needs_check(&cache, &at.root, now))
        .cloned()
        .collect();
    let mut deadline: Option<Instant> = None;
    if !due.is_empty() {
        let deadline = *deadline.insert(Instant::now() + NOTICE_TIME_LIMIT);
        match check_scopes(&due, &[], deadline, &mut GitRemote) {
            Ok(checks) => {
                for check in checks {
                    notice::record_check(
                        &mut cache,
                        &check.root,
                        notice::update_set(&check),
                        notice::reached(&check),
                        now,
                    );
                }
            }
            Err(_) => {
                roots.clear();
                due.clear();
            }
        }
    }
    if !style::is_quiet() {
        for at in &roots {
            if let Some(line) = notice::decide(&mut cache, at.scope, &at.root, repeat) {
                // A closed pipe is not an error of the notice.
                let _ = writeln!(std::io::stdout().lock(), "{line}");
            }
        }
    }
    let recommend_root = recommend_project_root();
    if let Some(root) = &recommend_root {
        for line in recommend_lines(&mut cache, root, repeat, now, &mut deadline) {
            let _ = writeln!(std::io::stdout().lock(), "{line}");
        }
    }
    notice::refresh_release(&mut cache, now);
    let release_line = if style::is_quiet() {
        None
    } else {
        upskill::release::parse_version(env!("CARGO_PKG_VERSION"))
            .and_then(|current| notice::decide_release(&mut cache, current, repeat))
    };
    if let Some(line) = release_line {
        let _ = writeln!(std::io::stdout().lock(), "{line}");
    }
    // The lookups can take seconds, and another run may have saved meanwhile:
    // apply the roots of this run onto the file as it is now.
    // The entry of a root without a lockfile is not handled here: `prune`
    // removes it.
    let handled: Vec<PathBuf> = roots.iter().map(|at| at.root.clone()).collect();
    let fresh = notice::NoticeCache::load(&cache_path);
    let checked: Vec<PathBuf> = due.iter().map(|at| at.root.clone()).collect();
    let mut merged = notice::merge_roots(fresh.clone(), &cache, &handled, &checked);
    if let Some(root) = &recommend_root {
        notice::merge_recommend(&mut merged, &cache, root);
    }
    notice::prune(&mut merged, has_lockfile, has_manifest);
    if merged != fresh {
        let _ = merged.save(&cache_path);
    }
    Some(())
}

/// The project root whose manifest the notice reads: the current directory,
/// when it is not the home directory and holds an `upskill.toml`. It needs no
/// lockfile, and no parent directory is searched.
fn recommend_project_root() -> Option<PathBuf> {
    let project = scope_root(Scope::Project).ok()?.root;
    if let Ok(global) = scope_root(Scope::Global) {
        if same_directory(&project, &global.root) {
            return None;
        }
    }
    has_manifest(&project).then_some(project)
}

/// The recommendation lines of the manifest in `root`, and the cache change
/// that goes with them. Bundle misses come from the global lockfile at every
/// run. The plugin checks run when due, share the notice deadline, and cache
/// only the ids of the missing plugins; a failed or timed-out check keeps the
/// earlier result of that plugin, and a check that gave no answer at all is not
/// recorded, so that the next run tries again. A malformed manifest or config, or an
/// unreadable lockfile, gives no line.
fn recommend_lines(
    cache: &mut notice::NoticeCache,
    root: &std::path::Path,
    repeat: bool,
    now: u64,
    deadline: &mut Option<Instant>,
) -> Vec<String> {
    use upskill::plugin::{
        check_claude_plugin_installed_until, check_copilot_plugin_installed_until,
    };
    use upskill::recommend::{PluginClient, missing_bundles, missing_plugins, plugin_targets};
    let global_root = scope_root(Scope::Global).ok().map(|at| at.root);
    let Ok(Some(manifest)) = upskill::manifest::load_manifest(root) else {
        return Vec::new();
    };
    let Ok(config) = config::load_config(global_root.as_deref(), Some(root)) else {
        return Vec::new();
    };
    let lock = match &global_root {
        Some(global) => match upskill::lockfile::Lockfile::load(global) {
            Ok(lock) => Some(lock),
            Err(_) => return Vec::new(),
        },
        None => None,
    };
    let mut missing = missing_bundles(&manifest.recommend, lock.as_ref());
    let targets = plugin_targets(&manifest.recommend, &config.clients);
    if !targets.is_empty() {
        if notice::needs_plugin_check(cache, root, now) {
            let limit = *deadline.get_or_insert_with(|| Instant::now() + NOTICE_TIME_LIMIT);
            let results: Vec<(String, notice::PluginProbe)> = targets
                .iter()
                .map(|(client, plugin)| {
                    let result = match client {
                        PluginClient::Claude => check_claude_plugin_installed_until(
                            &plugin.name,
                            PluginScope::User,
                            limit,
                        ),
                        PluginClient::Copilot => {
                            check_copilot_plugin_installed_until(&plugin.name, limit)
                        }
                    };
                    let probe = if result.is_installed() {
                        notice::PluginProbe::Present
                    } else if result.is_not_installed() {
                        notice::PluginProbe::Missing
                    } else if result.is_cli_not_found() {
                        notice::PluginProbe::CliNotFound
                    } else {
                        notice::PluginProbe::Unknown
                    };
                    (upskill::recommend::plugin_id(*client, plugin), probe)
                })
                .collect();
            if notice::plugin_check_answered(&results) {
                let previous = notice::cached_missing_plugins(cache, root);
                notice::record_plugin_check(
                    cache,
                    root,
                    notice::plugin_ids_after_check(&previous, &results),
                    now,
                );
            }
        }
        let cached = notice::cached_missing_plugins(cache, root);
        // An id whose entry left the manifest finds no target and drops out.
        missing.extend(
            missing_plugins(&targets, |_, _| Some(false))
                .into_iter()
                .filter(|m| cached.contains(&m.id)),
        );
    }
    if style::is_quiet() {
        return Vec::new();
    }
    notice::decide_recommend(cache, root, &missing, repeat)
}

/// True when the directory `root` holds an `upskill.toml`.
fn has_manifest(root: &std::path::Path) -> bool {
    root.join(upskill::manifest::MANIFEST_FILE_NAME).is_file()
}

/// True when the directory `root` holds a lockfile.
fn has_lockfile(root: &std::path::Path) -> bool {
    root.join(upskill::lockfile::LOCKFILE_NAME).is_file()
}

/// The cache file of the notice. `None` when no cache directory is known, so
/// that no file is written relative to the current directory.
fn notice_cache_path() -> Option<PathBuf> {
    Some(index::known_cache_root()?.join(notice::CACHE_FILE_NAME))
}

/// The width of the status label column of `update --check`.
const CHECK_LABEL_WIDTH: usize = 18;

/// The first 7 characters of a commit.
fn short_commit(commit: &str) -> String {
    commit.chars().take(7).collect()
}

/// Print the result of `update --check` to stdout, unless `--quiet` is set.
fn print_check(checks: &[ScopedCheck]) {
    if style::is_quiet() {
        return;
    }
    for check in checks {
        println!("{} ({}):", check.scope, check.root.display());
        if check.sources.is_empty() {
            println!("  nothing installed");
            continue;
        }
        let mut printed = false;
        for source in &check.sources {
            let (label, detail) = match &source.status {
                SourceStatus::UpToDate => continue,
                SourceStatus::UpdateAvailable { from, to } => {
                    let detail = match (from, to) {
                        (Some(from), Some(to)) => {
                            format!(
                                "{}  {} -> {}",
                                source.source,
                                short_commit(from),
                                short_commit(to)
                            )
                        }
                        _ => source.source.clone(),
                    };
                    ("update available", detail)
                }
                SourceStatus::PinnedToCommit => ("pinned to a commit", source.source.clone()),
                SourceStatus::NoRecordedCommit => (
                    "no recorded commit",
                    format!("{}: run \"upskill update\" once", source.source),
                ),
                SourceStatus::NotReachable { reason } => {
                    ("not reachable", format!("{}: {reason}", source.source))
                }
                SourceStatus::NotChecked => ("not checked", source.source.clone()),
            };
            printed = true;
            println!("  {label:<CHECK_LABEL_WIDTH$}  {detail}");
            for (kind, name) in &source.items {
                if let Some(rename) = source
                    .renames
                    .iter()
                    .find(|rename| rename.kind == *kind && rename.old_name == *name)
                {
                    println!("    {kind} {} — renamed from {name}", rename.name);
                } else {
                    println!("    {kind} {name}");
                }
            }
        }
        if !printed {
            println!("  up to date");
        }
    }
    let total: usize = checks.iter().map(ScopedCheck::update_count).sum();
    if total == 0 {
        println!("No updates available.");
        return;
    }
    let mut commands = Vec::new();
    for (scope, command) in [
        (Scope::Project, "upskill update"),
        (Scope::Global, "upskill update --global"),
    ] {
        if checks
            .iter()
            .any(|c| c.scope == scope && c.update_count() > 0)
        {
            commands.push(format!("\"{command}\""));
        }
    }
    println!(
        "{total} {} available. Run {}.",
        if total == 1 { "update" } else { "updates" },
        commands.join(" and ")
    );
}

/// The last line of `update --dry-run`.
const DRY_RUN_LAST_LINE: &str = "Each block is computed for the current state; a later block does not include the effect of an earlier one.";

/// The `update` observer for `--yes` and for a run without a terminal:
/// applies every source, also one without a change, so that its plugin and
/// MCP steps run. After an interrupt it stops before the next source.
/// Prints nothing.
struct ApplyAll;

impl UpdateObserver for ApplyAll {
    fn preview(&mut self, _preview: &SourcePreview) -> SourceDecision {
        // After an interrupt during the apply of a source, apply no other
        // source.
        if was_interrupted() {
            SourceDecision::Stop
        } else {
            SourceDecision::Apply
        }
    }

    fn applied(&mut self, _result: &SourceResult) {}

    fn interrupted(&self) -> bool {
        was_interrupted()
    }
}

/// The `update` observer for `--dry-run`: prints the block of each source
/// and applies nothing. The totals are printed after the run.
#[derive(Default)]
struct DryRunObserver {
    blocks: usize,
}

impl UpdateObserver for DryRunObserver {
    fn preview(&mut self, preview: &SourcePreview) -> SourceDecision {
        print_block(preview, &mut self.blocks);
        SourceDecision::Skip
    }

    fn applied(&mut self, _result: &SourceResult) {}

    fn interrupted(&self) -> bool {
        was_interrupted()
    }
}

/// The `update` observer for a terminal without `--yes`. It prints the
/// skipped-source diagnostics before any source block or question. For each
/// source it prints the adoption notice when the source adopted a `schema: 1`
/// lockfile, then the block of the source. For a source with changes it
/// asks `Apply? [y/N/q]` on stderr and reads one line; see [`parse_answer`].
/// A source without changes is not applied and is not asked about. After
/// an applied source it prints the result line ([`render_result`]).
///
/// Ctrl-C while the question waits exits with code 130 at once. After an
/// interrupt during the apply of a source, it returns
/// [`SourceDecision::Stop`] before the next block; the run exits with
/// code 130.
///
/// With `--quiet`, the blocks and the result lines are not printed, and the
/// question names the source: `Apply changes from <source>? [y/N/q]`. The
/// adoption notice and dropped tool warnings are printed in both cases.
#[derive(Default)]
struct TerminalObserver {
    blocks: usize,
    /// Warnings already shown before a prompt.
    previewed_tool_warnings: Vec<upskill::pipeline::AgentToolWarning>,
    /// True after the adoption notice was printed.
    notice_printed: bool,
    /// True after the skipped-source lines were printed.
    skipped_sources_printed: bool,
}

impl UpdateObserver for TerminalObserver {
    fn skipped_sources(&mut self, sources: &[SkippedSource]) {
        print_skipped_sources(sources);
        self.skipped_sources_printed = true;
    }

    fn preview(&mut self, preview: &SourcePreview) -> SourceDecision {
        use std::io::{BufRead, Write};

        // After an interrupt during the apply of a source, show and apply no
        // other source.
        if was_interrupted() {
            return SourceDecision::Stop;
        }
        if let Some(paths) = preview.adopted.as_deref().filter(|p| !p.is_empty()) {
            print_adoption_notice(Some(paths));
            self.notice_printed = true;
        }
        print_block(preview, &mut self.blocks);
        self.previewed_tool_warnings
            .extend(preview.details.agent_tool_warnings.iter().cloned());
        if !preview.has_changes() {
            return SourceDecision::Skip;
        }
        // The flag is set before the question is printed, so that an
        // interrupt after the question is visible always exits at once. The
        // stderr lock is held until the question is flushed, so that the
        // newline of the signal handler comes after the question.
        let mut err = std::io::stderr().lock();
        WAITING_FOR_ANSWER.store(true, Ordering::SeqCst);
        // An interrupt received before the flag was set did not exit.
        if was_interrupted() {
            WAITING_FOR_ANSWER.store(false, Ordering::SeqCst);
            return SourceDecision::Stop;
        }
        let _ = if style::is_quiet() {
            write!(err, "Apply changes from {}? [y/N/q] ", preview.source)
        } else {
            write!(err, "Apply? [y/N/q] ")
        };
        let _ = err.flush();
        drop(err);
        let mut line = String::new();
        let read = std::io::stdin().lock().read_line(&mut line);
        WAITING_FOR_ANSWER.store(false, Ordering::SeqCst);
        if was_interrupted() {
            return SourceDecision::Stop;
        }
        let answer = match read {
            Ok(0) | Err(_) => {
                // End the question line, which the user did not end.
                eprintln!();
                None
            }
            Ok(_) => Some(line.as_str()),
        };
        parse_answer(answer)
    }

    fn applied(&mut self, result: &SourceResult) {
        if !style::is_quiet() {
            println!("{}", render_result(result));
        }
    }

    fn interrupted(&self) -> bool {
        was_interrupted()
    }
}

/// The decision for one answer to `Apply? [y/N/q]`. `None` is end of
/// input or a read error. Letter case and surrounding white space are
/// ignored.
fn parse_answer(line: Option<&str>) -> SourceDecision {
    let Some(line) = line else {
        return SourceDecision::Stop;
    };
    match line.trim().to_lowercase().as_str() {
        "y" | "yes" => SourceDecision::Apply,
        "q" | "quit" => SourceDecision::Stop,
        _ => SourceDecision::Skip,
    }
}

/// Print the block of one source to stdout, after an empty line when it is
/// not the first block. With `--quiet`, only dropped tool warnings are
/// printed, on stderr.
fn print_block(preview: &SourcePreview, blocks: &mut usize) {
    if style::is_quiet() {
        print_agent_tool_warnings(&preview.details.agent_tool_warnings);
        return;
    }
    if *blocks > 0 {
        println!();
    }
    *blocks += 1;
    for (i, line) in render_block(preview).iter().enumerate() {
        if i == 0 {
            println!("{}", style::name(line));
        } else if line.starts_with("  skip ") || line.starts_with("  warning: ") {
            println!("{}", style::warn(line));
        } else if line == "  up to date" {
            println!("{}", style::dim(line));
        } else {
            println!("{line}");
        }
    }
}

/// The block of one source, without colour. The source label comes first,
/// followed by item lines and removal hints, dropped tool warnings, audience
/// skips, removed and updated bundle records, plugin and MCP server lines, and
/// hand-shake file lines. The block says `up to date` when there are none of these lines.
/// The block ends with one `kept modified file` line per note.
///
/// An item line names each modified file that is kept, each file that
/// `--force` replaces or deletes, and for `skip` each file that causes the
/// skip. Other files that are written or deleted are counted, not named.
fn render_block(preview: &SourcePreview) -> Vec<String> {
    let mut lines = vec![preview.source.clone()];
    for item in &preview.items {
        if item.action == PreviewAction::Remove
            && preview
                .details
                .renames
                .iter()
                .any(|rename| rename.kind == item.kind && rename.old_name == item.name)
        {
            continue;
        }
        let rename = preview
            .details
            .renames
            .iter()
            .find(|rename| rename.kind == item.kind && rename.name == item.name);
        let mut combined = item.clone();
        if let Some(rename) = rename {
            if let Some(old) = preview.items.iter().find(|old| {
                old.kind == rename.kind
                    && old.name == rename.old_name
                    && old.action == PreviewAction::Remove
            }) {
                combined.delete.extend(old.delete.iter().cloned());
                combined
                    .kept_modified
                    .extend(old.kept_modified.iter().cloned());
                combined.forced.extend(old.forced.iter().cloned());
            }
        }
        let mut line = render_item(&combined);
        if let Some(rename) = rename {
            line.push_str(&format!(", renamed from {}", rename.old_name));
        }
        lines.push(line);
        if item.action == PreviewAction::Remove {
            lines.extend(
                preview
                    .details
                    .hints
                    .iter()
                    .filter(|hint| hint.removed_kind == item.kind && hint.removed_name == item.name)
                    .map(render_removal_hint),
            );
        }
    }
    for warning in &preview.details.agent_tool_warnings {
        lines.push(format!(
            "  warning: {}",
            agent_tool_warning(warning, &warning.name)
        ));
    }
    for name in &preview.details.selection_skipped {
        lines.push(format!(
            "  skipped {name} — its audience shares no client with the selected client(s)"
        ));
    }
    for name in &preview.vanished_bundles {
        lines.push(format!(
            "  {:<8} bundle {name}   no longer in source ({})",
            "remove", preview.source
        ));
    }
    for change in &preview.bundle_changes {
        lines.push(match change {
            PreviewBundleChange::RecordBundle { name } => {
                format!("  {:<8} bundle {name}   lockfile record", "update")
            }
            PreviewBundleChange::InstallPlugin { name, client } => {
                format!("  install plugin {name} ({client})")
            }
            PreviewBundleChange::AddMcpServer { name, client } => {
                format!("  add MCP server {name} ({client})")
            }
        });
    }
    for path in &preview.handshake {
        lines.push(format!("  {:<8} {}", "write", slash_path(path)));
    }
    if preview.items.is_empty()
        && preview.details.selection_skipped.is_empty()
        && preview.handshake.is_empty()
        && preview.bundle_changes.is_empty()
        && preview.vanished_bundles.is_empty()
    {
        lines.push("  up to date".to_string());
    }
    for path in &preview.kept_notes {
        lines.push(format!("  kept modified file: {}", slash_path(path)));
    }
    lines
}

fn render_removal_hint(hint: &upskill::pipeline::RemovalHint) -> String {
    format!(
        "  hint: {} {} is in the source and not installed: {}",
        hint.kind, hint.name, hint.add_command
    )
}

/// One item line of a block; see [`render_block`].
fn render_item(item: &upskill::pipeline::PreviewItem) -> String {
    let word = match item.action {
        PreviewAction::Update => "update",
        PreviewAction::Complete => "complete",
        PreviewAction::Remove => "remove",
        PreviewAction::Skip => "skip",
    };
    let mut details: Vec<String> = Vec::new();
    match item.action {
        PreviewAction::Remove => details.push("no longer in source".to_string()),
        PreviewAction::Skip => details.push(format!(
            "modified or not managed by upskill: {}",
            item.blocking
                .iter()
                .map(|p| slash_path(p))
                .collect::<Vec<_>>()
                .join(", ")
        )),
        PreviewAction::Update | PreviewAction::Complete => {}
    }
    let counted: std::collections::BTreeSet<&PathBuf> = item
        .write
        .iter()
        .chain(&item.delete)
        .filter(|path| !item.forced.contains(path))
        .collect();
    match counted.len() {
        0 => {}
        1 => details.push("1 file".to_string()),
        n => details.push(format!("{n} files")),
    }
    for path in &item.kept_modified {
        if item.action == PreviewAction::Remove {
            details.push(format!("keeps modified {}", slash_path(path)));
        } else {
            details.push(format!(
                "keeps modified {} (no longer produced)",
                slash_path(path)
            ));
        }
    }
    for path in &item.forced {
        // A forced path of a removed item, or one that the update deletes,
        // is deleted; any other forced path is replaced.
        let lost = if item.action == PreviewAction::Remove || item.delete.contains(path) {
            "deletes"
        } else {
            "replaces"
        };
        details.push(format!("{lost} {} (--force)", slash_path(path)));
    }
    if item.record_only {
        details.push("record only".to_string());
    }
    let line = format!(
        "  {word:<8} {} {}   {}",
        item.kind,
        item.name,
        details.join(", ")
    );
    line.trim_end().to_string()
}

/// The result line printed after a source was applied: the non-zero counts
/// of `<n> updated`, `<n> moved to the current layout`, `<n> completed`, `<n> removed`, `<n> skipped`,
/// `<n> modified file(s) kept` and `<n> file(s) changed`, separated by
/// `, `, or `applied` when every count is 0.
fn render_result(result: &SourceResult) -> String {
    let mut parts = Vec::new();
    for (n, what) in [
        (result.updated, "updated"),
        (result.moved, "moved to the current layout"),
        (result.completed, "completed"),
        (result.removed, "removed"),
        (result.skipped, "skipped"),
    ] {
        if n > 0 {
            parts.push(format!("{n} {what}"));
        }
    }
    if result.kept_modified > 0 {
        parts.push(format!("{} modified file(s) kept", result.kept_modified));
    }
    if result.changed_files > 0 {
        parts.push(format!("{} file(s) changed", result.changed_files));
    }
    if parts.is_empty() {
        "  applied".to_string()
    } else {
        format!("  {}", parts.join(", "))
    }
}

/// The closing summary of a terminal run: the items updated, moved, completed or
/// removed ([`UpdateReport::changed_items`]) out of the items that the run
/// covers ([`UpdateReport::items_in_run`]), and the sources applied out of the
/// sources considered, then ` <k> source(s) not applied.` when a source with
/// changes was not applied, then ` <u> source(s) skipped.` when a source
/// was skipped (for either [`upskill::pipeline::SkipCause`]), then
/// ` Stopped; <r> source(s) not examined.` (or ` Stopped.` when no source
/// remained) when a preview returns [`SourceDecision::Stop`]. This occurs
/// after `q`, end of input or a read error, or when the observer sees an
/// interrupt, including one during the preceding apply. Ctrl-C while
/// waiting at the question exits with code 130 before the summary.
fn closing_summary(report: &UpdateReport) -> String {
    let mut line = format!(
        "Updated {} of {} item(s) from {} of {} source(s).",
        report.changed_items(),
        report.items_in_run,
        report.sources_applied,
        report.sources_considered
    );
    if report.sources_not_applied > 0 {
        line.push_str(&format!(
            " {} source(s) not applied.",
            report.sources_not_applied
        ));
    }
    if !report.skipped_sources.is_empty() {
        line.push_str(&format!(
            " {} source(s) skipped.",
            report.skipped_sources.len()
        ));
    }
    if report.stopped {
        if report.sources_remaining > 0 {
            line.push_str(&format!(
                " Stopped; {} source(s) not examined.",
                report.sources_remaining
            ));
        } else {
            line.push_str(" Stopped.");
        }
    }
    line
}

/// Exit code of a terminal run: 1 when an item was skipped because of
/// modified or unowned files, 0 otherwise.
///
/// Without `--quiet` it prints to stdout one of:
/// `nothing to update — lockfile is empty` when the run has no item,
/// without an empty line before it; after an empty line,
/// `everything is up to date — nothing to do` when no source was applied,
/// no source with changes was declined, no file was kept as a note, no item
/// or source was skipped, and no paths were recorded through lockfile
/// adoption. An adoption that recorded paths without other changes has no
/// closing summary. Other runs print the closing summary ([`closing_summary`]),
/// followed by `Changed <n> file(s) written or deleted` and the paths when files
/// changed but no item was updated, moved, completed or removed. Without
/// `--quiet` the blocks named the kept and the skipped
/// files; with `--quiet` it prints each `kept modified file` note and the
/// `skipped` lines of [`print_skipped`] to stderr. With a skipped item it then prints
/// `Use --force to replace.` to stderr.
fn finish_terminal_update(report: &UpdateReport) -> i32 {
    let skipped = report
        .items
        .iter()
        .any(|i| matches!(i.status, UpdateStatus::SkippedModified { .. }));
    if style::is_quiet() {
        // The blocks are not printed, so the kept notes go to stderr, as in
        // `update --yes --quiet` (issue #508).
        print_kept_modified(&report.kept_modified);
        print_skipped(report);
    } else if report.items.is_empty() && report.details.selection_skipped.is_empty() {
        println!("nothing to update — lockfile is empty");
    } else if report.sources_applied == 0
        && report.sources_not_applied == 0
        && report.kept_modified.is_empty()
        && !skipped
        && report.skipped_sources.is_empty()
        && report.details.selection_skipped.is_empty()
    {
        if report.adopted.is_none() {
            println!();
            println!("everything is up to date — nothing to do");
        }
    } else {
        println!();
        println!("{}", closing_summary(report));
        if report.changed_items() == 0 && !report.changed.is_empty() {
            print_changed_files(&report.changed);
        }
    }
    if skipped {
        eprintln!("Use --force to replace.");
        EXIT_ERROR
    } else {
        EXIT_SUCCESS
    }
}

fn print_update_report(report: &UpdateReport, dry_run: bool) {
    if style::is_quiet() {
        return;
    }
    if report.items.is_empty() && !dry_run {
        if report.details.selection_skipped.is_empty() {
            println!("nothing to update — lockfile is empty");
        }
        return;
    }
    if dry_run {
        // The blocks named the items; count the items that would change.
        let changes = report
            .items
            .iter()
            .filter(|i| match i.status {
                UpdateStatus::NotApplied { action } => action != PreviewAction::Skip,
                _ => false,
            })
            .count();
        println!();
        println!(
            "{} {} of {} item(s)",
            style::warn("Dry-run: would update"),
            changes,
            report.items_in_run
        );
        println!("{DRY_RUN_LAST_LINE}");
        return;
    }
    // An applied run counts the items it changed.
    let changes = report.changed_items();
    let skipped = report
        .items
        .iter()
        .any(|i| matches!(i.status, UpdateStatus::SkippedModified { .. }));
    if changes == 0
        && !skipped
        && report.changed.is_empty()
        && report.sources_not_applied == 0
        && report.skipped_sources.is_empty()
        && report.vanished_bundles.is_empty()
        && report.details.selection_skipped.is_empty()
    {
        // The `kept modified file` notes are printed by `finish_update`; a
        // run that prints them does not say that there was nothing to do.
        if report.adopted.is_none() && report.kept_modified.is_empty() {
            println!("everything is up to date — nothing to do");
        }
        return;
    }
    println!(
        "{} {} of {} item(s)",
        style::success("Updated"),
        changes,
        report.items_in_run
    );
    for item in &report.items {
        let kind_label = match item.kind {
            ItemKind::Rule => "rule ",
            ItemKind::Skill => "skill",
            ItemKind::Agent => "agent",
        };
        let status: colored::ColoredString = match &item.status {
            UpdateStatus::UpToDate => style::dim("up to date"),
            UpdateStatus::Updated { new_hash, .. } => {
                if let Some(rename) = report
                    .details
                    .renames
                    .iter()
                    .find(|rename| rename.kind == item.kind && rename.name == item.name)
                {
                    style::success(&format!("installed — renamed from {}", rename.old_name))
                } else {
                    style::success(&format!("updated → {}", short(new_hash)))
                }
            }
            UpdateStatus::MovedToCurrentLayout {
                kept_old_copy: true,
            } => style::success("moved to the current layout (old copy kept)"),
            UpdateStatus::MovedToCurrentLayout {
                kept_old_copy: false,
            } => style::success("moved to the current layout"),
            UpdateStatus::Removed => style::error_label("removed — no longer in source"),
            UpdateStatus::CompletedInterrupted => style::success("completed — interrupted before"),
            UpdateStatus::SkippedModified { .. } => {
                style::warn("skipped — modified or unmanaged files kept")
            }
            UpdateStatus::NotApplied { .. } => style::dim("not applied"),
            UpdateStatus::SourceSkipped {
                cause: upskill::pipeline::SkipCause::Unreachable,
            } => style::warn("skipped — source not reachable"),
            UpdateStatus::SourceSkipped {
                cause: upskill::pipeline::SkipCause::RequiresSkipped,
            } => style::warn("skipped — requires a source that was skipped"),
        };
        println!(
            "  {} {:<32} {}",
            style::dim(kind_label),
            style::name(&item.name),
            status
        );
        if item.status == UpdateStatus::Removed {
            for hint in report
                .details
                .hints
                .iter()
                .filter(|hint| hint.removed_kind == item.kind && hint.removed_name == item.name)
            {
                println!("{}", render_removal_hint(hint));
            }
        }
    }
    for (name, source) in &report.vanished_bundles {
        println!(
            "  {} {:<32} {} ({source})",
            style::dim("bundle"),
            style::name(name),
            style::error_label("removed — no longer in source")
        );
    }
    if !report.changed.is_empty() && changes == 0 {
        print_changed_files(&report.changed);
    }
    print_forced(&report.forced);
}

/// The modified or unmanaged files that `--force` replaced or deleted.
fn print_forced(forced: &[PathBuf]) {
    if style::is_quiet() || forced.is_empty() {
        return;
    }
    println!(
        "{} {} modified or unmanaged file(s) (--force)",
        style::success("Replaced or deleted"),
        forced.len()
    );
    for path in forced {
        println!("  {}", slash_path(path));
    }
}

fn short(h: &Option<String>) -> String {
    match h {
        Some(s) if s.len() >= 8 => s[..8].to_string(),
        Some(s) => s.clone(),
        None => "<no hash>".to_string(),
    }
}

fn run_doctor(global: bool, project: bool, json: bool) -> i32 {
    let roots = match report_scopes(global, project) {
        Ok(roots) => roots,
        Err(ScopeError::Other(err)) => {
            print_error_chain(&err);
            return EXIT_ERROR;
        }
        Err(err) => {
            print_error(&err);
            return err.exit_code();
        }
    };

    let manifest_report = if global && !project {
        None
    } else {
        match doctor_manifest() {
            Ok(report) => report,
            Err(err) => {
                print_error_chain(&err);
                return EXIT_ERROR;
            }
        }
    };
    // A malformed global `config.toml` fails here as it fails `add`, `update`,
    // `search` and `index`.
    if let Some(global) = scope_root(Scope::Global).ok().map(|at| at.root) {
        if let Err(err) = config::load_config(Some(&global), None) {
            print_error_chain(&err);
            return EXIT_ERROR;
        }
    }
    let config_report = doctor_config();

    match doctor_scopes(&roots) {
        Ok(report) => {
            if json {
                print_doctor_json(
                    &report,
                    manifest_report.as_ref(),
                    &config_report,
                    &doctor_leftover_configs(&roots),
                );
            } else {
                print_doctor_scopes(&report);
                print_doctor_manifest(manifest_report.as_ref(), &config_report);
                print_doctor_leftover_configs(&roots);
            }
            if report.is_clean() {
                EXIT_SUCCESS
            } else {
                EXIT_ERROR
            }
        }
        Err(err) => {
            print_error_chain(&err);
            EXIT_ERROR
        }
    }
}

/// What `doctor` reports about the `upskill.toml` of the project.
struct DoctorManifest {
    path: PathBuf,
    unknown_keys: Vec<String>,
    /// The unknown values of the top-level `clients` list.
    unknown_clients: Vec<String>,
    /// (plugin name, value) of each unknown value in a plugin `clients` list.
    unknown_plugin_clients: Vec<(String, String)>,
    /// The entries that upskill skips because a value holds a control
    /// character, such as `recommend.bundles[0]`.
    invalid_entries: Vec<String>,
    missing: Vec<upskill::recommend::Missing>,
    /// The read error of the global lockfile, which skips the check of the
    /// recommended bundles (#742).
    lockfile_error: Option<String>,
}

/// What `doctor` reports about the global `config.toml`.
struct DoctorConfig {
    path: PathBuf,
    unknown_keys: Vec<String>,
    unknown_clients: Vec<String>,
}

/// The path of the global `config.toml` with its unknown keys and unknown
/// `clients` values. An unreadable or malformed file gives none here;
/// `load_config` names it in an error.
fn doctor_config() -> DoctorConfig {
    let path = scope_root(Scope::Global)
        .map(|at| at.root.join(config::GLOBAL_CONFIG_PATH))
        .unwrap_or_default();
    let text = std::fs::read_to_string(&path).unwrap_or_default();
    DoctorConfig {
        unknown_keys: config::config_unknown_keys(&text),
        unknown_clients: upskill::manifest::manifest_unknown_clients(&text),
        path,
    }
}

/// Read the manifest of the project root of the notice, list its unknown keys
/// and compute the recommendations that this machine lacks. The plugin CLIs
/// run live, with a limit of 60 seconds. `Ok(None)` without a manifest; an
/// error for a malformed manifest or config.
fn doctor_manifest() -> anyhow::Result<Option<DoctorManifest>> {
    use upskill::plugin::{
        check_claude_plugin_installed_until, check_copilot_plugin_installed_until,
    };
    use upskill::recommend::{PluginClient, missing_bundles, missing_plugins, plugin_targets};
    let Some(root) = recommend_project_root() else {
        return Ok(None);
    };
    let Some(manifest) = upskill::manifest::load_manifest(&root)? else {
        return Ok(None);
    };
    let path = root.join(upskill::manifest::MANIFEST_FILE_NAME);
    let text = std::fs::read_to_string(&path).unwrap_or_default();
    let unknown_keys = upskill::manifest::manifest_unknown_keys(&text);
    let unknown_clients = upskill::manifest::manifest_unknown_clients(&text);
    let unknown_plugin_clients = upskill::manifest::manifest_unknown_plugin_clients(&text);
    let global_root = scope_root(Scope::Global).ok().map(|at| at.root);
    let config = config::load_config(global_root.as_deref(), Some(&root))?;
    let loaded = global_root
        .as_deref()
        .map(upskill::lockfile::Lockfile::load)
        .transpose();
    let (lock, lockfile_error) = match loaded {
        Ok(lock) => (lock, None),
        Err(err) => (None, Some(format!("{err:#}"))),
    };
    let mut missing = if lockfile_error.is_some() {
        Vec::new()
    } else {
        missing_bundles(&manifest.recommend, lock.as_ref())
    };
    let targets = plugin_targets(&manifest.recommend, &config.clients);
    let limit = Instant::now() + Duration::from_secs(60);
    missing.extend(missing_plugins(&targets, |client, name| {
        let result = match client {
            PluginClient::Claude => {
                check_claude_plugin_installed_until(name, PluginScope::User, limit)
            }
            PluginClient::Copilot => check_copilot_plugin_installed_until(name, limit),
        };
        if result.is_installed() {
            Some(true)
        } else if result.is_not_installed() {
            Some(false)
        } else {
            None
        }
    }));
    Ok(Some(DoctorManifest {
        path,
        unknown_keys,
        unknown_clients,
        unknown_plugin_clients,
        invalid_entries: upskill::recommend::invalid_entries(&manifest.recommend),
        missing,
        lockfile_error,
    }))
}

/// Informational lines for the manifest and the global config. They do not
/// change the exit code.
fn print_doctor_manifest(manifest: Option<&DoctorManifest>, config: &DoctorConfig) {
    if style::is_quiet() {
        return;
    }
    if let Some(m) = manifest {
        if !m.unknown_keys.is_empty()
            || !m.unknown_clients.is_empty()
            || !m.unknown_plugin_clients.is_empty()
            || !m.invalid_entries.is_empty()
            || !m.missing.is_empty()
            || m.lockfile_error.is_some()
        {
            println!();
        }
        if let Some(error) = &m.lockfile_error {
            println!(
                "{} the recommended bundles of {} were not checked: {error}",
                style::dim("note:"),
                m.path.display()
            );
        }
        for key in &m.unknown_keys {
            println!(
                "{} {} has the unknown key `{key}`, which this upskill ignores",
                style::dim("note:"),
                m.path.display()
            );
        }
        for client in &m.unknown_clients {
            println!(
                "{} {} has the unknown client `{client}` in `clients`, which this upskill ignores",
                style::dim("note:"),
                m.path.display()
            );
        }
        for (plugin, client) in &m.unknown_plugin_clients {
            println!(
                "{} {} has the unknown client `{client}` for the plugin `{plugin}`, which this upskill ignores",
                style::dim("note:"),
                m.path.display()
            );
        }
        for entry in &m.invalid_entries {
            println!(
                "{} {} has an invalid entry `{entry}`: a value holds a control character, so this upskill skips the entry",
                style::dim("note:"),
                m.path.display()
            );
        }
        for item in &m.missing {
            println!(
                "{} {} recommends {}: run \"{}\"",
                style::dim("note:"),
                m.path.display(),
                item.label,
                item.command
            );
        }
    }
    if !config.unknown_keys.is_empty() || !config.unknown_clients.is_empty() {
        println!();
        for key in &config.unknown_keys {
            println!(
                "{} {} has the unknown key `{key}`, which this upskill ignores",
                style::dim("note:"),
                config.path.display()
            );
        }
        for client in &config.unknown_clients {
            println!(
                "{} {} has the unknown client `{client}` in `clients`, which this upskill ignores",
                style::dim("note:"),
                config.path.display()
            );
        }
    }
}

/// The old YAML config files that still exist.
fn doctor_leftover_configs(roots: &[ScopeRoot]) -> Vec<PathBuf> {
    let root_of = |scope: Scope| {
        roots
            .iter()
            .find(|r| r.scope == scope)
            .map(|r| r.root.as_path())
    };
    config::migrate::leftover_yaml_configs(root_of(Scope::Global), root_of(Scope::Project))
}

/// Advisory lines for old YAML config files that still exist. They do not
/// change the exit code.
fn print_doctor_leftover_configs(roots: &[ScopeRoot]) {
    if style::is_quiet() {
        return;
    }
    let leftovers = doctor_leftover_configs(roots);
    if leftovers.is_empty() {
        return;
    }
    println!();
    for path in leftovers {
        println!(
            "{} {} is no longer read; `upskill update` migrates it, or delete it when its replacement exists",
            style::dim("note:"),
            path.display()
        );
    }
}

/// The `doctor --json` document: the scope report with the optional notes
/// after it. The keys follow the field order, which commands.md documents.
#[derive(serde::Serialize)]
struct DoctorJson<'a> {
    #[serde(flatten)]
    report: &'a DoctorScopes,
    #[serde(skip_serializing_if = "Option::is_none")]
    manifest: Option<ManifestJson<'a>>,
    #[serde(skip_serializing_if = "<[String]>::is_empty")]
    config_unknown_keys: &'a [String],
    #[serde(skip_serializing_if = "<[String]>::is_empty")]
    config_unknown_clients: &'a [String],
    #[serde(skip_serializing_if = "<[PathBuf]>::is_empty")]
    leftover_configs: &'a [PathBuf],
}

#[derive(serde::Serialize)]
struct ManifestJson<'a> {
    unknown_keys: &'a [String],
    unknown_clients: &'a [String],
    unknown_plugin_clients: Vec<UnknownPluginClientJson<'a>>,
    invalid_entries: &'a [String],
    missing_recommendations: Vec<MissingJson<'a>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    lockfile_error: Option<&'a str>,
}

#[derive(serde::Serialize)]
struct UnknownPluginClientJson<'a> {
    plugin: &'a str,
    client: &'a str,
}

#[derive(serde::Serialize)]
struct MissingJson<'a> {
    id: &'a str,
    command: &'a str,
}

fn print_doctor_json(
    report: &DoctorScopes,
    manifest: Option<&DoctorManifest>,
    config: &DoctorConfig,
    leftovers: &[PathBuf],
) {
    if style::is_quiet() {
        return;
    }
    let doc = DoctorJson {
        report,
        manifest: manifest.map(|m| ManifestJson {
            unknown_keys: &m.unknown_keys,
            unknown_clients: &m.unknown_clients,
            unknown_plugin_clients: m
                .unknown_plugin_clients
                .iter()
                .map(|(plugin, client)| UnknownPluginClientJson { plugin, client })
                .collect(),
            invalid_entries: &m.invalid_entries,
            missing_recommendations: m
                .missing
                .iter()
                .map(|i| MissingJson {
                    id: &i.id,
                    command: &i.command,
                })
                .collect(),
            lockfile_error: m.lockfile_error.as_deref(),
        }),
        config_unknown_keys: &config.unknown_keys,
        config_unknown_clients: &config.unknown_clients,
        leftover_configs: leftovers,
    };
    // serde_json::to_string_pretty cannot fail for these types: every key is
    // a string and every value serializes without error. unwrap is safe.
    println!("{}", serde_json::to_string_pretty(&doc).unwrap());
}

fn print_doctor_scopes(report: &DoctorScopes) {
    if style::is_quiet() {
        return;
    }
    for (index, entry) in report.scopes.iter().enumerate() {
        if index > 0 {
            println!();
        }
        println!(
            "{} ({})",
            style::name(&entry.scope.to_string()),
            entry.root.display()
        );
        print_doctor_report(&entry.report);
    }
    if !report.in_both_scopes.is_empty() {
        println!();
        for item in &report.in_both_scopes {
            println!(
                "{} {} {} is installed in both scopes",
                style::dim("note:"),
                item.kind,
                style::name(&item.name)
            );
        }
    }
    println!();
    println!("Support levels:");
    let client_width = report
        .support
        .iter()
        .map(|c| c.client.len())
        .max()
        .unwrap_or(0);
    for cell in &report.support {
        println!("{}", upskill::support::format_row(cell, client_width));
    }
}

fn print_doctor_report(report: &DoctorReport) {
    if report.is_clean() {
        println!("{} clean", style::success("doctor:"));
        // Fall through: still print skipped_plugins warnings if any.
    }

    if !report.missing_outputs.is_empty() {
        println!(
            "{} missing per-client outputs ({} item(s)) — reinstall to fix",
            style::error_label("doctor:"),
            report.missing_outputs.len()
        );
        for m in &report.missing_outputs {
            println!(
                "  {} {}",
                style::dim(kind_label(m.kind)),
                style::name(&m.name)
            );
            for path in &m.missing_files {
                println!("    - {}", style::dim(&slash_path(path)));
            }
        }
    }

    if !report.earlier_layout.is_empty() {
        println!(
            "{} recorded earlier global paths ({} item(s))",
            style::error_label("doctor:"),
            report.earlier_layout.len()
        );
        for e in &report.earlier_layout {
            println!(
                "  {} {}",
                style::dim(kind_label(e.kind)),
                style::name(&e.name)
            );
            for path in &e.files {
                let remedy = if e.missing_files.contains(path) {
                    "missing · run 'upskill update --global' to drop the record"
                } else if report
                    .unreadable_files
                    .iter()
                    .any(|item| item.files.contains(path))
                {
                    "unreadable · make the file readable before running 'upskill update --global'"
                } else if report
                    .modified_files
                    .iter()
                    .any(|item| item.files.contains(path))
                {
                    "modified · 'upskill update --global' will keep the old copy by default"
                } else {
                    "run 'upskill update --global' to move the output"
                };
                println!("    - {} ({remedy})", slash_path(path));
            }
        }
    }

    if !report.unrecorded_earlier_layout.is_empty() {
        println!(
            "{} unrecorded files at earlier global paths. upskill does not own these files; delete them by hand if you no longer need them",
            style::dim("note:")
        );
        for path in &report.unrecorded_earlier_layout {
            println!("    - {}", slash_path(path));
        }
    }

    if !report.unreadable_earlier_layout.is_empty() {
        println!(
            "{} earlier global path scan was incomplete. Make these paths readable and rerun doctor",
            style::dim("note:")
        );
        for path in &report.unreadable_earlier_layout {
            println!("    - {}", slash_path(path));
        }
    }

    if !report.leftover_files.is_empty() {
        println!("{} leftover upskill temporary files", style::dim("note:"));
        for path in &report.leftover_files {
            println!("    - {}", slash_path(path));
        }
    }

    if !report.modified_files.is_empty() {
        println!(
            "{} recorded files modified after install ({} item(s))",
            style::warn("doctor:"),
            report.modified_files.len()
        );
        for m in &report.modified_files {
            println!(
                "  {} {}",
                style::dim(kind_label(m.kind)),
                style::name(&m.name)
            );
            for path in &m.files {
                println!("    - {}", style::dim(&slash_path(path)));
            }
        }
    }

    if !report.unreadable_files.is_empty() {
        println!(
            "{} recorded files that could not be inspected ({} item(s))",
            style::error_label("doctor:"),
            report.unreadable_files.len()
        );
        for u in &report.unreadable_files {
            println!(
                "  {} {} {}",
                style::dim(kind_label(u.kind)),
                style::name(&u.name),
                style::dim(&format!("({})", u.error))
            );
            for path in &u.files {
                println!("    - {}", style::dim(&slash_path(path)));
            }
        }
    }

    if !report.stale_hashes.is_empty() {
        println!(
            "{} SSOT hash drift on local sources ({} item(s)) — `upskill update` to fix",
            style::warn("doctor:"),
            report.stale_hashes.len()
        );
        for s in &report.stale_hashes {
            println!(
                "  {} {} {}",
                style::dim(kind_label(s.kind)),
                style::name(&s.name),
                style::dim(&format!("({})", s.source))
            );
        }
    }

    if !report.orphan_entries.is_empty() {
        println!(
            "{} lockfile entries with no recoverable source ({} item(s)) — `upskill remove` to clear",
            style::dim("doctor:"),
            report.orphan_entries.len()
        );
        for o in &report.orphan_entries {
            let reason = match o.reason {
                OrphanReason::LocalPathGone => "local path gone".to_string(),
                OrphanReason::ItemMissingInSource => "item not in source".to_string(),
                OrphanReason::SourceUnreadable => format!(
                    "source not readable: {}",
                    o.error.as_deref().unwrap_or("unknown error")
                ),
            };
            println!(
                "  {} {} {} — {}",
                style::dim(kind_label(o.kind)),
                style::name(&o.name),
                style::dim(&format!("({})", o.source)),
                style::dim(&reason),
            );
        }
    }

    if !report.missing_plugins.is_empty() {
        println!(
            "{} {} plugin(s) recorded as installed but missing from client — `upskill update --yes` installs them, unless a line below names another command",
            style::error_label("doctor:"),
            report.missing_plugins.len()
        );
        for p in &report.missing_plugins {
            println!(
                "  {} {} ({}){}",
                style::dim("plugin"),
                style::name(&p.name),
                p.client,
                repair_hint(p.repair_command.as_deref()),
            );
        }
    }

    if !report.missing_rule_entries.is_empty() {
        println!(
            "{} {} rule(s) installed for opencode are missing from the global opencode config — `upskill update --global` writes them again, unless the file is not strict JSON or `instructions` is not an array; fix the file by hand then",
            style::error_label("doctor:"),
            report.missing_rule_entries.len()
        );
        for r in &report.missing_rule_entries {
            println!(
                "  {} {} {}",
                style::dim("rule"),
                style::name(&r.name),
                style::dim(&format!("({})", r.config.display())),
            );
        }
    }

    let (recorded, unrecorded): (Vec<_>, Vec<_>) =
        report.stale_rule_entries.iter().partition(|r| r.recorded);
    if !recorded.is_empty() {
        println!(
            "{} {} rule(s) not installed for opencode are listed in the global opencode config — `upskill update --global` deletes the entries",
            style::error_label("doctor:"),
            recorded.len()
        );
        print_stale_rule_entries(&recorded);
    }
    if !unrecorded.is_empty() {
        println!(
            "{} {} entry(ies) in the global opencode config name rule(s) that the lockfile does not record — delete the entries by hand",
            style::error_label("doctor:"),
            unrecorded.len()
        );
        print_stale_rule_entries(&unrecorded);
    }

    if !report.interrupted.is_empty() {
        println!(
            "{} interrupted add or update ({} item(s)) — run the same command again to complete it",
            style::error_label("doctor:"),
            report.interrupted.len()
        );
        for i in &report.interrupted {
            println!(
                "  {} {}",
                style::dim(kind_label(i.kind)),
                style::name(&i.name)
            );
            for file in &i.pending_files {
                let error = file
                    .error
                    .as_deref()
                    .map_or_else(String::new, |error| format!(", {error}"));
                println!("    - {} ({}{error})", file.path.display(), file.state);
            }
        }
    }

    print_doctor_orphaned_dependencies(report);
    print_doctor_skipped_plugins(report);
    print_doctor_mcps(report);
    print_doctor_orphaned_mcps(report);
}

fn print_stale_rule_entries(entries: &[&upskill::pipeline::StaleRuleEntry]) {
    for r in entries {
        println!(
            "  {} {} {}",
            style::dim("rule"),
            style::name(&r.name),
            style::dim(&format!("({})", r.config.display())),
        );
    }
}

fn print_doctor_orphaned_dependencies(report: &DoctorReport) {
    if report.orphaned_dependencies.is_empty() {
        return;
    }
    println!(
        "{} {} orphaned dependency(ies) — every item that required them is no longer installed",
        style::warn("doctor:"),
        report.orphaned_dependencies.len()
    );
    for d in &report.orphaned_dependencies {
        println!(
            "  orphaned dependency: {} {} (was required by {}, now absent)",
            style::dim(kind_label(d.kind)),
            style::name(&d.name),
            d.former_requirers.join(", "),
        );
        println!(
            "    {}",
            style::dim(&format!(
                "remove with `upskill remove {}` if no longer needed",
                d.name
            ))
        );
    }
}

fn print_doctor_orphaned_mcps(report: &DoctorReport) {
    if report.orphaned_mcps.is_empty() {
        return;
    }
    println!(
        "{} {} MCP server record(s) of a bundle that is no longer installed",
        style::warn("doctor:"),
        report.orphaned_mcps.len()
    );
    for m in &report.orphaned_mcps {
        println!(
            "  MCP '{}' ({}) of bundle '{}'; remove it with `{}` if no longer needed",
            m.name, m.client, m.bundle, m.remove_command
        );
    }
}

fn print_doctor_skipped_plugins(report: &DoctorReport) {
    if report.skipped_plugins.is_empty() {
        return;
    }
    println!(
        "{} {} plugin(s) never installed — client CLI was missing, or opencode was below version 2, at install time",
        style::warn("doctor:"),
        report.skipped_plugins.len()
    );
    for p in &report.skipped_plugins {
        println!(
            "  {} {} ({}){}",
            style::dim("plugin"),
            style::name(&p.name),
            p.client,
            repair_hint(p.repair_command.as_deref()),
        );
    }
    println!(
        "  {}",
        style::dim(
            "install the missing CLI (or opencode 2 or later) then run `upskill update --yes` to install the plugins skipped for a missing CLI or an opencode version below 2, unless a line above names another command; a plugin that needs a manual step keeps its instructions"
        )
    );
}

/// The text after a doctor plugin line: for a plugin that `update` does not
/// install (no recorded item comes from its bundle's source, or that source
/// is under a kind restriction), the command that installs it instead of
/// `upskill update --yes`.
fn repair_hint(command: Option<&str>) -> String {
    command
        .map(|c| format!(" — `update` does not install it; run `{c}`"))
        .unwrap_or_default()
}

fn print_doctor_mcps(report: &DoctorReport) {
    use upskill::pipeline::McpDoctorStatus;

    // Split genuine drift (fails is_clean → exit 1) from "cannot verify"
    // states (informational; the server may be configured via the client's
    // own CLI). Only the former is framed as "needs attention" so a normal
    // doctor run over a CLI-installed target does not look alarming.
    let drifted: Vec<&upskill::pipeline::McpDoctorEntry> = report
        .mcp_entries
        .iter()
        .filter(|e| matches!(e.status, McpDoctorStatus::NotRegistered))
        .collect();
    let unverifiable: Vec<&upskill::pipeline::McpDoctorEntry> = report
        .mcp_entries
        .iter()
        .filter(|e| {
            !matches!(
                e.status,
                McpDoctorStatus::Ok | McpDoctorStatus::NotRegistered
            )
        })
        .collect();

    if !drifted.is_empty() {
        println!(
            "{} {} MCP server(s) need attention",
            style::warn("doctor:"),
            drifted.len()
        );
        for entry in &drifted {
            println!(
                "  MCP '{}' is in the lockfile but not registered in {}; re-run `upskill update --yes`.",
                entry.name, entry.client
            );
        }
    }

    if !unverifiable.is_empty() {
        println!(
            "{} {} MCP server(s) could not be verified",
            style::dim("doctor:"),
            unverifiable.len()
        );
        for entry in &unverifiable {
            match &entry.status {
                McpDoctorStatus::CliNotFound => {
                    println!(
                        "  {} CLI not found; cannot verify MCP '{}'.",
                        entry.client, entry.name
                    );
                }
                McpDoctorStatus::QueryFailed { stderr } => {
                    println!(
                        "  could not query {} MCP list for '{}': {}",
                        entry.client, entry.name, stderr
                    );
                }
                McpDoctorStatus::ConfigMissing => {
                    println!(
                        "  MCP '{}' for {}: config file not found; cannot verify (it may be configured via the {} CLI).",
                        entry.name, entry.client, entry.client
                    );
                }
                McpDoctorStatus::ConfigUnreadable { detail } => {
                    println!(
                        "  MCP '{}' for {}: config file could not be read ({}); fix or re-run `upskill update --yes`.",
                        entry.name, entry.client, detail
                    );
                }
                McpDoctorStatus::Ok | McpDoctorStatus::NotRegistered => {}
            }
        }
    }
}

fn kind_label(kind: ItemKind) -> &'static str {
    match kind {
        ItemKind::Rule => "rule ",
        ItemKind::Skill => "skill",
        ItemKind::Agent => "agent",
    }
}

fn run_list(global: bool, project: bool, json: bool) -> i32 {
    let roots = match report_scopes(global, project) {
        Ok(roots) => roots,
        Err(ScopeError::Other(err)) => {
            print_error_chain(&err);
            return EXIT_ERROR;
        }
        Err(err) => {
            print_error(&err);
            return err.exit_code();
        }
    };

    match list_scopes(&roots) {
        Ok(scoped) => {
            if json {
                print_list_json(&scoped);
            } else {
                print_list_report(&scoped);
            }
            EXIT_SUCCESS
        }
        Err(err) => {
            print_error_chain(&err);
            EXIT_ERROR
        }
    }
}

/// The scopes that `list`, `doctor`, `update --check` and `update --notice`
/// report, in the order project, global.
///
/// `--global` gives the global scope and `--project` gives the project scope,
/// which fails with [`ScopeError::ProjectIsHome`] when the current directory is
/// the home directory. Without a flag, both scopes are given, except that the global scope alone
/// is given when the current directory is the home directory (both scopes
/// would be the same lockfile), and the project scope alone is given, with a
/// note on stderr, when the home directory is not known.
fn report_scopes(global: bool, project: bool) -> Result<Vec<ScopeRoot>, ScopeError> {
    report_scopes_with_note(global, project, !style::is_quiet())
}

/// As [`report_scopes`]; `note` says whether the missing-home note is printed.
fn report_scopes_with_note(
    global: bool,
    project: bool,
    note: bool,
) -> Result<Vec<ScopeRoot>, ScopeError> {
    if global {
        return Ok(vec![scope_root(Scope::Global).map_err(ScopeError::Other)?]);
    }
    if project {
        return Ok(vec![project_scope_root()?]);
    }
    let project_root = scope_root(Scope::Project).map_err(ScopeError::Other)?;
    let Ok(global_root) = scope_root(Scope::Global) else {
        if note {
            eprintln!("note: the global scope is not shown: HOME is not set");
        }
        return Ok(vec![project_root]);
    };
    if same_directory(&project_root.root, &global_root.root) {
        return Ok(vec![global_root]);
    }
    Ok(vec![project_root, global_root])
}

/// True when both paths name the same directory. Compares canonical paths and
/// compares the given paths when a path cannot be canonicalised.
fn same_directory(a: &std::path::Path, b: &std::path::Path) -> bool {
    match (a.canonicalize(), b.canonicalize()) {
        (Ok(a), Ok(b)) => a == b,
        _ => a == b,
    }
}

fn print_list_json(scoped: &[ScopedList]) {
    if style::is_quiet() {
        return;
    }
    // serde_json::to_string_pretty cannot fail for owned data — every
    // field on ScopedList derives Serialize and contains no maps with
    // non-string keys. unwrap is safe.
    let document = serde_json::json!({ "scopes": scoped });
    println!("{}", serde_json::to_string_pretty(&document).unwrap());
}

fn print_list_report(scoped: &[ScopedList]) {
    if style::is_quiet() {
        return;
    }
    if scoped
        .iter()
        .all(|s| s.report.is_empty() && s.report.excludes.is_empty())
    {
        println!("No items installed.");
        println!();
        println!("  Get started: upskill add owner/repo");
        println!("  Browse:      upskill search <query>");
        return;
    }

    for (index, entry) in scoped.iter().enumerate() {
        if index > 0 {
            println!();
        }
        println!(
            "{} ({})",
            style::name(&entry.scope.to_string()),
            entry.root.display()
        );
        let report = &entry.report;
        if report.is_empty() {
            println!("  No items installed.");
            print_list_excludes(&report.excludes);
            continue;
        }
        print_list_section("rules", &report.rules);
        print_list_section("skills", &report.skills);
        print_list_section("agents", &report.agents);
        print_list_bundles(&report.bundles);
        print_list_excludes(&report.excludes);
    }
}

fn print_list_excludes(excludes: &[String]) {
    if !excludes.is_empty() {
        println!("  excluded: {}", excludes.join(", "));
    }
}

fn print_list_section(label: &str, items: &[ListedItem]) {
    if items.is_empty() {
        return;
    }
    println!("  {} ({})", style::name(label), items.len());
    for item in items {
        let pinned = match &item.git_ref {
            Some(r) => format!("@{r}"),
            None => String::new(),
        };
        println!(
            "    {:<32} {}",
            style::name(&item.name),
            style::dim(&format!("{}{pinned}", item.source))
        );
    }
}

fn print_list_bundles(bundles: &[ListedBundle]) {
    if bundles.is_empty() {
        return;
    }
    println!("  {} ({})", style::name("bundles"), bundles.len());
    for bundle in bundles {
        let pinned = match &bundle.git_ref {
            Some(r) => format!("@{r}"),
            None => String::new(),
        };
        println!(
            "    {:<32} {}",
            style::name(&bundle.name),
            style::dim(&format!("{}{pinned}", bundle.source))
        );
    }
}

fn run_pack(args: &PackArgs) -> i32 {
    use upskill::catalog::{self, Catalog, CatalogUsageError, Header, PackedPlugin};
    use upskill::pack::{self, PackClient};

    if let Err(error) = args
        .bundles
        .iter()
        .try_for_each(|name| pack::validate_bundle_name(name))
    {
        print_error(format!("{error:#}"));
        return EXIT_USAGE;
    }
    let result = (|| -> anyhow::Result<()> {
        let root = std::env::current_dir()?;
        let mut clients = Vec::new();
        if args.claude || !args.copilot {
            clients.push(PackClient::Claude);
        }
        if args.copilot || !args.claude {
            clients.push(PackClient::Copilot);
        }
        let catalog = args
            .catalog
            .as_ref()
            .map(|catalog_root| {
                Catalog::open(
                    &root,
                    catalog_root,
                    &args.out,
                    &clients,
                    Header {
                        name: args.catalog_name.as_deref(),
                        owner: args.catalog_owner.as_deref(),
                    },
                )
            })
            .transpose()?;
        let bundles = pack::select_bundles(&root, &args.bundles, args.all)?;
        let mut directories = Vec::new();
        let mut plugins = Vec::new();
        let mut skipped = Vec::new();
        for bundle in bundles {
            let mut built = Vec::new();
            for &client in &clients {
                built.push((client, pack::build(&root, &bundle.name, client)?));
            }
            let client_name = |client: PackClient| match client {
                PackClient::Claude => "Claude Code",
                PackClient::Copilot => "Copilot CLI",
            };
            for (client, directory) in &built {
                for warning in &directory.agent_tool_warnings {
                    eprintln!(
                        "{} bundle `{}` for {}: {}",
                        style::warn("warning:"),
                        bundle.name,
                        client_name(*client),
                        agent_tool_warning(warning, &style::name(&warning.name).to_string())
                    );
                }
                let scoped = &directory.scoped_rules;
                if scoped.is_empty() {
                    continue;
                }
                let (subject, pronoun) = if scoped.len() == 1 {
                    ("rule with a path scope is", "it")
                } else {
                    ("rules with a path scope are", "them")
                };
                eprintln!(
                    "{} bundle `{}` for {}: {} {subject} not in the plugin ({}); install {pronoun} with `upskill add`",
                    style::warn("warning:"),
                    bundle.name,
                    client_name(*client),
                    scoped.len(),
                    scoped.join(", ")
                );
            }
            // A client output with nothing to pack is skipped. A named bundle
            // with nothing to pack for every selected client is refused;
            // `--all` skips it (#658).
            if !args.all && built.iter().all(|(_, directory)| !directory.has_content()) {
                return Err(pack::NothingToPack {
                    bundle: bundle.name.clone(),
                    clients: clients
                        .iter()
                        .map(|&client| client_name(client))
                        .collect::<Vec<_>>()
                        .join(" or "),
                    declares_plugins: bundle.declares_plugins,
                }
                .into());
            }
            for (client, directory) in built {
                if !directory.has_content() {
                    eprintln!(
                        "{} skipped bundle `{}` for {}: it has nothing to pack for this client",
                        style::warn("warning:"),
                        bundle.name,
                        client_name(client)
                    );
                    skipped.push((client, bundle.name.clone()));
                    continue;
                }
                plugins.push(PackedPlugin {
                    client,
                    name: bundle.name.clone(),
                    description: bundle.description.clone(),
                    dir_name: directory.dir_name.clone(),
                });
                directories.push(directory);
            }
        }
        // `--all` that packs no output fails before it writes any file (#678).
        if args.all && directories.is_empty() {
            anyhow::bail!("no bundle in {} has anything to pack", root.display());
        }
        let updates = catalog
            .as_ref()
            .map(|catalog| catalog.render(&plugins, &skipped, args.all))
            .transpose()?
            .unwrap_or_default();
        // With a catalog, write to the normalized path that `source` uses.
        let out = catalog
            .as_ref()
            .map_or(args.out.as_path(), |catalog| catalog.out_dir());
        for (target, count) in pack::write_plugin_dirs(out, &directories, args.force)? {
            if !style::is_quiet() {
                println!("Wrote {} ({} files)", target.display(), count);
            }
        }
        for update in updates {
            catalog::write_update(&update)?;
            if !style::is_quiet() {
                for name in &update.removed {
                    println!("Removed {} from {}", name, update.path.display());
                }
                println!("Wrote {}", update.path.display());
            }
        }
        Ok(())
    })();
    match result {
        Ok(()) => EXIT_SUCCESS,
        Err(error) => {
            let code = if error.downcast_ref::<CatalogUsageError>().is_some()
                || error.downcast_ref::<pack::NothingToPack>().is_some()
            {
                EXIT_USAGE
            } else {
                EXIT_ERROR
            };
            print_error(format!("{error:#}"));
            code
        }
    }
}

fn run_lint(paths: &[PathBuf], strict: bool) -> i32 {
    match lint(paths, strict) {
        Ok(report) => {
            print_lint_report(&report);
            if report.has_errors() {
                EXIT_ERROR
            } else {
                EXIT_SUCCESS
            }
        }
        Err(err) => {
            print_error_chain(&err);
            // Author-command misuse (consumer-project / unreadable
            // path) maps to usage error. The lint module surfaces
            // those as Err(_); per-rule findings travel inside Ok.
            EXIT_USAGE
        }
    }
}

fn print_lint_report(report: &LintReport) {
    if style::is_quiet() {
        return;
    }
    for f in &report.findings {
        let line = f.line.map(|n| format!(":{n}")).unwrap_or_default();
        let severity_label = match f.severity {
            upskill::lint::Severity::Error => style::error_label(f.severity.label()),
            upskill::lint::Severity::Warning => style::warn(f.severity.label()),
        };
        println!(
            "{}: {}{} {} {}",
            severity_label,
            style::name(&f.path.display().to_string()),
            line,
            style::dim(&format!("[{}]", f.rule_id)),
            f.message
        );
    }
    println!(
        "{} file(s) checked, {} findings",
        report.files_checked,
        report.findings.len()
    );
}

fn run_fmt(paths: &[PathBuf]) -> i32 {
    match fmt(paths) {
        Ok(report) => {
            print_fmt_report(&report);
            EXIT_SUCCESS
        }
        Err(err) => {
            print_error_chain(&err);
            EXIT_USAGE
        }
    }
}

fn print_fmt_report(report: &FmtReport) {
    if style::is_quiet() {
        return;
    }
    if report.files_changed.is_empty() {
        println!("{} file(s) checked, all formatted", report.files_checked);
        return;
    }
    for path in &report.files_changed {
        println!(
            "{} {}",
            style::warn("formatted:"),
            style::name(&path.display().to_string())
        );
    }
    println!(
        "{} file(s) checked, {} file(s) changed",
        report.files_checked,
        report.files_changed.len()
    );
}

fn run_new(kind: &str, name: &str) -> i32 {
    let parsed_kind = match NewKind::parse(kind) {
        Ok(k) => k,
        Err(err) => {
            print_error(&err);
            return EXIT_USAGE;
        }
    };
    let cwd = match std::env::current_dir() {
        Ok(p) => p,
        Err(err) => {
            print_error(format!("get current directory: {err}"));
            return EXIT_ERROR;
        }
    };
    match scaffold(&cwd, parsed_kind, name) {
        Ok(report) => {
            print_scaffold_report(&report);
            EXIT_SUCCESS
        }
        Err(err) => {
            let msg = format!("{:#}", err);
            print_error(&msg);
            // Author-command misuse (consumer-project) → usage error;
            // every other failure → 1.
            if msg.contains("consumer project") {
                EXIT_USAGE
            } else {
                EXIT_ERROR
            }
        }
    }
}

fn print_scaffold_report(report: &ScaffoldReport) {
    if style::is_quiet() {
        return;
    }
    let kind_label = match report.kind {
        NewKind::Rule => "rule",
        NewKind::Skill => "skill",
        NewKind::Agent => "agent",
        NewKind::Hook => "hook",
    };
    println!(
        "{} {kind_label} `{}` at {}",
        style::success("scaffolded"),
        style::name(&report.name),
        style::name(&report.written.display().to_string())
    );
    println!("edit the file and replace the TODO body before publishing.");
}

/// The configuration of `search` and `index`. These commands convert no
/// file: an old YAML config file whose replacement does not exist is read in
/// its place, with a note that names it (#740).
fn load_registry_config() -> anyhow::Result<config::Config> {
    let home = home_dir();
    let project_root = Some(std::path::Path::new("."));
    let pending = config::migrate::migrate_yaml_configs(home.as_deref(), project_root, true)?;
    if !style::is_quiet() {
        for migration in &pending {
            match migration {
                config::migrate::Migration::WouldMigrate { from, to } => eprintln!(
                    "{} reading {}; `upskill add` or `upskill update` converts it to {}",
                    style::dim("note:"),
                    from.display(),
                    to.display()
                ),
                config::migrate::Migration::BothExist { old, new } => eprintln!(
                    "{} {} is no longer read; move its keys to {}",
                    style::warn("warning:"),
                    old.display(),
                    new.display()
                ),
                config::migrate::Migration::Migrated { .. } => {}
            }
        }
    }
    config::migrate::load_config_previewing(home.as_deref(), project_root)
}

fn run_search(query: &str, limit: usize, registry: Option<&str>, kind: Option<&str>) -> i32 {
    let cfg = match load_registry_config() {
        Ok(c) => c,
        Err(err) => {
            print_error_chain(&err);
            return EXIT_ERROR;
        }
    };

    let mut found_any = false;
    let mut skills_sh_failed = false;

    // If --registry is specified, search only that registry.
    if let Some(reg_name) = registry {
        let entry = match cfg.registries.iter().find(|r| r.name == reg_name) {
            Some(e) => e,
            None => {
                eprintln!("error: registry '{}' not found in config", reg_name);
                return EXIT_ERROR;
            }
        };
        let fresh = match index::ensure_fresh(entry) {
            Ok(f) => f,
            Err(err) => {
                print_error(&err);
                return EXIT_ERROR;
            }
        };
        if let Some(w) = fresh.warning.as_ref().filter(|_| !style::is_quiet()) {
            eprintln!("{}", style::warn(w));
        }
        let results = search::search_index(&fresh.index, query, kind);
        if !results.is_empty() {
            found_any = true;
            if !style::is_quiet() {
                println!("{}", style::dim(&format!("── {} ──", reg_name)));
                for r in &results {
                    println!(
                        "  {} [{}]\t{}",
                        style::name(&r.name),
                        r.kind,
                        style::dim(&format!("upskill add {}:{}", r.source, r.path))
                    );
                }
            }
        }
    } else {
        // Query skills.sh unless --kind filters to something other than "skill".
        let skip_skills_sh = kind.is_some() && kind != Some("skill");
        if !skip_skills_sh {
            match search::search(query, limit) {
                Err(err) => {
                    skills_sh_failed = true;
                    print_error(&err);
                }
                Ok(results) if !results.is_empty() => {
                    found_any = true;
                    if !style::is_quiet() {
                        println!("{}", style::dim("── skills.sh ──"));
                        for skill in &results {
                            let repo = skill
                                .source
                                .trim_start_matches("github/")
                                .trim_start_matches("gitlab/");
                            println!(
                                "  {}\t{}\t{}",
                                style::name(&skill.name),
                                style::dim(&format!("{} installs", skill.installs)),
                                style::dim(&format!("upskill add {repo} {}", skill.name))
                            );
                        }
                    }
                }
                Ok(_) => {}
            }
        }

        // Search all configured registries.
        for entry in &cfg.registries {
            let fresh = match index::ensure_fresh(entry) {
                Ok(f) => f,
                Err(err) => {
                    if !style::is_quiet() {
                        eprintln!(
                            "{}: {}",
                            style::warn(&format!("registry '{}'", entry.name)),
                            err
                        );
                    }
                    continue;
                }
            };
            if let Some(w) = fresh.warning.as_ref().filter(|_| !style::is_quiet()) {
                eprintln!("{}", style::warn(w));
            }
            let results = search::search_index(&fresh.index, query, kind);
            if !results.is_empty() {
                found_any = true;
                if !style::is_quiet() {
                    println!("{}", style::dim(&format!("── {} ──", entry.name)));
                    for r in &results {
                        println!(
                            "  {} [{}]\t{}",
                            style::name(&r.name),
                            r.kind,
                            style::dim(&format!("upskill add {}:{}", r.source, r.path))
                        );
                    }
                }
            }
        }
    }

    if !found_any && !style::is_quiet() {
        println!("no skills found for '{}'", query);
    }
    // If skills.sh failed and there are no configured registries to fall
    // back on, propagate the error (backwards-compatible behavior).
    if skills_sh_failed && cfg.registries.is_empty() {
        return EXIT_ERROR;
    }
    EXIT_SUCCESS
}

/// Unconfigure one MCP entry from its target during `remove-mcp`. CLI-first
/// for targets with a native remove verb (claude, copilot); falls back to
/// deleting the entry from the target's config file when the CLI is absent.
/// VS Code and opencode are config-only. CLI failures warn (never abort);
/// config-file errors propagate to the caller.
fn unconfigure_mcp(
    client: &str,
    name: &str,
    scope: upskill::plugin::PluginScope,
    target: &std::path::Path,
) -> anyhow::Result<()> {
    use upskill::plugin::PluginOutcome;

    // CLI-first for targets with a remove verb; `None` = config-only target.
    let cli_outcome = match client {
        "claude" => Some(upskill::mcp::uninstall_claude(name, scope)),
        "copilot" => Some(upskill::mcp::uninstall_copilot(name)),
        _ => None,
    };

    match cli_outcome {
        // CLI absent, or a config-only target → remove from the config file.
        Some(PluginOutcome::CliNotFound) | None => match client {
            "claude" => upskill::ancillary::remove_claude_mcp(target, name)?,
            "copilot" => upskill::ancillary::remove_copilot_mcp(name)?,
            "vscode" => upskill::ancillary::remove_vscode_mcp(target, name)?,
            "opencode" => upskill::ancillary::remove_opencode_mcp(target, scope, name)?,
            _ => {}
        },
        Some(PluginOutcome::Failed { stderr, exit_code }) => {
            eprintln!(
                "{} failed to remove MCP '{}' from {} (exit {:?}): {}",
                style::warn("warning:"),
                name,
                client,
                exit_code,
                stderr.trim()
            );
        }
        Some(_) => {}
    }
    Ok(())
}

fn run_remove_mcp(name: &str, bundle: Option<&str>, global: bool, project: bool) -> i32 {
    let at = match resolve_scope(global, project, NoFlag::Global) {
        Ok(at) => at,
        Err(err) => {
            print_error(&err);
            return err.exit_code();
        }
    };
    print_scope_line(&at);
    let mcp_scope = PluginScope::of(at.scope);
    let target = at.root;

    let mut lock = match upskill::lockfile::Lockfile::load(&target) {
        Ok(l) => l,
        Err(err) => {
            print_error_chain(&err);
            return EXIT_ERROR;
        }
    };

    let matching_mcps: Vec<upskill::lockfile::LockedMcp> = lock
        .mcps
        .iter()
        .filter(|m| m.name == name && bundle.is_none_or(|b| m.bundle == b))
        .cloned()
        .collect();

    if matching_mcps.is_empty() {
        match bundle {
            Some(b) => print_error(format!(
                "MCP '{}' of bundle '{}' not found in lockfile",
                name, b
            )),
            None => print_error(format!("MCP '{}' not found in lockfile", name)),
        }
        return EXIT_ERROR;
    }

    for mcp in &matching_mcps {
        if let Err(err) = unconfigure_mcp(&mcp.client, &mcp.name, mcp_scope, &target) {
            print_error_chain(&err);
            return EXIT_ERROR;
        }
    }

    match bundle {
        Some(b) => lock.remove_mcps_of_bundle(name, b),
        None => lock.remove_mcps_by_name(name),
    }
    if let Err(err) = lock.save(&target) {
        print_error_chain(&err);
        return EXIT_ERROR;
    }

    if !style::is_quiet() {
        match bundle {
            Some(b) => println!(
                "{} MCP server '{}' of bundle '{}'",
                style::success("Removed"),
                style::name(name),
                b
            ),
            None => println!(
                "{} MCP server '{}'",
                style::success("Removed"),
                style::name(name)
            ),
        }
    }

    EXIT_SUCCESS
}

fn run_index(registry: Option<&str>, clear: bool) -> i32 {
    if clear {
        let dir = index::cache_dir();
        if dir.exists() {
            if let Err(err) = std::fs::remove_dir_all(&dir) {
                eprintln!("error: failed to clear index cache: {}", err);
                return EXIT_ERROR;
            }
        }
        if !style::is_quiet() {
            println!("cleared index cache");
        }
        return EXIT_SUCCESS;
    }

    let cfg = match load_registry_config() {
        Ok(c) => c,
        Err(err) => {
            print_error_chain(&err);
            return EXIT_ERROR;
        }
    };

    let entries: Vec<_> = if let Some(name) = registry {
        match cfg.registries.iter().find(|r| r.name == name) {
            Some(e) => vec![e.clone()],
            None => {
                eprintln!("error: registry '{}' not found in config", name);
                return EXIT_ERROR;
            }
        }
    } else {
        cfg.registries.clone()
    };

    if entries.is_empty() {
        if !style::is_quiet() {
            println!("no registries configured");
        }
        return EXIT_SUCCESS;
    }

    for entry in &entries {
        if !style::is_quiet() {
            println!("indexing {}...", entry.name);
        }
        match index::build_index(entry) {
            Ok(idx) => {
                if let Err(err) = index::write_index(&idx) {
                    eprintln!("error: failed to write index for '{}': {}", entry.name, err);
                    return EXIT_ERROR;
                }
                if !style::is_quiet() {
                    println!("  {} items indexed", idx.items.len());
                }
            }
            Err(err) => {
                eprintln!("error: failed to index '{}': {}", entry.name, err);
                return EXIT_ERROR;
            }
        }
    }
    EXIT_SUCCESS
}

#[cfg(test)]
mod tests {
    use super::*;
    use upskill::pipeline::PreviewItem;

    #[test]
    fn the_notice_looks_up_the_sources_for_5_seconds_at_most() {
        assert_eq!(NOTICE_TIME_LIMIT, Duration::from_secs(5));
    }

    fn item(action: PreviewAction) -> PreviewItem {
        PreviewItem {
            kind: ItemKind::Skill,
            name: "tool".into(),
            action,
            write: Vec::new(),
            delete: Vec::new(),
            kept_modified: Vec::new(),
            forced: Vec::new(),
            blocking: Vec::new(),
            record_only: false,
        }
    }

    fn preview(items: Vec<PreviewItem>) -> SourcePreview {
        SourcePreview {
            details: Default::default(),
            source: "local:/src".into(),
            items,
            kept_notes: Vec::new(),
            handshake: Vec::new(),
            adopted: None,
            bundle_changes: Vec::new(),
            vanished_bundles: Vec::new(),
        }
    }

    fn p(path: &str) -> PathBuf {
        PathBuf::from(path)
    }

    #[test]
    fn parse_answer_follows_the_table() {
        for line in ["y", "yes", "Y", "YeS", "  y \n", "yes\r\n"] {
            assert_eq!(parse_answer(Some(line)), SourceDecision::Apply, "{line:?}");
        }
        for line in ["q", "quit", "Q", " QUIT \n"] {
            assert_eq!(parse_answer(Some(line)), SourceDecision::Stop, "{line:?}");
        }
        for line in ["n", "no", "N", "", "\n", "maybe", "yy"] {
            assert_eq!(parse_answer(Some(line)), SourceDecision::Skip, "{line:?}");
        }
        assert_eq!(parse_answer(None), SourceDecision::Stop);
    }

    #[test]
    fn render_block_of_a_source_without_changes_says_up_to_date() {
        assert_eq!(
            render_block(&preview(Vec::new())),
            vec!["local:/src", "  up to date"]
        );
    }

    #[test]
    fn render_block_puts_dropped_tools_between_items_and_skipped_names() {
        let mut preview = preview(vec![item(PreviewAction::Update)]);
        preview.details.selection_skipped = vec!["other".to_string()];
        preview.details.agent_tool_warnings = vec![upskill::pipeline::AgentToolWarning {
            name: "helper".to_string(),
            dropped: upskill::generate::copilot::DroppedTools {
                tools: vec![upskill::model::ToolCap::Read],
                all_dropped: false,
            },
            entry_path: p(".github/agents/helper.agent.md"),
        }];
        let lines = render_block(&preview);
        assert_eq!(lines.len(), 4, "{lines:?}");
        assert!(lines[1].starts_with("  update "), "{lines:?}");
        assert_eq!(
            lines[2],
            "  warning: agent helper: the Copilot output drops the tool read"
        );
        assert!(lines[3].starts_with("  skipped other "), "{lines:?}");
    }

    #[test]
    fn render_block_counts_unchanged_files_and_names_kept_ones() {
        let mut update = item(PreviewAction::Update);
        update.write = vec![p("a.md"), p("b.md")];
        update.delete = vec![p("c.md")];
        update.kept_modified = vec![p("notes.md")];
        assert_eq!(
            render_block(&preview(vec![update]))[1],
            "  update   skill tool   3 files, keeps modified notes.md (no longer produced)"
        );
    }

    #[test]
    fn render_block_names_a_forced_file_and_does_not_count_it() {
        let mut update = item(PreviewAction::Update);
        update.write = vec![p("a.md"), p("b.md")];
        update.forced = vec![p("a.md")];
        assert_eq!(
            render_block(&preview(vec![update]))[1],
            "  update   skill tool   1 file, replaces a.md (--force)"
        );
    }

    #[test]
    fn render_item_says_deletes_for_a_forced_file_that_the_update_deletes() {
        let mut update = item(PreviewAction::Update);
        update.write = vec![p("a.md")];
        update.delete = vec![p("b.md")];
        update.forced = vec![p("b.md")];
        assert_eq!(
            render_item(&update),
            "  update   skill tool   1 file, deletes b.md (--force)"
        );
    }

    #[test]
    fn render_block_of_complete_remove_skip_and_record_only() {
        let mut complete = item(PreviewAction::Complete);
        complete.write = vec![p("a.md")];
        let mut remove = item(PreviewAction::Remove);
        remove.delete = vec![p("a.md")];
        remove.kept_modified = vec![p("b.md")];
        remove.forced = vec![p("c.md")];
        let mut skip = item(PreviewAction::Skip);
        skip.blocking = vec![p("a.md"), p("b.md")];
        let mut record = item(PreviewAction::Update);
        record.record_only = true;
        let lines = render_block(&preview(vec![complete, remove, skip, record]));
        assert_eq!(
            lines[1..],
            [
                "  complete skill tool   1 file",
                "  remove   skill tool   no longer in source, 1 file, keeps modified b.md, \
                 deletes c.md (--force)",
                "  skip     skill tool   modified or not managed by upskill: a.md, b.md",
                "  update   skill tool   record only",
            ]
        );
    }

    #[test]
    fn render_block_lists_handshake_files_then_notes() {
        let mut source = preview(Vec::new());
        source.handshake = vec![p("CLAUDE.md")];
        source.kept_notes = vec![p("style.md")];
        assert_eq!(
            render_block(&source),
            vec![
                "local:/src",
                "  write    CLAUDE.md",
                "  kept modified file: style.md",
            ]
        );
    }

    #[test]
    fn render_block_of_a_note_only_source_says_up_to_date_first() {
        let mut source = preview(Vec::new());
        source.kept_notes = vec![p("style.md")];
        assert_eq!(
            render_block(&source),
            vec![
                "local:/src",
                "  up to date",
                "  kept modified file: style.md"
            ]
        );
    }

    #[test]
    fn render_result_lists_the_non_zero_counts() {
        let result = SourceResult {
            source: "s".into(),
            updated: 2,
            removed: 1,
            kept_modified: 1,
            ..SourceResult::default()
        };
        assert_eq!(
            render_result(&result),
            "  2 updated, 1 removed, 1 modified file(s) kept"
        );
        assert_eq!(render_result(&SourceResult::default()), "  applied");
        let files_only = SourceResult {
            changed_files: 2,
            ..SourceResult::default()
        };
        assert_eq!(render_result(&files_only), "  2 file(s) changed");
        let both = SourceResult {
            updated: 1,
            changed_files: 1,
            ..SourceResult::default()
        };
        assert_eq!(render_result(&both), "  1 updated, 1 file(s) changed");
    }

    #[test]
    fn error_chain_text_leaves_out_both_marker_layers() {
        let err = anyhow::anyhow!("root cause")
            .context("outer step")
            .context(upskill::pipeline::AdoptedBeforeFailure {
                paths: vec!["a".into()],
            })
            .context(upskill::pipeline::SkippedBeforeFailure {
                sources: Vec::new(),
            });
        assert_eq!(error_chain_text(&err), "outer step: root cause");
        let plain = anyhow::anyhow!("root cause").context("outer step");
        assert_eq!(error_chain_text(&plain), format!("{plain:#}"));
    }

    /// A plain context layer above a marker layer is kept: a layer is removed
    /// only when the error holds a marker type and the layer prints the text
    /// of that marker type, whatever the position of the layer.
    #[test]
    fn error_chain_text_keeps_a_plain_layer_above_a_marker() {
        let err = anyhow::anyhow!("root cause")
            .context(upskill::pipeline::AdoptedBeforeFailure {
                paths: vec!["a".into()],
            })
            .context("plain step");
        assert_eq!(error_chain_text(&err), "plain step: root cause");
    }

    /// The prepare phase of `update` reads `interrupted()` of each observer,
    /// which follows the flag that the signal handler sets. The flag is
    /// global, so the three observers are checked in one test and the flag
    /// is cleared again.
    #[test]
    fn every_update_observer_reports_the_interrupt_flag() {
        let observers: [&dyn UpdateObserver; 3] = [
            &ApplyAll,
            &DryRunObserver::default(),
            &TerminalObserver::default(),
        ];
        for observer in observers {
            assert!(!observer.interrupted());
        }
        INTERRUPTED.store(true, Ordering::SeqCst);
        let after: Vec<bool> = observers.iter().map(|o| o.interrupted()).collect();
        INTERRUPTED.store(false, Ordering::SeqCst);
        assert_eq!(after, vec![true, true, true]);
    }

    #[test]
    fn closing_summary_counts_items_and_sources() {
        let mut report = UpdateReport {
            sources_considered: 2,
            sources_applied: 1,
            // The two entries below are of one item; 3 is the number of
            // items that the run covers, for example with planned
            // dependencies that have no status line.
            items_in_run: 3,
            ..UpdateReport::default()
        };
        for status in [
            UpdateStatus::Updated {
                old_hash: None,
                new_hash: None,
            },
            UpdateStatus::NotApplied {
                action: PreviewAction::Update,
            },
        ] {
            report.items.push(upskill::pipeline::UpdatedItem {
                kind: ItemKind::Skill,
                name: "x".into(),
                source: "s".into(),
                status,
            });
        }
        assert_eq!(
            closing_summary(&report),
            "Updated 1 of 3 item(s) from 1 of 2 source(s)."
        );
        report.sources_not_applied = 1;
        assert_eq!(
            closing_summary(&report),
            "Updated 1 of 3 item(s) from 1 of 2 source(s). 1 source(s) not applied."
        );
        report
            .skipped_sources
            .push(upskill::pipeline::SkippedSource {
                cause: upskill::pipeline::SkipCause::Unreachable,
                source: "u".into(),
                error: "e".into(),
            });
        assert_eq!(
            closing_summary(&report),
            "Updated 1 of 3 item(s) from 1 of 2 source(s). 1 source(s) not applied. \
             1 source(s) skipped."
        );
        report.skipped_sources.clear();
        report.stopped = true;
        assert_eq!(
            closing_summary(&report),
            "Updated 1 of 3 item(s) from 1 of 2 source(s). 1 source(s) not applied. Stopped."
        );
        report.sources_remaining = 3;
        assert_eq!(
            closing_summary(&report),
            "Updated 1 of 3 item(s) from 1 of 2 source(s). 1 source(s) not applied. \
             Stopped; 3 source(s) not examined."
        );
    }
}
