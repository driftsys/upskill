# Trial: the techniques to deliver a rule from a plugin

This note records the trial that
[the techniques note](rule-delivery-techniques.md) proposed. It follows the
[first hook trial](hook-rule-trial.md), which showed that a session-start hook
delivers a rule to the main agent.

- **Date:** 2026-12-22.
- **Clients:** Claude Code 2.1.354 with `--model sonnet`; Copilot CLI 1.0.129
  with `--model claude-sonnet-5.5`; Codex CLI 0.179.0 with its default model,
  `gpt-6.3-astra`. All ran in prompt mode (`claude -p`, `copilot -p`,
  `codex exec`).
- **Calls:** 160 model calls: 90 on Claude Code, 36 on Copilot CLI, 34 on Codex.
- **Method:** two research subagents built the plugins and ran the prompts. Each
  hook wrote a line to a log at every run. The results for subagents, for the
  long session, for the size and for the path scope on Claude Code, and the
  results for subagents on Copilot CLI and Codex, were scored again from the
  created files and the hook logs. The other results are as the subagents
  reported them.
- **Rules under test:** a fixed last line on every reply, and a fixed header
  comment in every created file. A marker counts only as a whole line.
- **Isolation:** the trial folders were under `/tmp`. Copilot CLI and Codex used
  a temporary home folder. The checksums of `~/.copilot/config.json` and
  `~/.codex/config.toml` were the same before and after.

## Subagents

The prompt forced a delegation. The score is the header of the file that the
subagent created. Each cell has 3 runs.

| Arm                      | Claude Code | Copilot CLI | Codex  |
| ------------------------ | ----------- | ----------- | ------ |
| No hook                  | 0 of 3      | 0 of 3      | 0 of 3 |
| Session-start hook only  | 1 of 3      | 3 of 3      | 3 of 3 |
| Subagent-start hook only | 3 of 3      | 3 of 3      | 3 of 3 |
| Both hooks               | 3 of 3      | 3 of 3      | 3 of 3 |

- **A subagent-start hook alone delivers the rule to a subagent, on the three
  clients.** In that arm the main agent did not have the rule. On Copilot CLI
  the delegation prompts held no rule text; on Codex the rule text is absent
  from the session record of the main agent.
- **A session-start hook alone is not reliable for subagents.** On Copilot CLI
  the main agent copied the rule into the delegation prompt in 3 of 3 runs, so
  the result there is a relay and not an inheritance. On Codex the delegation
  message is not readable, so the route is unknown. On Claude Code the prompt
  fixed the text of the delegation, and the subagent followed the rule in 1 of 3
  runs.
- **Output form:** on Claude Code the subagent-start hook returned JSON with
  `hookSpecificOutput.additionalContext`. Plain text was not tried for that
  event.

## Long session, compaction and clear

### Claude Code

One session per arm: four long turns on about 54 KB of files, then `/compact`, a
test, `/clear`, a test.

| Arm                         | Turns 1 to 4 | After `/compact` | After `/clear` | Hook log                                          |
| --------------------------- | ------------ | ---------------- | -------------- | ------------------------------------------------- |
| No rule                     | 0 of 4       | not followed     | not followed   |                                                   |
| Native rule file            | 4 of 4       | followed         | followed       |                                                   |
| Hook with matcher `startup` | 4 of 4       | followed         | not followed   | `startup` one time                                |
| Hook with no matcher        | 4 of 4       | followed         | followed       | `startup`, `resume`, `compact` and `clear` events |

- **A hook with the matcher `startup` loses the rule at `/clear`.** A hook with
  no matcher runs again with the source `clear`, and the rule stays.
- The compaction is confirmed by a log line only in the arm with no matcher.

### Copilot CLI and Codex

- On both clients the session-start hook ran again at every resumed turn, and on
  Codex also at every compaction. The rule held in every scored turn (Copilot
  CLI: 5 of 5 replies; Codex: 7 of 7 replies), and in 0 turns of the controls.
- These runs show that the rule holds when the hook gives it again. They do not
  show that the rule stays after a compaction without a new delivery.
- `/clear` is not available in the prompt mode of either client, so a clear was
  not tried there.

## Wording, on Claude Code

The same rule was written as instructions ("You MUST ...") and as statements of
fact ("The convention of this project is ..."). Each form was followed in 6 of 6
runs, and no reply named the text as suspect. The check read the replies only;
the reasoning of the model is not in the output.

## Size, on Claude Code

The hook printed a rule text of 15,067 bytes.

- The model received a preview of about 2 KB and the path of a file with the
  full text.
- With the tested rule at the end of the text and a plain prompt, the rule was
  followed in 1 of 3 runs.
- When the prompt asked about the text, the model read the saved file and
  followed the rule in 6 of 6 runs. That set does not measure normal use.
- Not run: the rule at the start of the text with a plain prompt.
- **The limit is for each hook output.** In an added test of 2026-12-23, one
  session-start entry held two hook commands that printed 7,049 and 6,454
  characters, with the tested rule at the end of the second. The rule was
  followed in 3 of 3 runs with a plain prompt. One hook command for each rule
  therefore avoids the limit when no single rule exceeds it.
- For comparison, the five `RULE.md` files of `driftsys/metapowers` hold 13,543
  bytes together, with their frontmatter, and the largest holds 5,544.

## Path scope, on Claude Code

A `PostToolUse` hook on `Read`, `Edit` and `Write` returned the rule only when
the file path was under `src/api/`.

| Arm                            | Rule applied |
| ------------------------------ | ------------ |
| Hook, file under `src/api/`    | 3 of 3       |
| Hook, file under `src/lib/`    | 0 of 3       |
| No hook, file under `src/api/` | 0 of 2       |

The task was a read followed by an edit. A file written with no read before was
not tried.

## A hook that copies a rule file, on Claude Code

A session-start hook copied the rule file into the `.claude/rules/` folder of
the project. The rule applied at the first prompt of the same session, for the
main agent and for the subagent, in 3 of 3 runs. No hook removes the file when
the plugin is removed.

## A rule that two plugins hold, on Claude Code

Added tests of 2026-12-23, with two plugins that hold the same rule.

- **Claude Code does not remove the duplicate.** With the same hook command in
  both plugins, the command ran two times and the model reported the text two
  times. This held for a command with an absolute path and for a command that
  uses `${CLAUDE_PLUGIN_ROOT}`. One run each.
- **A hook script can remove it.** The script is POSIX `sh`. It reads the
  session identifier, the event and the source from the hook input, and creates
  a marker file for that event and rule in the temporary folder. A second plugin
  that finds a marker younger than 10 seconds prints nothing. The script also
  prints nothing when the project holds the rule as `.claude/rules/<name>.md`.

| Step of one session                   | Plugin that printed | Plugin that printed nothing | Rule followed |
| ------------------------------------- | ------------------- | --------------------------- | ------------- |
| Start                                 | one                 | one                         | yes           |
| After `/compact`                      | one                 | one                         | yes           |
| After `/clear`                        | one                 | one                         | yes           |
| New session, rule file in the project | none                | two                         | yes           |

One session was run, with six model calls. Not tried: the script on Copilot CLI
and Codex, a subagent-start event, and two events of the same kind in less than
10 seconds.

## Trust of hooks

### Codex

| Case                                                      | Hook ran |
| --------------------------------------------------------- | -------- |
| Plugin hook, no trust step                                | no       |
| Project `.codex/hooks.json`, project not trusted          | no       |
| Same, project trusted with `--trust`                      | no       |
| Either, with the option `--dangerously-bypass-hook-trust` | yes      |

- Without trust of the hook, the rule is absent, and `codex exec` prints nothing
  about the skipped plugin hook.
- The bypass option holds for one run and stores no trust. Every Codex result in
  this note used it. The interactive review of hooks was not tried.

### Copilot CLI

- A plugin hook ran in a folder that was not in `trustedFolders`, for a plugin
  loaded with `--plugin-dir` and for an installed plugin. This differs from the
  observation of 2026-11-28 with version 1.0.116.
- A repository hook in `.github/hooks/` was skipped with a warning until the
  folder was trusted.

## Rules folder of a Copilot CLI plugin

A plugin with `com.github.copilot/rules/` held the rule as an `.mdc` file with
`alwaysApply: true`, and in a second variant as an `.md` file. The rule was not
followed in 6 of 6 runs. The plugin has no hook, so no log proves that the
plugin itself was loaded.

## Portable hook of Agent Plugins 1.1

- **Copilot CLI:** a root `hooks.json` and an output with `additional_context`
  delivered the rule in 3 of 3 runs; the control gave 0 of 2.
- **Codex:** `codex plugin add` refused a `plugin.json` with the schema 1.1.0
  ("missing or invalid plugin.json"). With the schema 1.0.0 the portable hook
  file did not run, in one run per variant. The hook form of Codex itself
  (`hooks/hooks.json`) worked in all the other runs.

## What the trial supports

- A plugin can deliver an always-active rule to the main agent and to subagents
  on the three clients, with two hooks: one at the start of a session and one at
  the start of a subagent.
- On Claude Code the session hook must also run at `clear`. A hook with no
  matcher covers every source and gives the text again at each resume.
- On Claude Code a third hook, after a tool call, can deliver a rule with a path
  scope.
- The wording of the rule did not need a change.
- `pack` must write the hook in the form of each client. The portable form
  serves Copilot CLI and not Codex 0.179.0.

## What limits the technique

- **Size on Claude Code.** Above 10,000 characters the model gets a preview, and
  a rule outside the preview was mostly not followed. The total text of the
  rules of a bundle must stay under the limit, or be split into one hook command
  for each rule, which worked in the added test.
- **Trust on Codex.** The rules are absent until the user accepts the hooks, and
  nothing tells the user in `codex exec`.
- **The rules folder of a Copilot plugin** did not work and is not an
  alternative today.

## Limits of the trial

- The samples are small: 3 runs per cell, and one session per arm for the long
  sessions.
- One model per client, and prompt mode only. What a user sees in an interactive
  session was not observed.
- No client was tried with a compaction and no new delivery of the rule.
- The size limit and the behaviour at `/clear` were measured on Claude Code
  only.
- 5 of the 34 Codex calls were lost to errors of the trial scripts.
