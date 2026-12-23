# Direction of opencode

This note records where the customization surfaces of opencode are going. It is
one of the client notes of the [ecosystem studies](README.md).

- **Version read:** v2.6.6, released 2026-12-20. The repository is now
  `anomalyco/opencode`. The 2.x line began in the period; v1.19.6 of 2026-11-17
  was the last release of the 1.x line that was seen.
- **Evidence:** the documentation at <https://opencode.ai/docs>, the release
  notes and the issues, read by a research subagent on 2026-12-21. Nothing was
  run for this note. The exact schema of the v2 configuration was not read.

## Surfaces

- **Instructions.** A global `~/.config/opencode/AGENTS.md`, and the `AGENTS.md`
  files from the workspace up to the home directory. `CLAUDE.md` is read where
  no `AGENTS.md` exists. The `instructions` array takes files, globs, paths
  under the home directory and URLs.
- **Path scope.** None is documented for a rule. A nested `AGENTS.md` file is
  loaded when the agent reads that folder. A glob in `instructions` selects
  files and is not a scope.
- **Skills.** opencode reads `.opencode/skills`, `.claude/skills` and
  `.agents/skills` in the project, and the same three under the home directory.
  A configuration key adds folders or HTTP catalogs. An MCP server can expose
  skills.
- **Agents.** Files in `.opencode/agents/`, with `mode`, `model` and a
  `permissions` list of rules. The documentation states that the `tools` field
  and other fields of version 1 are deprecated.
- **Commands.** Files in `.opencode/commands/`.
- **Hooks.** No hook file exists. A hook is code in a plugin.

## Plugins and distribution

- A plugin is a JavaScript or TypeScript module. The `plugins` array names npm
  packages, local paths and git sources. The command `opencode plugin` adds,
  lists, checks, updates and removes plugins.
- A plugin with a version range or a branch is checked for an update at startup
  and every 24 hours. An exact version or a commit hash stays pinned.
- **A plugin can add content of every kind, in code.** The version 2 plugin
  interface lets a plugin add skills, agents, commands and MCP servers. A folder
  of static content with a manifest is not documented.
- **A plugin can add instructions to a session.** An experimental call puts a
  keyed text into the session instructions. The documentation states that this
  text survives compaction. An open issue reports that the text of a context
  hook does not reach one provider.
- **No marketplace exists.** A closed issue carries the answer that a plugin
  marketplace is on the roadmap. No date and no format were found.
- The plugin interface of version 1 gets critical fixes only.

## Controls for an organization

- A managed configuration in a system folder, with support for device
  management. It has the highest precedence. The same folder can hold agents,
  commands, skills and plugins.
- A `policies` key with rules for the use of plugins, MCP servers, tools, skills
  and providers.
- A configuration served from a well-known URL of the organization, refreshed
  about every 10 minutes.

## Shared conventions

- opencode reads `AGENTS.md`, `CLAUDE.md`, `.claude/skills` and
  `.agents/skills`. An environment variable turns the Claude Code files off.
- No read of `.claude/agents` is documented.
- opencode does not read the plugin or marketplace format of Claude Code. Issues
  that asked for it are closed as duplicates of a broader issue, which was not
  read.

## Direction

1. **Version 2 changed the configuration and the plugin interface.** An adapter
   must target version 2.
2. **A generated plugin is the one package that can carry every kind** for
   opencode, with its own update check.
3. **A marketplace is announced and not specified.**
4. **Managed configuration and policies grow fast.**
5. **Compatibility with Claude Code is passive:** opencode reads some Claude
   Code files and plans no support for its plugins. This is an inference.

## What this means for the upskill adapter

- **Skills.** upskill writes a copy to `.agents/skills/<name>/`, which opencode
  reads. opencode also reads `.claude/skills/`, so a project that installs for
  Claude Code and for opencode gets each skill twice in opencode. This needs a
  check.
- **Agents.** upskill writes a `permission` map. The documentation of version 2
  describes a `permissions` list of rules. Whether the present output is still
  valid needs a check against the version 2 schema.
- **A rule with a path scope** still has no native form. A nested `AGENTS.md`
  file is the closest form.
- **A rule through a plugin** is possible in principle with the session
  instructions call. It is experimental, and upskill writes no plugin code for
  opencode today.

## Not determined

- The exact schema of the `plugins`, `permissions` and `policies` keys.
- Which plugin hook runs when a session starts.
- Whether a plugin package can hold static content files.
- The date of the first 2.0 release.
