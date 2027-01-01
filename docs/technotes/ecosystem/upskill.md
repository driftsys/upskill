# upskill, audited on the same criteria

This note records what the upskill code does on the criteria that the other
[ecosystem studies](README.md) use. Its purpose is to replace assumptions about
upskill with facts, and to show where upskill is weaker than assumed.

- **Commit read:** `5441340` on `main`, 2026-12-03.
- **Evidence:** the source code and the golden test fixtures, read by a research
  subagent. Each statement below was found in the code at the path given. Five
  statements were checked a second time by hand: the opencode rule output, the
  Copilot tool mapping, the exit code of `update --check`, the rule scope model,
  and the absence of command and hook output outside `pack`.
- **Limit:** nothing was built or run. The tests were read and not executed.
- **Check of 2026-12-21:** the note was compared with `main` at v0.10.2, 25
  commits later. The section [Check against v0.10.2](#check-against-v0102) gives
  the result. The other sections describe commit `5441340`.

## Rules

### Source format

- The fields of `RULE.md` are `schema`, `name`, `description`, `audience`,
  `license`, `scope.paths`, `metadata`, `requires`, `ignore`, and one block per
  client: `claude`, `copilot`, `opencode` (`src/model/rule.rs`).
- `scope.paths` is the only field that controls activation. An empty list means
  that the rule is always active. There is no mode by description and no manual
  mode.
- A block per client is merged key by key into the frontmatter of that client
  and overwrites the generated keys. It can therefore override `paths` or
  `applyTo`.
- `audience` limits an item to named clients. `codex` is accepted and produces
  no output.

This model is close to the `globs` model of Rulesync: one canonical field and an
override per client.

### Output

| Client                  | Project scope                                 | Global scope                                     | Activation                                 |
| ----------------------- | --------------------------------------------- | ------------------------------------------------ | ------------------------------------------ |
| Claude Code             | `.claude/rules/<name>.md`                     | `~/.claude/rules/<name>.md`                      | `paths` as a list                          |
| Copilot CLI and VS Code | `.github/instructions/<name>.instructions.md` | `~/.copilot/instructions/<name>.instructions.md` | `applyTo` as one string, `"**"` by default |
| opencode                | `.agents/rules/<name>/RULE.md`                | `~/.agents/rules/<name>/RULE.md`                 | none                                       |

- **A rule with `scope.paths` is always active on opencode.** The path patterns
  are dropped. The only record of the drop is a code comment in
  `src/generate/opencode.rs`. No warning is printed.
- `doctor` prints a table of support per client and per kind (`src/support.rs`).
  The table has no detail per rule and no column for scope.
- `lint` has no check for this loss.

### Use of the path scope

A count on 2026-12-03 found almost no use of `scope.paths`:

- In the upskill repository, one rule of five has a `scope` block. All five are
  test fixtures.
- In the markspec repository, the one rule has no scope.
- In the metapowers repository, none of the 5 rules has a scope.

A path scope fits a rule of a product repository, for example a convention for
one source folder. A rule of a distributed bundle is about process or behaviour
and applies everywhere, because the bundle cannot know the folder layout of the
consumer. Distributed bundles are the main use of upskill, so the loss of the
scope on opencode has no known case today. A `lint` warning is enough.

### Shared files

| File                                                          | What upskill does                                                                           | On `remove`               |
| ------------------------------------------------------------- | ------------------------------------------------------------------------------------------- | ------------------------- |
| `CLAUDE.md`, project scope                                    | Creates it with `@AGENTS.md` only when it is absent. Never changes an existing file.        | Left in place             |
| `opencode.json`, project scope                                | Adds the glob `.agents/rules/**/RULE.md` to `instructions`. Keeps other keys.               | The glob is left in place |
| `opencode.json`, global scope                                 | Adds one absolute path per rule.                                                            | The path is removed       |
| `.vscode/settings.json`, project scope                        | Sets `chat.instructionsFilesLocations` for `.github/instructions`. Keeps an existing value. | Left in place             |
| `.mcp.json`, `.vscode/mcp.json`, `~/.copilot/mcp-config.json` | Merges one server key, as a fallback when the client command line is absent.                | That key is removed       |

- upskill does not write `AGENTS.md`, `.github/copilot-instructions.md` or
  `.claude/settings.json`. It never joins rules into a root file. The risk of
  overwriting hand-written text in a root file, which the rule sync tools have,
  does not exist in upskill.
- The JSON files are read as strict JSON and written again with standard
  formatting. A file with comments is refused. The formatting of a hand-edited
  file is lost.
- In the global scope, VS Code Copilot gets no registration of the rules folder.

## Ownership and conflicts

- The lockfile records, per item: kind, name, source, ref, commit, a SHA-256
  hash of the source folder, the clients, and the files. Each file entry has the
  client, the path and a SHA-256 hash.
- A file is `Modified` when it is recorded and its hash differs. A file is
  `Unowned` when it exists and is not recorded.
- Without `--force`, an item with a conflicting file is not written. `update`
  skips the item and exits 1.
- `--force` replaces modified and unowned files and reports each one.
- `remove` deletes unchanged files. It keeps modified files and reports them. It
  never deletes a file that is not recorded.
- The same kind and name from another source stops `add`. The message offers
  `--force` or `--as <name>`.

This is stronger than the rule sync tools, which keep no record of what they
wrote. It is comparable to APM.

## Links

- Generation rewrites a relative link only when it points to a resource file of
  the same item, and only for flat outputs. The link gets the prefix `<name>/`
  (`src/generate/link_rewrite.rs`).
- A link to another item, a `../` link and a URL are left unchanged. Nothing
  resolves one item from another.
- `lint` has no link check.
- "Directives" are `<!-- @client:X -->` blocks that keep or remove body text per
  client.

## Agents

- The fields of `AGENT.md` are `mode`, `model`, `tools`, `preload-skills` and
  one block per client. `tools` is a closed list: read, write, edit, bash, grep,
  glob, web-fetch, web-search. An unknown name is a parse error.

| Field            | Claude Code                  | Copilot                                                                                                                                                                               | opencode                                               |
| ---------------- | ---------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------ |
| `tools`          | Written with capital letters | Only bash, web-fetch and web-search are written, as `shell`, `fetch` and `web_search`. Read, write, edit, grep and glob are dropped. When all are dropped, no `tools` key is written. | A `permission` map with `allow`. No `deny` is written. |
| `model`          | Copied as written            | Copied as written                                                                                                                                                                     | Copied as written                                      |
| `preload-skills` | `skills:`                    | A `## Skills` text section                                                                                                                                                            | A `## Skills` text section                             |

- **Update of 2027-01-01:** this gap is closed. Every tool now has a Copilot
  name; see the [Copilot note](../agent-customization/copilot.md). The next two
  points and the Copilot cell of `tools` describe the state at the audit.
- **A dropped tool is not reported.** The fixture
  `tests/fixtures/expected/copilot/security-reviewer.AGENT.md` shows
  `tools: [read, grep, glob, bash]` written as `tools: [shell]`.
- An agent whose tools are all dropped gets no `tools` key on Copilot. Whether
  Copilot then gives the agent all tools was not determined. If it does, the
  agent has more permissions than its author intended.
- `model` is not translated. A model name that is valid for one client is
  written to all clients.
- Two code comments still state that `preload-skills` is dropped. They are out
  of date.

APM refuses to write an agent for Kiro when a tool value cannot be expressed.
upskill has no equivalent.

## Commands and hooks

- `add` does not install commands or hooks. They exist only in the output of
  `pack`.
- A command is written into the plugin as a skill with
  `disable-model-invocation: true`. Claude Code keeps `argument-hint`. Copilot
  drops it without a report. opencode has no command output.
- Ten hook events are mapped to the names of Claude Code and Copilot. A hook
  with no matcher for a client is skipped for that client without a report.
- A consumer who installs with `add` and not through a plugin therefore gets no
  commands and no hooks.

## Skills

- One copy per client: `.claude/skills/<name>/`, `.github/skills/<name>/`, and
  `.agents/skills/<name>/` for opencode. The global scope has the same three
  copies under the home directory.
- Extra files in the skill folder are copied with their file mode, except for
  the patterns in `ignore`.

APM and Tessl write one shared `.agents/skills/` folder for most clients.

## Check modes for CI

| Command            | Exit code                                                                                                                                                              |
| ------------------ | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `doctor`           | 1 on a missing output, a modified file, a stale hash of a local source, an orphan, a missing plugin, an interrupted install or a missing opencode entry. 0 when clean. |
| `update --check`   | 0 when updates exist. 1 only on an error.                                                                                                                              |
| `update --dry-run` | 0                                                                                                                                                                      |
| `lint`             | 1 on errors, or on warnings with `--strict`. 2 on misuse. It refuses to run in a consumer project.                                                                     |
| `fmt`              | No `--check`. It rewrites files and exits 0.                                                                                                                           |
| `list`             | 0                                                                                                                                                                      |

- `doctor` is a usable gate for drift of recorded files.
- `doctor` cannot report an unowned file, because an unowned file is not
  recorded.
- No command fails when a source has an update.
- No command checks the format of source files without changing them.

## Versions

- A source is identified by its label `owner/repo@ref` and the resolved commit.
  An item is identified by the hash of its folder.
- `update` compares commits for a git source, through `git ls-remote`, and
  content hashes for a local source.
- A consumer pins a version with `@ref` in the source string. The pin is stored
  as `ref` in the lockfile.
- `metadata.version` is read only for the manifest that `pack` writes.
- `requires.version` is accepted and not enforced.

## `pack`

- The plugin carries skills with their resources, agents, commands as skills,
  hooks, `.mcp.json`, `.lsp.json` and a manifest.
- Rules are not in the plugin. A generated `init` skill tells the model to run
  `upskill add … --kind rule --project`. A notice hook is added.
- `--catalog` writes `.claude-plugin/marketplace.json` and
  `.github/plugin/marketplace.json`.
- An output with nothing to pack gets a warning. No other dropped content is
  reported.

## Import

There is no command and no code path that converts existing client files or a
plugin into upskill items. `new` is the only command that creates source files.

## Weaker than assumed

The list is in order of weight.

1. Agent tools are dropped for Copilot without a report, and an agent can lose
   its whole `tools` key. This concerns permissions. (Closed on 2027-01-01.)
2. `add` installs no commands and no hooks. Only a plugin carries them, and only
   for Claude Code and Copilot CLI. At v0.10.2, `add` prints a line that names
   the skipped items.
3. The gates for CI are limited to `doctor` and `lint`. `update --check` exits 0
   when updates exist, and `fmt` has no check mode.
4. No per-rule or per-field report of loss exists. The support table is per kind
   only.
5. `remove` leaves the `opencode.json` glob and the `.vscode/settings.json`
   entry in the project scope.
6. Hand-edited JSON files lose comments and formatting, or are refused.
7. `requires.version` is not enforced, and an item has no version of its own.
8. A rule with a path scope becomes always active on opencode, without a report.
   This has a low weight: see [use of the path scope](#use-of-the-path-scope).

## Check against v0.10.2

A research subagent compared this note with `main` at v0.10.2 on 2026-12-21. It
read the code and the documentation, and ran nothing. The `add` message and the
keys of the project manifest were checked a second time by hand.

**No weakness of the list above is fixed.** The Copilot tool mapping, the
opencode rule output, the exit code of `update --check`, the absence of a check
mode in `fmt`, the entries that `remove` leaves, the `requires.version` field
and the absence of an import command are unchanged. The handling of JSON files,
the hook event mapping and the `argument-hint` field were not checked again.

**One point changed.** `add` still installs no command and no hook, but it now
prints, for example,
``skipped 2 command item(s), 1 hook item(s): only `upskill pack` writes them``.
A request for a command or a hook by name is an error that names `pack`.

**The project manifest is new** (PR #734,
[ADR-0048](../../adr/0048-project-manifest.md)).

- `upskill.toml`, at the project root, replaces `.upskill/config.yaml`. The
  global configuration is `~/.config/upskill/config.toml`.
- Its keys are `clients`, `registries` and a `[recommend]` table.
- `[recommend]` lists bundles for the global scope and client plugins that the
  project recommends to each developer. An entry has no ref and no version.
- upskill installs nothing from this list. `update --notice` prints one line per
  missing entry with the command to run. `doctor` lists a missing entry as a
  note, which does not change the exit code.
- The file does not list what the project scope installs. No command installs
  what the file lists, and no command compares the installed state with the
  file. The lockfile is unchanged.
- The ADR states that the file is meant to become a declarative manifest. This
  is an intent and is not implemented.

The file gives upskill a part of the split between team content and personal
content: the team commits a list of personal content that it recommends, and
each developer installs that content in the global scope.

**Other changes** between the two commits: native Windows binaries with an
installer, a comparison of text files with normalised line endings in `update`,
more reports in `doctor` (paths of an interrupted install, leftover temporary
files, earlier global files that are not recorded), and bundle membership that
does not depend on the order of sources.

## Stronger than assumed, or already present

- The rule format already has one canonical activation field with an override
  per client.
- upskill never writes into a root instruction file, so it cannot overwrite
  hand-written rules there.
- Ownership by recorded hash, with separate handling of modified and unowned
  files, on install, update and removal.
- `doctor` already exits 1 on drift of recorded files.

## Not determined

- Whether Copilot treats an agent without a `tools` key as an agent with all
  tools.
- How `pack` copies hook scripts, and what the Copilot `powershell` field does.
- Whether `doctor` or `update` repairs a stale entry in `.vscode/settings.json`
  or `opencode.json` in the project scope.
- Whether an unknown frontmatter key in a rule or an agent gives a lint warning.
