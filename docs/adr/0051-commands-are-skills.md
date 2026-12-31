# AD-0051 — Commands are skills, and the plugin gives the name prefix

Status: **accepted**. Date: 2026-12-30. Amends
[AD-0046](0046-plugin-mvp-components.md), Decisions 1, 8 and 11 and its other
statements about the command kind, [AD-0047](0047-plugin-first-setup.md),
Decisions 5 and 8 and its consequences for existing installs, and one sentence
of [AD-0002](0002-portable-content-format.md) (Decision 4). The direction is in
[the synthesis of the ecosystem studies](../technotes/ecosystem/synthesis.md#decisions-of-2026-12-22).

Epic: [#291](https://github.com/driftsys/upskill/issues/291).

All decisions are implemented. The seven skills of the bundle `upskill` follow
Decision 7: they no longer have the prefix `upskill-`.

## Context

AD-0046 added the item kind `COMMAND.md`. `pack` renders it as a skill that only
the user can call, and `add` and `update` skip it. The kind has these problems:

- The output is already a skill. With upskill 0.11.0, a `COMMAND.md` and a
  `SKILL.md` with `disable-model-invocation: true` and the same content gave the
  same Claude Code output, apart from the name. For Copilot CLI, the skill kept
  `argument-hint` and the command lost it.
- `add` installs the skill for Claude Code, Copilot and opencode. It installs no
  command.
- The kind always blocks the model from calling the item. In most cases the
  author wants both the user and the model to be able to call it.
- Three clients state that a command is a skill (see the
  [client study](../technotes/ecosystem/synthesis.md#findings-of-the-client-study)).

No `COMMAND.md` exists in `driftsys/metapowers`. In this repository only two
test fixtures use the kind.

A command is called by its name, so the name matters more than the kind. Claude
Code and Copilot CLI show a plugin skill as `/<plugin>:<name>`
([technote T4](../technotes/t4-copilot-plugin-component-trials.md), trial 1, and
[technote T5](../technotes/t5-hosted-marketplace-smoke.md), checks C9 and P9).
The convention before this record also put a prefix in the item name, so the
user saw the prefix two times: `/upskill:upskill-writing-rules`. The
`superpowers` plugin has no prefix in its item names:
`/superpowers:writing-plans`.

## Decision

### Commands

1. **The command kind is removed.** `COMMAND.md`, `items.commands`,
   `upskill new command`, and the parts of `lint`, `fmt`, `pack`, `add` and
   `update` that handle them are deleted. A command is written as a `SKILL.md`.
2. **Both the user and the model can call a skill by default.** The author
   writes a `description` that tells the model when to use the skill.
3. **`disable-model-invocation: true` is optional.** It is documented for a
   skill that only the user should start, for example one that publishes or
   deletes something. `argument-hint` is documented beside it. Both fields
   already pass through unchanged, so no code is added.
4. **A skill body may hold `$ARGUMENTS`.** Section 5.5 of the content format
   prohibits this variable in text that reaches every client, except in the body
   of a command. That exception moves to skills, and the renderer keeps the
   variable unchanged. The ban on `$ARGUMENTS` in AD-0002 no longer applies to
   skills.
5. **No migration.** A directory that holds only `COMMAND.md` is no longer an
   item, and no message names the old kind. The change is breaking and is marked
   as such in the changelog.
6. **The two fixtures become skills** with `disable-model-invocation: true`, so
   the tests continue to cover a user-only skill in `pack` output.

### Names

7. **The plugin name is the prefix.** `pack` names the plugin after the bundle,
   and the client adds that name. The name of a skill or an agent does not
   repeat the bundle name: `writing-rules` in the bundle `upskill` is called as
   `/upskill:writing-rules`. The generated skill `<bundle>-plugins` of
   [AD-0050](0050-plugin-rules-through-hooks.md) keeps its name.
8. **A name states the action,** as in `writing-rules` or
   `reviewing-a-pull-request`. A single general noun such as `rules` is avoided.
9. **A family prefix is used only for a group inside a bundle,** as in
   `tech-diagramming-d2` and `tech-diagramming-plantuml`. It names the subject
   and not the bundle.
10. **A bundle name is short and stable,** because the user types it in each
    call.
11. **Rules and hooks keep a free choice.** No user calls them by name.
12. **The convention is a recommendation.** `lint` does not check it.

The skills of the bundle `upskill` are renamed to follow Decision 7:
`upskill-writing-rules` becomes `writing-rules`, and the other six lose the same
prefix. The hook `upskill-setup` keeps its name (Decision 11). As in Decision 5,
no alias and no migration exist.

## Consequences

- `add` writes a skill under its own name, without a plugin prefix. Two sources
  can therefore supply the same name more often. `add` already refuses to
  replace an item of another source.
- `--as <alias>` solves such a conflict only if the generated `name` follows the
  alias. Up to upskill 0.11.0 it changed the directory and the recorded name,
  but the generated `SKILL.md` kept the original `name`, and Copilot CLI then
  listed only one of the two skills (observed on 2026-12-30 with Copilot CLI
  1.0.129 and upskill 0.10.2, in the review of this record). This is corrected
  before the skills of the bundle `upskill` are renamed.
- opencode receives content only through `add`, so its users see the name
  without a prefix.
- A plugin holds the items of its whole `requires` closure. An item of a
  required bundle therefore shows the name of the plugin that the user
  installed.
- `HOOK.md` is the only remaining kind that only `pack` writes.

## Not verified

- Whether opencode obeys `disable-model-invocation`. If it does not, its model
  can start a skill that is meant only for the user.
- Whether opencode and Copilot replace `$ARGUMENTS` in the body of a skill that
  `add` installed.

## Alternatives considered

- **Keep the kind and let the model call it.** Rejected: it would then be a
  second name for a skill, with fewer clients.
- **A portable `user-only` field.** Rejected: `disable-model-invocation` already
  reaches the output of each client.
- **Keep a prefix in each item name.** Rejected: plugins are the main delivery
  route, and there the prefix appears two times.
- **Keep the prefix in the source and let `pack` remove it.** Rejected: one
  skill would have two names, and a reference to it in the text of another item
  would be wrong in one of the two forms.
- **Let `add` put the bundle name before each item name.** Rejected: it has the
  same problem of two names, and it needs new code in a route with limited
  investment.
