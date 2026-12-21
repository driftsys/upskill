# Codex CLI customization research

On 2026-11-29, `codex --version` returned `codex-cli 0.172.0` on macOS arm64.
This matches the November 24 release at the top of the [CLI changelog][rel]. All
observations below use that binary. The documentation was read on the trial
date. The October Gate 6 notes supplied trial ideas only.

| Kind       | Support    | Project            | Global           | Evidence                  |
| ---------- | ---------- | ------------------ | ---------------- | ------------------------- |
| Rules      | Yes        | AGENTS.md chain    | C/AGENTS.md      | §1 observed               |
| Skills     | Yes        | .agents/skills     | H/.agents/skills | §2 observed               |
| Agents     | Yes        | .codex/agents      | C/agents         | §3 observed               |
| Prompts    | Deprecated | None documented    | C/prompts        | §4 documented             |
| Hooks      | Yes        | .codex/hooks.json  | C/hooks.json     | §5 documented             |
| MCP        | Yes        | .codex/config.toml | C/config.toml    | §6 observed               |
| LSP        | BLOCKED    | Unknown            | Unknown          | §7 source gap             |
| Plugins    | Yes        | Catalog M          | Catalog H/M      | §8 local install observed |
| Batch runs | Yes        | Git working tree   | C                | §9 CLI help observed      |

Here C means `$CODEX_HOME`, H means `$HOME`, and M means
`.agents/plugins/marketplace.json`. The plugin columns give **catalog**
locations. A repository catalog does not establish project-only activation.

## 1. Rules

Codex starts with the first nonempty global instruction file, preferring
`AGENTS.override.md` to `AGENTS.md`. It walks from the repository root to the
starting directory. Each directory supplies at most one file, in order of
preference: override, normal, then a configured fallback filename. Deeper
instructions appear later. [Instruction discovery][rules]

**Observed.** In a trusted Git fixture we placed unique markers in the global,
root and nested files. The root file also contained a line `@included.md`. The
referenced file held a separate marker. From the nested directory:

```sh
cx -C "$p/nested" debug prompt-input probe > prompt.json
```

The instruction text contained `LANEGLOBAL`, `LANEROOT`, the literal reference
and `LANEOVERRIDE`, in that order. The referenced file's marker and the nested
normal marker were absent. Moving the nested override out of discovery and
repeating the command exposed `LANENEST`.

**Project size budget.** The instruction guide gives a combined 32 KiB default.
The [advanced guide][advanced] describes a per-file limit. With
`-c project_doc_max_bytes=12`, the global marker survived, root text ended at
`LANEROOT\n@in`, and the nested override disappeared. This fixture shows a
shared project budget. The 0.168 [budget change][budget] confirms that only
project files are truncated by this setting. Global and thread instructions can
contribute to the combined-size warning.

A trusted project's top-level TOML `developer_instructions` also appeared
alongside global and root AGENTS text. With a different marker in the same user
config key, only the project value appeared. Moving the project config aside
restored the user value on the next `cx debug prompt-input probe`.

## 2. Skills

Codex scans `.agents/skills` from the working directory through its repository
ancestors, plus the user directory in the table. Each skill has a directory with
a `SKILL.md`. YAML `name` and `description` identify it. Codex can select it by
description, or the user can select it with `$name`. The body loads on use.
Optional `agents/openai.yaml` holds UI and invocation policy.
[Skill discovery and invocation][skills]

**Observed.** Project `laneskill` and personal `userskill` each had a `LANEDESC`
description and a `LANESKILLBODY` body. The section 1 command listed both names,
descriptions and paths. It omitted the body marker. The same layout under
project `.codex/skills` and `$CODEX_HOME/skills` also exposed distinct test
skills. A second `laneskill` in `.codex/skills` produced two entries of that
name with different descriptions in the same prompt.

Setting `policy.allow_implicit_invocation: false` in one skill's
`agents/openai.yaml` removed its description from the rendered catalog. Its
unchanged sibling control remained. Explicit invocation is documented. This run
measured discovery only.

## 3. Custom agents

One TOML file per role lives under `.codex/agents/` or the personal `agents/`
directory under the Codex home. Required fields are `name`, `description` and
`developer_instructions`. The parent supplies permissions, provider and MCP
access. [Custom agents][agents]

**Observed.** We wrote `lanerole.toml` in the project and `userrole.toml` in the
Codex home with distinct names, descriptions and instruction markers.
`cx debug prompt-input probe` listed both role descriptions in the spawn tool
schema. The project role body marker was absent. Child execution, resource
lookup and effective permissions still need a model turn.

## 4. Commands

The documented legacy form is a top-level Markdown file in `$CODEX_HOME/prompts`
called as `/prompts:<basename>`. Optional YAML fields are `description` and
`argument-hint`. Substitutions include `$1` through `$9`, `$ARGUMENTS` and named
uppercase parameters supplied as `KEY=value`. A doubled dollar sign is literal.
Restart the session after edits. The guide describes a personal, explicit-only
feature and recommends skills for new work. Project custom slash commands and
packaged slash aliases are **BLOCKED** pending a supported interface. Menu
display and expansion were not tested. [Custom prompts][cmd]

## 5. Hooks

**Documented.** Trusted project layers and the Codex home accept either
`hooks.json` or inline `[hooks]` in their `config.toml`. Matching definitions
can run from multiple sources. CLI users review new or changed non-managed hooks
with `/hooks`. [Hook configuration and event schemas][hooks]

| When          | Event names                                |
| ------------- | ------------------------------------------ |
| Session       | SessionStart, SessionEnd                   |
| Subagent      | SubagentStart, SubagentStop                |
| Tool          | PreToolUse, PermissionRequest, PostToolUse |
| Model request | PreModelRequest, PostModelRequest          |
| Compaction    | PreCompact, PostCompact                    |
| Turn          | UserPromptSubmit, Stop, Interrupt          |

A command handler reads one JSON object from stdin. Common keys include
`hook_event_name`, `session_id`, `cwd` and `transcript_path`. Each event defines
its extra fields and allowed results. For example, a SessionStart handler can
exit zero and emit the following JSON on stdout:

```json
{"hookSpecificOutput":{"hookEventName":"SessionStart","additionalContext":"A"}}
```

PreToolUse can return a permission decision. Exit 2 and stderr have blocking
semantics for specific events. Applying the same result shape to every event
would change behavior. The packaging guide names manual desktop installs for
lifecycle hooks. In a later 0.172.0 CLI trial, the native hook inventory listed
a compatibility-manifest plugin's SessionStart hook as untrusted. A portable
manifest installed successfully but yielded no listed plugin hook, even with an
explicit OpenAI hook path. Post-review delivery to a model remains unverified on
this release. [Packaging][pack]

## 6. MCP servers

**Observed configuration.** In the trusted project we declared
`[mcp_servers.projprobe]` with `command = "/usr/bin/false"`. The CLI wrote a
second entry to the disposable user's config and reported both entries:

```sh
cx mcp add userprobe --url https://example.invalid/mcp
# Added global MCP server 'userprobe'.
cx mcp list --json | jq -r '.[].name'
# projprobe
# userprobe
cx mcp remove userprobe
# Removed global MCP server 'userprobe'.
```

Use `command`, optional `args` and `env` for stdio, or `url` for streamable
HTTP. HTTP supports referencing an environment variable for a bearer token. Tool
discovery, authentication and successful RPC were outside this inventory trial.
[MCP configuration][mcp]

## 7. LSP servers

**BLOCKED.** The CLI manual and official plugin layout yielded no declaration
for registering a native language server or mapping extensions to languages. The
documented server component is MCP. There is no verified Codex output path or
invocation test for an upskill `lsps` entry. [Plugin structure][pack]

## 8. Plugins and marketplaces

**Observed.** A local marketplace named `lanemarket` contained one entry named
`lane`. Its `source` was an object with `source: local` and the relative
`path: ./plugins/lane`. The plugin's root `plugin.json` declared the Agent
Plugins 1.0 schema, name, version `0.1.0` and description. The fixture had one
`skills/packedlane/SKILL.md` with a unique description, `PACKED_DESC`.

```sh
cx plugin marketplace add "$trial/market"
cx plugin add lane@lanemarket --json
cx debug prompt-input probe > installed.json
cx plugin remove lane@lanemarket
cx plugin marketplace remove lanemarket
cx debug prompt-input probe > removed.json
```

Add returned `pluginId: lane@lanemarket`, version `0.1.0` and an install path
under `$CODEX_HOME/plugins/cache/`. The installed prompt contained the unique
description once. The final prompt omitted it and retained the native skills.
This covers local installation, discovery and removal. Hosted distribution and
resource execution remain open.

We also tested a plugin-only role. We rendered a prompt with `packrole.toml` in
the native project agent directory, moved that copy aside, then repeated
marketplace add and plugin add with identical TOML bytes at
`agents/packrole.toml` inside the package. The native control exposed
`PACKROLE_DESCRIPTION`. With only the plugin copy, that marker disappeared from
the spawn schema. The unrelated native role and packaged skill remained visible.
This rules out automatic discovery at that package path in this fixture.

**Documented.** Portable packages use root `plugin.json`, `skills/` and
`mcp.json` (with `mcpServers`). OpenAI settings live in `extensions.com.openai`.
Codex also accepts a compatibility manifest at `.codex-plugin/plugin.json`. See
section 5 for hooks. No plugin route was verified for rules, custom roles,
legacy prompts or LSP. [Packaging][pack]

## 9. Non-interactive runs and isolation

The following shell setup reproduces the isolation used in the trials. Run the
fixture commands from the new repository. Only the binary path is taken from the
installed CLI. Each Codex process receives an empty base environment.

```sh
bin=$(command -v codex)
trial=$(mktemp -d)
p="$trial/repo"
mkdir -p "$p/nested" "$trial/home" "$trial/cx"
git init -q "$p"
cd "$p"
p=$(pwd -P)
printf '[projects."%s"]\ntrust_level = "trusted"\n' "$p" \
  > "$trial/cx/config.toml"
cx() {
  env -i HOME="$trial/home" CODEX_HOME="$trial/cx" TMPDIR="$trial" \
    PATH=/usr/bin:/bin:/usr/sbin:/sbin "$bin" "$@"
}
cx --version
cx debug prompt-input probe
```

The CLI warned that it skipped helper PATH aliases under the temporary
directory. Prompt rendering and the inventory operations above succeeded.
`debug prompt-input` prints the assembled input and tool schemas without an
authenticated model turn. Search structured message text for fixture markers and
inspect the corresponding tool schema for role selection.

For a separately provisioned smoke profile, the batch command is
`codex -a never exec --sandbox read-only --ephemeral --json 'probe'`.
`codex exec --help` confirmed the batch flags. JSONL can show tool calls,
results and turn completion. A prompt dump shows initial exposure. A completed
turn with a marker available only in the selected resource tests actual use. We
ran no authenticated inference. [Non-interactive execution][exec]

[rel]: https://learn.chatgpt.com/docs/changelog
[rules]: https://learn.chatgpt.com/docs/agent-configuration/agents-md
[advanced]: https://learn.chatgpt.com/docs/config-file/config-advanced
[skills]: https://learn.chatgpt.com/docs/build-skills
[agents]: https://learn.chatgpt.com/docs/agent-configuration/subagents
[cmd]: https://learn.chatgpt.com/docs/custom-prompts
[hooks]: https://learn.chatgpt.com/docs/hooks
[mcp]: https://learn.chatgpt.com/docs/extend/mcp
[pack]: https://developers.openai.com/plugins/build/plugins
[exec]: https://learn.chatgpt.com/docs/non-interactive-mode
[budget]: https://github.com/openai/codex/pull/59445
