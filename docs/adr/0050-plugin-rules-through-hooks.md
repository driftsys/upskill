# AD-0050 — Rules of a plugin through hooks

Status: **accepted**. Date: 2026-12-23. Amends
[AD-0044](0044-plugin-output-of-a-bundle.md),
[AD-0046](0046-plugin-mvp-components.md), [AD-0047](0047-plugin-first-setup.md)
and [AD-0049](0049-codex-project-rules-reader.md). The evidence is
[the trial of the techniques to deliver a rule](../technotes/ecosystem/rule-delivery-trial.md),
[the first hook trial](../technotes/ecosystem/hook-rule-trial.md) and
[the techniques per client](../technotes/ecosystem/rule-delivery-techniques.md).
The direction is in
[the synthesis of the ecosystem studies](../technotes/ecosystem/synthesis.md#decisions-of-2026-12-22).

Epic: [#291](https://github.com/driftsys/upskill/issues/291). Related:
[#761](https://github.com/driftsys/upskill/issues/761).

[#765](https://github.com/driftsys/upskill/issues/765) implements this record
for the Claude Code and Copilot CLI outputs of `pack`. The experimental output
of `pack --codex` implements Decisions 2 to 9 for Codex; see
[Codex output](#codex-output-2027-01-02). Two parts wait: the reader of AD-0049
(Decision 13) and the smoke test on Codex (Decision 15). The section
[Changes at implementation](#changes-at-implementation-765) lists what the
implementation changed in the text of the decisions.

## Context

No client loads a rule file from a plugin. AD-0046, Decision 2, therefore keeps
rules out of the plugin: for a client output with rules, `pack` writes an `init`
skill, and the developer runs it in each repository to copy the rules of the
bundle with `upskill add`. This has four costs:

- The developer needs the `upskill` binary and one step in each repository.
- Rules that belong to the developer, such as the process rules of
  `driftsys/metapowers`, become files of each repository.
- Every packed plugin with rules holds a skill named `init` with a different
  content, and a generic skill installer refuses the repository for that reason
  (#761).
- The rules do not follow the version of the plugin.

AD-0046 rejected the delivery of a rule by a session-start hook for two reasons:
a rule with a path scope loses the scope, and a developer who also ran `init`
gets the text two times. It listed the size limit of hook text as not verified.
AD-0044 rejected the removal of a duplicate by session identifier, because not
every client supplies one.

The trials of 2026-12-21 to 2026-12-23 give new facts:

- A session-start hook delivers a rule to the main agent on Claude Code, Copilot
  CLI and Codex. A subagent-start hook alone delivers it to a subagent on the
  three clients (3 of 3 runs each).
- On Claude Code, a hook with the matcher `startup` loses the rule after
  `/clear`. A hook that also runs for the source `clear` keeps it.
- The Claude Code documentation gives a limit of 10,000 characters for one hook
  output. In the trial, one output of 15,067 bytes reached the model as a
  preview of about 2 KB. Two hook commands of one entry, with outputs of 7,049
  and 6,454 characters, delivered a rule at the end of the second one.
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

AD-0049 decides the delivery of project rules for Codex; it is accepted and not
implemented. The other clients load project rules from the files that `add`
writes.

## Decision

1. **Two routes, by owner.** A plugin delivers the always-on rules of its bundle
   closure through hooks. A project rule is installed by `upskill add`: a rule
   file for Claude Code, Copilot and opencode in the project or global scope,
   and the index of AD-0049 for Codex in the project scope.
2. **Always-on rules as hooks.** For each rule of the closure without
   `scope.paths`, `pack` writes context for two events in each client output:
   the start of a session and the start of a subagent. The author writes no hook
   item for it.
3. **One hook command for each rule.** The hook entry of an event holds one hook
   command for each rule, so that the size limit applies to one rule and not to
   the sum. In each client output, `pack` counts the bytes of the larger of the
   two text files of the rule, after JSON escaping, and adds 256 bytes for a
   rule with resources. A rule above 10,000 bytes is an error of `pack` that
   names the rule.
4. **Output form.** `pack` writes the text of each rule in the output form of
   each client, as for a context hook (AD-0046, Decision 4). For a session
   start, the Claude Code entry has the matcher `startup|clear|compact`, and the
   Codex entry the matcher `^(startup|clear|compact)$`.
5. **One script.** Each client output holds one generated POSIX `sh` script that
   every rule hook command runs. The script does not need Python or the
   `upskill` binary. It prints the text of the rule, except in the cases of
   Decisions 6 and 7. In every case that those decisions do not name, the script
   prints the text: an error costs tokens and never a rule. When the script does
   not find the text file, it prints nothing and exits with code 0.
6. **The copy of the project is used.** On Claude Code and Copilot CLI, the
   script prints nothing for a rule that the client loads from a file with the
   name that `add` gives:
   - Claude Code: `.claude/rules/<name>.md` in the project directory or in the
     home directory, at the start of a session and of a subagent.
   - Copilot CLI: `.github/instructions/<name>.instructions.md` in the project
     directory or `.copilot/instructions/<name>.instructions.md` in the home
     directory, at the start of a session only.

   With `CLAUDE_CONFIG_DIR` set on Claude Code, or `COPILOT_HOME` set on Copilot
   CLI, the script does not look in the home directory, because the client then
   reads another directory.

   The project directory is the directory that the client names in its
   environment (`CLAUDE_PROJECT_DIR`, `COPILOT_PROJECT_DIR`), else the `cwd` of
   the hook input, else the current directory. On Codex the script does not
   apply this decision: the index of AD-0049 reaches the model only through a
   reader that the user may not have trusted.
7. **One delivery for each event.** Before it prints, the script creates a
   marker file. Two installed plugins that hold the same rule therefore deliver
   it one time.
   - The name of the marker holds the session identifier, the event, the source
     of the event, the agent identifier, the rule name and a hash of the rule
     text, with every character outside letters, digits, `.`, `_` and `-`
     replaced.
   - The marker is in a directory of the user inside the temporary directory,
     created with mode 700. The script does not use a directory that is a
     symbolic link or that another user owns.
   - The script writes the time in seconds (`date +%s`) to a temporary file in
     the marker directory and creates the marker from it with `ln`, which fails
     when the marker exists. The marker therefore holds the time from its
     creation, and of two hooks that run at the same time only one prints.
   - When the marker exists and the age of its time is from 0 to 10 seconds, the
     script prints nothing. For any other age, or no valid time, the script
     creates the claim file `<marker>.<old time>` with `ln` (0 replaces a time
     that is not valid). Only one process can create it. That process replaces
     the marker with the new time and prints the text.
   - When the claim file exists and the age of its time is from 0 to 10 seconds,
     the script prints nothing. For any other age, or no valid time, the script
     replaces the marker with the new time and prints the text. An old claim is
     from a process that stopped or from a run that was delayed.
   - When `ln` cannot create the claim file and no claim file exists, for
     example on a file system without hard links, the script prints the text.
   - The script writes no marker and prints the text when the hook input holds
     no session identifier, when a subagent event holds no agent identifier,
     when `date +%s` gives no number, when `id -u` fails, when it cannot create
     or use the marker directory, and when it cannot write the temporary file.
8. **Resources of a rule.** `pack` copies the resources of a rendered rule to
   `rules/<name>/` in the client output. The text file of such a rule ends with
   a note of two sentences: relative links in the rule start at the directory
   `@UPSKILL_RULE_DIR@`, and the resource files are in its subdirectory
   `<name>`. The script replaces the token with the absolute path of the
   directory `rules` of the plugin. The text is the generated rule file of
   `add`, in which a link to a resource starts with `<name>/`, so the linked
   path is correct from that directory.
9. **Rules with a path scope.** `pack` writes nothing for a rule with
   `scope.paths`. It counts these rules on stderr and names `upskill add`,
   except for Codex, which `add` does not support. AD-0046, Decision 13, still
   decides the case of a bundle with nothing to pack.
10. **No `init`.** `pack` no longer writes the `init` skill, and the `--source`
    option of `pack` is removed, because only the text of `init` used it. A
    plugin with rules needs no step in the repository and no `upskill` binary.
11. **No notice hook for rules.** `pack` no longer adds the update-notice hook
    to an output that has rules, because the plugin installs no content that
    `update` maintains. The plugin `upskill@metapowers` keeps its setup hook
    (AD-0047, Decision 3).
12. **Third-party plugins.** When the closure declares third-party plugins for a
    client, `pack` writes a skill named `<bundle>-plugins` that only the user
    calls. It lists those plugins as `init` did. The name holds the bundle name,
    so two packed plugins do not share it. `pack` writes the skill only when the
    output holds a file other than the manifest.
13. **The reader of AD-0049.** The reader hook of the project index for Codex
    also runs for the source `clear`, and a second entry of the reader runs at
    the start of a subagent.
14. **opencode.** `pack` writes no plugin for opencode. Its rules come from
    `add`.
15. **Status.** Plugin rules are experimental until a smoke test passes in each
    client with a hosted marketplace: two installed plugins that share a rule, a
    subagent, a clear where the client has one, a rule with a resource, and a
    rule that the project also holds. The smoke test on Codex is open. The smoke
    test passed on 2027-01-01 in Claude Code 2.1.358 and Copilot CLI 1.0.129
    ([technote T6](../technotes/t6-plugin-rules-smoke.md)), so plugin rules are
    no longer experimental in these two clients. On Claude Code this accepts two
    checks together: the hook output of the installed plugins at the start of a
    session and after a clear, and model sessions that loaded the installed
    directories with `--plugin-dir`.

## Amendments

- AD-0044, Decisions 1 and 8: `pack` has no `--source` option.
- AD-0044, Decision 4: the `init` command is removed. Decision 12 of this record
  keeps the list of third-party plugins.
- AD-0044, Decision 5: a client output with rules no longer includes the notice
  hook.
- AD-0044, Alternatives, "Deduplicate by session ID": accepted for the rule
  script, with the text printed when a client supplies no identifier.
- AD-0046, Decision 2: replaced by Decisions 2 and 10 of this record. `pack`
  renders an always-on `RULE.md` as hooks.
- AD-0046, Decision 4: the hook of a rule runs the script of Decision 5. A
  context hook of a hook item still prints a static file.
- AD-0046, Decision 5: the texts of rules are not joined. Each rule has its own
  hook command, and the order in which the model receives the rules is not
  defined. The alternative "one hook entry for each hook item" stays rejected
  for hook items.
- AD-0046, Decision 8: `pack` no longer renders `init`, and a command named
  `init` in a bundle with rules is no longer an error.
- AD-0046, Consequences: a bundle with rules no longer needs the `init` step and
  the `upskill` binary.
- AD-0046, Alternatives, "Render every rule as a session-start hook": accepted
  for rules without a path scope. Decision 6 answers the text given two times.
- AD-0047, Decision 2: `pack` no longer embeds the notice hook files in the
  plugin of a bundle that has rules.
- AD-0049, Decision 5: the matcher becomes `^(startup|clear|compact)$`, and the
  reader has a second entry for the start of a subagent.
- AD-0049, Amendments, first point: no `init` installs the rules. The team runs
  `upskill add` with `--codex` to write the index.
- AD-0049, Alternatives, "Render the rules as a hook in each bundle plugin":
  accepted for plugin rules. The index stays the route for project rules.

The implementation ([#765](https://github.com/driftsys/upskill/issues/765))
changed [the roadmap](../roadmap.md), the specification, the book and the skill
`upskill-managing-content` (now `managing-content`), which stated that no hook
delivers rule text and that rules need `init`.

## Changes at implementation (#765)

The decisions above hold the implemented text. These points differ from the
accepted text or were added:

- Decision 3: the size check applies to each client output, on the larger text
  file of the rule in that output, and not only to the Claude Code form. It adds
  256 bytes for a rule with resources, for the path that replaces the token. The
  10,000 limit comes from Claude Code. It also applies to the Copilot CLI
  output, whose limit is not verified, so that one limit holds for both.
- Decision 5: the case of a missing text file is added.
- Decision 7: the marker is created with `ln` from a file that already holds the
  time, and not with a `set -C` redirection. A claim file decides which process
  takes over an old marker. A time in the future does not count as recent.
- Decision 7: the script reads the session identifier as `session_id` or
  `sessionId`, and the agent identifier as `agent_id` or `agentId`, because the
  field names of Copilot CLI are not verified.
- Decision 8: the note about the resources is part of the text file. The script
  replaces only the token. The token stands for the directory `rules` and not
  for `rules/<name>`, because the links of the generated rule file already start
  with `<name>/`. A rule text that holds the token is an error of `pack`.
- Decision 11: the directory `plugins/` of this repository, which held the
  sources of the notice hook, and its test are removed, because no code embeds
  those files. The plugin `upskill@metapowers` gets its notice from the script
  of its setup hook.
- Decision 12: an output that holds only its manifest gets no `<bundle>-plugins`
  skill, so that "nothing to pack" (AD-0046, Decision 13) keeps its meaning. A
  skill with that name in the same output is an error of `pack`.
- Added: the name of a rendered rule must contain only ASCII letters, digits,
  `-` and `_`, and must not start with a hyphen, because it is an unquoted word
  of the hook command. Another name is an error of `pack`.

## Trial of the packed output (2026-12-23)

A scratch bundle was packed with a build of the #765 branch. It held one skill,
a rule that asks for a marker word at the end of every reply, and a rule with
one resource file. Three calls of Claude Code 2.1.357 in prompt mode, with
`--model sonnet` and `--plugin-dir`, gave these results:

| Case                                                                                  | Result |
| ------------------------------------------------------------------------------------- | ------ |
| The main session followed the rule                                                    | 1 of 1 |
| The model gave the absolute path of the resource file inside `<plugin>/rules/<name>/` | 1 of 1 |
| A subagent followed the rule                                                          | 1 of 1 |

This is one run for each case, on Claude Code only. It is not the smoke test of
Decision 15. The trial ran with an earlier form of the note of Decision 8, one
sentence that named the directory `<plugin>/rules/<name>` of the rule.

One more call on the same day used the note of Decision 8 in its present form
and a rule whose body links its resource file. The model gave the path
`<plugin>/rules/<name>/<file>` and read the file at that path (1 of 1).

## Trial on Copilot CLI (2026-12-24)

The bundles of `driftsys/metapowers` were packed with a build of `main` after
#765. Five calls of Copilot CLI 1.0.129 in prompt mode, with
`--model claude-sonnet-5.5`, `--plugin-dir` and a separate `COPILOT_HOME`, asked
the model to quote the note of Decision 8, which only the hook output holds:

| Case                                                                  | Result                                                           |
| --------------------------------------------------------------------- | ---------------------------------------------------------------- |
| The plugin `metapowers`, 5 rules, empty home directory                | 5 markers; the model quoted the note                             |
| The plugins `metapowers` and `gardenpowers`, which hold one rule both | The model found the note one time                                |
| One subagent                                                          | 5 markers with an agent identifier; the subagent quoted the note |
| The project holds a file of one rule                                  | 4 markers; the model had the project file and not the note       |
| The home directory holds files of two rules                           | 3 markers; the model had neither text of the two rules           |

This is one run for each case. The last case led to the sentence about
`CLAUDE_CONFIG_DIR` and `COPILOT_HOME` in Decision 6: Copilot CLI read the
directory of `COPILOT_HOME`, the script found the files in the home directory,
and the two rules reached the model from neither. The accepted text listed this
as a consequence. The script now prints the rule in this case.

The names of the markers show that the hook input of Copilot CLI holds a session
identifier, the source `new` at the start of a session, and an agent identifier
at the start of a subagent.

## Codex output (2027-01-02)

`pack --codex` writes one hook command for each rule and event, in the JSON form
of Claude Code, with `PLUGIN_ROOT` and the client name `codex`. These points are
specific to Codex:

- Each rule hook has `additionalContextLimit: 5000`, in tokens, because the
  documented default of about 2,500 tokens can be below a rule of 10,000 bytes.
  The 10,000-byte limit of a rule stays.
- The script does not look for project files (Decision 6).
- The matcher map of AD-0046, Decision 7, also accepts the key `codex`, and
  `UPSKILL_CLIENT` can be `codex`.
- The warning about a rule with a path scope does not name `upskill add`,
  because `add` has no Codex client.

Codex CLI 0.179.0 listed the hooks of the packed output with these values, as
untrusted
([checks](0049-codex-project-rules-reader.md#checks-of-the-plugin-layout-2027-01-02)).

The [design](../archive/specs/2027-01-02-pack-codex-design.md) and the
[plan](../archive/plans/2027-01-02-pack-codex.md) add these choices for the
whole Codex output. The maintainer approved the design and delegated the design
decisions to a review by the model Fable on 2027-01-02.

- The output is separate from the Claude Code and Copilot CLI outputs, whose
  bytes do not change. Without a client flag, `pack` does not write it while it
  is experimental.
- Only `pack` can select Codex. The generator has a Codex client that is not in
  the list of clients of `add`, `update` and the config files, and its files use
  the layout of the Claude Code output.
- A bundle name outside the name rule of the Agent Plugins manifest schema fails
  the whole run, also with another client flag. The same holds for a marketplace
  name that Codex refuses.
- A skill that only the user calls, with an `agents/openai.yaml` of the author
  that lacks the policy, is an error and not a change of the author's file.
- An MCP server that Codex ignores stays in `mcp.json` with a warning, so that a
  later Codex release needs no new `pack`. The schema allows such a server. A
  server that sets `PLUGIN_ROOT` or `PLUGIN_DATA` in `env` is an error, because
  the file would not match the schema that it declares.
- A matcher map without the key `codex` gives no warning, as a map without the
  key of another client does.
- No bundle key is added for third-party plugins of Codex.
- These points of earlier records do not hold for Codex: the file name
  `.mcp.json` and the LSP servers in each output (AD-0046, Decisions 9 to 11),
  and the agents in each output (AD-0044, Decision 1).

## Trial of the Codex output (2027-01-02)

Codex CLI 0.179.0 on macOS ran with a disposable profile and a loopback
Responses endpoint that gave fixed answers and recorded each request. No hosted
model was called. Two plugins came from `pack --all --codex`. The first held
three rules, a skill, a context hook and a command hook; the second held one of
the same rules. One rule had 9 KB of text and one a resource file. The counts
are copies of each rule in one request.

| Case                                                          | Copies |
| ------------------------------------------------------------- | -----: |
| Hooks not trusted, `codex exec`; no message about it          |      0 |
| Hooks allowed for one run, `codex exec`                       |      1 |
| Resume of that session                                        |      1 |
| Interactive session after "Trust all and continue"            |      1 |
| The same session after `/clear`                               |      1 |
| `codex exec` with the saved trust                             |      1 |
| `codex exec` after an update of both plugins, no rule changed |      0 |
| Subagent without the history of its parent                    |      1 |
| Subagent with the history of its parent, the default of Codex |      2 |

- The rule that both plugins hold arrived one time. The 9 KB rule arrived in
  full. The note about resources held the absolute path of the installed
  directory `rules`.
- Context hooks arrived one time for each session start and prompt. Command
  hooks received `UPSKILL_CLIENT=codex`.
- The hook input has `session_id`, and `source` at a session start. At a
  subagent start it has `agent_id` and no field about the inherited history.
- The duplicate in a subagent with inherited history is a known limit. Without
  the `subagent-start` hook, a subagent without that history would get no rule,
  and Decision 5 accepts a token cost but not a lost rule.
- Each case ran one time, except the counts for a main session, which several
  runs repeated.

## Consequences

- A developer who installs a plugin gets its always-on rules in every
  repository, with the version of the plugin. The removal of the plugin removes
  them.
- A team that needs every developer to have a rule installs it with `add` and
  commits the result. A developer without the plugin gets no plugin rule and no
  message.
- A user of a plugin gets no rule with a path scope and no message about it. The
  message of Decision 9 reaches the author only.
- A repository where a developer ran `init` before keeps its rule files, and
  those files are used. The text of the plugin is used after the files are
  removed.
- On Claude Code and Copilot CLI, any file with the name of Decision 6 stops the
  plugin text: a copy in an older version, a copy with a path scope, and a file
  that a user wrote by hand.
- upskill does not read the directory that `CLAUDE_CONFIG_DIR` or `COPILOT_HOME`
  names. With one of them set, the script does not look in the home directory,
  and a rule that the client loads from the named directory is given two times.
- On Codex, a rule that the project index and a plugin both hold is given two
  times.
- Two installed plugins that hold different versions of one rule each deliver
  their version.
- Each subagent receives every always-on rule of every installed plugin. On
  Claude Code a rule file has the same effect.
- Copilot CLI has no matcher for the start of a session, and in the trial the
  hook ran at every resumed turn. The text is given again at each resume.
- On Codex the rules are absent until the user trusts the hooks of the plugin,
  and `codex exec` prints no message about it.
- A second event of the same kind and source with the same session identifier,
  and at the start of a subagent the same agent identifier, delivers no rule
  within 10 seconds of the first one, also with one plugin. An example is two
  `/clear` in 10 seconds, when both give the same session identifier. The
  whole-branch review confirmed it for the script with two inputs that have the
  source `clear`.
- The script needs `sh`. It does not run on Windows without it, and the rule
  hooks have no PowerShell entry for Copilot CLI.
- The script leaves marker files in the temporary directory. upskill does not
  delete them.
- `driftsys/metapowers` must be packed again. Its `init` skills disappear, which
  removes the skills with one name and different contents that #761 reports. The
  copies of the source skills in the packed output stay.
- The plugin `upskill@metapowers` gets the skill `upskill-plugins` in its Claude
  Code output at its next `pack`, because the bundle `upskill` declares a
  third-party plugin for Claude Code.

## Not verified

- The Codex output with a hosted model. On Claude Code and on Copilot CLI, the
  implemented script ran at the start of a session and of a subagent, and after
  a clear (see the two trials and
  [technote T6](../technotes/t6-plugin-rules-smoke.md)).
- A Claude Code model session with the plugins in the installed state. In T6 the
  model sessions loaded the installed directories with `--plugin-dir`, and the
  installed state was checked by the hook output, at the start of a session and
  after a clear only.
- With the packed output on both clients: a compaction.
- The tried script had no agent identifier and no hash of the text in the name
  of the marker, and no check of the marker directory. The implemented script
  has tests of these points that ran with `sh` and `dash`. The trial of the
  packed output did not examine the marker.
- In Copilot CLI, the source after a compaction.
- Whether the limit of Claude Code counts the text or the whole output when the
  output is JSON, and whether it holds at the start of a subagent. The size
  trial measured plain text.
- A size limit of hook text in Copilot CLI. In Codex, a rule of 9 KB arrived in
  full; the limit itself is not measured.
- Whether a subagent of Copilot CLI receives the instruction files of the
  project. Decision 6 therefore does not apply there at the start of a subagent.
- The project directory when the client starts in a subdirectory of the
  repository.
- Whether a model on Codex reads a resource through the note of Decision 8. On
  Claude Code, the note in its implemented form had one call, in which the model
  read a linked resource file (see the trial of the packed output). In T6 the
  model read the resource file in both clients. The execution of a resource
  script from the plugin directory is not tried on any client.

- Whether a client gives two events of the same kind and source with one session
  identifier in 10 seconds. In T6, one `/clear` gave a new session identifier in
  both clients; two `/clear` in 10 seconds were not tried.
- The rule after a compaction with no new delivery. In every trial the hook ran
  again.
- What a user sees in an interactive session. Every trial used prompt mode,
  except the clear on Copilot CLI in T6 and the trust and clear steps on Codex,
  which a script controlled.
- The start of a subagent with the reader of AD-0049.
- The samples are small: 3 runs for each cell, one session for each long
  session, and one run for each case of the trial of the packed output, of the
  trial on Copilot CLI and of T6.

## Alternatives considered

- **One output for Codex and Copilot CLI now.** Deferred to a trial (see the
  [roadmap](../roadmap.md#stage-4--agent-plugins-output-and-codex-adapter)): the
  format defines no agents and no LSP servers, and the two clients may need
  different hook files.
- **Codex reads the Claude Code output.** Rejected: a skill that only the user
  calls loses that restriction, and AD-0049, Decision 7, decides another layout.
- **Keep `init`.** Rejected: it needs the binary and a step in each repository,
  it makes plugin rules into files of the repository, and it causes #761.
- **Keep `init` for rules with a path scope.** Rejected: no rule of
  `driftsys/metapowers` has a path scope, and `add` already installs such a
  rule.
- **Static text with no script.** Rejected: two installed plugins of one
  marketplace give a shared rule two times in every session and in every
  subagent, and a rule that the project holds comes two times.
- **One hook output for all rules, and an error of `pack` above the limit.**
  Rejected: the five `RULE.md` files of `driftsys/metapowers` hold 13,543 bytes
  together, with their frontmatter, and the largest holds 5,544.
- **Leave a rule with resources to `add`.** Rejected: the largest rule of
  `driftsys/metapowers` has a resource, so its plugin would still need a step in
  each repository.
- **No list of third-party plugins.** Not chosen: the bundle `metapowers`
  declares one, and the plugin would give no instruction to install it.
- **A dependency between plugins in place of the closure.** Not chosen: it
  changes the closure model of AD-0044, and of the clients read, only Claude
  Code documents plugin dependencies.
- **A hook that copies rule files into the project or the home directory.**
  Rejected: Claude Code documents no hook for the removal of a plugin, and no
  client removes a file that a hook wrote, so the files stay.
- **An output style that the plugin forces** (Claude Code). Rejected: one style
  is active at a time, and it replaces the style of the user.
- **Instructions of an MCP server.** Rejected: it needs a running server process
  to deliver text.
- **The rules folder of a Copilot CLI plugin.** Rejected: the rule was not
  followed in 6 of 6 runs. No log proves that the trial plugin was loaded.
- **A hook after a tool call for rules with a path scope.** Not chosen: it was
  tried on Claude Code only, for a read followed by an edit.
- **Drop the index of AD-0049 and keep project rules in `AGENTS.md`.** Rejected:
  upskill would have no route for the rules of a team on Codex, and AD-0049
  gives the reasons not to write `AGENTS.md`.
- **Apply Decision 6 on Codex.** Rejected: a developer who trusted the hooks of
  a bundle plugin and not the reader would get the rule from neither route.
- **A marker with no time limit.** Rejected: the rule would not come again at
  the second compaction or clear of one session.
