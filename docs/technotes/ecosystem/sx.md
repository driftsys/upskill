# sx (Sleuth)

- **Repository:** <https://github.com/sleuth-io/sx>
- **Documentation:** <https://help.sleuth.io/sleuth-skills> and the `docs/`
  folder of the repository.
- **Version read:** v2.3.10, released 2026-11-30. Go, Apache-2.0, about 320
  stars.
- **Evidence:** README, the specification files in `docs/`, and parts of the Go
  source. The pages of help.sleuth.io were read only through their index, so
  statements about the hosted product are inferred. Not installed, not run. See
  the [evidence snapshot](README.md#evidence-snapshot).

## What it is

sx is a package manager for AI assets, described as a private npm for a team.
Assets are published to a "vault". Each user installs from the vault. The hosted
product, Skills.new, adds a web interface, server-side permissions and
approvals.

## Model

- **Asset types:** skill, rule, agent, command, hook, MCP server (experimental)
  and Claude Code plugin.
- **Package:** a folder with `metadata.toml` and a content file (`SKILL.md`,
  `RULE.md`, `AGENT.md`, `mcp.json`). It is distributed as a zip archive.
- **Metadata:** `[asset]` has the name, the semantic version and the type. A
  section per type follows, for example `[rule]`. An optional `clients = [...]`
  field limits an asset to named clients.
- **Dependencies between assets:** version ranges in the PEP 508 style.
- **Collections:** named groups of assets. A collection can carry scopes.

## Vaults

A vault is one of three things:

- a local or synchronized folder (Dropbox, Google Drive);
- a git repository with the same layout;
- the hosted service Skills.new.

Layout of a vault: `sx.toml` is the manifest and the source of truth.
`assets/<name>/` holds the latest version in readable form.
`.sx/versions/<name>/<version>/` holds immutable archives. `.sx/audit`,
`.sx/usage`, `.sx/benchmarks` and `.sx/quality` hold records.

`sx add <path>` publishes an asset. A team shares a vault by pointing every
member at the same folder or repository.

## Scopes

This is the central mechanism of sx. Each asset in `sx.toml` has scope rows. The
kinds are:

| Scope  | Meaning                                                      | Where the files are written               |
| ------ | ------------------------------------------------------------ | ----------------------------------------- |
| `org`  | everyone; the default with no rows                           | the user's home, for example `~/.claude/` |
| `repo` | one repository, by URL                                       | `<repo>/.claude/`                         |
| `path` | paths inside one repository                                  | `<repo>/<subpath>/.claude/`               |
| `team` | the repositories of a team, or global when the team has none | as for `repo` or `org`                    |
| `user` | one user, by email                                           | the user's home                           |
| `bot`  | a named CI identity                                          | as resolved                               |

At `sx install`, sx reads the git remote of the current directory and the value
of `git config user.email`. It resolves the scopes against them and writes the
result to a lock file.

A path scope works by writing into a nested client folder. The client finds the
content of the nested folder by its own discovery rules.

Permissions: a vault without organization administrators has no control. With
administrators, they control the `org`, `repo`, `path` and `bot` scopes, and a
team administrator controls the team scope. On a git or folder vault the client
enforces this, so a user can bypass it. On Skills.new the server enforces it.

## Lock file and install

- The lock file is per user. It is in the sx cache, not in the repository.
- It is derived from `sx.toml` at each install, with scopes already resolved.
- Each entry records the name, version, type, clients, one source with SHA-256
  hashes, the scopes and the dependencies.
- The manifest pins one exact version per asset. No range or channel model for
  consumers was found.
- Install is manual (`sx install`), or automatic through an optional
  session-start hook of Claude Code.
- Clients: Claude Code, Cline, Codex, Cursor, Copilot, Gemini, Kiro, opencode
  and others.

## Rules

- A rule is `RULE.md` plus a `[rule]` section with a title, a description and
  `globs`. A section `[rule.<client>]` passes values to one client, for example
  `[rule.cursor] always-apply = true`.
- Each rule becomes one file: `.claude/rules/<name>.md` with `paths`,
  `.cursor/rules/<name>.mdc` with `globs`,
  `.github/instructions/<name>.instructions.md` with `applyTo`.
- For opencode, sx writes the file and registers it in `instructions`.
- A client without a rules folder gets `.sx/rules/<name>.md` and an import line
  in `AGENTS.md`.
- The plugin specification of sx states that plugins do not load `CLAUDE.md`, so
  rules are not delivered through plugins.

## Plugins

- sx installs a Claude Code plugin as an asset type.
- sx generates marketplace manifests from `sx.toml` at each save:
  `.claude-plugin/marketplace.json`, `.codex-plugin/plugin.json` and
  `.agents/plugins/marketplace.json`. The vault is then also a plugin
  marketplace. Each collection becomes one plugin.
- The generator exports skills only. Other types are planned.

## Governance and measurement

- Open source: an append-only audit log in `.sx/audit/`, usage records, SHA-256
  verification, and team permissions enforced by the client.
- Hosted: server-side permissions, change requests with approval, dashboards.
- Not found: a security scan, a policy engine, a lint command.
- Benchmarks compare a task with the skill and without it. Quality scores are
  from 0 to 100. Both are run by extensions of a desktop application.

## Strengths

- A precise answer to "which content applies where": scopes by repository, path,
  team and user in one manifest.
- A vault that needs no infrastructure, and that is also a plugin marketplace.
- An audit log in the open-source version.

## Weaknesses

- Plugin export covers skills only.
- Rule delivery needs sx on every machine.
- Scope enforcement on a git vault is on the client only.
- No documented lint, validation or security scan.
- The documentation does not state whether files written into a repository are
  committed or ignored.
- Approvals and analytics depend on the hosted product.

## Ideas for upskill

- A path scope through a nested client folder.
- A catalog generated from the same source as the bundles, which
  `upskill pack --catalog` already does for all kinds.
- An audit record of installs, if governance needs one later.

The identity-based scopes are not proposed for upskill. They are heavy, and the
open-source enforcement is on the client only. The [synthesis](synthesis.md)
lists the ideas with the others.
