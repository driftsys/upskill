# T6: smoke test of plugin rules with a hosted git marketplace

Status: run on 2027-01-01; every case passed in both clients. Clients: Claude
Code 2.1.358 and GitHub Copilot CLI 1.0.129, on macOS (Darwin 24.6.0). Model of
each client: `claude-sonnet-5-6` (Claude Code) and `claude-sonnet-5.6` (Copilot
CLI). Hosted marketplace: the public repository `driftsys/metapowers` at commit
`c924fa3`, plugins `metapowers`, `metapowers-core` and `gardenpowers` in version
0.2.4.

This is the smoke test of [AD-0050](../adr/0050-plugin-rules-through-hooks.md),
Decision 15, for Claude Code and Copilot CLI. The Codex part waits for the Codex
output of `pack`. The smoke test of the other plugin components is
[T5](t5-hosted-marketplace-smoke.md).

## Content under test

No fixture was needed, because the published plugins share rules:

| Rule                           | Plugins                         | Resource      |
| ------------------------------ | ------------------------------- | ------------- |
| `international-english`        | `metapowers`, `metapowers-core` | None          |
| `scope-discipline`             | `metapowers`, `metapowers-core` | None          |
| `sdd-working-memory-lifecycle` | `metapowers`, `gardenpowers`    | `wip-gate.sh` |
| `delegation-basics`            | `metapowers`                    | None          |
| `delegation-classes`           | `metapowers`                    | None          |

The three plugins hold eight rule hooks for five different rules. The script
`hooks/rule.sh` in each installed plugin was identical to `src/pack/rule.sh` at
commit `6fbf1f8`.

## Method

Each case is one session with one run, and no run was repeated. Each model
session had its own `TMPDIR`, so its marker files show which rules the hooks
printed. The model had to count and quote three sentences without a tool: the
note about the resource directory, which only the hook output holds, and the
first sentence of two other shared rules. A case passes when the marker files
and the answer of the model agree. For Claude Code, the hook events of the
stream-json output are a third source.

- **Copilot CLI.** The plugins were installed from the hosted marketplace into a
  separate `COPILOT_HOME`. This install records a content hash and no commit.
  Three sessions used prompt mode. `/clear` does not work in prompt mode, so
  that session was interactive, and a script controlled it through a
  pseudo-terminal.
- **Claude Code, hooks.** The plugins were installed from the hosted marketplace
  into a separate `CLAUDE_CONFIG_DIR`. Claude Code is not signed in there, so
  these runs used `/context` and `/clear`, which make no model call.
- **Claude Code, model.** The signed-in client loaded the same installed plugin
  directories with `--plugin-dir` and `--setting-sources project`. The home
  directory held files of two of the rules. The client did not load them because
  of `--setting-sources`, but the script finds them and prints nothing.
  Therefore `--settings` gave the hooks the variable `CLAUDE_CONFIG_DIR`, with
  which the script does not look in the home directory.

## Results

| Case                                            | Claude Code | Copilot CLI |
| ----------------------------------------------- | ----------- | ----------- |
| Two plugins share a rule: the model has it once | Pass        | Pass        |
| A rule with a resource: the model read the file | Pass        | Pass        |
| A subagent has each shared rule once            | Pass        | Pass        |
| After `/clear`, the model has each rule once    | Pass        | Pass        |
| The project also holds a rule                   | Pass        | Pass        |

- **Start.** Five hooks printed a rule and three printed nothing. The model
  quoted each of the three sentences once and read `wip-gate.sh` at the path
  that the note gives. One session covers the first two rows.
- **Subagent.** Five more markers had the agent identifier of the subagent. The
  subagent quoted each of the three sentences once.
- **Clear.** Both clients gave a new session identifier after `/clear`. The
  source in the hook input was `clear` in Claude Code and `new` in Copilot CLI.
  Five markers had the new session identifier. Asked after `/clear`, the model
  quoted each of the three sentences once in both clients.
- **Project rule.** The project held a file named as
  `sdd-working-memory-lifecycle`, with a code word. Four hooks printed a rule.
  The model found no note about the resource directory and gave the code word.

The Claude Code runs without a model call, with the installed plugins, gave the
same hook output: at the start and after `/clear`, five hooks printed a rule and
three printed nothing.

The test used eight model sessions. The four sessions of Claude Code reported a
total cost of about 0.32 USD.

## Limits

- On Claude Code, no model session used plugins in the installed state. The
  installed state was checked by the hook output only, at the start of a session
  and after `/clear`. The subagent, the project rule and the reading of the
  resource were not checked in the installed state.
- One run for each case, one model, macOS only.
- A model's statement about its own context is weak evidence. The marker files
  show what the hooks printed, not what the model received.
- Not tested: a compaction, a resumed session, two `/clear` within 10 seconds,
  Windows, and the execution of a resource script.
