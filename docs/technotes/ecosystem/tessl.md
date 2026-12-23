# Tessl

- **Site:** <https://tessl.io>
- **Documentation:** <https://docs.tessl.io>, read through the full text file
  <https://docs.tessl.io/llms-full.txt>.
- **Version read:** CLI 0.126.0, dated 2026-11-27. Commercial product. The
  documentation does not state whether the CLI is open source.
- **Evidence:** the documentation text, the pricing page and the launch article
  of January 2026. Not installed, not run. See the
  [evidence snapshot](README.md#evidence-snapshot).

## What it is

Tessl is a registry of versioned content for agents, with a CLI that installs it
and a service that evaluates it. Its position is that a skill is software and
needs a life cycle: versions, tests and review.

## Model

- **Unit:** a "plugin". It replaced the earlier term "tile". One skill alone is
  a minimal plugin.
- **Content:** skills in the Agent Skills format, rules (plain Markdown without
  frontmatter, always active), commands, MCP servers in a bundled `.mcp.json`,
  and hooks.
- **Layout:** `.tessl-plugin/plugin.json`, `skills/<name>/SKILL.md`, `rules/`,
  `commands/`, `evals/`, `.mcp.json`.
- **Manifest fields:** `name` in the form `workspace/plugin`, a semantic
  `version`, a `description`. Optional fields include `private`, `author`,
  `repository` and `license`.
- **Hooks:** five generic events (PreToolUse, PostToolUse, UserPromptSubmit,
  SessionStart, Stop), or a pass-through block per agent.

## Registry and workspaces

- The hierarchy is organization, workspace, project. A workspace is the boundary
  for private publishing. A project links a repository.
- `tessl plugin publish --workspace X` publishes privately by default.
- Making a plugin public needs an approval request and cannot be reversed.
- A plugin can be archived or unpublished. There is no hard deletion.

## Install

- The consumer manifest is `tessl.json`, with the dependencies and their
  versions.
- Sources: the registry, a GitHub repository or a URL, a local path, and a
  commit.
- Files go to `.tessl/plugins/<workspace>/<name>/`. Skills are linked by
  symbolic links into the folder of each agent.
- Two modes: `vendored` commits `.tessl/plugins`. `managed` ignores it, and a
  user runs `tessl install` after a clone.
- Updates are manual: `tessl outdated` and `tessl update`. No notification and
  no automatic update of content was found.
- A web feature, "Rollout PR", opens pull requests on many repositories to add a
  plugin.
- Supported agents: Claude Code, Cursor, Codex, Gemini CLI, Antigravity, Copilot
  CLI and Copilot in VS Code. opencode is not listed.
- `--global` installs under `~/.tessl/`.

## Rules

- The rules of all installed plugins are joined into one generated file,
  `.tessl/RULES.md`, which is ignored by git.
- Cursor gets one `.mdc` file per plugin.
- For Claude Code, Tessl writes `CLAUDE.md` with instructions to gather context,
  and an MCP configuration.
- When `AGENTS.md` exists, Tessl appends a reference to `.tessl/RULES.md`,
  marked `<!-- tessl-managed -->`.
- No use of `.claude/rules` was found. Delivery depends on the agent following
  the reference.

## Evaluations

See [evaluations](evals.md). In short: a review gives a score from 0 to 100 for
one skill, and a scenario evaluation runs a task with the plugin and without it
and scores both.

## Authoring help

- `tessl skill new` and `tessl plugin new` create a scaffold.
- `tessl skill lint` and `tessl plugin lint` validate.
- `tessl review fix` runs an improvement loop on a skill.
- `tessl plugin import` converts a Claude Code plugin or marketplace.
- `tessl plugin pack` builds an archive.
- A GitHub Action publishes from CI.

## Governance

- Security scans by Snyk, free on all plans.
- Install policy: warn or block below a security score, an allowlist of git
  sources, rules on the age of a release, and required plugins.
- Publish policy: a minimum review score that each skill must meet, and a block
  on public publishing.
- Audit log, single sign-on, roles, and a choice of region.
- A workspace can make the organization policy stricter and cannot relax it.
- The pricing page lists policies, required skills, audit logs and single
  sign-on under the Enterprise plan.

## Relation to standards

- Skills follow the Agent Skills specification.
- Tessl reads Claude Code plugin and marketplace manifests for import.
- An organization feature synchronizes a Claude marketplace and excludes
  versions that the policy blocks.
- Tessl does not write native plugins of the clients. It installs by symbolic
  links and MCP.

## Pricing

Free at 0 USD with 1,000 credits per month, Team at 100 USD per month with 5,000
credits, Enterprise on request. Publishing and installing are free. Credits pay
for reviews, evaluations and agent runs.

## Strengths

- The only tool studied with a complete evaluation workflow.
- A publish policy that gates on quality, and an install policy that gates on
  security.
- Two install modes in one manifest.
- Import from Claude Code plugins.

## Weaknesses

- Evaluations run only in the Tessl cloud and cost credits. Self-hosting needs
  the Enterprise plan.
- Rule delivery depends on a reference that the agent must follow.
- No native plugin output and no opencode support.
- Updates of content are manual.
- The terms changed during 2026 (tile to plugin, skill review to review), and
  the plan names in the documentation and on the pricing page differ.

## Ideas for upskill

- A local evaluation of a skill with and without the skill.
- A review score with a threshold for CI.
- A quality gate at release time.
- Scenario generation from real commits.

The [synthesis](synthesis.md) lists the ideas with the others.
