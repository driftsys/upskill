# Plugin installation — extend Bundle, shell out to client CLIs

**Status**: Accepted (2026-05-22)

## Context

[ADR-0001](0001-multi-kind-compiler-architecture.md) and
[ADR-0003](0003-generation-pipeline.md) established the SSOT-to-files contract:
upskill reads SSOT items, generates per-client output files, and never invokes
the host client at runtime. That contract is the right shape for rules, skills,
and agents — they are content that each client consumes by reading files from a
known path.

Plugins do not fit that mold. Claude Code plugins (e.g. `superpowers`), Copilot
CLI plugins, VS Code extensions, and opencode modules carry hooks, slash
commands, marketplace registration, and runtime state that the host client owns.
Re-emitting that surface from upskill SSOT duplicates the upstream plugin, can't
capture hooks and commands cleanly, and would have us shipping a second-class
copy of artifacts like `superpowers` that already exist as fully-formed plugins
maintained upstream.

Each of the four target clients exposes a CLI for plugin/extension management:

- `claude plugin marketplace add <source>` +
  `claude plugin install <plugin>@<marketplace> --scope <s>`
- `copilot plugin marketplace add <source>` +
  `copilot plugin install <plugin>@<marketplace>`
- `code --install-extension <ext-id>`
- `opencode plugin add <package>` (opencode 2 or later)

These CLIs already implement the lifecycle work (marketplace registration,
version pinning, scope semantics, idempotent updates) that upskill would
otherwise reinvent.

## Decision

### Bundle gains an optional `plugins:` map

[ADR-0007](0007-bundle-yaml-format.md) defined the Bundle YAML schema. This ADR
extends it with one new top-level key, `plugins:`, a map keyed by upskill-level
plugin name:

```yaml
schema: 1
name: superpowers-baseline
description: Superpowers plugin and supporting rules
items:
  rules:
    - license-awareness
plugins:
  superpowers:
    claude:
      source: anthropics/claude-plugins
      plugin: superpowers
      install_url: https://github.com/obra/superpowers#install
    copilot:
      source: obra/superpowers-marketplace
      plugin: superpowers
      install_url: https://github.com/obra/superpowers#install
    vscode:
      extension: anthropic.superpowers
      install_url: https://marketplace.visualstudio.com/items?itemName=anthropic.superpowers
    opencode:
      module: superpowers-opencode
      install_url: https://opencode.ai/plugins/superpowers
```

- The map key (`superpowers`) is the upskill-level identity — used in the
  lockfile, CLI output, and `upskill remove plugin superpowers`.
- Per-client blocks (`claude`, `copilot`, `vscode`, `opencode`) are each
  optional and typed to that client's actual install primitives. A plugin that
  only exists for Claude Code carries only a `claude:` block.
- Each client block MAY carry `install_url:` — a URL surfaced in the warn-skip
  message when that client's CLI is not on PATH. The field is optional; if
  absent, the warning fires without the URL line.

### Install shells out to the native CLI

When `upskill add` resolves a bundle that declares plugins and the user has the
matching client targeted, upskill shells out:

| Client   | Commands                                                                                                                                                                  |
| -------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| claude   | `claude plugin marketplace add <source>` (idempotent — checked via `claude plugin marketplace list`), then `claude plugin install <plugin>@<marketplace> --scope <scope>` |
| copilot  | `copilot plugin marketplace add <source>` (idempotent), then `copilot plugin install <plugin>@<marketplace>`                                                              |
| vscode   | `code --install-extension <extension>` (naturally idempotent)                                                                                                             |
| opencode | `opencode plugin add <module>`                                                                                                                                            |

Claude's `--scope` derives from the resolved install scope of the run. The scope
comes from `--global` or `--project`, or, without a flag, from git detection and
the refusal of the project scope in the home directory (see the specification,
§1.2 and §2.1 to §2.3):

| install scope | lockfile location           | `claude --scope` |
| ------------- | --------------------------- | ---------------- |
| global        | `$HOME/.upskill-lock.json`  | `user`           |
| project       | `<root>/.upskill-lock.json` | `project`        |

Claude's `local` scope (machine-local, not committed) is not exposed via
upskill; users who want it can call `claude plugin install` directly.

Copilot CLI does not support a `--scope` flag — plugins are installed globally
regardless of the upskill project/global context.

### CLI-missing policy: warn-skip

If a bundle declares a plugin for client X and X's CLI is not on PATH, upskill
prints a warning and continues with the rest of the install:

```text
warn: claude CLI not found; skipped plugin 'superpowers' for claude.
      manual install: https://github.com/obra/superpowers#install
```

The rules/skills/agents portion of the bundle still installs. Rationale: in
mixed-client teams, the bundle's primary value (SSOT-derived content) is
independent of whether every plugin lands. Failing the whole install for a
missing tertiary tool is hostile.

### opencode: version 2 or later only

upskill uses the plugin commands of opencode 2 or later only:
`opencode plugin add <package>` to install and `opencode plugin list` to check.
`remove` edits the config without running an opencode command. It deletes a URI
entry from the `plugin` and `plugins` arrays of the config for its scope. Global
removal deletes the exact module identifier from both arrays of the global
config. Project removal leaves that config alone and prints a notice when the
module identifier is still listed there. An installed plugin record that still
references the same entry keeps it in place. In the project scope, only a record
of the same kind (URI or module) counts. Before it runs any `opencode plugin`
command, upskill runs `opencode --version`. When the major version is below 2,
or no version can be read, upskill runs no `opencode plugin` command: opencode
1.x reads `opencode plugin <word>` as an install of the module `<word>`, so
`opencode plugin list` would install a module named `list`. An install then
records the plugin as `skipped`, and `add` prints a warning that names
`opencode 2` and the version found. `doctor` treats the plugin as a plugin whose
state cannot be checked: it is not reported as missing.

A plugin declared with `plugin_uri` is installed by a write to the config file,
not by a command (the key and the file are in the decision below). Its lockfile
record carries `"config_write": true`. A record without the marker is also
treated as a URI when the project config of its scope lists the exact
identifier. Other unmarked records are treated as modules. For URI records,
`doctor` and the repair of `update` check the `plugin` and `plugins` arrays in
the config of the lockfile scope without running opencode. When `update` applies
or repairs a URI plugin, it writes the entry and sets the marker. For a module,
`doctor` checks the global config in both scopes, then checks with
`opencode plugin list` under the version check if no exact entry is present.

### The opencode config file and the `plugins` key

The `opencode.json` of a scope is the file that opencode reads for that scope.
Trials with opencode 2.1.4 (issues #565 and #573) tested the following, with
`XDG_CONFIG_HOME` unset:

- In the global scope, opencode read `~/.config/opencode/opencode.json`. It
  ignored `~/opencode.json` and `~/.opencode/opencode.json`. `~/opencode.json`
  is the file that upskill wrote in the global scope before this decision.
- With a project `opencode.json` that held an entry under the legacy `plugin`
  key, `opencode debug config` printed only the key `plugins`, with the legacy
  entry listed under it. Only the listing was checked, not the loading of a
  plugin.
- In one trial (2026-11-20, opencode 2.1.4, `XDG_CONFIG_HOME` pointed at a copy
  of the global configuration, `opencode run` in a project directory; recorded
  in issue #581), a relative `instructions` path in the global configuration was
  resolved against the project directory: the marker file in
  `<project>/.agents/rules/` was loaded and the marker file in the config
  directory was not. The rules glob `.agents/rules/**/RULE.md` therefore does
  not reach `~/.agents/rules/` from the global configuration. The first runs
  with an absolute path stopped responding; the second trial below shows that
  the cause was the standard input of `opencode run`, not the path.
- In a second trial (2026-11-21, opencode 2.1.4, same method, recorded in issue
  #581), `opencode run` was started with standard input redirected from
  `/dev/null`. Without that redirection `opencode run` stops responding. In the
  global configuration these `instructions` values were not loaded: an absolute
  glob with `**`, the same glob under another directory, a `~/` glob with `**`,
  and an absolute glob with `*` in a directory segment. These values were
  loaded: a single absolute file path, a single `~/` file path, an absolute path
  with a wildcard in the file name only, and a `{file:...}` value whose content
  is an absolute file path. A file `$XDG_CONFIG_HOME/opencode/AGENTS.md` was
  also loaded; that file belongs to the user, so upskill does not write it. All
  the paths of this trial were absolute or `~/` paths on macOS; other platforms
  were not tested.

upskill uses `$XDG_CONFIG_HOME/opencode/opencode.json` when `XDG_CONFIG_HOME` is
set and absolute. In the two trials above, which ran with `XDG_CONFIG_HOME`
pointed at a copy of the global configuration, opencode loaded the
`instructions` of that file, so the location is read. No trial tested the plugin
or MCP entries in that location.

Decision:

- In the project scope the file is `<project>/opencode.json`. In the global
  scope it is `$XDG_CONFIG_HOME/opencode/opencode.json` when `XDG_CONFIG_HOME`
  is set and is an absolute path, and `$HOME/.config/opencode/opencode.json`
  otherwise. The file is chosen from the scope of the lockfile that the run
  uses, not from the scope that an entry of that lockfile records. The plugin
  write, listed check and removal for `plugin_uri`, and the MCP operations use
  that file, while `module` plugins use the global config in both scopes and
  project removal leaves their entries there.
- upskill writes a `plugin_uri` plugin to the `plugins` array. The listed check
  and the removal accept an entry under `plugin` or `plugins`; the removal
  deletes the entry from both. An older entry under `plugin` stays in place and
  counts as present on write, so the write adds no second entry under `plugins`.
  There is no migration before version 1.0.
- upskill neither reads nor cleans the old `$HOME/opencode.json`.
- In the global scope upskill writes one `instructions` entry per rule that is
  installed for opencode, to the global configuration file: the absolute path of
  the generated file, `<home>/.agents/rules/<name>/RULE.md`. An absolute path
  does not depend on the home directory notation. It was tested on macOS only.
  upskill writes no glob there, because the global configuration does not expand
  `**`. The project scope keeps the single relative glob in
  `<project>/opencode.json`.
- `add` and `update` write the entry of each rule that the run installs for
  opencode. `remove --global` deletes the entry of each rule that it removes,
  `add --global --exclude` deletes the entry of each installed rule that it
  removes (an error there fails the command and restores the rule), and
  `update --global` deletes the entry of each rule that left its source; an
  error of a deletion by `remove` or `update` is ignored, as for the plugin
  entry. An install that records a rule for fewer clients, so that the lockfile
  no longer lists opencode for it, deletes the entry of that rule; an error
  there is reported, as for a write. A rule whose generated file was modified is
  still installed for opencode, and `update` writes its missing entry. upskill
  deletes the entry of a rule that it removes in that operation, and `add` and
  `update` (not `remove`) delete the entry of a rule that the lockfile records
  for other clients than opencode (an earlier run can have saved the lockfile
  and then failed to edit the file). An entry of the same form for a name that
  the lockfile does not record at all is kept, because its origin is unknown;
  `doctor` reports it. The rules step reads and parses the file whenever the run
  installs an opencode rule (to find out whether the entry is present), or
  deletes an entry. A run that installs no opencode rule and deletes no entry
  reads the file only to find such a stale entry, when the lockfile records a
  rule for other clients than opencode; a file that cannot be read as JSON adds
  no deletion and no error there. The plugin and MCP steps read it when the run
  writes an entry of theirs. A file that is not strict JSON (for example one
  with comments) therefore breaks every run that installs an opencode rule, also
  when all entries are present. `doctor --global` reports a recorded rule whose
  entry is missing, as drift with exit code 1, and `update --global` writes it
  again, also when the file has no `instructions` array. It also reports, as
  drift, the entry of a rule that the lockfile records for other clients than
  opencode (`stale_rule_entries` with `recorded: true`, which means that the
  lockfile records a rule of that name for other clients), and `update --global`
  deletes it. The removal of an entry that fails during `remove` or the orphan
  cleanup of `update` leaves an entry of a rule that the lockfile no longer
  records; `doctor --global` reports every entry of the form
  `<home>/.agents/rules/<name>/RULE.md` whose name the lockfile does not record
  as an opencode rule (`stale_rule_entries` with `recorded: false`, which means
  that the lockfile records no rule of that name), as drift with exit code 1.
  upskill does not delete such an entry, because it cannot tell it from an entry
  that the user wrote by hand in the same form; the user deletes it by hand.
  Entries in another form are not reported (issue #596). When the file is not
  strict JSON, `doctor` reports every recorded rule as missing, and `update`
  cannot repair it: it fails with a parse error until the user fixes the file.
  Other entries and other keys of the file are kept. An `instructions` value
  that is not an array is an error, and `update` cannot repair it either.
- upskill does not read or write `$XDG_CONFIG_HOME/opencode/AGENTS.md`.

### Repair by `update`

The plugin step of an applied source attempts every plugin of the bundles that
the lockfile records for the source, for each client of the plugin that the
plugin selection selects: the client flags or `clients` setting, or for a bare
`update` the `clients` recorded on the record of each bundle (#743). An
`update --yes` run applies every source, so it installs a missing or skipped
plugin of a selected client through that step.

For a source without a kind restriction, a plugin with no lockfile record
appears in the preview and makes a terminal run ask for confirmation
([ADR-0043, Decision 4](0043-per-source-update-prompts.md#decision)).

A terminal run does not apply a source whose preview changes nothing. For such a
source the repair runs instead: it installs again every plugin of the bundles
that the lockfile records for the source, when the lockfile records the plugin
as installed and the check of `doctor` reports it missing, or records it as
skipped. The repair installs only that client of the plugin. A skipped plugin
whose install succeeds is recorded as installed; when the client CLI is still
absent or opencode is still below 2, it stays skipped and the warning of `add`
is printed again. The repair does not run for a source that the answer did not
apply, with `--dry-run`, `--check` or `--notice`. A repair install that fails
prints a warning and does not change the exit code of `update`, as for `add`.

A source under a kind restriction (the lockfile records at least one root bundle
for the source, and every such root bundle has recorded kinds, `add --kind`; a
dependency bundle with `required_by` does not count, ADR-0009 and #648) runs no
plugin step in `update`, and the repair does not run for it either. For a
missing or skipped plugin of such a source, `doctor` names the `upskill add`
command of the bundle on the plugin's line. That command has no `--kind`, so it
also removes the kind restriction of the bundle.

`update` runs over the sources of the items that the lockfile records. When no
recorded item comes from the source that the lockfile records for a plugin's
bundle (for example a bundle with `items: {}`), `update` does not reach that
plugin; for such a plugin `doctor` names the `upskill add` command of the bundle
on the plugin's line. The header of missing plugins says that
`upskill update --yes` installs them unless a line names another command. The
footer of skipped plugins says that `upskill update --yes` installs the plugins
skipped for a missing CLI or an opencode version below 2, unless a line names
another command, and that a plugin that needs a manual step (status
`instructions`, listed with the skipped plugins) keeps its instructions: the
repair never tries such a plugin again, and the plugin step of an applied source
prints its instructions again.

`update` prints the plugin results of the plugin step of each applied source and
of the repair with the printer of `add`; each plugin is attempted, and reported,
once per source of the run.

### Lockfile records the resolved triple

Each plugin install records `(client, marketplace, plugin-name,
scope)` (or the
client-equivalent identifier) in `.upskill-lock.json` so that `remove`, `update`
and `doctor` can find the plugin again. `remove` applies the opencode config
cleanup rules above. Claude Code, Copilot CLI and VS Code plugins stay
installed. The lockfile schema bump is documented in the format spec.

### Implementation shape

New module `src/plugin.rs`, peer to `src/fetch.rs`. Uses `std::process::Command`
directly — no new dependencies, no async, consistent with the project's "shell
out to git" stance from ADR-0001.

The module exposes typed functions per client operation
(`install_claude_plugin`, `install_copilot_plugin`, `install_vscode_extension`,
`install_opencode_plugin`, the `uninstall_*` functions, which `remove` does not
call, and the `check_*_installed` functions that `doctor` uses). The install and
uninstall functions return a `PluginOutcome`, the check functions return a
`PluginCheckResult`, and none writes to stdout/stderr — presentation lives in
`main.rs` per existing project conventions.

### Platform scope

Per PR #135 the supported Windows path is `install.sh` under WSL — `upskill`
runs as a Linux ELF binary regardless of host OS. Amendment (2026-12): releases
also ship native Windows binaries (x64 and ARM64) with `install.ps1`. On native
Windows, the shell-out runs each client CLI through `cmd /c`, so that `PATHEXT`
finds `.cmd` and `.bat` wrappers (`src/plugin.rs`). The rest of this paragraph
describes WSL. Inside WSL all four target CLIs are present on PATH as ordinary
Linux executables (Claude Code, Copilot, opencode, and VS Code each ship Linux
builds; VS Code's WSL-remote workflow additionally injects a `code` shim that
proxies to Windows-side `code.exe` via interop). Shellout is indistinguishable
from native Linux — no `cfg!(windows)` branches, no `PATHEXT` handling, no
`.cmd` argument-escaping concerns.

Presence detection for the warn-skip policy uses `Command::spawn()` and matches
`ErrorKind::NotFound`, which is portable across every platform Rust targets — no
`which` crate dependency, consistent with ADR-0001 §3.

Since PR #157, `upskill` itself builds and runs on native Windows (`USERPROFILE`
fallback, Windows CI), and since the amendment above it installs from a release
binary with `install.ps1`. Both WSL and native Windows are supported. On native
Windows, the `cmd /c` shell-out resolves `.cmd` and `.bat` shims through
`PATHEXT`. The arguments are not escaped for `cmd`, so a plugin id or
marketplace source that contains a `cmd` special character such as `&`, `|` or
`%` is not passed unchanged. VS Code Insiders discovery is not handled.

## Consequences

**Positive.**

- Native lifecycle (marketplace updates, version pinning, scope semantics,
  idempotent upgrades) is delegated to each client, not reinvented in upskill.
- Consistent with the "shell out to git instead of `git2`" stance from
  [ADR-0001](0001-multi-kind-compiler-architecture.md) §3 — a proven pattern in
  the codebase.
- Bundle authors get a single SSOT entry that fans out to whichever clients the
  consumer has installed.
- Warn-skip keeps mixed-client teams unblocked: a Copilot-only user installing a
  bundle that includes a `claude:` plugin block sees a warning and gets the rest
  of the bundle.

**Negative.**

- Determinism loss: install outcome depends on which CLIs are present, which
  marketplaces they have configured, and which upstream plugin versions resolve
  at install time. Integration tests must shim the client CLIs on PATH (the
  pattern already used by `fetch.rs::tests` for `git`).
- Bundle schema growth: `plugins:` is a non-trivial sub-shape with four
  client-specific blocks (`claude`, `copilot`, `vscode`, `opencode`). Future
  clients add more blocks.
- Warn-skip can mask a real misconfiguration (user expected the plugin to
  install but the CLI was missing). Mitigated by `doctor`, which surfaces every
  skipped plugin during reconciliation.

## Alternatives considered

**(a) Patch `~/.claude/settings.json` directly.** Rejected: depends on
undocumented internal schema, breaks across Claude Code versions, duplicates
registration logic the CLI already implements, and doesn't generalise to VS Code
or opencode (each has its own state file). One exception exists: for the
`plugin_uri` form of the `opencode:` block, upskill writes the URI to the
`plugins` array of `opencode.json` itself (`write_opencode_plugin_uri`). That
exception is the decision recorded in "The opencode config file and the
`plugins` key" above.

**(b) Re-emit plugin contents from SSOT.** Rejected: duplicates upstream plugins
like `superpowers`, can't represent hooks or slash commands in the current item
model, and forces upskill to track upstream plugin updates instead of letting
each client's CLI do it.

**(c) New top-level `Plugin` kind alongside rules/skills/agents.** Rejected:
plugins compose with rules/skills/agents in practice — a bundle like
`superpowers-baseline` wants to ship both the plugin and its supporting rules in
one unit. Keeping plugins on Bundle aligns with how authors actually distribute
them. A standalone Plugin kind would force users to install two artifacts to get
a coherent setup.

**(d) Hard-fail when the target client's CLI is missing.** Rejected: too hostile
to mixed-client teams. A user who runs
`upskill add
some-bundle --claude --vscode` (the client-selection flags
specified in [ADR-0012](0012-consumer-client-filtering.md)) and is missing
`code` would lose the entire install. Warn-skip lets the parts that can install
proceed, and `doctor` reports the gap so it's not silently lost.

**(e) Per-plugin `install_url` (single URL, applies to all clients).** Rejected:
install instructions are usually client-specific — "how to install superpowers
for Claude Code" differs from "how to install the VS Code extension." Per-client
`install_url:` is the natural home.

**(f) Make `install_url:` required.** Rejected: forces every bundle author to
track one URL per client block even when the warn-skip path is unlikely.
Optional, with a graceful degradation in the warning message when absent.

## Migration

None — additive. `plugins:` is optional on Bundle. Existing bundles without
plugin entries are unaffected. v0.6 introduces the schema extension; v0.5
bundles parse unchanged.

## References

- Predecessor: [ADR-0001](0001-multi-kind-compiler-architecture.md)
  (SSOT-to-files contract, dependency philosophy).
- Predecessor: [ADR-0003](0003-generation-pipeline.md) (generation pipeline this
  ADR explicitly _does not_ extend).
- Predecessor: [ADR-0007](0007-bundle-yaml-format.md) (Bundle YAML schema this
  ADR extends with `plugins:`).
- Authoritative spec:
  [`docs/format-spec.md`](https://github.com/driftsys/upskill/blob/main/docs/topics/0001-content-format.md)
  §3.7 — to be updated with the `plugins:` sub-shape.
- Claude Code plugin CLI: `claude plugin --help`,
  `claude plugin marketplace --help`.
- GitHub Copilot CLI plugin: `copilot plugin --help`,
  `copilot plugin marketplace --help`.
