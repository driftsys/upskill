# AD-0050 — Rules of a plugin through hooks

Status: **proposed**. Date: 2026-12-23. Amends
[AD-0044](0044-plugin-output-of-a-bundle.md),
[AD-0046](0046-plugin-mvp-components.md) and
[AD-0049](0049-codex-project-rules-reader.md). The evidence is
[the trial of the techniques to deliver a rule](../technotes/ecosystem/rule-delivery-trial.md),
[the first hook trial](../technotes/ecosystem/hook-rule-trial.md) and
[the techniques per client](../technotes/ecosystem/rule-delivery-techniques.md).
The direction is in
[the synthesis of the ecosystem studies](../technotes/ecosystem/synthesis.md#decisions-of-2026-12-22).

Epic: [#291](https://github.com/driftsys/upskill/issues/291). Related:
[#761](https://github.com/driftsys/upskill/issues/761).

This record decides planned work. When it is accepted, no change that it decides
is implemented.

## Context

No client loads a rule file from a plugin. AD-0046, Decision 2, therefore keeps
rules out of the plugin: `pack` writes an `init` skill, and the developer runs
it in each repository to copy the rules of the bundle with `upskill add`. This
has four costs:

- The developer needs the `upskill` binary and one step in each repository.
- Rules that belong to the developer, such as the process rules of
  `driftsys/metapowers`, become files of each repository.
- Every packed plugin holds a skill named `init` with a different content, and a
  generic skill installer refuses the repository for that reason (#761).
- The rules do not follow the version of the plugin.

AD-0046 rejected the delivery of a rule by a session-start hook for two reasons:
a rule with a path scope loses the scope, and a developer who also ran `init`
gets the text two times. It listed the size limit of hook text as not verified.

The trials of 2026-12-21 to 2026-12-23 give new facts:

- A session-start hook delivers a rule to the main agent on Claude Code, Copilot
  CLI and Codex. A subagent-start hook alone delivers it to a subagent on the
  three clients (3 of 3 runs each).
- On Claude Code, a hook with the matcher `startup` loses the rule after
  `/clear`. A hook that also runs for the source `clear` keeps it.
- On Claude Code, one hook output above 10,000 characters reaches the model as a
  preview of about 2 KB. The limit holds for each hook output: two outputs of
  about 7,000 characters delivered a rule at the end of the second one.
- Claude Code runs the same hook command of two plugins two times. A hook script
  with a marker file for each session event printed the rule one time, at the
  start, after `/compact` and after `/clear`, and printed nothing when the
  project held the rule as a file.
- Codex does not run a hook of a plugin before the user trusts the hook.
- The rules folder of a Copilot CLI plugin did not deliver a rule.

Two kinds of rules exist, with two owners:

| Kind         | Chosen by                               | Example                           |
| ------------ | --------------------------------------- | --------------------------------- |
| Plugin rule  | each developer, who installs the plugin | the process rules of a skillset   |
| Project rule | the team, in a commit of the repository | the conventions of one repository |

AD-0049 decides the delivery of project rules for Codex. The other clients load
project rules from the files that `add` writes.

## Decision

1. **Two routes, by owner.** A plugin delivers the always-on rules of its bundle
   closure through hooks. A project rule is installed by `upskill add` in the
   project or global scope, as today: a rule file for Claude Code, Copilot and
   opencode, and the index of AD-0049 for Codex.
2. **Always-on rules as hooks.** For each rule of the closure without
   `scope.paths`, `pack` writes context for two events in each client output:
   the start of a session and the start of a subagent. The author writes no hook
   item for it.
3. **One hook command for each rule.** Each rule has its own hook command and
   its own output, so that the size limit applies to one rule and not to the
   sum. A rule whose output for Claude Code exceeds 10,000 characters is an
   error of `pack` that names the rule.
4. **Output form.** `pack` writes the text of each rule in the output form of
   each client, as for a context hook (AD-0046, Decision 4). For a session
   start, the Claude Code entry has the matcher `startup|clear|compact`, and the
   Codex entry the matcher `^(startup|clear|compact)$`.
5. **One script.** Each client output holds one generated POSIX `sh` script that
   every rule hook command runs. The script does not need Python or the
   `upskill` binary. It prints the text of the rule, except in the two cases of
   Decisions 6 and 7. When the script cannot read the hook input or cannot write
   a marker, it prints the text.
6. **The copy of the project is used.** The script prints nothing for a rule
   that `add` installed for the same client in the project or in the global
   scope. It tests the rule file of the client by name: for Claude Code,
   `.claude/rules/<name>.md` in the project and in the home directory; for
   Copilot CLI, `.github/instructions/<name>.instructions.md` in the project and
   `.copilot/instructions/<name>.instructions.md` in the home directory; for
   Codex, the line `<!-- rule: <name> -->` in `.upskill/codex-rules.md`.
7. **One delivery for each event.** Before it prints, the script creates a
   marker file in the temporary directory of the user. The name of the marker
   holds the session identifier, the event, the source of the event, the agent
   identifier, the rule name and a hash of the rule text. When a marker with the
   same name exists and is not older than 10 seconds, the script prints nothing.
   Two installed plugins that hold the same rule therefore deliver it one time.
8. **Rules with a path scope.** `pack` writes nothing for a rule with
   `scope.paths`. It counts these rules on stderr and names `upskill add`. A
   named bundle that holds only such rules is not an error.
9. **No `init`.** `pack` no longer writes the `init` skill. A plugin with rules
   needs no step in the repository and no `upskill` binary.
10. **The reader of AD-0049.** The reader hook of the project index for Codex
    also runs for the source `clear`, and a second entry of the reader runs at
    the start of a subagent.
11. **opencode.** `pack` writes no plugin for opencode. Its rules come from
    `add`.
12. **Status.** Plugin rules are experimental until a smoke test passes in each
    client with a hosted marketplace: two installed plugins that share a rule, a
    subagent, a clear, and a rule that the project also holds. The Codex part
    waits for the Codex output of `pack` (AD-0049, Decision 7).

## Amendments

- AD-0044: the `init` command is removed.
- AD-0046, Decision 2: replaced by Decisions 2 and 9 of this record. `pack`
  renders an always-on `RULE.md` as hooks.
- AD-0046, Decision 4: the hook of a rule runs the script of Decision 5. A
  context hook of a hook item still prints a static file.
- AD-0046, Decision 8: `pack` no longer renders `init`, and a command named
  `init` in a bundle with rules is no longer an error.
- AD-0046, Consequences: a bundle with rules no longer needs the `init` step and
  the `upskill` binary.
- AD-0046, Alternatives, "Render every rule as a session-start hook": accepted
  for rules without a path scope. Decision 6 answers the text given two times.
- AD-0049, Decision 5: the matcher becomes `^(startup|clear|compact)$`, and the
  reader has a second entry for the start of a subagent.
- AD-0049, Amendments, first point: no `init` installs the rules. The team runs
  `upskill add` with `--codex` to write the index.
- AD-0049, Alternatives, "Render the rules as a hook in each bundle plugin":
  accepted for plugin rules. The index stays the route for project rules.

## Consequences

- A developer who installs a plugin gets its always-on rules in every
  repository, with the version of the plugin. The removal of the plugin removes
  them.
- A team that needs every developer to have a rule installs it with `add` and
  commits the result. A developer without the plugin gets no plugin rule and no
  message.
- A repository where a developer ran `init` before keeps its rule files, and
  those files are used. The text of the plugin is used after the files are
  removed.
- A rule that the project holds in an older version than the plugin is used in
  the version of the project.
- Two installed plugins that hold different versions of one rule each deliver
  their version.
- Each subagent receives every always-on rule of every installed plugin. On
  Claude Code a rule file has the same effect.
- On Codex the rules are absent until the user trusts the hooks of the plugin,
  and `codex exec` prints no message about it.
- The script needs `sh`. It does not run on Windows without it.
- The script leaves marker files in the temporary directory. upskill does not
  delete them.
- `driftsys/metapowers` must be packed again. Its `init` skills disappear, which
  ends the name conflict of #761.
- The hook file of a client output holds one entry for each rule and event.

## Not verified

- The script on Copilot CLI and on Codex. The test of 2026-12-23 ran on Claude
  Code only, with one session.
- The fields of the hook input that the script reads, in Copilot CLI and Codex:
  the session identifier, the source and the agent identifier.
- Whether the size limit of Claude Code counts the text or the whole output when
  the output is JSON, and whether it holds at the start of a subagent.
- A size limit of hook text in Copilot CLI and Codex.
- A clear on Copilot CLI and Codex. Prompt mode offers none.
- Two events of the same kind in one session in less than 10 seconds.
- The rule after a compaction with no new delivery. In every trial the hook ran
  again.
- What a user sees in an interactive session. Every trial used prompt mode.
- The start of a subagent with the reader of AD-0049.
- The samples are small: 3 runs for each cell and one session for each long
  session.

## Alternatives considered

- **Keep `init`.** Rejected: it needs the binary and a step in each repository,
  it makes plugin rules into files of the repository, and it causes #761.
- **Keep `init` for rules with a path scope.** Rejected: no rule of
  `driftsys/metapowers` has a path scope, and `add` already installs such a
  rule.
- **Static text with no script.** Rejected: two installed plugins of one
  marketplace give a shared rule two times in every session and in every
  subagent, and a rule that the project holds comes two times.
- **One hook output for all rules, and an error of `pack` above the limit.**
  Rejected: the five rules of `driftsys/metapowers` hold 13,543 characters
  together, and the largest holds 5,544.
- **A dependency between plugins in place of the closure.** Not chosen: it
  changes the closure model of AD-0044, and only Claude Code documents plugin
  dependencies.
- **A hook that copies rule files into the project or the home directory.**
  Rejected: no client runs a hook when a plugin is removed, so the files stay.
- **An output style that the plugin forces** (Claude Code). Rejected: one style
  is active at a time, and it replaces the style of the user.
- **Instructions of an MCP server.** Rejected: it needs a running server process
  to deliver text.
- **The rules folder of a Copilot CLI plugin.** Rejected: the rule was not
  followed in 6 of 6 runs.
- **A hook after a tool call for rules with a path scope.** Not chosen: it was
  tried on Claude Code only, for a read followed by an edit.
- **Drop the index of AD-0049 and keep project rules in `AGENTS.md`.** Rejected:
  upskill would have no route for the rules of a team on Codex, and AD-0049
  gives the reasons not to write `AGENTS.md`.
- **A marker for each session with no time limit.** Rejected: the rule would not
  come again after a compaction of the same session.
