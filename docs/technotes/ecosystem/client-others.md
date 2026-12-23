# Direction of the clients that upskill does not support

This note covers Cursor and Gemini CLI, and in less depth Antigravity, Windsurf,
Kiro and Cline. Its purpose is to show what a dedicated adapter would cost and
what the shared locations already cover. It is one of the client notes of the
[ecosystem studies](README.md).

- **Evidence:** the documentation and the repositories of each product, read by
  a research subagent on 2026-12-21. Nothing was run. Statements about Windsurf,
  Kiro and Cline come partly from search summaries and from sources of third
  parties.
- **Caution on Cursor:** the pages of `cursor.com/docs` redirect to
  `docs.grok.com`, where the product is documented as "Grok Build". Secondary
  sources report a rename on 2026-11-30 after an acquisition. This was not
  checked against an official announcement. The documentation keeps the
  `.cursor/` paths. This note uses the name Cursor.

## Cursor

- **Rules.** `.cursor/rules/*.mdc` with `alwaysApply`, `description` and
  `globs`, which give four modes: always, by decision of the model, for named
  files, and manual. `AGENTS.md` is read at the root and in subfolders.
- **Skills.** `.agents/skills/` and `.cursor/skills/`. Cursor also reads
  `.claude/skills/` and `.codex/skills/`.
- **Subagents.** `.cursor/agents/` and `.claude/agents/`.
- **Hooks.** `.cursor/hooks.json`.
- **Plugins.** `.cursor-plugin/plugin.json`, and a marketplace file for a
  repository with several plugins. **A plugin carries rules**, with skills, MCP
  configuration, agents, commands and hooks. Cursor also loads a plugin in the
  Agent Plugins format, and expands `${CLAUDE_PLUGIN_ROOT}` in an MCP
  configuration.
- **Organization.** Team rules that an administrator can enforce, and hooks from
  device management on the enterprise plan.

## Gemini CLI

- **Version read:** v0.74.1, released 2026-12-17. The changelog states that
  Antigravity CLI replaced Gemini CLI on 2026-06-18 for free users. The status
  for paid use was not determined.
- **Instructions.** `GEMINI.md`, in a hierarchy, with file imports. No path
  scope. **`AGENTS.md` is not read by default**: a setting must name it.
- **Skills.** `.gemini/skills/` or `.agents/skills/`.
- **Extensions.** The manifest is `gemini-extension.json`. An extension carries
  MCP servers, one context file that is always loaded, commands, skills, agents,
  hooks and policies. It installs from a git URL with a ref and an automatic
  update. An update that changes content asks for consent again.
- **Organization.** System settings, a policy engine and workspace trust.
- No support for the plugin format of Claude Code was found.

## All clients in one table

| Client      | Reads `AGENTS.md` | Reads `.agents/skills` | Own rules folder with a path scope | Own plugin unit | A plugin carries rules | Hooks   |
| ----------- | ----------------- | ---------------------- | ---------------------------------- | --------------- | ---------------------- | ------- |
| Cursor      | yes               | yes                    | yes                                | yes             | yes                    | yes     |
| Gemini CLI  | with a setting    | yes                    | no                                 | yes             | one context file       | yes     |
| Antigravity | yes               | yes                    | yes; the path scope is inferred    | yes             | yes                    | yes     |
| Windsurf    | yes               | not determined         | yes                                | not determined  | not determined         | partial |
| Kiro        | yes               | not determined         | yes                                | partial         | partial                | yes     |
| Cline       | yes               | yes                    | yes                                | partial         | not determined         | yes     |

For comparison, from the other client notes: Claude Code reads `AGENTS.md` and
does not document `.agents/skills`; Copilot is in its own note; Codex and
opencode read both.

Antigravity has a command that imports the plugins of Claude Code and the
extensions of Gemini CLI.

## Direction

1. **`AGENTS.md` is read almost everywhere.** Gemini CLI is the exception.
2. **`.agents/skills/` with the Agent Skills format is the common location for
   skills.**
3. **A portable plugin core exists, the Agent Plugins format.** The
   [note on standards](standards.md) covers it.
4. **The native plugin formats still differ:** `.cursor-plugin`,
   `gemini-extension.json` and a format of Antigravity.
5. **Several clients let a plugin carry rules:** Cursor, Antigravity, and Gemini
   CLI for one context file. Claude Code, Copilot CLI and Codex do not.
6. **Controls for an organization are specific to each client.** No shared
   format exists.

## What a generic install covers

An install into the shared locations, with no adapter per client:

- **Rules with no scope**, as a section of `AGENTS.md`: Cursor, Antigravity,
  Windsurf, Kiro and Cline. Gemini CLI needs a setting.
- **Skills** in `.agents/skills/`: Cursor, Gemini CLI, Antigravity and Cline.
- **MCP servers:** no shared file. Each client has its own configuration.

What still needs an adapter per client: a rule with a path scope, hooks,
subagents, the plugin manifest, and the policy of an organization.

This supports the decision to add clients only on request. A consumer on one of
these clients gets the skills of a bundle from `.agents/skills/` today, and
would get the rules with no scope from an `AGENTS.md` section, which the Codex
adapter needs in any case.

## Not determined

- Whether Windsurf reads `.agents/skills/`.
- The plugin unit of Kiro, and whether a Cline plugin carries rules.
- The paths of project MCP configuration and project commands in Cursor.
- The status of Gemini CLI for paid use.
- The name and the owner of Cursor at the date of this note.
