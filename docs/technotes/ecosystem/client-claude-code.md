# Direction of Claude Code

This note records where the customization surfaces of Claude Code are going. It
is one of the client notes of the [ecosystem studies](README.md).

- **Version read:** v2.1.353, released 2026-12-18.
- **Evidence:** the documentation at <https://code.claude.com/docs>, the
  changelog and the issues of `anthropics/claude-code`, read by a research
  subagent on 2026-12-21. The pages on hooks, subagents, MCP and commands were
  not read in full; statements about them come from the changelog. Nothing was
  run for this note.

## Surfaces

- **Instructions and rules.** `CLAUDE.md`, `.claude/rules/` with `paths`, `@`
  imports and a managed `CLAUDE.md`. Claude Code reads `AGENTS.md` since
  v2.1.277: by default only when no `CLAUDE.md` exists, and a setting can load
  both.
- **Skills.** The Agent Skills format with extensions. A `paths` field activates
  a skill by file pattern. Commands are merged into skills, and
  `.claude/commands/` still works.
- **Subagents.** An agent can declare that it runs without `CLAUDE.md`.
- **Hooks.** New in the period: a hook type that calls an MCP tool, an event for
  loaded instructions, and managed hooks.
- **Other plugin components.** Output styles, LSP servers, monitors, workflows,
  themes and JavaScript modules.

## Plugins and marketplaces

- A plugin can carry skills, commands, agents, hooks, MCP servers, LSP servers,
  output styles, workflows, themes, monitors, executables and user
  configuration.
- **A plugin cannot carry a rule.** A plugin has no rules folder. A `CLAUDE.md`
  file at the root of a plugin is not loaded, and the validation command warns
  about it. The documentation advises a skill.
- **The request for rules in plugins is open.** Issue #14200, opened on
  2025-12-16, is the main request. A maintainer wrote on 2026-08-17 that no
  rules folder exists for plugins yet, proposed a skill with `paths`, and left
  the question of rules in plugins open. No date was found.
- **Versions.** The `version` of the plugin manifest, or else a commit hash. A
  set version holds users on it until it changes. An archive source can be
  pinned by hash.
- **Dependencies.** A plugin declares dependencies with version ranges, resolved
  against git tags. A dependency on another marketplace needs an explicit
  permission.
- **Record of the install.** A file on the machine records the scope, the path
  and the version of each plugin. It is not a lockfile of the project.
- **Project settings.** `extraKnownMarketplaces` and `enabledPlugins` in
  `.claude/settings.json` declare the plugins of a project. They do not install
  them: each contributor still runs the install command.
- **Updates.** Automatic update is off by default for a marketplace of a third
  party, and can be set per marketplace.

## Controls for an organization

- Managed settings come from the administration console, from device management,
  or from a file.
- Keys exist for an allowlist of marketplaces, a blocklist, plugins that are
  forced on or blocked, a ban on plugins loaded from a local path, a mode where
  only plugins customize the client, a mode where only managed hooks run, and
  redirects of plugins.
- The audit is a set of telemetry events for the install and the load of a
  plugin, and an analytics interface.

## Shared conventions

- `AGENTS.md` is read, as stated above.
- Skills follow the Agent Skills format.
- The documentation does not name `.agents/skills/`. An open issue asks for it.
- No shared plugin format was found.

## Direction

1. **The client takes over distribution.** Dependencies, version tags, release
   channels and redirects are documented. For Claude Code, a tool that packs a
   native plugin needs no install, version or update layer of its own.
2. **The client takes over governance.** Allowlists, forced plugins and
   telemetry exist. Little is left for a third party on this client.
3. **A rule in a plugin remains the open gap.** The documented workaround is a
   skill with `paths`, which is not always loaded. The
   [hook trial](hook-rule-trial.md) shows a second workaround.
4. **Skills are the main extension surface.** Commands are a form of skill.
5. **`AGENTS.md` is a supported fallback.**
6. **The rate of change is high:** about 220 releases between June and December
   2026.

## What remains for a tool like upskill

- A rule carried by a plugin.
- A lockfile for a team and an install of the project plugins in one step.
- Output for the other clients from the same source.
- The difference in the meaning of a path scope between the clients.

## Not determined

- Whether Anthropic made a statement on `.agents/skills/`.
- The full list of changes to hooks, MCP and subagents in the period.
- Whether a date exists for rules in plugins.
