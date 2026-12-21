# Trial: a rule delivered by a session-start hook

This note records a trial of the idea that [rule delivery](rule-delivery.md)
describes: a plugin carries the text of a rule, and a session-start hook gives
the text to the model at the start of each session. ADR-0044 deferred this idea.

- **Date:** 2026-12-21.
- **Clients:** Claude Code 2.1.352 with `--model sonnet`, and Copilot CLI
  1.0.121 with `--model claude-sonnet-5.5`. Both ran in prompt mode (`-p`).
- **Method:** a research subagent built the plugins and ran the prompts. The
  rule file runs of Claude Code were repeated by hand, with checks of what the
  model had in context.
- **Limits:** the number of runs is small and differs per cell, because a script
  error used a part of the run budget. The baseline of Claude Code is not valid
  (see below). opencode was not tried, because `pack` writes no plugin for
  opencode. Interactive sessions, `/clear` and compaction were not tried.

## Design

One text holds two rules whose effect a script can detect:

1. End every reply with the exact final line `-- conv: zebra-41`.
2. Start every created file with a comment that contains `reviewed-by: kiln`.

Three arms per client, each run in a new folder:

- **Control:** no rule.
- **Rule file:** the text as a native rule file of the project.
  `.claude/rules/conventions.md` for Claude Code, and
  `.github/instructions/conventions.instructions.md` with `applyTo: "**"` for
  Copilot CLI.
- **Hook:** no rule file. A local plugin, loaded with `--plugin-dir`, whose
  session-start hook prints the text.

Three prompts: create a Python file (P1), answer a question with no file (P2),
create a shell script (P3).

## The hook that works

| Client      | Plugin files                                                             | Hook                                                                                  | Form of the output                                             |
| ----------- | ------------------------------------------------------------------------ | ------------------------------------------------------------------------------------- | -------------------------------------------------------------- |
| Claude Code | `.claude-plugin/plugin.json`, `hooks/hooks.json`, `rules/conventions.md` | `SessionStart`, matcher `startup`, `cat "${CLAUDE_PLUGIN_ROOT}/rules/conventions.md"` | Plain text on standard output reaches the model.               |
| Copilot CLI | `plugin.json`, `hooks.json`, a script, `rules/conventions.md`            | `sessionStart`, a script                                                              | The script must print JSON: `{"additionalContext": "<text>"}`. |

- On Copilot CLI, plain text on standard output did not reach the model. A log
  file showed that the hook ran, and the model reported no conventions. The JSON
  form worked.
- In a check run on each client, the model quoted the rule text and named the
  hook as its origin.

## Results

Each cell gives the runs that followed the rule and the runs made.

| Client      | Arm       | Final line (rule 1) | File comment (rule 2) |
| ----------- | --------- | ------------------- | --------------------- |
| Claude Code | control   | 0 of 11             | 0 of 10               |
| Claude Code | hook      | 13 of 13            | 11 of 11              |
| Claude Code | rule file | not valid           | not valid             |
| Copilot CLI | control   | 0 of 8              | 0 of 7                |
| Copilot CLI | hook      | 5 of 5              | 4 of 4                |
| Copilot CLI | rule file | 6 of 6              | 5 of 5                |

A second prompt in the same session, after a resume, with one run per cell:

| Client      | Arm       | Final line on the second reply |
| ----------- | --------- | ------------------------------ |
| Claude Code | hook      | followed                       |
| Copilot CLI | hook      | followed                       |
| Copilot CLI | rule file | followed                       |

On Copilot CLI the log file shows that the hook ran again at the resume. On
Claude Code the hook has the matcher `startup`, and the rule was followed after
`--continue`. Whether the hook ran again there was not observed.

### The baseline of Claude Code is not valid

In the trial folders, Claude Code did not load the project rule file. Checks by
hand showed:

- The model answered that no convention with the test words was in its context.
  This was the same in a folder that is a git repository, and with or without
  the option `--setting-sources`.
- A `CLAUDE.md` file with a test word in the same folder was not in the context
  either.
- The global rules of the user were in the context when `--setting-sources` was
  not given.

The cause was not determined. A probable cause is that the trial folders were
new folders that the user had never accepted as trusted. The first runs of this
arm followed the rule in 8 of 9 runs of P3 and in 0 of 10 runs of P1 and P2. The
P3 runs took longer, and the model named "your project rules" in a reply, so the
model probably read the file by its own action during the task. These runs do
not measure a rule file that the client loads.

One observation follows from this: in the same folders, the plugin hook did
deliver its text. Text from a plugin hook reached the model where the
instruction files of the project did not.

## Findings

1. **The mechanism works on both clients.** A plugin can give the text of a rule
   to the model through a session-start hook, and the model then followed both
   rules in every run of this trial.
2. **On Copilot CLI, the hook was as effective as the rule file** in this small
   sample: both were followed in every run.
3. **On Claude Code, the comparison with a rule file is open.** The hook was
   followed in every run. The rule file baseline needs a repeat in a folder
   where Claude Code loads project instructions.
4. **The two clients need different hook output.** Claude Code takes plain text.
   Copilot CLI takes a JSON object with `additionalContext`. `pack` already
   writes a hook file per client, so the difference fits in the generation.
5. **The trial does not cover a long session.** Text from a hook enters the
   conversation once. A rule file is an instruction that the client can load
   again. What remains of hook text after `/clear` or after compaction was not
   tried. The Claude Code hook events for these cases have their own matchers.

## Not determined

- Why Claude Code did not load the project instruction files in the trial
  folders.
- The behaviour after `/clear`, after compaction, and in a session of many
  turns.
- Whether a client limits or truncates the size of hook output.
- Whether Copilot CLI needs the project folder in `trustedFolders` when the
  plugin is loaded with `--plugin-dir`. The hook ran in two folders that were
  not listed.
- How the user sees the hook text in an interactive session of each client.
- The behaviour of a rule with a path scope. A hook has no path scope.
