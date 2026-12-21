# Draft design for the Codex adapter

Start Codex as **experimental**. Implement unconditional project rules first.
One reviewed reader plugin loads the current repository's generated rule file at
session start. On CLI 0.172.0 the trial also discovered native skills and custom
agents. A local plugin carrying a skill is the smallest verified starting point
for `pack`. [Client research][research], [rule trials][trial]

## Generated output

| Kind    | Proposed first route                     | Condition                           |
| ------- | ---------------------------------------- | ----------------------------------- |
| Rule    | Trusted Codex plugin and static index    | Verify project lifecycle            |
| Skill   | Native skill directory or a packed skill | One exposure per name               |
| Agent   | Native TOML role                         | Preserve inherited restrictions     |
| Command | Explicit-only packed skill               | Verify invocation and arguments     |
| Hook    | Plugin hook                              | Verify CLI trust and event result   |
| MCP     | Native TOML or portable plugin MCP       | Verify transport per route          |
| LSP     | No output                                | Native registration remains BLOCKED |

**Rules.** Leave team `AGENTS.md` under its existing owner. Codex reads nested
files according to the launch directory. Other clients also consume team
instructions. Appending a Codex-only body would expose it to those readers. An
`@` reference did not include a generated rule in the trial. An override file
can hide the team's normal file entirely.

The October decision selected a Codex-specific package for always-on rules: one
trusted SessionStart hook reads a static rule index. The first trial bound the
package to one project root. The fresh-clone trial moved the index into each
project. Test personal rules and overlaps separately. The project TOML
`developer_instructions` key masks the user's value and raises the rule to
developer priority. Exclude that route. Preserve path scope by rejecting
unsupported globs. [October decision][october]

In the 0.172.0 adapter experiment, the CLI discovered the hook with
`.codex-plugin/plugin.json` and reported it as untrusted. A portable root
manifest worked for skills but yielded no hook in the same inventory.
Installation and removal, replacing a package with a new version and direct
execution of the discovered command passed in a disposable profile. After human
review, two loopback capture runs on 0.172.0 found one copy of each rule on
startup, two on resume without compaction, and two in the task request after
automatic compaction on resume. An unrelated repository received zero. These are
outbound request counts with a fixed local response.

Use `^(startup|compact)$` as the experimental SessionStart matcher for
unconditional project rules. With the reviewed 0.2.0 package, two repetitions
each showed one copy per rule on startup, ordinary resume and the first task
request after automatic compaction. The other repository received zero. Start a
fresh thread to apply rule changes immediately because ordinary resume retains
previously delivered text.

The November plugin MVP decision keeps authored rules with `init`. A
Codex-specific exception needs an explicit Stage 4 decision before the
production packer can emit this rule package. [Plugin MVP][components]

**Skills.** Render `<name>/SKILL.md` with name, description and the canonical
body. Copy supporting files with their relative paths. Use `.codex/skills/` in
the project and `$CODEX_HOME/skills/` in global scope. These paths were observed
on 0.172.0. The documented `.agents/skills/` path is already used by opencode.
Codex listed duplicate names when both directories held a copy. Inspect
effective names across native, shared and installed plugin sources. Report a
collision before writing another copy or replacing a manual skill. Test older
clients before promising a minimum version.

**Agents.** Generate `.codex/agents/<name>.toml` or
`$CODEX_HOME/agents/<name>.toml`. Render the name, description and canonical
body as TOML `developer_instructions`. Keep the parent's execution boundary. An
explicit SSOT tool restriction or model setting needs a faithful Codex mapping.
Report unsupported restrictions before generating an agent that could do more
than its author allowed. Verify relative resource lookup with a spawned child
before offering agents that reference local files.

**Commands.** For `pack`, use a skill with `agents/openai.yaml` setting
`policy.allow_implicit_invocation` to false. Explicit skill invocation is the
candidate interface. Check the actual installed selector, argument delivery and
lack of implicit selection before advertising it. The legacy personal prompts
directory cannot implement project distribution. Keep command/skill name
collisions and the reserved bundle `init` name visible during pack preflight.

**Hooks.** Candidate package output is `hooks/hooks.json` with resources under
the plugin root. Map only portable events for which a CLI callback test
establishes the matcher, payload and result. For command hooks pass
`UPSKILL_CLIENT=codex` and resolve scripts relative to `PLUGIN_ROOT`. For
context hooks verify one injection with a distinct marker for each event.
Installation must leave hook review to the user. Standalone rule items do not
become session-start hooks. [Plugin MVP decision][components]

**MCP.** Use `[mcp_servers.<name>]` in the selected scope's config for native
entries. The observed CLI add command writes globally. Project installs need a
project config edit. Preserve TOML outside the owned entry, including comments.
Map stdio and streamable HTTP separately and retain environment references. For
a packed server evaluate root `mcp.json`, its schema and the `mcpServers` map.
Validate tool use and detachment for each transport before enabling it. Report a
same-name conflict across native and plugin sources.

**LSP.** Report this kind as unsupported for Codex until a client interface and
a working test exist.

## First implementation slice: project rule lifecycle

When a developer starts a fresh Codex session in a configured repository, the
first model request should already contain the project's selected rules.
Starting Codex from a nested directory should have the same result. The
developer should only need to start the session. The Codex plugin route has a
separate prerequisite on the machine: installation and native hook review.

The 0.3.0 trial met the fresh-clone target on macOS with Codex CLI 0.172.0. One
installed and reviewed plugin read `.upskill/codex-rules.md` from the current
Git working tree. With the generated file committed, a new clone received its
rule once in the first request from both the root and a nested directory. No
upskill command ran in the clone. A second repository received its own rule, and
an unconfigured repository received none. The next fresh session after a pull
received the updated rule. The package and its native review stayed valid across
changes to the project data.

For production, the proposed writer is `upskill add --codex --project`. This
lets `init` install rules through `add` as required by the
[plugin MVP][components]. The trial used an experimental renderer. The remaining
implementation checks cover file ownership, command behavior and how the adapter
should handle an untrusted workspace.

Use the following checks for the production implementation:

1. Add different rule sets in the two selected projects. Capture one copy of
   each expected rule in fresh root and nested sessions. The control receives
   zero. Verify that team instruction files retain their bytes.
2. Update one rule in the first project. A fresh thread receives its new text
   once, the second project retains its own text, and the plugin stays
   installed. Record whether Codex requests another review. Old threads can
   retain previously delivered rules.
3. Remove one rule while retaining another. Then remove the final rule in that
   project. Check fresh request bodies, manual edits, surviving bundle
   references, and the second project's rules after both operations.
4. Have `doctor` distinguish a missing index, an edited owned file and a missing
   or unreviewed plugin. Refuse path-scoped inputs before writing.

Use these examples as Stage 4 acceptance tests after the Stage 3 refactor. Fork,
clear and hosted-provider trials can extend the support claim later.

## Ownership and CLI operations

ADR-0041 makes a separate representation per client the baseline. A shared
source body can yield different files for each reader. A client-specific
directory alone cannot guarantee isolation, because Codex also discovers
opencode's shared skills. Treat existing files and registrations as inputs to
selection. Preserve manual files and other client owners. [ADR-0041][baseline]

| Operation | Proposed Codex behavior                                        |
| --------- | -------------------------------------------------------------- |
| add       | Resolve client and scope, preflight names and effective paths. |
| update    | Compare installed content and ownership before replacing it.   |
| remove    | Release selected references and retire only owned output.      |
| doctor    | Check recorded paths, effective config and duplicate readers.  |
| pack      | Emit a separate Codex package and merge its catalog entries.   |

For `add`, expose `--codex` through the existing selection and support table.
Record successful item paths and owned config entries in the installation state.
Retain the current pack-only policy for commands, hooks and LSP. Re-running
`add` with identical inputs should produce the same state.

For `update` and `remove`, test multiple rule contributions, manual edits,
direct and bundle references, and two clients using the same source. Recompute
an owned aggregate from surviving references. Check for shadowing before a
write. A changed manual field needs an actionable conflict. For `doctor`,
distinguish missing, modified, shadowed and duplicated items. A configured MCP
entry or listed skill establishes discovery only.

For `pack`, reuse bundle dependency order and the existing output/catalog merge
rules. Use portable root `plugin.json` for the skill-only experiment. Use the
compatibility manifest for the rule-hook experiment. Use
`.agents/plugins/marketplace.json` in the metapowers catalog. Preserve entries
from other producers and runs outside the selected output. Keep native and
packed copies from competing. Installing a plugin changes the user's profile. A
repository catalog alone gives no project confinement. Keep agents native until
a plugin-only role is verified. Defer the packed `init` command until the rule
delivery decision and explicit invocation are verified. [Bundle output][pack]

## Smoke and remaining decisions

1. In two disposable Git roots with a disposable user home and Codex home,
   record the CLI version, trust state and baseline prompt. Place unrelated
   manual instructions, config and a shared skill in the fixtures.
2. After `add`, inspect `codex debug prompt-input` from the target, a nested
   directory and the second root. Check one intended copy, resource location,
   override precedence and absence outside the selected scope. Repeat with
   opencode output present and deliberately introduce a duplicate name.
3. In an authenticated read-only smoke, explicitly invoke a skill that must read
   a resource-only marker. Spawn a role with a different marker and check its
   actual child tool results and inherited permissions. For MCP, call a harmless
   fixture tool. Retain JSONL and the CLI exit status.
4. Change each marker, update, repeat in a fresh session, then remove and repeat
   with a surviving owner. Check manual bytes and config keys before and after.
   Test same-session refresh and resume separately before making claims about
   them.
5. Repeat with the packed fixture, first locally and then from the hosted
   metapowers catalog. Verify installation, component invocation, update and
   removal in the intended scope. Verify an unrelated project and client.
6. A human should exercise the CLI pickers, invoke the explicit-only command
   with quoted arguments, and review a benign hook in `/hooks`. Compare the
   callback before review, after approval and after the script changes. Review
   the replacement through the normal UI. Never seed a trust hash.

Rule changes in existing threads, fork and clear behavior, command arguments,
agent discovery, plugin hook contract and LSP registration remain open. Promote
only the kinds covered by a passing runtime smoke on the named release.
[Stage 4 roadmap][roadmap]

[research]: ../../technotes/codex-client-research.md
[baseline]: ../../adr/0041-separate-client-representations-as-design-baseline.md
[pack]: ../../adr/0044-plugin-output-of-a-bundle.md
[components]: ../../adr/0046-plugin-mvp-components.md
[roadmap]: ../../roadmap.md
[october]: ../../archive/specs/2026-10-23-customization-delivery-proposal.md
[resume-test]: https://github.com/openai/codex/blob/rust-v0.172.0/codex-rs/core/tests/suite/hooks.rs#L2470
[trial]: ../../technotes/codex-rule-adapter-trial.md
