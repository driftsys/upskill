# Direction of the shared standards

This note records how far the standards for agent content go, who governs them,
and which kinds of content still differ per client. It belongs to the
[ecosystem studies](README.md).

- **Evidence:** the specification sites, their repositories and issues, and
  announcements, read by a research subagent on 2026-12-21. The existence, the
  versions and the maintainers of the Agent Plugins specification, and two
  issues that this note names, were checked a second time by hand. Nothing was
  run for this note.

## Agent Plugins

This is the main finding of the study. The earlier notes did not know this
format.

- **What it is.** "An open, vendor-neutral standard for packaging reusable
  components that extend AI agents into distributable plugins." Site:
  <https://agent-plugins.org>. Repository: `agentplugins/agent-plugins-spec`,
  created 2026-04-03, about 1,500 stars.
- **Versions.** 1.0.0 and 1.1.0. The repository was last changed on 2026-12-16.
- **Maintainers.** Six people, from Amazon, Cursor, Google DeepMind, Microsoft,
  OpenAI and Vercel. Anthropic is not in the list. The project states that the
  community governs it; no foundation was found.
- **Format.** A `plugin.json` file at the root of the plugin, with a `$schema`.
  Data of one vendor is under `extensions.<reverse domain>`, or in a folder with
  that name.
- **Content.** Skills in `skills/`, MCP servers in `mcp.json`, and, since 1.1.0,
  hooks in `hooks.json` with portable events: `SessionStart`,
  `UserPromptSubmit`, `PreToolUse`, `PostToolUse` and `Stop`.
- **Not in the format.** Agents, commands and rules. A client adds them in its
  own extension folder: Copilot has `com.github.copilot/rules/`.
- **Left for later**, by the file `FUTURE_CONSIDERATIONS.md`: permissions,
  verification of origin, secrets, controls for an enterprise, an audit record,
  dependencies, and tests of a plugin.
- **Adoption.**
  - Codex documents a root `plugin.json` with this schema.
  - Copilot CLI and VS Code document the format, versions 1.0 and 1.1.
  - Cursor loads a plugin in this format, by its documentation.
  - Claude Code does not. Issue `anthropics/claude-code#118238` of 2026-12-17
    asks for version 1.1 and is open.
  - APM has issues about dependencies on an Agent Plugin.

## Agent Skills

- **Format.** `name` and `description` are required. `license`, `compatibility`,
  `metadata` and `allowed-tools` are optional; the last is experimental. The
  `name` must match the folder name.
- **Governance.** Anthropic gave the specification to the Agentic AI Foundation
  of the Linux Foundation on 2026-10-22.
- **Location.** `.agents/skills/` is not in the specification. Clients adopted
  it from a proposal. Claude Code does not document it.
- **Open proposals:** standard keys for a version and a date in `metadata`,
  dependencies that a tool can evaluate, a standard plugin folder. No proposal
  for signing or for a registry was found.

## AGENTS.md

- **Governance.** The Agentic AI Foundation.
- **Format.** Plain Markdown with no required field. The nearest file wins. No
  import and no path scope.
- **An open proposal** (`agentsmd/agents.md#179`, April 2026) asks for a
  standard rule format in `.agents/rules/`. It compares the path scope fields of
  seven tools: `paths`, `globs` and `applyTo`. Commenters note that the
  activation modes differ too. No decision.

## MCP

- The official registry is still marked as a preview. It stores metadata that
  points to npm, PyPI, Docker or bundle files. Other registries can implement
  its interface.
- No shared file for the MCP configuration of a project exists. The Agent
  Plugins format has `mcp.json` in a plugin.

## OpenAPM

- OpenAPM 1.0.0 specifies a manifest, a lockfile and a policy file, seven kinds
  of content, and a table of targets. See [APM](apm.md).
- Microsoft is the one editor. No other implementation was found.
- APM consumes Claude Code plugins and Agent Plugins. It is a manager and a
  policy layer above the plugin formats, and not a competing plugin format.

## Subagents, commands and hooks

- No shared specification exists for agents or for commands. No proposal was
  found.
- Hooks get a first shared vocabulary in Agent Plugins 1.1.0.

## Security

- The OWASP Agentic Skills Top 10 is an incubator project.
- No standard for signing or for the origin of a skill or a plugin is in force.
  Agent Plugins lists it as future work.

## State per kind of content

| Kind                   | State        | Evidence                                                                                 |
| ---------------------- | ------------ | ---------------------------------------------------------------------------------------- |
| Skill                  | Standard     | One format that the clients read as it is; the location is shared except for Claude Code |
| Rule with no scope     | Standard     | `AGENTS.md`, read by most clients                                                        |
| Rule with a path scope | Divergent    | `paths`, `globs`, `applyTo`, and different activation modes; one open proposal           |
| MCP configuration      | Converging   | Standard server metadata; `mcp.json` in a plugin; no shared project file                 |
| Hook                   | Converging   | Portable events in Agent Plugins 1.1.0; adoption has started                             |
| Agent                  | Divergent    | A format per vendor; no proposal                                                         |
| Command                | Disappearing | Claude Code, Copilot and Codex each state that a command is now a skill                  |
| Plugin package         | Converging   | Agent Plugins for five vendors; the Claude Code format is read by Codex, Copilot, Cursor |

The column "State" is a reading of the evidence, and not a fact from a source.

## Inferences

- Within a year, a skill and a rule with no scope will need little generation
  per client. A rule with a path scope and an agent will still need it.
- The plugin package has two forms in use: the Claude Code format and Agent
  Plugins. Each side reads a part of the other: Codex, Copilot and Cursor read
  Claude Code manifests, and Claude Code does not read Agent Plugins.
- No standard covers the whole mix. Rules and agents are outside every plugin
  standard, and each client adds them in its own way.

## Not determined

- Whether Anthropic plans to adopt Agent Plugins.
- The list of clients that declare support for Agent Skills.
- The date of general availability of the MCP registry.
- The extension folders of Agent Plugins for vendors other than GitHub.
