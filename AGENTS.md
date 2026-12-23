# AGENTS.md

Instructions for AI coding agents working in this repository.

## Project

upskill is a Rust CLI for authoring and distributing AI-assistance content
(rules, skills, agents) across multiple AI coding clients (Claude Code, Copilot,
opencode) from a single source of truth. The central abstraction is
**generation** — SSOT in, per-client output out.

**Released.** The redesign around the SSOT-to-client generation pipeline shipped
in v0.2.0, and later releases extend it. See
[ADR-0001](docs/adr/0001-multi-kind-compiler-architecture.md) for the umbrella
decision and the rest of `docs/adr/` for concern-specific design.

**Design priority**: single static binary, ~3 MB target. No Node.js, no npm, no
async runtime, no `git2` (shell out to `git` instead). Other deps are admitted
on a case-by-case basis — see ADR-0001 §3 (dependency philosophy relaxed for
`serde_yaml_ng`, `pulldown-cmark`, `dprint-plugin-markdown`).

## Stack

- **Language**: Rust, edition 2024. **MSRV: 1.85** (first stable to support
  edition 2024).
- **Crate**: `upskill` is both library (`lib.rs`) and binary (`main.rs`).
- **Dependencies**: `clap` 4 (derive), `anyhow` 1, `thiserror` 2, `serde` 1,
  `serde_json` 1, `serde_yaml_ng` 0.10, `toml` 1, `pulldown-cmark` 0.11,
  `dprint-plugin-markdown` `=0.21.1` (exact pin — see
  [ADR-0003](docs/adr/0003-generation-pipeline.md)), `sha2` 0.11, `ureq` 2,
  `ctrlc` 3.
- **Out**: `tokio`, `reqwest` (no async, `ureq` is sync), `git2` (~5 MB — shell
  out to `git`), `dialoguer` (raw stdin is enough). Don't add these without a
  strong reason recorded in an ADR.
- **Release profile**: `opt-level = "z"`, `lto`, `codegen-units = 1`, `strip`,
  `panic = "abort"`.

## Build commands

```bash
cargo test <test_name>  # Run a single test
just assemble           # Compile
just test               # Run all tests
just lint               # Lint + format check
just check              # Run all checks (test + lint)
just build              # Assemble + check
just verify             # Commit check + build — run before PR
just fmt                # Format Rust + Markdown
just book               # Build the mdBook docs into book/
just book-serve         # Serve the mdBook with live reload (opens in browser)
just smoke              # List the smoke test cells; `just smoke --run` makes paid model calls
```

After `git clone` or `git worktree add`, run `./bootstrap` once. It installs
`git-std` (from `driftsys/git-std`) into `~/.local/bin` and runs
`git std bootstrap`. Release tagging (`just release`) uses `git std bump`.

## Architecture

Primary crate:

- `upskill` — library/CLI implementation and domain logic in Rust.

### Module layout

```text
src/
├── main.rs              CLI entry point, clap derive, command dispatch
├── lib.rs               Module declarations and re-exports
│
├── model/               SSOT data model:
│                        Rule, Skill, Agent, Command, Hook, Bundle + common
│                        + `entry.rs`: the list of entry files and the
│                        file-name-to-kind function
├── parse/               SSOT parsing: YAML frontmatter + bundle loader/discovery
│                        + HOOK.md body sections
├── generate/            SSOT → per-client rendering:
│                        Client enum + claude/copilot/opencode + directives + dprint
│
├── source.rs            Source URL parsing and classification (typed errors)
├── fetch.rs             Git clone, shallow clone, local path resolution
├── search.rs            skills.sh API search
├── index.rs             Registry index: scan, cache, HEAD-based freshness check
├── config.rs            User and project configuration loading and merging
│                        (global `config.toml`, project layer from `upskill.toml`)
├── config/migrate.rs    One-time conversion of the retired YAML config files
├── manifest.rs          The project manifest `upskill.toml`
├── scope.rs             The two install scopes (project, global) and their roots
├── select.rs            Consumer-side client selection (`--claude`, `--copilot`, ...)
├── target.rs            Stable identities for client configuration surfaces
├── conflict.rs          Item conflict detection for `upskill add`
├── pack.rs              Build Claude Code and Copilot CLI plugin output from a bundle
├── catalog.rs           Marketplace files of pack --catalog
├── pack/hooks.rs        Hook file, context files and command-hook resources
├── plugin.rs            Client CLI shell-out for plugin installation
├── recommend.rs         Recommended bundles and plugins of the project manifest:
│                        which are missing, and the command that adds each
├── mcp.rs               Client-native MCP server configuration
├── style.rs             Output styling and the color disable chain
│
├── pipeline/            Local + git → per-client install pipeline,
│                        git-config clone URLs, SSOT hashing,
│                        list / remove / update / doctor over the lockfile,
│                        update check (`check.rs`: `git ls-remote`, no fetch)
├── legacy/              Frozen historical output layout
├── bundle.rs            Bundle dependency resolution
├── lint.rs              Author command — validate SSOT against the format spec
├── fmt.rs               Author command — canonicalise YAML frontmatter
├── scaffold.rs          Author command — `upskill new <kind> <name>`
├── support.rs           Support level table (client x kind), printed by `doctor`
├── release.rs           CLI release check: version parsing, tag selection,
│                        release URL, time limit and opt-out variable
├── notice.rs            `update --notice`: when a session notice line prints,
│                        its cache file and run lock; removal of current items
│                        from the cache after an applying `update`
├── ancillary.rs         CLAUDE.md / opencode.json / .vscode/settings.json
│                        first-time hand-shake files
└── lockfile.rs          .upskill-lock.json (`schema: 3`; reads `schema: 1` and `2`)
```

Outside `src/`, `plugins/` holds the sources of the session-notice hook plugins
for Claude Code and Copilot CLI. Each plugin calls `upskill update --notice`
from a session-start hook; the Copilot plugin adds `--repeat`, because Copilot
CLI gives the line to the model and does not show it to the user. The Claude
Code hook uses the matcher `startup` because the notice is meant for a new
session: a resumed, cleared, compacted or forked session does not run the lookup
again. These plugins are no longer published as standalone plugins. `pack`
embeds their hook files, through `include_str!` in `src/pack/hooks.rs`, in the
plugin of every bundle that has rules. The published `upskill` plugin is
generated by `pack` from `skills/upskill.bundle.yaml`, and the repository
`driftsys/metapowers` holds the output in `plugins/` and the marketplace
manifests (`.claude-plugin/marketplace.json` for Claude Code,
`.github/plugin/marketplace.json` for Copilot CLI). The release step in
[CONTRIBUTING.md](CONTRIBUTING.md) regenerates it. `driftsys/metapowers` also
commits the plugins of its own bundles in `packed/`, written by
`upskill pack --all --force --source https://github.com/driftsys/metapowers --out packed --catalog .`.
Its CI runs that command with the upskill release that `UPSKILL_VERSION` names
in its `.github/workflows/ci.yml`, and fails when `git status --porcelain`
reports a change. Each of the two runs keeps the marketplace entries of the
other, because their sources are outside its `--out`.

Documentation map: [docs/README.md](docs/README.md). The published mdBook source
is `docs/book/`; specifications are included from their canonical files. Working
specs and plans are in `docs/wip/`; research is in `docs/technotes/`.

Core docs (published at <https://driftsys.github.io/upskill/>):

- `docs/book/intro.md` — book entrypoint
- `docs/book/getting-started.md` / `docs/book/commands.md` /
  `docs/book/recipes.md` — user guide
- `docs/book/conventions.md` — upskill conventions, including the recommended
  `skills/` layout
- `docs/specification/specification.md` — upskill specification
- `docs/specification/format-spec.md` — portable on-disk content format
- `docs/adr/` — architecture decisions; [the index](docs/adr/README.md) lists
  all records

### Key conventions

- **Error handling**: use `anyhow::Result<T>` + `.with_context()` by default.
  `source.rs` uses `thiserror` for `SourceParseError`.
- **`main.rs` only does I/O orchestration** — call modules, handle errors, print
  results. Business logic lives in the library modules.
- **Only `main.rs` writes to stdout/stderr.** Every other module returns data
  structures or `Result<T>`; presentation belongs in `main.rs`.
- **Zero warnings policy** — compiler, clippy, and docs tooling. `-D warnings`
  is enforced in CI.
- **Clippy `too_many_arguments`** — group related flags into structs (e.g.
  `AddContext`) when a function would exceed 7 params.

### Install layout

Per-item generated output, copy only (no symlinks). One lockfile shape
(`.upskill-lock.json`, written as `schema: 3`; `schema: 1` and `schema: 2` are
still read) in two possible locations: `<cwd>/` (project scope, committed) or
`$HOME/` (global scope, not committed). Per-client output paths and ancillary
files (`CLAUDE.md`, `.vscode/settings.json`, `opencode.json`) are specified in
[ADR-0003](docs/adr/0003-generation-pipeline.md) and
[format-spec §7](docs/specification/format-spec.md); the global Copilot paths
are in [specification §3.1](docs/specification/specification.md).

The opencode config file (`opencode.json`) is at the project root in the project
scope. In the global scope it is `$XDG_CONFIG_HOME/opencode/opencode.json` (when
absolute) or `~/.config/opencode/opencode.json`. A trial with opencode 2.1.4
confirmed the second location and not `$HOME/opencode.json`. In the trials of
issue #581, opencode loaded the `instructions` of the first location; no trial
tested MCP entries there. upskill writes `plugin_uri` entries to the `plugins`
array and MCP servers to the `mcp` map of the scope's config. In opencode 2.1.4,
`opencode plugin add` writes the exact `module` argument to the global config's
`plugins` array in both scopes. In the global scope upskill also writes, for
each rule that is installed for opencode, the absolute path of the rule's
generated file (`<home>/.agents/rules/<name>/RULE.md`) to its `instructions`
array, because opencode expands no `**` glob there; `remove` and `add --exclude`
delete the entry of a rule that they remove, `update` writes the entries of the
rules it installs and deletes those of rules that left the source, `add` and
`update` delete the entry of a rule that the lockfile records for other clients
than opencode (`remove` keeps it), and `doctor` reports a missing entry, such a
stale entry, and an entry of the same form for a name that the lockfile does not
record, which upskill keeps
([ADR-0008](docs/adr/0008-plugin-install-shellout.md), issue #581).

Without a scope flag, `add` stops outside a git repo (exit 2); `update`,
`remove` and `remove-mcp` use the global scope there; `list`, `doctor`,
`update --check` and `update --notice` report both scopes. The project scope is
refused (exit 2, pass `--global`) when `cwd` is the home directory. A global
install writes Copilot content under `$HOME/.copilot/`. `add`, `update`,
`remove` and `remove-mcp` print `scope: <scope> (<root>)` to stderr unless
`--quiet` is set; `update --check` and `update --notice` print no scope line,
and with no flag in the home directory they report the global scope instead of
refusing. `update --notice` is built for a session-start hook: it exits 0 in
every case after argument parsing, also on an interrupt, writes nothing to
stderr, never fetches, and keeps for each scope root the time of the last check,
the updates found and the printed set in `<cache>/upskill/notice.json`
(`$XDG_CACHE_HOME` when absolute, else `~/.cache`). Before reading the cache, it
creates `notice.lock` in the same directory. A lock dated less than 60 seconds
before or after the current time makes another run exit silently. A lock dated
at least 60 seconds before or after the current time is removed only if the
observed ownership token still matches. The run then retries creation once. A
changed token makes the run exit silently, as for a busy lock. Each run writes a
unique token and removes the lock on completion only if that token still
matches. An interrupted run can leave its lock to expire. The token check and
removal are separate operations, so simultaneous replacements can still race.
Other lock errors allow the run to continue without a lock. It prints a set
once; with `--repeat` (valid only with `--notice`) it prints at every run that
can proceed past the run lock while cached updates remain. An applied `update`
removes from the cached updates of its scope root the items that it reports as
updated, moved to the current layout, up to date, completed after an
interruption, or removed, and the old names of applied renames. A cache failure
there prints nothing. The notice also checks for a newer upskill release: one
`git ls-remote --tags` of `https://github.com/driftsys/upskill` at most once in
24 hours, with a 3-second limit, skipped when `UPSKILL_NO_UPDATE_CHECK` is
nonempty. It fetches no content. When the current directory (not the home
directory, no walk-up) holds an `upskill.toml` with `[recommend]` entries, it
also prints, once per set, the command of each recommended bundle that the
global lockfile lacks (computed at every run) and of each recommended plugin
that `claude plugin list --scope user` or `copilot plugin list` does not show.
The plugin check runs at most once in 24 hours under the 5-second limit (a check
with no answer is not recorded and runs again at the next notice), and
`notice.json` caches only the missing plugin ids under `recommend`. A malformed
manifest or config, or an unreadable lockfile, prints no recommendation. A
failed or timed-out plugin CLI keeps the earlier result of that plugin, and a
CLI that is not installed drops it (on Unix only; on Windows it counts as a
failed check, debt #737); bundle lines still print.

### Source format

`upskill add` accepts:

- `owner/repo` — GitHub shorthand
- `owner/repo@ref` — pinned ref/tag/branch
- `owner/repo:path/to/items` — subfolder that contains the item directories (a
  subfolder or repository root that is itself one item directory is refused)
- `owner/repo@ref:path` — combined
- `https://github.com/owner/repo[...]` — full URL
- `https://<host>/<path>[...]` — any other https git host (GitLab including
  self-hosted and subgroups, Bitbucket, Gitea, …)
- `.`, `./path`, `../path`, `/abs/path`, `~/path` — local paths
- Windows only, `.\path`, `..\path`, `\\?\C:\path`, and
  `\\?\UNC\server\share\path` — local paths

### Authentication

upskill never injects credentials into clone URLs. Clones use the bare
`https://<host>/...` URL and rely entirely on git's own configuration —
credential helpers (keychain, manager), `url.<base>.insteadOf` rewrites, and
SSH. There are no token env vars or `gh` / `glab` CLI fallbacks; configure git
the way you would for any manual `git clone`.

### Exit codes

| Outcome       | Code |
| ------------- | ---- |
| Success       | 0    |
| General error | 1    |
| Usage error   | 2    |
| SIGINT        | 130  |

### Testing

- **Unit tests** live alongside modules. `source.rs` is pure — test parsing
  exhaustively. Other unit tests cover flag resolution, lockfile read/write,
  hash computation, env-var precedence, fetch with subfolder, etc.
- **Integration tests** live in `tests/` as `cli_*.rs` files and use
  `assert_cmd` + `tempfile`. Construct the binary through
  `common::upskill_cmd(&fake_home)` — never a raw
  `Command::cargo_bin("upskill")`. The harness points `HOME`/`USERPROFILE` at a
  tempdir so a stray global-scope write can't land in the developer's real
  `$HOME` (`add` outside a git repo needs `--project` or `--global`).
  `tests/cli_test_harness_guard.rs` enforces this; a file that must control
  `HOME` itself opts out with an `upskill-allow-raw-cargo-bin: <reason>`
  comment. Pattern:

  ```rust
  mod common;

  let tmp = tempfile::tempdir().unwrap();
  let home = tmp.path().join("home");
  std::fs::create_dir_all(&home).unwrap();
  common::upskill_cmd(&home)
      .current_dir(tmp.path())
      .args(["add", "owner/repo", "--claude"])
      .assert()
      .success();
  ```

- Existing test files:
  - **CLI:** `cli_add`, `cli_add_git_subfolder_item`, `cli_add_root_item`,
    `cli_alias_requires`, `cli_bundle_cross_source`, `cli_bundle_install`,
    `cli_ci_mode`, `cli_client_filtering`, `cli_colocation_remove`,
    `cli_conflict`, `cli_doctor`, `cli_doctor_orphan`,
    `cli_doctor_source_lookup`, `cli_exit_codes`, `cli_fmt`, `cli_global_scope`,
    `cli_install`, `cli_interrupted`, `cli_legacy_source_labels`, `cli_lint`,
    `cli_list`, `cli_lockfile_schema`, `cli_mangen`, `cli_mcp`, `cli_misc`,
    `cli_new`, `cli_opencode_plugins`, `cli_opencode_rules`, `cli_ownership`,
    `cli_pack`, `cli_pack_only_items`, `cli_plugin_smoke_fixture`, `cli_quiet`,
    `cli_recommend`, `cli_recorded_path_guard`, `cli_relaxed_naming`,
    `cli_remove`, `cli_repeatable`, `cli_requires`, `cli_resources`,
    `cli_scope`, `cli_search`, `cli_smoke_source`, `cli_stdio_discipline`,
    `cli_support_levels`, `cli_update`, `cli_update_bundle`, `cli_update_check`,
    `cli_update_excludes`, `cli_update_notice`, `cli_update_prompt`,
    `cli_update_rename`, `cli_update_source_overlap`,
    `cli_update_unreachable_source`, `cli_ux_polish`.
  - **Pipeline:** `pipeline_ignore`, `pipeline_local`, `pipeline_lockfile`,
    `pipeline_mcp`, `pipeline_source`.
  - **Generation (v0.2 pipeline):** `generate_skills`, `generate_rules`,
    `generate_agents`, `generate_strip_ssot_fields`. Golden fixtures in
    `tests/fixtures/`.
  - **Parsing:** `parse_bundles`.
  - **Plugins:** `plugins_notice_hook` (the `upskill` hook plugins in
    `plugins/`), `plugins_setup_hook` (the `upskill-setup` session-start hook
    script).
  - **Release:** `release_workflow` (publishing gate and targets of
    `.github/workflows/release.yml`).
  - **Harness:** `tests/common/mod.rs` (`upskill_cmd`) and
    `cli_test_harness_guard` (enforces the fake-`$HOME` convention).
  - When adding behavior, prefer extending the matching file or creating a new
    `cli_<area>.rs` / `pipeline_<area>.rs` / `generate_<area>.rs`.

### Available skills

Skills provide specialized instructions and workflows for specific tasks. Use
the skill tool to load a skill when a task matches its description.

<available_skills>
<skill>
<name>upskill-evaluating-prompts</name>
<description>Use when setting up the RED-GREEN-REFACTOR cycle for a rule, skill,
or subagent — i.e., when the `writing-*` skills tell you to "run a failing test
first." Trigger when authoring meta-skills, when validating that an existing
rule/skill/subagent actually shapes behavior, or when auditing whether a skill
activates correctly. Do NOT trigger for content authoring itself — see
upskill-writing-rules, writing-skills, upskill-writing-subagents.</description>
<location>skills/upskill-evaluating-prompts/SKILL.md</location>
</skill>
<skill>
<name>upskill-prompt-design</name>
<description>Use as the entry point to the upskill framework's prompt-design
discipline. Trigger when someone is new to the framework, when an author is not
sure which meta-skill to activate, when reviewing how a team is using
rules/skills/subagents, or when cross-cutting concerns (portability across
clients, classification, token economics, composition patterns) come up. Do NOT
trigger for general one-shot prompt-writing guidance — that is an onboarding
concern outside the framework. Do NOT trigger for specific authoring tasks —
hand off to upskill-prompt-distilling, upskill-writing-rules, writing-skills,
upskill-writing-subagents, or upskill-managing-content.</description>
<location>skills/upskill-prompt-design/SKILL.md</location>
</skill>
<skill>
<name>upskill-prompt-distilling</name>
<description>Use BEFORE authoring any rule, skill, or subagent. Trigger when
someone says "we should encode X", "the agent keeps forgetting Y", "let's add a
rule for Z", or any variant where new behavior needs to live somewhere in the
framework. Also trigger when reviewing existing content that is misbehaving —
wrong-layer placement is a common silent root cause. Do NOT trigger for refining
content already correctly placed; hand off to upskill-writing-rules,
writing-skills, or upskill-writing-subagents.</description>
<location>skills/upskill-prompt-distilling/SKILL.md</location>
</skill>
<skill>
<name>upskill-managing-content</name>
<description>Use when working in an upskill-consumer repo and needing to add,
modify, vendor, audit, or remove installed content (rules, skills, agents,
bundles). Trigger when `upskill lint` or `upskill doctor` reports issues.
Trigger when adding a third-party bundle or updating one from upstream. Trigger
when generated per-client files (e.g., `.claude/`, `.github/skills/`) look stale
or wrong. Do NOT trigger for actual authoring decisions — hand off to
upskill-prompt-distilling, upskill-writing-rules, writing-skills, or
upskill-writing-subagents. Do NOT trigger for cosmetic typo fixes in skill
bodies; raw edits to source registry files plus `upskill lint` are
sufficient.</description>
<location>skills/upskill-managing-content/SKILL.md</location>
</skill>
<skill>
<name>upskill-writing-rules</name>
<description>Use when adding or editing rules in CLAUDE.md, AGENTS.md, or any
always-loaded instructions file. Trigger when authoring repo conventions,
invariants, or behavioral guardrails. Also trigger when an existing rule is
being violated despite being present — that means the rule needs refactoring,
not the agent. Do NOT trigger for skill or subagent authoring; see
writing-skills and upskill-writing-subagents.</description>
<location>skills/upskill-writing-rules/SKILL.md</location>
</skill>
<skill>
<name>upskill-writing-bundles</name>
<description>Use when authoring or editing upskill .bundle.yaml manifests —
declaring items, plugins, requires dependencies, naming conventions, or
troubleshooting bundle resolution errors. Also use when adding plugin install
declarations for client CLIs (Claude Code, Copilot, VS Code,
opencode).</description>
<location>skills/upskill-writing-bundles/SKILL.md</location>
</skill>
<skill>
<name>upskill-writing-subagents</name>
<description>Use when designing a new subagent or modifying an existing one's
system prompt, tool surface, or return contract. Trigger when the parent is
observed doing work inline that should be delegated, OR when a subagent is
observed dumping raw output, OR when subagent scope is drifting. Also trigger
when designing managed/project-scoped/user-global subagent tiers with different
permission models. Do NOT trigger for skill or rule authoring; see
writing-skills and upskill-writing-rules.</description>
<location>skills/upskill-writing-subagents/SKILL.md</location>
</skill> </available_skills>

## Workflow

Workflow model:

```text
Story/Task -> ATDD -> TDD -> Implement -> Update SPEC/USAGE -> PR -> Review -> Merge
```

1. Start from acceptance criteria. Read the issue and write acceptance tests
   first.
2. Work by example: start with ATDD integration tests using CLI/snapshot
   testing, then move to TDD with focused unit tests.
3. Update specification and usage docs with implementation changes.
4. One PR per story/task with code, tests, and docs together.
5. Use Conventional Commits (`feat`, `fix`, `refactor`, `docs`, `test`,
   `chore`).
6. Before opening a PR, run `just fmt` then `just verify`.
7. After opening a PR, fix CI issues first, then respond to review comments.
8. Fix critical findings immediately.
9. Track non-critical follow-up work as debt in a story.
10. Merge with a squash commit to keep history clean.

Agent-specific rules:

- Start from acceptance criteria first.
- Work by example: start with ATDD integration tests using CLI/snapshot testing,
  then move to TDD with focused unit tests.
- Every branch must be sandboxed in its own git worktree, in
  `.claude/worktrees/<branch>` (already gitignored).
- Keep code, tests, and docs in the same PR.
- Use Conventional Commits (`feat`, `fix`, `refactor`, `docs`, `test`, `chore`).
- Before opening a PR, run `just fmt` then `just verify`.
- After opening a PR, fix CI issues first, then respond to review comments on
  the PR.
- Fix critical findings immediately.
- Track non-critical follow-up work as debt in a story.

## Issue Model

Issue hierarchy:

```text
Initiative (label only - initiative:<name>)
  -> Epic (issue + epic + epic:<name> labels)
         -> Story  (user-facing requirement)
         -> Task   (technical requirement)
         -> Debt   (refactoring/review findings)
```

Issue types and labels:

- Epic: `epic`
- Story: `story`
- Task: `task`
- Debt: `debt`
- Bug: `bug`

Severity:

- `K0`: Must-have
- `K1`: Should-fix
- `K2`: Nice-to-have

Effort:

- `XS`: Trivial
- `S`: Small
- `M`: Medium
- `L`: Large
- `XL`: Extra large

Priority matrix:

```text
          XS   S    M    L     XL
K0     P0   P0   P0   P1    P1
K1     P0   P1   P1   P2    drop
K2     P1   P2   P2   drop  drop
```

Issue rules:

1. Every story/task/debt starts with `Epic:` as the first non-blank body line
   (`Epic: #N` or `Epic: org/repo#N`).
2. Use one `epic:<name>` label plus one issue-type label.
3. When creating a child issue, update the parent epic task list.
4. Epics are created by humans; agents create stories, tasks, and debt.

Review findings policy:

- `K0`: fix in the PR immediately (or open a bug issue if blocked).
- `K1` / `K2`: open a debt issue with severity, effort, and priority labels.

Reference process: [fast-track](https://github.com/driftsys/fast-track)

## Conventions

- Zero warnings policy for compiler, clippy, and docs tooling.
- Use `cargo fmt` and `clippy`; prefer `just fmt` before committing.
- Keep modules focused; avoid generic helper buckets.
- Prefer typed errors and clear user-facing messages.
- Add comments only where logic is non-obvious.

<!-- git-std:bootstrap -->

## Post-clone setup

Run `./bootstrap` after `git clone` or `git worktree add`.
