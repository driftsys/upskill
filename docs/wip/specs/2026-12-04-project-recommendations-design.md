# Project manifest `upskill.toml`, with recommendations — design

Status: draft, approach agreed 2026-12-04. Date: 2026-12-04.

## Intent

A team needs two kinds of content that a clone of the repository does not give:

- **client plugins**, for example `upskill@metapowers`, installed per user
  through Claude Code or Copilot CLI;
- **global-scope bundles**, installed in each person's `$HOME`.

Today each team member must know about this content and install it by hand.
Claude Code's own `enabledPlugins` key in a committed `.claude/settings.json`
does not prompt the user and does not install anything: the plugin only shows as
"isn't installed here" in `/plugin`.

The repository lists this content once, in a root `upskill.toml`. At session
start, the `upskill` plugin's hook runs `upskill update --notice`, which
compares the list with what the person has and prints the command for each
missing entry. This is the same model as `.vscode/extensions.json`.

`upskill.toml` is meant as the first part of a declarative project manifest,
like `Cargo.toml` or `apm.yml` (Microsoft APM): the manifest holds what the
project wants, and `.upskill-lock.json` holds what was resolved and installed.
This first version holds recommendations, plus the two project settings that
were in `.upskill/config.yaml` (`clients`, `registries`), which it replaces.

## Goals

- One committed file lists the recommended global bundles and client plugins.
- The session notice prints one ready-to-run command for each recommended entry
  that the person does not have.
- The check adds no network access to the notice and keeps it fast.
- The project has one upskill file at its root: `.upskill/config.yaml` is
  retired, and its keys move into `upskill.toml`.
- upskill configuration has one format: the global config moves from
  `~/.config/upskill/config.yaml` to `~/.config/upskill/config.toml`.
- The file name, format and shape leave room for later `required` entries, pins
  and an `upskill add` that writes the manifest, without a rename.

## Non-goals

- Installing anything. The notice prints commands; the person runs them.
- Writing the manifest. Nothing in this version writes `upskill.toml`.
- Pins (`ref`). Entries name what to install, not which version. A global
  install is shared by every project on the machine, so two repositories that
  pin different refs would conflict.
- Project-scope recommendations. Project-scope content already reaches the team
  through the committed lockfile and generated files.
- `require`, `allow`, `deny`. Real enforcement belongs to each client's managed
  settings.
- Reading or writing the clients' `enabledPlugins` / `extraKnownMarketplaces`.
- opencode plugins. The session-notice hook exists only for Claude Code and
  Copilot CLI.
- Reading `apm.yml`.
- Changing the content formats: bundles (`*.bundle.yaml`), frontmatter and
  `HOOK.md` stay YAML.

## Anti-goals

- A notice that repeats the same lines at every session for a person who chose
  not to install (except with `--repeat`, as today).
- A session start that becomes slow because of the plugin check.
- A malformed `upskill.toml` that makes the notice print an error or exit
  non-zero. The notice exits 0 and writes nothing to stderr in every case.
- A repository file that installs content on a person's machine without the
  person running a command.

## Constraints

- `update --notice` contract (AGENTS.md, ADR-0047): exit 0 in every case after
  argument parsing, nothing on stderr, never fetches, run lock, cache in
  `<cache>/upskill/notice.json`, print a set once unless `--repeat`.
- One new dependency for TOML, recorded in an ADR as AGENTS.md requires. It must
  come from a crate family that can later edit a TOML file and keep its comments
  and order (`toml_edit`), because a later `upskill add` will write the
  manifest. The ADR records the measured release-binary size increase.
- Only `main.rs` writes to stdout/stderr.
- Pre-1.0: no compatibility shims.

## Approaches

**A. One list in the manifest, checked by the notice — chosen.** Bundles are
checked against the global lockfile at every run. Plugins are checked with
`claude plugin list` / `copilot plugin list` at most once in 24 hours, through
the notice cache. One list for all clients; plugin checks do not slow most
sessions. Costs: a plugin installed meanwhile can stay reported for up to one
day; the plugin list can duplicate a `.claude/settings.json`.

**B. Bundles only.** Plugins left to the clients' `enabledPlugins`. Half the
work and no external program in the hook, but it leaves out half of the need,
and Claude Code does not prompt for `enabledPlugins`.

**C. Bundles in the manifest, plugins read from the clients' settings files.**
One place per plugin if the team already uses `enabledPlugins`, but the Copilot
file shape is unconfirmed, and the list is split across two kinds of file.

Also decided in the discussion:

- **Plugin, not a VS Code extension.** An extension reaches only VS Code users;
  terminal clients do not load it.
- **A root manifest, not a `recommend:` key in `.upskill/config.yaml`.** The
  file is meant to grow into a manifest.
- **The manifest absorbs the project config.** Keeping `.upskill/config.yaml`
  beside it was rejected: its only keys, `clients` and `registries`, are
  committed team decisions, and `apm.yml` likewise holds `targets` and
  `registries`.
- **TOML, not YAML.** A later `upskill add` will write the manifest. `toml_edit`
  edits TOML and keeps comments and order; no known Rust YAML library does, and
  `serde_yaml_ng` drops comments on rewrite. Changing the format after adoption
  would rename the file for every team. Costs: one dependency, and upskill then
  uses TOML for configuration and YAML for content, as Cargo does. The global
  config moves to TOML too, so configuration has one format.
- **`.upskill/policy.yaml` with `require`/`allow`/`deny`.** Deferred: no current
  need.
- **Pins on global entries, as exact ref or minimum version.** Deferred: the
  global install is shared across repositories (see Non-goals).

## Design (decided with the user)

### Files

- `upskill.toml` at the project root, the directory that holds the project
  lockfile `.upskill-lock.json`. Committed.
- `~/.config/upskill/config.toml` for the global config. Same keys as today's
  `config.yaml`.
- `.upskill/config.yaml` and `~/.config/upskill/config.yaml` are no longer read
  as configuration. Instead, `add` and `update` migrate them: when an old file
  exists and its replacement does not, upskill reads the YAML, writes
  `upskill.toml` (project) or `config.toml` (global) with the same `clients` and
  `registries`, deletes the old file, and prints
  `migrated .upskill/config.yaml to upskill.toml` on stderr. Comments in the old
  file are not kept. When both the old file and its replacement exist, nothing
  is merged: upskill prints
  `warning: .upskill/config.yaml is no longer read; move its keys to upskill.toml`
  and leaves both files. `update --notice` neither migrates nor prints; `doctor`
  reports a leftover old file without changing it. Without this, a leftover
  `clients:` setting would disappear silently and `update` would generate for
  every client. This is a deliberate exception to the pre-1.0 no-migration rule;
  a debt issue tracks removing the migration code in a later release. An older
  upskill reads only `.upskill/config.yaml`, so once a migrated `upskill.toml`
  is committed, a teammate on an older version gets no client setting and
  generates for every client. The ADR and the release notes tell teams to
  upgrade everyone before committing the migrated file.

```toml
# upskill.toml
clients = ["claude", "copilot"]

[[registries]]
name = "team"
source = "https://git.example.com/team/skills"

[[recommend.bundles]]
source = "driftsys/metapowers"
bundle = "delegation-policies"

[[recommend.plugins]]
name = "upskill@metapowers"
marketplace = "driftsys/metapowers"
```

- `clients`, `registries`: same meaning as in config today. They merge with the
  global config as the project config does today (project `clients` replaces
  global `clients`; registries merge).
- `recommend.bundles[]`: `source` (any source form that `upskill add` accepts,
  without `@ref`) and `bundle` (a bundle name in that source). Global scope is
  implied.
- `recommend.plugins[]`: `name` in the form `<plugin>@<marketplace-name>`,
  `marketplace`, the source passed to `<cli> plugin marketplace add`, and an
  optional `clients` list (`claude`, `copilot`). Without `clients`, the entry
  applies to the clients that the merged config's `clients` selects, limited to
  `claude` and `copilot`.

```toml
[[recommend.plugins]]
name = "some-plugin@claude-only-marketplace"
marketplace = "org/claude-only-marketplace"
clients = ["claude"]
```

### Parsing and errors

- A TOML syntax error, or a known key with a wrong type, stops every command
  that reads the file, including `add` and `update`, with exit 1 and a message
  that names the file. Today `add` and `update` ignore a broken config
  (`resolve_selection` calls `load_config(...).unwrap_or_default()`); that
  silent fallback is removed for both `upskill.toml` and `config.toml`.
- An unknown key is ignored, so that an older upskill can read a manifest that
  uses keys added later (`required`, `ref`). `upskill doctor` names each unknown
  key with its file.
- `update --notice` prints nothing about recommendations in either case, and
  keeps its exit-0, no-stderr contract. The rest of the notice still runs.

### First setup

The notice runs only from the session-start hook of the `upskill` plugin (or of
a packed bundle plugin that has rules, ADR-0047). A person who has neither sees
no recommendation. This is accepted: the documentation names one manual step per
machine, installing the `upskill` plugin; the manifest covers the rest.

### Check

- **Bundles:** an entry is satisfied when `$HOME/.upskill-lock.json` records a
  bundle with that name from the same source. Checked at every notice run; a
  local file read only.
- **Plugins:** an entry is satisfied for a client when that client's CLI lists
  it at user scope (`check_claude_plugin_installed` in `src/plugin.rs`). Checked
  at most once in 24 hours per project root; the result is kept in the notice
  cache. Only clients that the entry applies to and whose CLI is on `PATH` are
  checked.
- **Copilot check:** `src/plugin.rs` has no Copilot installed-check today. The
  first task is a trial of `copilot plugin list` output. If it identifies
  `<plugin>@<marketplace>` reliably, the check is added. If not, Copilot plugin
  recommendations are never reported (not always reported), and the ADR records
  why.

### `upskill doctor`

`doctor` reports a malformed manifest (as an error), unknown keys, and the
missing recommendations. Missing recommendations are informational: they do not
change the exit code, because a CI runner has no global bundles or client
plugins.

### Output

For each missing entry, the notice prints the command to run:

- bundle: `upskill add <source> <bundle> --global`
- Claude Code plugin:
  `claude plugin marketplace add <marketplace> && claude plugin install <name> --scope user`
- Copilot CLI plugin:
  `copilot plugin marketplace add <marketplace> && copilot plugin install <name>`

## Calls made by Claude (correct any of them)

These were not discussed with the user and are proposals.

1. **Declining is "print once".** The set of missing recommendations prints once
   per project root, as the update notice does. It prints again only when the
   set changes, for example when the team adds an entry. With `--repeat`
   (Copilot CLI hook) it prints at every run while entries are missing. No
   separate "not interested" setting.
2. **Which clients are checked:** each client that the entry applies to and
   whose CLI is on `PATH`, whichever client runs the hook. The notice does not
   know which client called it.
3. **A project root without a lockfile still counts.** Today the notice skips
   roots without `.upskill-lock.json`, and `prune` drops their cache entries. A
   repository that only has `upskill.toml` must still get the recommendation
   notice.
4. **Parsing, first setup and per-client entries** (sections above) were
   Claude's proposals after the builder check; the user accepted all three.
5. **`doctor` exit code:** missing recommendations are informational (section
   above). `doctor` runs the plugin CLIs live, not from the notice cache,
   because the person asked for a check.
6. **Source comparison** uses the same normalisation as the lockfile's source
   labels, so `driftsys/metapowers` and `https://github.com/driftsys/metapowers`
   match.
7. **Records:** one new ADR (next number after ADR-0047) fixes the manifest and
   lockfile split, the TOML choice and dependency, the config move, and this
   first scope. Docs in `docs/book/` (commands, conventions, getting started),
   the specification, and AGENTS.md (stack, config paths) are updated.

8. **Assumptions from the builder check:** the project root is the current
   directory, as for the notice today, with no walk up to a parent. A recorded
   global bundle satisfies an entry whatever its recorded `@ref`, also when it
   is recorded as a dependency of another bundle. Plugin CLI calls share the
   notice's 5-second limit; a failed or timed-out call reports nothing. An old
   `config.yaml` that is still present is ignored silently.

## Left to the builder

- The module for the manifest model and parser.
- The exact TOML crate within the `toml_edit` family, and its features.
- The exact text of the notice lines, within the shapes above.
- How plugin check results are stored in `NoticeCache`.
- The test files (likely `cli_update_notice` and a new `cli_manifest` /
  `cli_recommend`).
