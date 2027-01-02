# Codex output of `pack` — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use
> superpowers:subagent-driven-development (recommended) or
> superpowers:executing-plans to implement this plan task-by-task. Steps use
> checkbox (`- [ ]`) syntax for tracking.

**Goal:** `upskill pack <bundle> --codex` writes `<bundle>-codex/`, a plugin
that Codex CLI 0.179.0 installs, and names each part that it leaves out.

**Architecture:** The generator gets `Client::Codex`, which is not in
`Client::ALL`, so only `pack` can produce it. `PackClient::Codex` selects the
manifest, hook, MCP and catalog forms inside `src/pack.rs`, `src/pack/` and
`src/catalog.rs`. The hook file reuses the structures of the Claude Code output.

**Tech Stack:** Rust 2024, `serde_json`, `serde_yaml_ng`, `assert_cmd`.

**Spec:** [the design](../specs/2027-01-02-pack-codex-design.md)

## Global Constraints

- The Claude Code and Copilot CLI output bytes do not change. This includes
  `src/pack/rule.sh`, which both outputs hold: do not edit it. The existing
  tests in `tests/cli_pack.rs` and `tests/pack_rule_script.rs` stay unchanged.
- Without a client flag, `pack` writes Claude Code and Copilot CLI only.
- `codex` is not accepted as a client by `add`, `update`, a config file or
  `Client::from_str`, and `Client::ALL` keeps its three values.
- MSRV 1.85: no let-chains. Zero compiler and clippy warnings. No new
  dependency.
- Only `main.rs` writes to stdout and stderr.
- Integration tests use `common::upskill_cmd(&home)`.
- Comments, messages and commits are in plain, literal English.

## Decisions made in this plan

1. **Generator.** `From<Client> for LegacyClient` maps `Codex` to `Claude`. The
   planner then gives `.claude/skills/<name>/...`, and `plugin_relative_path`
   removes the first component, as for the Claude Code output. The Claude layout
   also puts rule resources in `<name>/`, which the rule note needs.
2. **Selection.** `SelectedClient` gets no Codex value.
   `ClientSelection::codex_plugin()` is a separate constructor for `pack`.
3. **Extension key.** The manifest has
   `"extensions": {"com.openai": {"hooks": "./hooks/hooks.json"}}`, the form of
   the trial of 2026-12-21.
4. **Plugin name.** The manifest schema allows 1 to 64 characters of `a-z`,
   `0-9`, `.` and `-`, with a letter or digit at each end and without `--` or
   `..`. `pack` accepts more in a bundle name, so the Codex output refuses a
   name outside this rule. The error stops the whole run, also with `--all` or
   with another client flag.
5. **Scoped rules.** The warning for Codex has no advice to use `upskill add`,
   because `add` has no Codex client.
6. **Matcher defaults.** `^(startup|clear|compact)$` applies to the rule hooks
   and to a `session-start` context hook without a matcher, as in Claude Code.
7. **MCP warnings.** Checks with Codex 0.179.0 on 2027-01-02, without a model
   call, show more losses than the absolute path of the design. Codex lists no
   `sse` server, and no server whose command holds `/` or `\` and does not start
   with `./`. In `args` and `env` it replaces `${PLUGIN_ROOT}` and
   `${PLUGIN_DATA}`, and no other `${...}`; the command, `url` and headers keep
   the text. It lists no `Authorization` header, also not one with a literal
   value. `pack` therefore gives three warnings: servers that Codex ignores,
   servers with a variable that Codex does not replace, and servers with an
   `Authorization` header. The servers stay in `mcp.json`, so that a later Codex
   release needs no new pack.
8. **Event names.** In the same checks Codex listed all ten events of the Claude
   Code form, and reduced a `SessionEnd` timeout of 10 seconds to 3. No hook
   ran.
9. **A matcher map without `codex`** gives no Codex hook and no warning, as the
   design says. The documentation states it.
10. **Reserved names in `env`.** The MCP schema forbids `PLUGIN_ROOT` and
    `PLUGIN_DATA` in the `env` of a server, and Codex 0.179.0 drops such a
    server without a message. `pack` stops with an error for the whole run when
    Codex is a selected client, because the file would not match the schema that
    it declares. Other ignored servers keep the warning of point 7, because the
    schema allows them.

The maintainer delegated the design decisions to a review by Fable on
2027-01-02. It confirmed the points above and decided the scope of the name
error (point 4), points 9 and 10, and that ignored servers stay in `mcp.json`.

## Review Focus

1. A bundle name such as `My_Bundle`: an error that states the name rule, and no
   written file (Task 2).
2. A user-only skill whose own `agents/openai.yaml` has the policy: the file is
   kept byte for byte. Without the policy, or with invalid YAML: an error that
   names the file (Task 2).
3. An item whose `audience` excludes Codex: not in the output, and an agent of
   this kind is not in the warning (Tasks 1 and 2).
4. A bundle that holds only agents, with `--codex`: nothing to pack, exit code
   2; with `--all` and `--catalog`, its earlier catalog entry is removed (Task
   2).
5. A project that holds `.claude/rules/<name>.md`: the Codex rule hook still
   prints the rule (Task 1).

---

### Task 1: The Codex plugin directory with skills, rules and hooks

**Files:**

- Create: `src/generate/codex.rs`, `tests/cli_pack_codex.rs`
- Modify: `src/generate/mod.rs`, `src/generate/directives.rs`, `src/select.rs`,
  `src/legacy/layout.rs`, `src/pipeline/install.rs`,
  `src/pipeline/bundle_plan.rs`, `src/model/hook.rs`, `src/parse/hook.rs`,
  `src/pack.rs`, `src/pack/hooks.rs`, `src/pack/rules.rs`, `src/catalog.rs`,
  `src/cli.rs`, `src/main.rs`

**Interfaces:**

- Produces:
  - `generate::Client::Codex`, `name()` = `"codex"`; not in `ALL`; `from_str`
    still refuses `codex`.
  - `generate::codex::{skill_frontmatter, rule_frontmatter, agent_frontmatter}`
    with the signatures of `generate::claude`. A skill has no passthrough block.
    A rule has `name`, `description` and `paths` (a sequence, only with a
    nonempty `scope.paths`). An agent has `name` and `description`; `pack` needs
    only to know that the agent targets Codex.
  - `ClientSelection::codex_plugin() -> Self` and
    `ClientSelection::generation_clients(&self) -> Vec<Client>`: the targeted
    clients of `Client::ALL` in that order, then `Codex` when selected. The
    three loops over `ALL_CLIENTS` in `plan_item_dirs` use it.
  - `ClientMatcher.codex: Option<String>`.
  - `pack::PackClient::Codex`; `PackArgs.codex: bool`.
  - `marketplace_path(PackClient::Codex)` = `.agents/plugins/marketplace.json`.
- In this task, the Codex output has no agent, MCP, LSP or `<bundle>-plugins`
  file. Task 2 adds MCP servers and the warnings.

- [ ] **Step 1: Write the failing unit tests**

  - `src/generate/mod.rs`, `codex_is_a_generator_client_only_for_pack`:
    `!Client::ALL.contains(&Client::Codex)`,
    `"codex".parse::<Client>().is_err()`.
  - `src/generate/directives.rs`, `codex_keeps_its_blocks`: a body with a
    `@client:codex` block, a `@client:claude` block and a `@client:!codex` block
    keeps only the first for `Client::Codex`.
  - `src/select.rs`, `only_the_codex_plugin_selection_targets_codex`:
    `codex_plugin().generation_clients() == [Client::Codex]`, and
    `all().generation_clients() == Client::ALL`.
  - `src/model/hook.rs`: change `matcher_map_refuses_an_unknown_client_key` to
    the key `cursor` and the text
    ``unknown matcher client `cursor`; expected `claude`, `copilot` or `codex` ``.
    Add `matcher_map_accepts_codex` for `{ codex: Bash }`.
  - `src/parse/hook.rs`: a map with only `codex` gives no problem. The message
    for an empty map becomes
    ``event `<key>` has a `matcher` map with none of `claude`, `copilot` and `codex` ``.

- [ ] **Step 2: Write the failing CLI tests in `tests/cli_pack_codex.rs`**

  The fixture copies `tests/fixtures/pack/registry` with file modes, as
  `Fixture::new` in `tests/cli_pack.rs` does, and runs
  `pack <args> --out <out>`.

  - `codex_is_written_only_with_its_flag`: the directories in `<out>` are

    | Flags                        | Directories                                 |
    | ---------------------------- | ------------------------------------------- |
    | none                         | `demo-claude`, `demo-copilot`               |
    | `--codex`                    | `demo-codex`                                |
    | `--claude --codex`           | `demo-claude`, `demo-codex`                 |
    | `--claude --copilot --codex` | `demo-claude`, `demo-codex`, `demo-copilot` |

  - `the_manifest_names_the_hook_file_only_when_there_is_one`: for `demo`,
    `plugin.json` equals

    ```json
    {
      "$schema": "https://agent-plugins.org/schemas/1.0.0/plugin.schema.json",
      "name": "demo",
      "description": "Demo bundle",
      "version": "1.2.0",
      "license": "MIT",
      "extensions": { "com.openai": { "hooks": "./hooks/hooks.json" } }
    }
    ```

    For `norules` it has no `extensions` key and no `hooks` directory exists.
  - `each_rule_has_one_command_for_each_event`: in `hooks/hooks.json` of `demo`,
    `SessionStart` is one group with the matcher `^(startup|clear|compact)$`,
    and `SubagentStart` is one group without a matcher. Each holds the handlers
    of `naming` and then `style`:

    ```json
    {
      "type": "command",
      "command": "sh \"${PLUGIN_ROOT}/hooks/rule.sh\" codex session-start naming f55e17a6c52d5901",
      "additionalContextLimit": 5000
    }
    ```

    `rules/naming.session-start.json` holds `hookSpecificOutput` with
    `hookEventName` = `SessionStart` and the rule text. `hooks/rule.sh` is equal
    to `src/pack/rule.sh`.
  - `the_rule_command_prints_the_rule_also_when_the_project_holds_it` (Unix):
    run the command with `PLUGIN_ROOT` set, as `run_rule_command` in
    `tests/cli_pack.rs` does, in a directory that holds
    `.claude/rules/naming.md` and with the same file in `HOME`. The first run
    prints the JSON. A second run with the same session prints nothing.
  - `hook_items_use_the_codex_matcher_and_the_plugin_root`: a hook item with
    `session-start` text, and `post-tool` with
    `matcher: { claude: Edit, codex: Bash }`, `run: check.sh`, `timeout: 10`.
    The context group has the matcher `^(startup|clear|compact)$` and one
    handler with the command
    `cat "${PLUGIN_ROOT}/hooks/context/session-start.json"` and
    `additionalContextLimit` 5000. The `PostToolUse` group has the matcher
    `Bash` and the command
    `UPSKILL_CLIENT=codex "${PLUGIN_ROOT}/hooks/<name>/check.sh"`, `timeout` 10
    and no `additionalContextLimit`. `hooks/<name>/check.sh` exists.
  - `a_matcher_map_without_codex_skips_the_hook`: `hookdemo` has no
    `PostToolUse` and no `hooks/edit-checks` directory. A string matcher is
    written unchanged.
  - `client_blocks_and_audience_select_codex`: a skill keeps its `@client:codex`
    block and loses its `@client:claude` block. A skill with
    `audience: [claude]` is absent, and one with `audience: [codex]` is present.

- [ ] **Step 3: Run the tests and see them fail**

  Run: `cargo test --test cli_pack_codex`. Expected: every test fails because
  `--codex` is an unexpected argument.

- [ ] **Step 4: Implement**

  Values that the tests do not give:

  - `--codex` help:
    `Write the Codex plugin directory (experimental). Only this flag selects it.`
    The help of `pack` says that without a client flag it writes the Claude Code
    and Copilot CLI directories.
  - Client name in messages: `Codex`. Client order: Claude Code, Copilot CLI,
    Codex, also in `Catalog::open`.
  - `has_path_scope` for Codex reads `paths`. `context_bytes` for Codex is the
    form of Claude Code.
  - The hook command structure gets an optional `additionalContextLimit` after
    `timeout`, omitted for Claude Code.

- [ ] **Step 5: Run the checks**

  Run: `just fmt`, `just verify`, `just sanity`, `just msrv-check`. Expected:
  all pass, and `git diff` shows no change in `tests/cli_pack.rs`,
  `tests/fixtures/pack/expected` or `src/pack/rule.sh`.

- [ ] **Step 6: Commit** —
      `feat(pack): write a Codex plugin with skills, rules and hooks`

### Task 2: User-only skills, MCP servers, left-out parts, names and the catalog

**Files:**

- Modify: `src/pack.rs`, `src/main.rs`; `src/catalog.rs` only if a test needs it
- Test: `tests/cli_pack_codex.rs`

**Interfaces:**

- Consumes: `PackClient::Codex` and the fixture of Task 1.
- Produces: five fields of `PluginDir`, filled for Codex and empty for the other
  clients, each sorted by name: `agents: Vec<String>`,
  `lsp_servers: Vec<String>`, `ignored_mcp_servers: Vec<String>`,
  `mcp_servers_with_variables: Vec<String>`,
  `mcp_servers_with_authorization: Vec<String>`.

- [ ] **Step 1: Write the failing tests**

  - `a_user_only_skill_gets_the_codex_policy`: for a skill with
    `disable-model-invocation: true`, `skills/<name>/agents/openai.yaml` holds
    exactly `policy:\n  allow_implicit_invocation: false\n`. A skill without the
    field, or with `false`, gets no such file. `SKILL.md` keeps the field.
  - `an_author_policy_file_is_kept_or_refused`: with the author file
    `interface:\n  display_name: X\npolicy:\n  allow_implicit_invocation: false\n`
    the bytes are kept. With only `interface`, with the value `true`, and with
    invalid YAML, `pack` exits with code 1, writes nothing, and stderr contains
    the skill name, `agents/openai.yaml` and
    `policy.allow_implicit_invocation: false`. The file of a skill that is not
    user-only is copied without a check.
  - `mcp_json_uses_the_portable_types`: a bundle with a local server (`node`,
    args, env), an `http` server with a header and an `sse` server gives

    ```json
    {
      "$schema": "https://agent-plugins.org/schemas/1.0.0/mcp.schema.json",
      "mcpServers": {
        "hosted": { "type": "streamable-http", "url": "https://example.com/mcp", "headers": { "Authorization": "Bearer ${TOKEN}" } },
        "local": { "type": "stdio", "command": "node", "args": ["server.js"], "env": { "MODE": "fast" } },
        "old": { "type": "sse", "url": "https://example.com/sse" }
      }
    }
    ```

    in `mcp.json`, and no `.mcp.json`. Without servers, `mcp.json` is absent.
  - `left_out_parts_are_named_also_with_quiet`: `--codex --quiet` gives exactly
    these stderr lines, in this order, for a bundle with one of each part:

    ```text
    warning: bundle `b` for Codex: 1 rule with a path scope is not in the plugin (scoped)
    warning: bundle `b` for Codex: 1 agent is not in the plugin (helper)
    warning: bundle `b` for Codex: 1 LSP server is not in the plugin (ra)
    warning: bundle `b` for Codex: 1 MCP server is in the plugin, but Codex ignores it (abs): use a command on PATH or a path that starts with `./`, and not the transport `sse`
    warning: bundle `b` for Codex: 1 MCP server holds a `${...}` variable that Codex does not replace (hosted)
    warning: bundle `b` for Codex: 1 MCP server holds an `Authorization` header that Codex does not list (hosted)
    ```

    With two of each, the names are joined with `, `, and the texts are
    `2 rules with a path scope are`, `2 agents are`, `2 LSP servers are`,
    `2 MCP servers are in the plugin, but Codex ignores them` and
    `2 MCP servers hold` for the last two. The header name is matched without
    case, and a literal value also gives the warning. The servers stay in
    `mcp.json`. An agent with `audience: [claude]` is not named.
    `--claude --copilot` gives no warning about agents, LSP servers or MCP
    servers.
  - `codex_ignores_sse_and_most_command_paths` (unit test in `src/pack.rs`):
    ignored are the transport `sse` and the commands `/usr/bin/x`, `C:\x.exe`,
    `bin/x`, `~/x` and `${PLUGIN_ROOT}/x`; not ignored are `node`, `./x` and the
    transport `http`.
  - `codex_replaces_only_the_plugin_variables` (unit test in `src/pack.rs`): a
    variable is found in `Bearer ${TOKEN}`, `${A:-b}` and `${PLUGIN_ROOT}/${X}`,
    and not in `${PLUGIN_ROOT}/d`, `${PLUGIN_DATA}`, `$TOKEN` or `x`. The check
    reads the command, `args`, `env` values, `url` and header values.
  - `codex_refuses_a_bundle_name_outside_the_manifest_rule`: `My_Bundle`,
    `a--b`, `a.` and a name of 65 characters give exit code 1 and no output with
    `--codex`, and success with `--claude`. Stderr contains the name and
    `a Codex plugin name must have 1 to 64 lowercase ASCII letters, digits, '.' and '-', start and end with a letter or digit, and not contain '--' or '..'`.
    With `--claude --codex`, and with `--all --codex` and `--catalog` in a
    registry that holds one such bundle, the exit code is also 1, and no
    directory and no marketplace file is written.
  - `a_bundle_with_only_agents_has_nothing_to_pack_for_codex`: exit code 2 and
    no output for `--codex`.
  - `third_party_plugins_give_no_skill_for_codex`: `demo-codex` has no
    `skills/demo-plugins`.
  - `the_codex_catalog_is_merged`: with `--catalog`, `--codex` writes only
    `.agents/plugins/marketplace.json`, with the entry source
    `./plugins/demo-codex`. A second run keeps a top-level `interface` field and
    an entry with an object `source`. `--all --force` removes the earlier entry
    of a bundle that now holds only agents and prints the removal.

- [ ] **Step 2: Run the tests and see them fail**

  Run: `cargo test --test cli_pack_codex`. Expected: the new tests fail, except
  those that only pin behavior of Task 1 (third-party plugins, catalog).

- [ ] **Step 3: Implement** in `src/pack.rs` and the warning block of
      `run_pack`.

  Read `disable-model-invocation` from the frontmatter of the generated
  `SKILL.md`. Check the plugin name in `build`, before any file is planned. The
  conflict check of two MCP declarations stays common to all clients.

- [ ] **Step 4: Run the checks** of Task 1, Step 5. Expected: the same result.

- [ ] **Step 5: Commit** —
      `feat(pack): write Codex MCP servers and name the parts left out`

### Task 3: Free check with Codex 0.179.0, and documentation

**Files:**

- Modify: `docs/specification/specification.md` §2.8 and its command table,
  `docs/book/commands.md` (the same text), `docs/book/recipes.md`,
  `docs/book/support-levels.md`, `docs/topics/0001-content-format.md` §3.10,
  `docs/adr/0049-codex-project-rules-reader.md`,
  `docs/adr/0050-plugin-rules-through-hooks.md`, `docs/roadmap.md`,
  `docs/wip/README.md`, `skills/managing-content/SKILL.md`, `AGENTS.md`

- [ ] **Step 1: Install the built output in a disposable profile**

  Pack a scratch bundle that holds a user-only skill, two rules (one with a
  resource), a context hook, a command hook for each portable event, and one MCP
  server of each type, with `--catalog`. With a temporary `HOME` and
  `CODEX_HOME`, run `codex plugin marketplace add`, `codex plugin add`,
  `codex mcp list`, `codex debug prompt-input` and `hooks/list` of
  `codex app-server`. No model call. Expected: every hook is listed as untrusted
  with its `additionalContextLimit`, the user-only skill is absent from the
  prompt, the `stdio` server on PATH and the `streamable-http` server are
  listed, and the `sse` server is absent.

- [ ] **Step 2: Answer the open free checks of the design**: a header and an
      `env` value with a variable that is set, and a stdio server with
      arguments.

- [ ] **Step 3: Fix a difference between the output and Codex** with a failing
      test first, in the task that owns the code.

- [ ] **Step 4: Update the documentation.** State that the Codex output is
      experimental and that the paid trial is open; that the rules are absent
      until the user trusts the hooks; that an update probably needs a new
      trust; that `codex exec` prints no message about it; and what is left out.
      State also that a matcher map without `codex` gives no Codex hook, that no
      hook event has run in a trial, that Codex reduces a `session-end` timeout
      to 3 seconds, and that it is not known whether Codex sends an
      `Authorization` header that it does not list. Record the facts of the
      probe and of Steps 1 and 2 in AD-0049 and AD-0050.

- [ ] **Step 5: Run** `just fmt`, `just verify`, `just sanity`,
      `just msrv-check` and `just book`. Expected: all pass.

- [ ] **Step 6: Commit** — `docs: describe the Codex output of pack`

Not in this plan: the paid trial (it needs the maintainer's agreement), and the
move of the design and this plan to `docs/archive/`, which `sdd-gardening` does
before the pull request.
