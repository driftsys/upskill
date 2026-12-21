# Direction of GitHub Copilot

This note records where the customization surfaces of Copilot CLI and of Copilot
in VS Code are going. It is one of the client notes of the
[ecosystem studies](README.md).

- **Versions read:** Copilot CLI 1.0.129, released 2026-12-18, and VS Code
  1.151.1, released 2026-12-19.
- **Evidence:** the GitHub documentation, the changelog and the issues of
  `github/copilot-cli`, the VS Code documentation and the GitHub changelog, read
  by a research subagent on 2026-12-21. The changelog of the CLI was read for
  versions 1.0.116 to 1.0.129 only. Nothing was run for this note.

## Surfaces

- **Instructions, Copilot CLI.** It reads `.github/copilot-instructions.md`,
  `.github/instructions/**/*.instructions.md` with `applyTo`, `AGENTS.md`,
  `CLAUDE.md`, `.claude/CLAUDE.md`, `GEMINI.md`, and the user files under
  `~/.copilot/`. No precedence between them is defined.
- **Instructions, VS Code.** `copilot-instructions.md`, `AGENTS.md` and
  `CLAUDE.md` as files that are always active, and `.instructions.md` files with
  `applyTo`.
- **Skills.** The CLI knows `.github/skills`, `.agents/skills`, `.claude/skills`
  and, since 1.0.129, `.copilot/skills/`. `gh skill` is in public preview.
- **Custom agents.** `.github/agents/*.agent.md`. The CLI added agents of an
  organization.
- **Prompt files.** `.github/prompts/*.prompt.md` is marked as legacy in the VS
  Code documentation, which says to use skills for new work.
- **Hooks.** Portable hooks came with the Agent Plugins format 1.1 in CLI
  1.0.128. A hook of a plugin runs in a folder that is not trusted; a hook of a
  repository needs a trusted folder.
- **MCP.** The CLI loads `.mcp.json`, `.github/mcp.json` and, since 1.0.129,
  `.copilot/mcp-config.json`.

## Plugins and marketplaces

- **Copilot uses the Agent Plugins format**, versions 1.0 and 1.1. The portable
  parts are `skills/` and `mcp.json`. Agents, commands, rules, hooks and LSP
  servers of Copilot are in a folder named `com.github.copilot/`. The
  [note on standards](standards.md) covers the format.
- **Compatibility with Claude Code.** The CLI falls back to
  `.claude-plugin/plugin.json` and `.claude-plugin/marketplace.json`, and
  accepts `CLAUDE_PLUGIN_ROOT`. VS Code detects several plugin formats, the
  Claude Code format included.
- **Rules in a plugin are specified and do not work as specified.** Open issue
  #5440 reports that `.instructions.md` files and `applyTo` in
  `com.github.copilot/rules/` are ignored without a message on CLI 1.0.109 to
  1.0.118, and that only `.mdc` files with `alwaysApply` and `globs` work. No
  answer of a maintainer was seen.
- **Versions.** A `version` string. A source accepts a ref and a full commit
  hash. An archive source accepts a hash.
- **Updates.** A command updates one plugin or all. Automatic update of a
  marketplace of the user needs a setting of the user; a setting of the
  repository is ignored.
- **Record of the install.** A folder under `~/.copilot/` and a list command
  with JSON output. It is not a lockfile of the project.
- **Project settings.** `enabledPlugins` and `extraKnownMarketplaces` in
  `.claude/settings.json` or `.github/copilot/settings.json`.

## Controls for an organization

- Managed settings of an enterprise, generally available since 2026-10-28:
  required plugins, blocked plugins and an allowlist of marketplaces, for VS
  Code, the CLI and the Copilot application.
- A setting of 2026-11-16 that allows skills, agents, hooks and MCP servers only
  from plugins or from managed settings.
- Allowlists and denylists of MCP servers.
- Custom instructions of an organization apply to the chat on GitHub.com and to
  the cloud agent. The CLI does not load them; a request is open.
- No record of the origin of loaded content. A maintainer moved the request to
  the backlog.

## Shared conventions

Copilot reads `AGENTS.md`, `CLAUDE.md`, `GEMINI.md`, `.claude/skills`,
`.agents/skills` and the plugin manifests of Claude Code.

## Direction

These points are inferences from the facts above.

1. **The plugin is the unit of distribution.** The CLI, VS Code and the cloud
   agent move to it, and an administrator can require it. The platform takes
   over distribution, versions and governance for Copilot.
2. **Prompt files are legacy.** A command is a skill.
3. **The CLI follows the conventions of VS Code and of Claude Code quickly:**
   about 14 releases in 3 weeks of December 2026.
4. **A rule in a plugin is not reliable yet.**
5. **Governance grows, and the record of origin stays open.**

## What this means for upskill

- **Copilot CLI reads `.claude/skills` and `.agents/skills` as well as
  `.github/skills`.** A project that installs with upskill for Claude Code,
  Copilot and opencode holds three copies of each skill, and Copilot CLI may see
  all three. This needs a check.
- **The plugin format of `pack` for Copilot CLI is the legacy format.** The
  current format is Agent Plugins 1.x with a `com.github.copilot/` folder.
- **A Copilot plugin has a folder for rules.** If issue #5440 is fixed, or if
  `pack` writes `.mdc` files, a plugin could carry rules for Copilot with no
  hook. This needs a trial.

## Not determined

- Whether VS Code reads `.claude/rules`.
- The changes between June and November 2026.
- Whether the hooks of the CLI and of VS Code are the same in detail.
- How the cloud agent reads plugins.
