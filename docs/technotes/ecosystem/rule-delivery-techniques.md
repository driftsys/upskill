# Techniques to deliver a rule from a plugin

This note lists the mechanisms by which a plugin could make a text an
always-active rule, per client, and what the documentation states for each. It
prepares a trial. It continues [rule delivery](rule-delivery.md) and the
[hook trial](hook-rule-trial.md).

- **Date:** 2026-12-21.
- **Evidence:** documentation, changelogs, source and issues, read by research
  subagents. Nothing was run for this note. A statement that comes from a user
  comment in an issue is marked as such.

## Claude Code

Read at v2.1.353, on <https://code.claude.com/docs>.

### Mechanisms

| Mechanism                                              | Main agent at start                 | Subagents                            | After compaction and `/clear`               | Path scope                         | Cost                             | Writes outside the plugin  |
| ------------------------------------------------------ | ----------------------------------- | ------------------------------------ | ------------------------------------------- | ---------------------------------- | -------------------------------- | -------------------------- |
| 1. `SessionStart` hook that prints the text            | yes                                 | no, by inference                     | only when the matcher includes these events | no                                 | the text at each run of the hook | no                         |
| 2. Hook that copies rule files into a rules folder     | not documented for the same session | yes, as native rules, by inference   | yes, rules are read again from disk         | yes, native                        | native                           | yes; nothing removes them  |
| 3. `SubagentStart` hook with context                   | no                                  | yes                                  | not applicable                              | no                                 | per subagent                     | no                         |
| 4. `UserPromptSubmit` hook with context                | yes, at every prompt                | no                                   | yes                                         | no                                 | the text at every prompt         | no                         |
| 5. `PostToolUse` hook with context, for a file pattern | after a matching tool call          | only when the subagent runs the tool | yes                                         | yes, by the `if` field of the hook | per matching call                | no                         |
| 6. Output style of the plugin with `force-for-plugin`  | yes                                 | no                                   | yes, a part of the system prompt            | no                                 | in every request, cached         | no                         |
| 7. Instructions of an MCP server of the plugin         | yes                                 | not documented                       | yes, announced again                        | no                                 | once, limit of 4,096 characters  | no; needs a server process |
| 8. Skill with `paths`                                  | no, the model decides               | no                                   | not applicable                              | yes                                | the description only             | no                         |
| 9. Default agent through the settings of the plugin    | replaces the system prompt          | no                                   | yes                                         | no                                 | not applicable                   | no                         |
| 10. Managed `CLAUDE.md` of an organization             | yes                                 | yes, by inference                    | yes                                         | no                                 | native                           | set by an administrator    |

### Facts from the documentation

- **Hook output has a limit of 10,000 characters.** Past it, the output is saved
  to a file and the model gets a preview of 2,000 characters.
- **`SessionStart` matchers** are `startup`, `resume`, `clear`, `compact` and
  `fork`.
- **No hook runs at the install or the removal of a plugin.** The `Setup` hook
  runs only with explicit init options.
- **`InstructionsLoaded` observes only.** It cannot add text.
- **The documentation advises to write hook context as statements of fact**, and
  not as commands, because text that reads like an instruction of a system can
  trigger the defence against prompt injection.
- **An output style with `force-for-plugin: true`** applies "automatically
  whenever the plugin is enabled" and overrides the output style that the user
  chose. One style is active at a time; with several plugins, the first one
  loaded wins. Without `keep-coding-instructions: true`, the style removes the
  coding instructions of Claude Code. A style does not apply to subagents.
- **The instructions of an MCP server** are put into the context at startup,
  with a limit of 4,096 characters.
- **An agent set as the default agent replaces the system prompt.** This does
  not fit a rule.
- **A managed `CLAUDE.md`** can be placed in a system folder or given by a key
  of the managed settings. It cannot be excluded by a user.
- The documentation states: "To include instructions in a plugin, write them as
  a skill."

### What users do today

Both are in the comments of issue `anthropics/claude-code#14200`. They are
reports of users, not documentation.

- **A community plugin, `ericfhernandez/plugin-rules`.** It reads the
  `rules/*.md` files of every enabled plugin. A rule with no `paths` is given as
  context by a `SessionStart` hook, again after `/clear` and after compaction. A
  rule with `paths` is given after a read or an edit of a matching file, once
  per session. The total is kept under 10,000 characters.
- **A hook that copies** `rules/*.md` into `~/.claude/rules`, with the plugin
  name as a prefix.
- A user reports that a skill with `paths` was not invoked by the model in a
  test, and calls it "a hint, not a rule".

### Candidates for the trial

1. **`SessionStart` hook for rules with no scope, joined with a `SubagentStart`
   hook and a `PostToolUse` hook for rules with a path scope.** This is the
   design of the community plugin. To settle: subagents, a long conversation,
   `/clear`, and what the user sees.
2. **A hook that copies rule files.** To settle: whether the files load in the
   same session, whether subagents get them, and how they are removed.
3. **An output style with `force-for-plugin`.** To settle: whether the model
   follows it as a rule, and the conflict with the style of the user or of
   another plugin. The conflict is a strong reason against it for a bundle that
   a user installs beside other plugins.
4. **Instructions of an MCP server.** To settle: subagents, and the cost of a
   server process for a text.

### Not determined

- When rule files are loaded relative to `SessionStart`.
- Whether subagents load the files of `.claude/rules`.
- Whether a plugin `SessionStart` hook runs in every surface (IDE, desktop).
- What the user sees for hook output.
- The keys that the settings file of a plugin may set today.

## Copilot CLI

Read through the changelog of 1.0.128, in the hooks reference, the plugin
reference and issue `github/copilot-cli#5440`.

| Mechanism                                                         | Main agent at start                                | Subagents                | After compaction and resume           | Path scope          | State                                               |
| ----------------------------------------------------------------- | -------------------------------------------------- | ------------------------ | ------------------------------------- | ------------------- | --------------------------------------------------- |
| 1. `sessionStart` hook that returns `additionalContext`           | yes, shown by the [hook trial](hook-rule-trial.md) | no                       | runs at a new and a resumed session   | no                  | documented                                          |
| 2. `subagentStart` hook that returns `additionalContext`          | not applicable                                     | yes                      | per subagent                          | no                  | documented                                          |
| 3. Portable hooks of Agent Plugins 1.1, with `additional_context` | yes, by the specification                          | no, by the specification | not at a resume, by the specification | no                  | in Copilot CLI since 1.0.128; not tried             |
| 4. `com.github.copilot/rules/*.mdc` with `alwaysApply`            | yes in some reports, no in others                  | not documented           | not documented                        | yes, with `globs`   | the folder is documented; the behaviour has defects |
| 5. Hook that writes instruction files                             | not in the first session                           | not documented           | read at a new session                 | yes, with `applyTo` | writes outside the plugin; nothing removes them     |
| 6. Instructions of an MCP server                                  | only with a command line option                    | not documented           | not documented                        | no                  | changelog only                                      |

- The hooks reference states: "Only `additionalContext` is consumed for
  `sessionStart`", and for a subagent: "it is prepended to the subagent's first
  user message".
- The documentation and the changelog disagree on whether a
  `userPromptSubmitted` hook can add context.
- The plugin page of VS Code names "custom instructions" as "plugin rules". The
  file types were not read.

## Codex

Read in the Codex documentation and in the source of `openai/codex`.

| Mechanism                                               | Main agent at start                  | Subagents                      | After compaction and resume                              | Path scope | State                          |
| ------------------------------------------------------- | ------------------------------------ | ------------------------------ | -------------------------------------------------------- | ---------- | ------------------------------ |
| 1. `SessionStart` hook of a plugin that prints the text | yes                                  | with a `SubagentStart` hook    | matchers `startup`, `resume`, `clear`, `compact`, `fork` | no         | documented, and read in source |
| 2. `UserPromptSubmit` hook                              | yes, at every turn                   | not documented                 | yes                                                      | no         | documented                     |
| 3. Managed hook in `requirements.toml`                  | yes                                  | with a `SubagentStart` handler | as 1                                                     | no         | documented; trusted by policy  |
| 4. Hook that writes into an `AGENTS.md` file            | at the next run                      | not documented                 | not documented                                           | per folder | writes into a shared file      |
| 5. Instructions as a part of a plugin                   | no                                   |                                |                                                          |            | no such part exists            |
| 6. Instructions of an MCP server                        | no context block was found in source |                                |                                                          |            | read in source, in part        |

- The hooks page states: "Plain text on stdout is added as extra developer
  context".
- **A hook of a plugin does not run until the user reviews it.** The
  documentation states: "Installing or enabling a plugin doesn't automatically
  trust its hooks". A changed script needs a new review. A rule that a hook
  delivers is therefore absent until the user accepts the hook.

## opencode

Read in the documentation of version 2 and in the source of
`anomalyco/opencode`. Every mechanism needs plugin code; opencode has no hook
command.

| Mechanism                                                | Main agent at start                                      | Subagents            | After compaction          | State                                                          |
| -------------------------------------------------------- | -------------------------------------------------------- | -------------------- | ------------------------- | -------------------------------------------------------------- |
| 1. Session instruction entry, set by the plugin          | needs a session; no hook for a new session is documented | not found            | yes, stored per session   | experimental; a feature of opencode itself uses it             |
| 2. `context` hook that adds to the system text           | yes, at every request                                    | probably             | computed at every request | documented; an open issue reports that one provider ignores it |
| 3. An MCP server that the plugin adds, with instructions | yes, when the server has a visible tool                  | depends on the tools | announced again           | read in source                                                 |
| 4. The `instructions` array and the managed folder       | yes                                                      | not documented       | native                    | documented; this is what upskill writes today                  |

## Across the clients

- **One technique is common to Claude Code, Copilot CLI and Codex:** a hook at
  the start of a session that returns the rule text, with a second hook at the
  start of a subagent. Agent Plugins 1.1 defines the first as a portable hook.
- **The output form differs per client**, and one output cannot serve all:
  - Claude Code: plain text, or JSON with
    `hookSpecificOutput.additionalContext`.
  - Copilot CLI, legacy hook: JSON with `additionalContext`; plain text is
    ignored.
  - Agent Plugins 1.1: JSON with `additional_context`.
  - Codex: plain text, or JSON with `hookSpecificOutput.additionalContext`;
    output that looks like invalid JSON fails the hook.
- **No client removes files that a hook wrote.** A hook that copies rule files
  leaves them after the plugin is removed, on every client.
- **A path scope** is native only in the rules folder of a Copilot plugin, and
  only for `.mdc` files. On Claude Code, a hook after a tool call can imitate
  it.
- **opencode stays apart.** It needs plugin code, and the present output of
  upskill through the `instructions` array is the supported form.

## Proposed trial

The candidate for a design is: a hook at the start of a session and a hook at
the start of a subagent, with the output form of each client. The trial must
settle what the documentation leaves open.

| Question                                                                                       | Clients                         |
| ---------------------------------------------------------------------------------------------- | ------------------------------- |
| Does a subagent follow a rule that only the subagent hook delivers?                            | Claude Code, Copilot CLI, Codex |
| Does the rule hold after the compaction of a long conversation, and after `/clear`?            | Claude Code, Copilot CLI, Codex |
| Does a rule text written as an instruction pass, or must it be written as a statement of fact? | Claude Code                     |
| What happens to a rule text of more than 10,000 characters?                                    | Claude Code                     |
| What does the user see, and what does Codex do before the hook is trusted?                     | all three                       |
| Does a `.mdc` rule with `alwaysApply` in a Copilot plugin load in the current release?         | Copilot CLI                     |
| Does the portable hook of Agent Plugins 1.1 work as the legacy hook does?                      | Copilot CLI, Codex              |
| Does a hook after a tool call deliver a rule with a path scope?                                | Claude Code                     |
| For comparison: a hook that copies rule files. Same session or next? Subagents?                | Claude Code                     |
