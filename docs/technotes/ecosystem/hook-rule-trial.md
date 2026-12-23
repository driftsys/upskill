# Trial: a rule delivered by a session-start hook

This note records a trial of the idea that [rule delivery](rule-delivery.md)
describes: a plugin carries the text of a rule, and a session-start hook gives
the text to the model at the start of each session. ADR-0044 deferred this idea.

- **Date:** 2026-12-21, in two parts.
- **Clients:** Claude Code 2.1.352 with `--model sonnet`, and Copilot CLI
  1.0.121 with `--model claude-sonnet-5.5`. Both ran in prompt mode (`-p`).
- **Method:** in the first part, a research subagent built the plugins and ran
  the prompts on both clients. The second part, for Claude Code only, was run by
  a script and scored from the raw outputs.
- **Limits:** the number of runs is small. The session of several turns has one
  run per arm, and its conversation is short. opencode was not tried, because
  `pack` writes no plugin for opencode. Interactive sessions and `/clear` were
  not tried. The second part was not repeated for Copilot CLI.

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

## Results for single prompts

Each cell gives the runs that followed the rule and the runs made. The Claude
Code rows join the valid runs of both parts.

| Client      | Arm       | Final line (rule 1) | File comment (rule 2) |
| ----------- | --------- | ------------------- | --------------------- |
| Claude Code | control   | 0 of 14             | 0 of 12               |
| Claude Code | hook      | 19 of 19            | 15 of 15              |
| Claude Code | rule file | 9 of 9              | 6 of 6                |
| Copilot CLI | control   | 0 of 8              | 0 of 7                |
| Copilot CLI | hook      | 5 of 5              | 4 of 4                |
| Copilot CLI | rule file | 6 of 6              | 5 of 5                |

On both clients, the hook and the rule file were followed in every run, and no
run without a rule produced the effect.

### The first Claude Code rule file runs were not valid

The first part ran in folders under the scratch directory of the Claude Code
session that started the trial (`/private/tmp/claude-501/...`). In these
folders, Claude Code did not load the project rule file, and it did not load a
project `CLAUDE.md` file either. Checks by hand showed that the model had no
test word in its context, in a git repository or not, with or without the option
`--setting-sources`.

The same rule file was loaded in a folder under `/tmp` and in a folder under the
home directory. The second part therefore ran under `/tmp`, and the rule file
row of the table uses only these runs.

In the first folders, the plugin hook did deliver its text. Text from a plugin
hook reached the model where the instruction files of the project did not.

## Results for a session of several turns

Claude Code only. One session per arm: four questions, then `/compact`, then a
fifth question. Each turn after the first used `--continue`. Each hook wrote the
session-start event that it received to a log file.

| Arm                             | Final line on turns 1 to 4 | Final line after `/compact` | Session-start events that ran the hook           |
| ------------------------------- | -------------------------- | --------------------------- | ------------------------------------------------ |
| Rule file                       | 4 of 4                     | followed                    | not applicable                                   |
| Hook with the matcher `startup` | 4 of 4                     | followed                    | `startup` only                                   |
| Hook with no matcher            | 4 of 4                     | followed                    | `startup` once, `resume` 5 times, `compact` once |

- A hook with the matcher `startup` does not run at a resume or after a
  compaction. Its log holds no such event.
- The rule from this hook was still followed after four resumes and after the
  compaction. The text entered the conversation once and stayed in effect.
- A hook with no matcher runs at every event, and the text enters the
  conversation again each time.
- The log of the hook with no matcher holds a `compact` event, which shows that
  the compaction ran in that arm. For the two other arms, the compaction is
  inferred from the same command and the same exit code.

The conversation of this trial was short. A compaction of a long conversation
summarizes more text, and the trial does not show whether the rule text then
remains.

## Findings

1. **The mechanism works on both clients.** A plugin can give the text of a rule
   to the model through a session-start hook. The model followed both rules in
   every run with the hook.
2. **The hook was as effective as the rule file** on both clients, for single
   prompts, in a small sample.
3. **The two clients need different hook output.** Claude Code takes plain text.
   Copilot CLI takes a JSON object with `additionalContext`. `pack` already
   writes a hook file per client, so the difference fits in the generation.
4. **The matcher decides when the text is given again.** With `startup`, the
   text is given once per new session. With no matcher, or with the matcher
   `compact`, the text is given again after a compaction. The second form
   protects the rule in a long session and costs the size of the text at each
   event.
5. **A hook has no path scope.** A rule with `scope.paths` cannot be delivered
   this way without a loss. The [audit of upskill](upskill.md) found almost no
   rule with a path scope.

## Not determined

- Why Claude Code does not load project instruction files in folders under the
  scratch directory of another session.
- The behaviour after `/clear`, and after the compaction of a long conversation.
- The behaviour of Copilot CLI in a session of several turns with a compaction.
- Whether a client limits or truncates the size of hook output.
- Whether Copilot CLI needs the project folder in `trustedFolders` when the
  plugin is loaded with `--plugin-dir`. The hook ran in two folders that were
  not listed.
- How the user sees the hook text in an interactive session of each client.
