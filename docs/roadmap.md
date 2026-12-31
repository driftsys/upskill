# Upskill roadmap

Updated: **2026-12-31**. Status: **planned delivery scope**. The MVP and the
plugin distribution are released (0.9.0 to 0.12.0). The other stages are listed
in delivery order and are not implemented unless a stage says so. Release
numbers and dates of these stages will be assigned separately.

## Direction

Upskill manages agent customization from one source, with a client adapter
choosing native conventions/configuration or active plugin behavior for each
feature. Decisions prioritize **reliability and performance**, then
**maintainability as clients evolve**.

**Plugins come first.** upskill keeps one source of rules, skills, agents, hooks
and MCP servers, and `pack` releases it in the plugin formats that the clients
install by themselves. `add` and `update` stay for the content that no plugin
carries, such as a rule with a path scope and all content for OpenCode, and for
teams that commit the installed files. Investment in them is limited: they
receive fixes. A restore from the lockfile and a check mode for CI are added if
a user asks. Other new work goes to the author and release commands. Governance
(a policy file, a scanner, the approval of executables) is postponed. These are
the
[decisions of 2026-12-22](https://github.com/driftsys/upskill/blob/main/docs/technotes/ecosystem/synthesis.md#decisions-of-2026-12-22),
taken after the
[study of comparable tools](https://github.com/driftsys/upskill/blob/main/docs/technotes/ecosystem/README.md).

The Codex adapter also needs changes to `add` and `update` (AD-0049).

Claude Code and Copilot CLI are supported; OpenCode is experimental; Codex is
the next client. **`driftsys/metapowers` is the marketplace repository.**

Plugin packaging and runtime loading are separate decisions: a plugin can
distribute or update content that the client loads through native conventions.
Hooks are used where they provide required behavior, rather than for every
customization.

The organizing baseline is
[separate generated client representations](https://github.com/driftsys/upskill/blob/main/docs/adr/0041-separate-client-representations-as-design-baseline.md),
with explicitly qualified sharing exceptions. Resources follow the selected
representation, ownership follows references, and removal never silently loads a
default. This does not select exact installed paths or package defaults. Each
client receives a support level instead of passing release gates.

## Delivery order

| Stage | Content                                                                | State                                       | Tracking   |
| ----- | ---------------------------------------------------------------------- | ------------------------------------------- | ---------- |
| MVP   | Install, update, removal and notices for Claude Code and Copilot CLI.  | Released                                    | #283       |
| 1     | Stabilize the shipped features: review debt and old working documents. | Complete; K2 debt remains                   | #283, #291 |
| 2     | Plugin distribution: hooks, MCP and LSP servers, catalog, rules.       | Released; one smoke test and one fix remain | #291       |
| 3     | Refactor where the Codex adapter needs it.                             | Part of stage 4                             | #291       |
| 4     | Agent Plugins output and Codex adapter.                                | Next                                        | #291       |
| 5     | Extra capabilities: tools, permissions, hooks outside a plugin, MCP.   | Not started                                 | #291       |

The next work, in this order:

1. **A warning for dropped agent tools** (stage 2). The Copilot output of an
   agent keeps only the tools `bash`, `web-fetch` and `web-search`, and drops
   the others without a message.
2. **The hosted-marketplace smoke test of the rule hooks** (stage 2).
3. **The Agent Plugins output of `pack`, for Codex** (stage 4).
4. **A trial of the same output on Copilot CLI** (stage 4).
5. **The rest of the Codex adapter** (stage 4).

In parallel, a first team outside this project must be found to try the plugins.
The
[synthesis of the studies](https://github.com/driftsys/upskill/blob/main/docs/technotes/ecosystem/synthesis.md#findings-of-the-demand-study)
names this as the most useful next evidence. No K0 or K1 issue is open. A K2
debt issue is fixed when other work touches the same code.

## MVP — Released

Tracking: [MVP epic #283](https://github.com/driftsys/upskill/issues/283).

The
[re-steer decision](https://github.com/driftsys/upskill/blob/main/docs/adr/0042-resteer-customization-delivery.md)
of 2026-11-11 replaced the earlier gate sequence. The
[re-steer design](https://github.com/driftsys/upskill/blob/main/docs/archive/specs/2026-11-11-customization-resteer-design.md)
holds the full requirements. Its steps 0 to 8 were released in 0.9.0 on
2026-11-16:

| Step | Content                                                                            |
| ---- | ---------------------------------------------------------------------------------- |
| 0    | Park unused code (section 7). Record this re-steer as one decision record.         |
| 1    | Fix [#465](https://github.com/driftsys/upskill/issues/465). Run trial T1.          |
| 2    | Ownership record, schema 2, adoption step; `remove` by recorded files (section 1). |
| 3    | `update` with modified and unowned file protection (section 1).                    |
| 4    | Repeatable operations with pending records and interruption tests (section 2).     |
| 5    | Scope reporting, both-scope `list` and `doctor`, global output paths (section 3).  |
| 6    | Recorded commits and `update --check` (section 4).                                 |
| 7    | Smoke test and support levels for Claude Code and Copilot CLI (section 6).         |
| 8    | Notice mode; Claude Code plugin; Copilot CLI plugin (section 4).                   |

Section numbers refer to the re-steer design.

After 0.9.0:

- 0.9.1 added `upskill pack`, which builds a bundle as a Claude Code or Copilot
  CLI plugin
  ([ADR-0044](https://github.com/driftsys/upskill/blob/main/docs/adr/0044-plugin-output-of-a-bundle.md)).
  Plugin output was experimental until the smoke test of stage 2 passed on
  2026-11-28; 0.9.8 documents it as no longer experimental.
- 0.9.1 and 0.9.2 fixed the OpenCode plugin check and OpenCode global installs.
  OpenCode stays experimental: no smoke run has passed.
- 0.9.3 (2026-11-23) fixed `doctor`, the discovery of unreadable directories and
  the notice lock. It also records the excludes of `add` in the lockfile, which
  is now written as `schema: 3`
  ([ADR-0045](https://github.com/driftsys/upskill/blob/main/docs/adr/0045-record-add-excludes-in-lockfile.md)).

## Stage 1 — Stabilize the shipped features

Fix or close the review debt that the MVP and `pack` left open. This work ran in
parallel with stage 2. A debt item that touches the code of a stage 2 change was
fixed in that change or before it.

The planned work of this stage was completed on 2026-12-07. The K2 debt that is
still open does not block another stage.

- Fix the K1 debt (#570, #613). Done.
- Triage the K2 debt filed against #283: fix the items that change behavior,
  close or merge the others. Done (#624).
- Triage the working documents in `docs/wip/` (#536). Done on 2026-11-23: only
  the hook item kind design stayed there, and the
  [archive](https://github.com/driftsys/upskill/blob/main/docs/archive/README.md#triage-of-2026-11-23)
  lists the other documents with three open points.
- Delete the unused Python gate harness (#540). Done.

## Stage 2 — Finish plugin distribution

Released in 0.9.4 to 0.9.8. Every item of the plugin MVP below is implemented;
the end of this section lists the remaining work. The hosted-marketplace smoke
test passed on 2026-11-28 with upskill 0.9.7 (#637), and 0.9.8 documents plugin
output as no longer experimental.

This stage is the plugin MVP and ran in parallel with stage 1. A plugin cannot
hold an always-loaded rule file, so a bundle needs hooks and commands to be
complete as a plugin. This stage started with one design session. Its decision
record,
[ADR-0046](https://github.com/driftsys/upskill/blob/main/docs/adr/0046-plugin-mvp-components.md),
covers all items below and amends
[ADR-0044](https://github.com/driftsys/upskill/blob/main/docs/adr/0044-plugin-output-of-a-bundle.md),
which limited the plugin content to skills, resources and agents, and whose
`init` command listed the MCP servers of the bundle without installing them. MCP
servers in `pack` are implemented in #633, command items and the user-only init
skill in #632, LSP servers in `pack` in #634, and hook items in #631. Several
bundles, `--all` and the marketplace files in `pack` are implemented in #635.

- **Hook item kind (`HOOK.md`).** One file in an item directory holds all hook
  events of that directory, one `## <event>` section for each event. An event
  either adds text to the model's context or runs a script. The target is `pack`
  output. Implemented in #631: `pack` writes context hooks as static JSON files
  and copies command hook scripts; `add` and `update` skip hook items.
- **Command item kind (`COMMAND.md`).** A command that the user calls in the
  client. Implemented in #632: `pack` renders it in both clients as a user-only
  skill at `skills/<name>/SKILL.md`; `add` and `update` skip it with a count.
  Removed again by
  [AD-0051](https://github.com/driftsys/upskill/blob/main/docs/adr/0051-commands-are-skills.md):
  a command is written as a skill.
- **Init command.** The `init` command of a packed plugin copies into the git
  repository the content that a plugin cannot load, today the rules of the
  bundle, with `upskill add --kind rule --project`. `pack` already writes it
  (ADR-0044). Implemented in #632 as the user-only skill `skills/init/SKILL.md`.
  In the plugin MVP, `init` copies only rules (ADR-0046), and the smoke test
  qualified it (checks C12 and P12 passed). `init` never writes `AGENTS.md`: the
  user owns it, and upskill only creates a `CLAUDE.md` that holds `@AGENTS.md`
  when no `CLAUDE.md` exists.
- **MCP servers in the plugin.** `pack` writes the MCP servers that a bundle
  declares into the plugin, so the client installs and removes them with the
  plugin. Implemented in #633: `pack` writes them to `.mcp.json` at the plugin
  root, and `init` no longer lists them.
- **LSP servers in the plugin.** `pack` writes the LSP servers that a bundle
  declares into the plugin. Both clients load LSP servers from a plugin
  (`.lsp.json` in Claude Code, `lsp.json` in Copilot CLI). Implemented in #634
  for `pack`, using the bundle key `lsps`. `add` and `update` do not configure
  LSP servers or record them in the lockfile. They report their count in the
  same stderr skip line as hook items, unless `--quiet` or a kind restriction
  applies.
- **Catalog generation.** Write the marketplace manifests
  (`.claude-plugin/marketplace.json`, `.github/plugin/marketplace.json`) from
  the bundles of a registry, so they match the packed plugins. Implemented in
  #635 with `pack --catalog`.
- **Hosted-marketplace smoke test** in both clients, with hooks, commands, MCP
  servers, LSP servers, the `init` command and a generated catalog. Passed in
  Claude Code 2.1.308 and Copilot CLI 1.0.116 (#637,
  [technote T5](https://github.com/driftsys/upskill/blob/main/docs/technotes/t5-hosted-marketplace-smoke.md)).
  Plugin output is no longer experimental since 0.9.8. The packed plugins are
  committed in `driftsys/metapowers` (#636).

The plugin MVP holds the component types that both Claude Code and Copilot CLI
load from a plugin. Component types that only one client loads (Claude Code
workflows, output styles, themes, monitors, `bin/`) are later work for that
client.

Entry file names are singular (`RULE.md`, `HOOK.md`). The keys of a bundle file
are plural (`items.rules`, `items.hooks`).

ADR-0046 also decides these points:

- `pack` writes the text of a context hook as a static file and merges the hooks
  of one event in the order of the bundle closure.
- The `init` command copies only rules. No hook delivers rule text.
- The packed plugins are committed in `driftsys/metapowers`, and its CI checks
  them against a new `pack` run.
- `pack` keeps the Copilot CLI `plugin.json` at the plugin root.
- Rules inside a Copilot CLI plugin do not reach the model (trial of 2026-11-24
  on Copilot CLI 1.0.112), so Copilot CLI rules need `init`.

The evidence is in
[technote T4](https://github.com/driftsys/upskill/blob/main/docs/technotes/t4-copilot-plugin-component-trials.md).

[ADR-0050](https://github.com/driftsys/upskill/blob/main/docs/adr/0050-plugin-rules-through-hooks.md),
accepted on 2026-12-23, changes the plugin output of this stage. The text above
describes the behaviour before
[#765](https://github.com/driftsys/upskill/issues/765).

Implemented in #765 for Claude Code and Copilot CLI:

- `pack` renders each rule without a path scope as a hook at the start of a
  session and at the start of a subagent, so the plugin delivers the rule text
  itself.
- `pack` no longer writes the `init` command or the update-notice hook, and has
  no `--source` option. Rules with a path scope stay with `upskill add`.
- `pack` writes the skill `<bundle>-plugins`, which lists the third-party
  plugins that the bundle declares for the client.

Remaining work of this stage:

- **A warning for dropped agent tools.** `map_tool` in the Copilot output has no
  name for `read`, `write`, `edit`, `grep` and `glob`, so these tools are
  dropped without a message. When all tools of an agent are dropped, the output
  has no `tools` key. Whether Copilot CLI then gives the agent every tool was
  not determined; the
  [audit of upskill](https://github.com/driftsys/upskill/blob/main/docs/technotes/ecosystem/upskill.md)
  has the details.
- **The hosted-marketplace smoke test of the rule hooks.** Plugin rules are
  experimental until it passes in each client (AD-0050, Decision 15).

## Stage 3 — Refactor where the Codex adapter needs it

This is not a separate stage before stage 4. The refactoring is done inside the
stage 4 changes, only where a fourth client would otherwise duplicate code.

- Replace duplicated generation, configuration and lifecycle logic with shared
  code where the client contracts actually match.
- Remove dead code and obsolete adapter paths that these changes make unused.
- Update tests and documentation to describe the resulting architecture.

Each change keeps the behavior of the supported clients, verified by their
regression tests.

## Stage 4 — Agent Plugins output and Codex adapter

Add Codex as a client for rules, skills and agents, then hooks. A command is a
skill
([AD-0051](https://github.com/driftsys/upskill/blob/main/docs/adr/0051-commands-are-skills.md)).
Codex starts as experimental and becomes supported when its smoke run passes.

[Agent Plugins](https://github.com/driftsys/upskill/blob/main/docs/technotes/ecosystem/standards.md)
is a plugin format that Codex, Copilot and Cursor read. Claude Code does not
read it and keeps its own output.

1. **Agent Plugins output of `pack`, for Codex.** The Codex output uses the
   Agent Plugins 1.0 root manifest
   ([AD-0049](https://github.com/driftsys/upskill/blob/main/docs/adr/0049-codex-project-rules-reader.md),
   Decision 7) and the rule hooks of
   [AD-0050](https://github.com/driftsys/upskill/blob/main/docs/adr/0050-plugin-rules-through-hooks.md).
2. **Trial on Copilot CLI.** The same output replaces the present Copilot CLI
   output if skills, agents, hooks, MCP servers and LSP servers still work
   there. Agents, LSP servers and hooks are the main risks: the format does not
   define agents or LSP servers, and it defines portable hooks only since
   version 1.1, which Codex 0.179.0 refuses. The two clients may therefore need
   a different hook file in one layout.
   [AD-0046](https://github.com/driftsys/upskill/blob/main/docs/adr/0046-plugin-mvp-components.md)
   rejected the format for Copilot CLI because it loads no rules. Rules now
   arrive through hooks, so a passed trial leads to an amendment of that record.
   If the trial fails, the present Copilot CLI output stays.
3. **Project rules for Codex.** `add` writes the committed index file, and the
   setup plugin holds its reader (AD-0049, amended by AD-0050).
4. **Agent files for Codex.** Agents are outside the Agent Plugins format.

## Stage 5 — Extra capabilities

Extend the client adapters with these managed capabilities. The scope of this
stage is reviewed before it starts, because the clients now manage more of these
capabilities for plugins, and `add` and `update` receive limited investment:

| Capability     | Scope                                                                                                      |
| -------------- | ---------------------------------------------------------------------------------------------------------- |
| Tools          | Map tool identifiers and capabilities; expose unsupported mappings                                         |
| Permissions    | Translate native approval and execution controls without silently broadening access                        |
| Hooks          | Install hooks outside a plugin; translate payloads and results between clients                             |
| MCP management | Manage server configuration outside a plugin, transport/authentication references, discovery and lifecycle |

Record a support level for each capability on each client. Test combined
configurations as well as individual features. This stage adds first-class
management; it does not remove MCP functionality already shipped.

## Later expansion

- **Cursor and Gemini CLI:** include their requirements in the model now;
  schedule adapter implementation after the Claude Code, Copilot, Codex and
  OpenCode adapters.
- **Subagents:** retain in the customization inventory; management expansion is
  not yet assigned to a release.
- **VS Code:** qualify profiles for the actual Copilot, Claude, Codex or Local
  runtime. Reuse client integrations where supported; add editor-specific
  integration only where needed. Selecting a model does not select its vendor's
  agent runtime.
- **Remote and cloud surfaces:** establish configuration discovery, executable
  deployment and trust separately before claiming support.

## References

- [Client support commitment](https://github.com/driftsys/upskill/blob/main/docs/adr/0013-agent-customization-targets.md)
- [Six-client capability evidence and plugin examples](https://github.com/driftsys/upskill/blob/main/docs/technotes/customization-adapter-evidence.md)
- [Original customization research](https://github.com/driftsys/upskill/blob/main/docs/technotes/agent-customization/README.md)
