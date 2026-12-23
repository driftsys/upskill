# Plugin import and export

This note records how APM reads a Claude Code plugin and writes it for other
clients, what `apm pack` produces, and which release formats upskill could
write.

**Evidence:** APM documentation and source files under `src/apm_cli/`
(`deps/plugin_parser.py`, `deps/plugin_root_render.py`,
`integration/hook_command_paths.py`, `integration/command_integrator.py`,
`models/format_detection.py`, `marketplace/models.py`,
`install/primitive_classification.py`), read at v0.39.3. Nothing was run. See
the [evidence snapshot](README.md#evidence-snapshot).

## How APM reads a plugin

### Detection

APM looks for `plugin.json` in this order: the root of the package,
`.github/plugin/`, `.claude-plugin/`, `.cursor-plugin/`.
`.codex-plugin/plugin.json` is a separate route that the user selects. A package
with an eligible `apm.yml` is treated as an APM package, whatever plugin files
it has.

### Two routes

**Native route.** Used for Claude Code, and for Copilot in the project scope.

- APM copies the plugin without change to `.agents/plugins/<plugin>/`.
- APM generates a local marketplace file and writes `extraKnownMarketplaces` and
  `enabledPlugins` into the settings file of the client.
- The client loads a real plugin. Namespaces and `${CLAUDE_PLUGIN_ROOT}` work.
- APM does not install a plugin on this route when the plugin uses symbolic
  links, unknown manifest keys, `dependencies`, `outputStyles`, `settings`,
  `userConfig`, component paths outside the plugin, or a partial selection of
  skills. It prints one warning and exits 0.

**Translate route.** Used for all other clients.

- APM converts the plugin into its own `.apm/` layout and writes a generated
  `apm.yml`.
- From there the content is deployed as for any APM package.

### Mapping on the translate route

| Plugin part                                   | APM primitive                                                       | Notes                                                                                                                                                                                       |
| --------------------------------------------- | ------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `skills/`                                     | skills                                                              |                                                                                                                                                                                             |
| `commands/`                                   | prompts, then the command format of each client                     | Not deployed to Codex. Copilot CLI does not load prompt files. Frontmatter keys outside `description`, `allowed-tools`, `model`, `argument-hint` and `input` are dropped with a diagnostic. |
| `agents/`                                     | agents                                                              | Skipped for Gemini CLI without a warning.                                                                                                                                                   |
| `hooks/`                                      | hooks                                                               | Skipped for opencode without a warning.                                                                                                                                                     |
| `.mcp.json`, `.lsp.json`                      | `dependencies.mcp` and `dependencies.lsp` in the generated manifest |                                                                                                                                                                                             |
| output styles, `bin/`, monitors, `userConfig` | none                                                                | No translation code was found.                                                                                                                                                              |

### Variables and paths

- The generated manifest keeps `${CLAUDE_PLUGIN_ROOT}` unchanged. Each client
  render expands it. The lockfile therefore does not depend on a machine.
- Hook commands are rewritten by regular expressions. Scripts are copied to a
  folder per package.
- The documentation lists open problems with hooks that expect the plugin root
  on clients other than Claude Code and Copilot.

### Metadata and locking

- From `plugin.json`: `name`, `version`, `description`, `author`, `license`,
  `repository`, `homepage`, `tags` and `dependencies`.
- Plugin dependencies are not resolved. The documentation tells the user to
  declare them in `apm.yml`.
- `marketplace.json` entries are accepted in the Copilot form and in the Claude
  Code form. An `npm` source is refused.
- The lockfile stores the resolved commit, the plugin name and a hash per file.
  A ref that moved is refused until the user accepts it.

### Names

- On the translate route, a command gets its file name with no plugin prefix.
- Two plugins with the same skill name or agent name collide. APM does not
  resolve this.

## What `apm pack` produces

- By default, a Claude Code plugin bundle: a generated `plugin.json`, `agents/`,
  `skills/`, `commands/`, `instructions/`, `hooks/` and a merged `hooks.json`.
  Hook script paths are rewritten onto `${CLAUDE_PLUGIN_ROOT}`.
- With targets, the manifests `.claude-plugin/plugin.json`,
  `.github/plugin/plugin.json` and `.codex-plugin/plugin.json`. The Codex
  manifest carries only skills and MCP servers.
- A portable format, `--format agent-plugin`, carries only skills and MCP. It
  fails when agents or hooks are present.

## Design choices worth taking

1. Convert an outside format into the tool's own format first, and deploy only
   from that format.
2. An allowlist of manifest keys. A plugin with an unknown key is refused or
   flagged.
3. Placeholders stay in the stored form and are expanded per client at
   generation.
4. A component path that the manifest declares is authoritative. A missing path,
   or a path outside the plugin, fails the import.
5. The native route where a client can load a real plugin, translation only
   elsewhere.

## Design choices to avoid

1. Translation without a namespace and without collision handling.
2. Rewriting shell commands of hooks with regular expressions.
3. Skipping a part for a client without a warning.

## State of upskill

- upskill does not read a plugin as input. A search of `src/` for `plugin.json`,
  `marketplace.json` and `.claude-plugin` finds only test fixtures and
  documentation strings.
- A bundle can declare `plugins:`. upskill then calls the command line of each
  client to install the plugin (`src/plugin.rs`).
- `upskill pack` writes Claude Code and Copilot CLI plugins and marketplace
  files. It does not read them.
- The entry files of upskill are `RULE.md`, `SKILL.md`, `AGENT.md`, `COMMAND.md`
  and `HOOK.md`. An item is a folder that contains one of them. Bundles are
  `*.bundle.yaml` files.

## Options for import in upskill

The parts of a Claude Code plugin map onto upskill items: `skills/` to
`SKILL.md`, `commands/` to `COMMAND.md`, `agents/` to `AGENT.md`,
`hooks/hooks.json` to `HOOK.md`, plus a generated bundle file. Hooks are the
difficult part, because the plugin format is JSON with shell commands and the
upskill format is Markdown sections.

Two designs are possible:

- **One-time import.** A command converts a plugin into upskill source files.
  The team then owns and edits the files. The result is checked by `lint` and
  packed like any bundle.
- **Live source.** `upskill add` reads a plugin repository at each install and
  each update.

The one-time import keeps upskill independent of the format choices of the
plugin author. The live source ties each update to them. This note recommends
the one-time import as the first step. No decision is recorded.

## Release formats that upskill could write

| Format                                           | What it can carry                                                                                   | Effort        | Value                                                                                                                                   |
| ------------------------------------------------ | --------------------------------------------------------------------------------------------------- | ------------- | --------------------------------------------------------------------------------------------------------------------------------------- |
| Standard skills layout, `skills/<name>/SKILL.md` | skills                                                                                              | low           | Read by `npx skills`, `gh skill`, skills.sh, APM and Tessl.                                                                             |
| APM package, `apm.yml` and `.apm/`               | rules as instructions with `applyTo`, skills, agents, commands as prompts, hooks, MCP, dependencies | medium        | APM then deploys to its clients, which include Cursor, Gemini CLI, Windsurf and Kiro. It is the only outside format that carries rules. |
| Codex plugin, `.codex-plugin/plugin.json`        | skills, agents, hooks, MCP                                                                          | planned       | A third native client.                                                                                                                  |
| Tessl plugin, `.tessl-plugin/plugin.json`        | skills, rules, commands, hooks, MCP                                                                 | low to medium | Only for a user of Tessl. Tessl can also import a Claude Code plugin.                                                                   |
| sx asset, `metadata.toml` and a content file     | all kinds                                                                                           | medium        | Low. The user base is small.                                                                                                            |

Open questions:

- Whether a bundle repository in the recommended `skills/` layout of upskill
  already installs with `npx skills` without change. Not checked.
- How much of a plugin that `upskill pack` writes survives an install by APM. A
  trial against the `driftsys/metapowers` marketplace would answer this.

Proposed rules for a release format:

- Each format is an output adapter of `pack`.
- Each adapter reports, per item, what the format cannot carry.
- A format is accepted only when it has a published specification.
- The outputs are generated in CI and committed, with a check that they are
  current.
