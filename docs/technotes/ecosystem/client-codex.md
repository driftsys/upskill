# Direction of Codex

This note records where the customization surfaces of OpenAI Codex are going,
and what an upskill adapter would write. It is one of the client notes of the
[ecosystem studies](README.md).

- **Version read:** `rust-v0.179.0`, released 2026-12-17.
- **Evidence:** the Codex documentation and the releases and issues of
  `openai/codex`, read by a research subagent on 2026-12-21. The documentation
  address `developers.openai.com/codex` redirects to `learn.chatgpt.com/docs`.
  The pages on plugins and on managed configuration were read in part. The date
  of each feature was not determined. Nothing was run for this note.

## Surfaces

- **Instructions.** `AGENTS.md` only. The global file is in `~/.codex`. In a
  project, Codex reads one file per folder from the project root down to the
  current folder, and joins them in that order, so that a deeper file comes
  later. `AGENTS.override.md` is read first where it exists. The limit is 32 KiB
  by default (`project_doc_max_bytes`); a file past the limit is dropped.
- **Path scope.** None for instructions. No rules folder, no pattern and no
  frontmatter. An open issue asks for an include directive.
- **Skills.** `.agents/skills` in the repository, `~/.agents/skills` for the
  user and `/etc/codex/skills` for an administrator. The format is `SKILL.md`,
  with an optional `agents/openai.yaml` file for interface data and policy.
- **Subagents.** One TOML file per agent in `.codex/agents/` or
  `~/.codex/agents/`. The required fields are `name`, `description` and
  `developer_instructions`. `model` is optional. A list of tools is not
  documented, and the sandbox, the approval policy and the MCP servers cannot be
  set per agent.
- **Custom prompts.** Deprecated. The documentation says to use skills.
- **Hooks.** On by default. The events include `SessionStart`, `PreToolUse`,
  `PostToolUse`, `UserPromptSubmit`, `Stop` and `SessionEnd`. The configuration
  is `.codex/hooks.json` in a trusted project, a file in the Codex home, a
  system file, or a table in `config.toml`.
- **MCP.** `mcp_servers` in `config.toml`.

## Plugins and marketplaces

- Codex has plugins. The manifest is a `plugin.json` file at the root of the
  plugin, with a schema of `agent-plugins.org`, version 1.0.0.
  `.codex-plugin/plugin.json` remains as a fallback. Fields of OpenAI are under
  an `extensions` key.
- A plugin carries skills, an MCP configuration, hooks and assets. Agents,
  instructions and commands are not named. **No way to carry an always-active
  instruction in a plugin was found.**
- A marketplace is `.agents/plugins/marketplace.json` in a repository or under
  the home directory. Codex also reads `.claude-plugin/marketplace.json`, which
  the documentation calls a legacy form.
- A project turns a plugin on in `.codex/config.toml`, in a trusted project.
- The update mechanism and the degree of compatibility with a Claude Code plugin
  were not determined. The documentation lists a guide for the submission of a
  Claude Code plugin, which was not read.

## Controls for an organization

- `requirements.toml`, set by an administrator, limits the approval policy, the
  sandbox, the hooks, the MCP servers that a user can turn on, and the sources
  of plugin marketplaces.
- The allowlist of MCP servers matches the name and the identity of a server:
  the command for a local server, the URL for a remote server.

## Shared conventions

- Skills are in the shared location `.agents/skills`.
- The plugin manifest follows the Agent Plugins format. The
  [note on standards](standards.md) covers this format.
- Codex reads the marketplace file of Claude Code.
- An issue reports that Codex finds and reads `~/.claude/CLAUDE.md`. This is not
  documented.

## Direction

These points are inferences from the facts above.

1. The client has taken over packaging and distribution, with plugins,
   marketplaces and settings per project.
2. Skills are the one reusable unit. A command is written as a skill.
3. Governance moves into the client through `requirements.toml`.
4. A plugin format that is not owned by one vendor is forming.
5. An always-active instruction has one home, `AGENTS.md`. A path scope and an
   instruction in a plugin are gaps.

## What an upskill adapter would write

| upskill kind           | Codex output                                                                | Loss                                       |
| ---------------------- | --------------------------------------------------------------------------- | ------------------------------------------ |
| Rule with no scope     | A section in `AGENTS.md`                                                    | A shared file; the 32 KiB limit            |
| Rule with a path scope | A nested `AGENTS.md` file in the folder of the scope, where one folder fits | No pattern; a warning where no folder fits |
| Skill                  | `.agents/skills/<name>/SKILL.md`                                            | None                                       |
| Agent                  | `.codex/agents/<name>.toml`                                                 | The list of tools has no equivalent        |
| Command                | A skill                                                                     | The form of a command                      |
| Hook                   | `.codex/hooks.json`, or `hooks/hooks.json` in a plugin                      | Event names need a mapping                 |
| MCP server             | `mcp_servers` in `config.toml`, or `mcp.json` in a plugin                   | None found                                 |

Two consequences for the design:

- **Codex is the first client where upskill must write into a shared root
  file.** The marked section that the [synthesis](synthesis.md) moved to the
  Codex adapter is needed here.
- **Codex has a `SessionStart` hook and plugins that carry hooks.** The rule
  delivery of the [hook trial](hook-rule-trial.md) may apply to Codex. It was
  not tried.

## Not determined

- When plugins, hooks and subagents were released.
- How a plugin is updated, and how much of a Claude Code plugin Codex reads.
- The file locations of the managed configuration and the details of the plugin
  allowlist.
- Whether a `SessionStart` hook of Codex gives its output to the model.
