# Rule delivery

A rule is guidance that a client loads without a request from the model: always,
or when a file matches a path pattern. This note compares how the tools deliver
rules. It draws on the notes for [APM](apm.md), [sx](sx.md), [Tessl](tessl.md)
and the [rule sync tools](rule-sync-tools.md). See the
[evidence snapshot](README.md#evidence-snapshot) for the limits.

## Why rules are the hard kind

- A skill, an agent or a command is one file or folder that one item owns. A
  rule often goes into a file that people also write by hand: `CLAUDE.md`,
  `AGENTS.md`, `.github/copilot-instructions.md`.
- Clients differ in what they can express. Some have a folder with one file per
  rule and a path pattern. Some read one root file only.
- A native plugin cannot carry a rule that is always active.

## The three mechanisms

Every tool studied uses the same three mechanisms.

### 1. One file per rule, where the client has a rules folder

One activation field in the source is translated for each client.

| Tool     | Source field                         | Claude Code                            | Copilot                                                      | Cursor                                                   |
| -------- | ------------------------------------ | -------------------------------------- | ------------------------------------------------------------ | -------------------------------------------------------- |
| APM      | `applyTo`                            | `.claude/rules/<name>.md` with `paths` | `.github/instructions/<name>.instructions.md` with `applyTo` | `.cursor/rules/<name>.mdc` with `globs` or `alwaysApply` |
| sx       | `globs`                              | the same                               | the same                                                     | the same                                                 |
| Rulesync | `globs`, with an override per client | the same                               | the same                                                     | the same                                                 |
| Tessl    | none; rules are always active        | not used                               | not found                                                    | one `.mdc` file per plugin                               |

### 2. One root file, where the client has no rules folder

| Tool     | What it does for Codex and similar clients                                                                                                  |
| -------- | ------------------------------------------------------------------------------------------------------------------------------------------- |
| APM      | `apm compile` writes all rules into `AGENTS.md`. A rule for one directory goes into the `AGENTS.md` of that directory.                      |
| sx       | Writes `.sx/rules/<name>.md` and an import line in `AGENTS.md`.                                                                             |
| Rulesync | Folds the rules into `AGENTS.md`, or into a nested `AGENTS.md` when the rule names a subproject path. Warns near the 32 KiB limit of Codex. |
| Ruler    | Joins all rules into `AGENTS.md`.                                                                                                           |
| Tessl    | Writes `.tessl/RULES.md` and a marked reference in `AGENTS.md`.                                                                             |

A rule with a path pattern loses the pattern when it is folded into a root file.
The rule becomes always active, or its pattern stays as text that the client
does not enforce. No tool reports this loss for each rule.

### 3. A shared file that people also write by hand

| Tool     | Behaviour                                                                                                                                                                                                                                   |
| -------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| APM      | Never overwrites a file without its generated marker in the first five lines. It warns and keeps the hand-written file. For Claude Code, a hand-written `CLAUDE.md` without `@AGENTS.md` makes the compiled rules invisible, and APM warns. |
| Rulesync | Overwrites by default. An option keeps the text outside two markers.                                                                                                                                                                        |
| Ruler    | Overwrites after a backup copy. Uses a heuristic to tell its own output from hand-written text.                                                                                                                                             |
| Tessl    | Appends one marked reference line.                                                                                                                                                                                                          |
| sx       | Adds an import line. The detail was not read.                                                                                                                                                                                               |

## Rules and plugins

No tool studied delivers rules through a native plugin.

| Tool    | How rules reach a consumer who uses plugins                                                                                                                                                                                                                          |
| ------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| sx      | Not through the plugin. The documentation states that rules need `sx install`.                                                                                                                                                                                       |
| Tessl   | Through its own install, a generated file and a reference.                                                                                                                                                                                                           |
| APM     | Through `apm install` and `apm compile`. `apm pack` puts `instructions/` in the bundle, but a client does not load them from a plugin.                                                                                                                               |
| upskill | The packed plugin has an init command. The command tells the model to run `upskill add <source> <bundle> --kind rule --project`. See [ADR-0044](../../adr/0044-plugin-output-of-a-bundle.md). The same ADR lists "deliver rules through a session hook" as deferred. |

Rules are therefore the one kind that requires a tool on the machine of the
consumer, or a step in the repository of the consumer.

## Other points

- **opencode:** it does not scan a rules folder. Rulesync and sx register each
  rule file in the `instructions` array of `opencode.json`. upskill does the
  same in the global scope. APM gives opencode no rule file per rule.
- **Scope by path:** sx writes into a nested client folder. Rulesync and APM
  write a nested `AGENTS.md`.
- **Global rules:** Rulesync writes the root file of each client under the home
  directory. Cursor has no global rules. Windsurf stores global rules in one
  file with another format, and APM excludes it.
- **Order between sources:** when several sources write the same root file, the
  order follows declaration or discovery. No tool has an explicit priority
  field.
- **Ownership:** only APM records a hash of each deployed file. The rule tools
  find a difference by a new generation and a comparison.

## What no tool solves

1. A report, per rule and per client, of activation that is lost or reduced.
2. Safe handling of hand-written text in shared files as the default behaviour.
3. Delivery of a rule that is always active through a native plugin.
4. An explicit order between rules from several sources in one root file.
5. A common source format for rules. Each tool has its own.

## Options for upskill

- **A trial of rule delivery by a session-start hook.** A plugin would inject
  the text of its always-active rules as context at the start of a session. This
  would make a plugin carry its own rules. The trial must check, per client,
  that the injected text is followed as a rule file is followed, and what the
  user sees. A rule with a path pattern cannot be delivered this way.
- **A loss report.** `lint`, `add` and `pack` would state which rule loses its
  path pattern on which client.
- **A marked section in shared files.** Text outside the markers is never
  changed.
- **A check mode for CI.** upskill already records ownership hashes, so the
  check can compare recorded files and does not need a new generation.
- **A comparison of the rule format** of upskill with the `globs` model of
  Rulesync, before the format is fixed.

These are options, not decisions. The [synthesis](synthesis.md) lists them with
the other ideas.
