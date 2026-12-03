# APM (Microsoft Agent Package Manager)

- **Repository:** <https://github.com/microsoft/apm>
- **Documentation:** <https://microsoft.github.io/apm/>
- **Version read:** v0.39.3, released 2026-12-01. Python, Apache-2.0, about
  4,500 stars.
- **Evidence:** README, documentation pages, and parts of the source under
  `src/apm_cli/`. Not installed, not run. See the
  [evidence snapshot](README.md#evidence-snapshot).

## What it is

APM is a dependency manager. A repository declares what its agents load in a
manifest, `apm.yml`. `apm install` resolves the manifest, records the result in
`apm.lock.yaml`, and writes files in the format of each client. APM calls a
client a "harness" and a kind of content a "primitive".

The project states three promises: portable by manifest, verified by lockfile,
governed by policy.

## Model

- **Package:** a git repository, or a folder in one. It can have an `apm.yml`,
  or only a `SKILL.md`, a `skills/` folder or a `plugin.json`. There is no
  central registry and no account.
- **Primitives:** instructions, skills, prompts, agents, hooks, plugins, MCP
  servers and LSP servers. Authors write them under `.apm/`. MCP servers are
  declared in `apm.yml`.
- **Manifest:** `apm.yml` names the targets and the dependencies. A dependency
  is `owner/repo#ref`, a local path, or `name@marketplace`.
- **Lockfile:** `apm.lock.yaml` records the resolved commit of each package and
  a SHA-256 hash of each deployed file. Transitive dependencies are recorded.
- **Download folder:** `apm_modules/`, not committed.
- **Frozen install:** `apm install --frozen` installs what the lockfile records
  and fails when the manifest and the lockfile disagree.

## Clients

Copilot, Claude Code, Cursor, Codex, Gemini CLI, opencode, Windsurf, Kiro and
Grok Build are stable targets. Antigravity, Hermes, Grok Bot and a skills-only
target are selected explicitly. Skills for most clients are written once to
`.agents/skills/`. Claude Code, Kiro and Grok Build keep their own skill
folders.

| Client      | instructions | prompts | agents | skills | commands | hooks | MCP |
| ----------- | :----------: | :-----: | :----: | :----: | :------: | :---: | :-: |
| Copilot     |     yes      |   yes   |  yes   |  yes   |    no    |  yes  | yes |
| Claude Code |     yes      |   no    |  yes   |  yes   |   yes    |  yes  | yes |
| Cursor      |     yes      |   no    |  yes   |  yes   |   yes    |  yes  | yes |
| Codex       |      no      |   no    |  yes   |  yes   |    no    |  yes  | yes |
| Gemini CLI  |      no      |   no    |   no   |  yes   |   yes    |  yes  | yes |
| opencode    |      no      |   no    |  yes   |  yes   |   yes    |  no   | yes |

"No" for instructions means that the client gets no file per rule. It gets the
compiled `AGENTS.md` or `GEMINI.md`.

## How each primitive is handled

- **Instructions:** one file per rule with an `applyTo` glob. See
  [rule delivery](rule-delivery.md) for the mapping. `apm install` writes the
  files per rule. A second command, `apm compile`, writes the root context files
  (`AGENTS.md`, `CLAUDE.md` that imports `@AGENTS.md`, `GEMINI.md`).
- **Prompts and commands:** there is no command primitive. APM derives the slash
  commands of each client from `*.prompt.md` files. Copilot CLI does not load
  prompt files. Codex gets nothing.
- **Agents:** written in each client's format, TOML for Codex. A field that a
  client cannot express is dropped with a warning. For Kiro, an invalid `tools`
  value makes APM refuse to write that agent.
- **Hooks:** authored in the JSON hook format of Claude Code. APM merges them
  into `.claude/settings.json`, writes one file per package for Copilot, renames
  events per client, and maps tool names for Antigravity. Every hook file goes
  to every target. To limit a hook to one client, the author splits the package.
- **MCP servers:** declared once, written to the configuration file of each
  client. Secrets stay as `${VAR}` references. Servers can come from the GitHub
  MCP Registry.
- **Links:** a relative Markdown link between files of a package is rewritten at
  deployment to point at the deployed copy.

## Precedence and ownership

- A primitive in the repository's own `.apm/` wins over a dependency primitive
  with the same name.
- Between dependencies, the first one declared in `apm.yml` wins.
- APM does not overwrite a file that it did not write, unless `--force` is
  given.
- When a user edits a deployed file, APM keeps the edit and warns. `apm audit`
  reports the difference. `apm export-patch` turns the edit into a patch for the
  package author. `apm find <file>` names the package that wrote a file.

## Plugins

APM installs plugins from the marketplaces of Claude Code, Copilot and Codex,
and `apm pack` builds plugins. See
[plugin import and export](plugin-import-export.md).

## Governance

Organization policy, approval of executables, a hidden-Unicode scan, a CI gate
and an inventory export. See [governance](governance.md).

## Other commands

- `apm run`: runs a script from `apm.yml`, similar to `npm run`. It compiles a
  prompt file and substitutes `${input:name}` first. Marked experimental.
- `apm init --discover`: finds skills that already exist in the repository and
  adds them as local dependencies.
- `apm outdated`, `apm update`, `apm prune`, `apm deps why`.
- Dependabot and Renovate can update APM manifests. JFrog Artifactory hosts APM
  packages.
- The formats are published as a specification, OpenAPM v0.1, with conformance
  tests.

## Strengths

- Reproducible installs with a declared manifest, a lockfile and a frozen mode.
- The largest governance feature set of the open-source tools studied.
- Wide client coverage.
- Installs from existing marketplaces and from an MCP registry.
- Detailed documentation of edge cases and of known limits.

## Weaknesses

- Two commands for rules. The documentation needs many paragraphs to state which
  rule goes to which file.
- No lint command, no format command and no scaffold for authors.
- Translation of a plugin to other clients loses namespaces and has no collision
  handling.
- opencode gets no instructions per file and no hooks.
- The organization policy does not apply to user-scope installs.
- Requires Python or a native binary built from Python.

## Ideas for upskill

- Approval of executables before deployment.
- Refusal to write an agent when a permission field cannot be expressed.
- `find` and `export-patch` commands.
- Link rewriting between items.
- One shared `.agents/skills/` folder.
- An allowlist of plugin manifest keys for import.

The [synthesis](synthesis.md) lists them with the other ideas.
