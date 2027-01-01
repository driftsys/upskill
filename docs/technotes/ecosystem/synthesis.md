# Ideas to take

This note joins the findings of the [ecosystem studies](README.md). It states
the vision that the studies were compared against, places each tool, and lists
the ideas that upskill could take.

The note records proposals. The only decisions that it records are in the
section [Decisions of 2026-12-22](#decisions-of-2026-12-22). See the
[evidence snapshot](README.md#evidence-snapshot) for the limits of the evidence.

## Decisions of 2026-12-22

The project owner took these decisions in the discussion of 2026-12-22, after
all the studies. They replace the proposals of the other sections where the two
differ. This note is informative: each decision binds the work only when an
architecture decision record or the roadmap states it.

1. **The direction is accepted.** upskill keeps one source of the mix and
   releases it in the forms that the clients install by themselves. Direct
   deployment is for the content that no plugin carries.
2. **The command kind is dropped.** A command becomes a skill. The clients are
   moving the same way; see the [client study](#findings-of-the-client-study).
3. **Governance is postponed.** No policy file and no scanner are planned. The
   [demand study](#findings-of-the-demand-study) found little outside demand for
   them.
4. **`add` and `update` stay, with limited investment.** They receive fixes. A
   restore of a project from the lockfile and a check mode for CI are added if a
   user asks. Other new work goes to the author and release commands.

The reasons to keep `add` and `update`:

- opencode has no plugin format that carries content, so `add` is the only
  install route for it.
- A hook delivers a rule that is always active. A native rule file with a path
  scope comes only from `add`.
- Agent Plugins carries no agents.
- Some teams commit the installed files to the project and do not use plugins.
- Reproducible installs from a lockfile are the strongest outside demand that
  the [demand study](demand.md) found.

The rule to place a new idea: when the plugin system of a client can do it,
`pack` produces it; when it cannot, the idea belongs to `add`.

The removal of `add` and `update` is to be considered again only when three
conditions hold: rules delivered by hooks are released and hold in real use,
opencode has a plugin format that carries content, and no content of the project
owner is installed with `add`.

The next work is an architecture decision record for
[rules delivered from a plugin by hooks](rule-delivery-trial.md). The record
must start from the three records of the next section.

### Records that the studies did not take into account

The studies were written on a branch that was 25 commits behind `main`. Three
accepted records on `main` already decide parts of what this note proposes.
Where this note differs from them, the records are right about the present
state:

- [AD-0046](../../adr/0046-plugin-mvp-components.md), Decision 2, states that
  rules stay with `init` and that `pack` never renders a `RULE.md` as a hook. A
  decision to deliver rules by hooks amends that record.
- [AD-0047](../../adr/0047-plugin-first-setup.md) makes the plugin
  `upskill@metapowers` the setup path. The accepted direction continues that
  record; it is not a new start.
- [AD-0049](../../adr/0049-codex-project-rules-reader.md) decides the delivery
  of project rules for Codex: `add` writes one committed index file,
  `.upskill/codex-rules.md`, and one reader hook in the setup plugin prints the
  file at the start of a session. upskill never writes `AGENTS.md` for a rule.
  Every statement of this note about a section of `AGENTS.md` for the Codex
  adapter is therefore outdated.

AD-0049 gives a second design for the same problem, and the next record must
compare the two:

| Point                         | Rule text in the hook of each bundle plugin | Committed index and one reader hook (AD-0049)          |
| ----------------------------- | ------------------------------------------- | ------------------------------------------------------ |
| Install step in the project   | none                                        | `add` writes the index                                 |
| Two bundle plugins installed  | each gives its rules; a rule can come twice | one reader, each rule one time                         |
| Rules of the project reviewed | no, they come with the plugin               | yes, the team commits the index                        |
| Subagents                     | a second hook, as tried                     | not decided; the reader runs at the start of a session |
| After a clear                 | needs the source `clear`                    | the matcher is `startup` and `compact`                 |

The [trial of the techniques](rule-delivery-trial.md) agrees with the Codex
trials of AD-0049 on two points: a plugin hook does not run before the user
trusts it, and the Agent Plugins 1.0 manifest installs on Codex 0.179.0. It adds
that the 1.1.0 manifest is refused.

## The vision used for the comparison

The project owner stated the vision in the discussion of 2026-12-03 as three
goals:

1. **The mix.** An agent needs rules, skills, subagents, commands, hooks and MCP
   servers together. One kind alone is not enough. The unit is the bundle, and
   upskill gives it one standard format.
2. **Clean versioned deployment.** A version of a bundle arrives on each client,
   updates and is removed, and does not overwrite or collide with content that
   it does not own.
3. **Compatibility with the ecosystem.** Standard formats as input and as
   output, and operation beside the existing tools.

Two further statements from the same discussion:

- upskill builds and releases skillsets, and it also deploys them. The
  deployment tool is part of the product.
- upskill keeps its own schema, so that it does not depend on the plans of
  another project. It takes ideas from the tools that are best in each area.

## Where each tool stands

| Tool                                    | Mix                                     | Clean deployment                                                  | Compatibility                                                   | Authoring help                               | Governance                                   |
| --------------------------------------- | --------------------------------------- | ----------------------------------------------------------------- | --------------------------------------------------------------- | -------------------------------------------- | -------------------------------------------- |
| [APM](apm.md)                           | all kinds, transitive dependencies      | hashes per file, no overwrite, frozen install                     | reads plugins and marketplaces, MCP registry, own specification | none                                         | policy, approval, scan, CI gate              |
| [sx](sx.md)                             | all kinds, collections                  | lock per user; behaviour for files in a repository not documented | generates marketplaces for skills                               | type detection, benchmarks in an application | audit log; approvals hosted                  |
| [Tessl](tessl.md)                       | skills, rules, commands, hooks, MCP     | vendored or managed mode; edits `AGENTS.md` with a marker         | Agent Skills format, imports plugins                            | lint, scaffold, review, evaluations          | policy on install and publish, on paid plans |
| [Rulesync](rule-sync-tools.md)          | rules, commands, subagents, skills, MCP | overwrites by default; check mode                                 | import and convert for many clients                             | none                                         | none                                         |
| [Ruler](rule-sync-tools.md)             | rules; some skills and subagents        | overwrites after a backup                                         | none                                                            | none                                         | none                                         |
| [Skill installers](skill-installers.md) | skills only                             | copy                                                              | Agent Skills format                                             | `gh skill publish` validates                 | none                                         |
| upskill                                 | all kinds, bundles with `requires`      | ownership hashes, conflict detection, clean removal               | native plugins, skills.sh search, MCP; no import                | `new`, `lint`, `fmt`, `pack`                 | none                                         |

Findings:

- The mix is not unique to upskill. APM, sx and Tessl also package several
  kinds.
- Clean deployment is where upskill can be the best. Only APM is comparable.
- Authoring help is rare. Only Tessl has more, and it is a paid cloud service.
- Compatibility on input is the weakest point of upskill: there is no import.
- Governance is absent in upskill and is a funded market elsewhere.
- Installing one skill on one machine is a solved problem with three large
  vendors.

## Ideas, by goal

The column "Source" names the tool that the idea comes from. The column "Note"
links the study with the detail.

### Goal 1: the mix and its format

| Idea                                                                  | Source            | Change in upskill                                                             | Note                              |
| --------------------------------------------------------------------- | ----------------- | ----------------------------------------------------------------------------- | --------------------------------- |
| One canonical activation field for rules, with an override per client | Rulesync          | Compare the rule format of upskill with this model before the format is fixed | [rule delivery](rule-delivery.md) |
| A local evaluation with the item and without it                       | Tessl, sx         | A new command that uses the client of the user; no cloud                      | [evaluations](evals.md)           |
| An activation test for a skill                                        | Tessl             | Part of the evaluation command                                                | [evaluations](evals.md)           |
| A check against the Agent Skills specification                        | `gh skill`, Tessl | An addition to `lint`                                                         | [evaluations](evals.md)           |
| Refusal to write an agent when a permission field cannot be expressed | APM               | Review how `tools` and `model` are handled per client                         | [APM](apm.md)                     |
| Link rewriting between items                                          | APM               | Check the present behaviour, then decide                                      | [APM](apm.md)                     |

### Goal 2: clean versioned deployment

| Idea                                                   | Source                     | Change in upskill                                      | Note                                  |
| ------------------------------------------------------ | -------------------------- | ------------------------------------------------------ | ------------------------------------- |
| Rule delivery by a session-start hook in a plugin      | none; deferred in ADR-0044 | A trial per client                                     | [rule delivery](rule-delivery.md)     |
| A report of lost activation, per rule and per client   | none; unsolved by all      | An addition to `lint`, `add` and `pack`                | [rule delivery](rule-delivery.md)     |
| A marked section in shared files, by default           | Rulesync, Tessl            | A change to how shared files are written               | [rule delivery](rule-delivery.md)     |
| A check mode for CI                                    | Rulesync, APM              | `doctor --ci` or an equivalent                         | [governance](governance.md)           |
| A warning for the 32 KiB limit of the Codex file       | Rulesync                   | Part of the Codex adapter                              | [rule sync tools](rule-sync-tools.md) |
| A nested `AGENTS.md` or client folder for a path scope | Rulesync, sx, APM          | An input to the Codex adapter and to rule scope        | [rule delivery](rule-delivery.md)     |
| Approval of executables                                | APM                        | A new step before a hook or an MCP command is deployed | [governance](governance.md)           |
| Hidden-Unicode scan                                    | APM                        | An addition to `lint`, `add` and `pack`                | [governance](governance.md)           |
| `find` and `export-patch` commands                     | APM                        | New commands that read the lockfile                    | [APM](apm.md)                         |
| One shared `.agents/skills/` folder                    | APM, Tessl                 | Compare with the present output paths                  | [APM](apm.md)                         |
| A call to an external scanner                          | APM, Tessl                 | An option in `lint` or CI                              | [governance](governance.md)           |
| A policy file for sources and kinds                    | APM                        | Needs an ADR; a later step                             | [governance](governance.md)           |

### Goal 3: compatibility

| Idea                                              | Source         | Change in upskill                                                                   | Note                                                |
| ------------------------------------------------- | -------------- | ----------------------------------------------------------------------------------- | --------------------------------------------------- |
| One-time import of a Claude Code plugin           | APM, Tessl     | A new command; an allowlist of manifest keys; a namespace or a refusal on collision | [plugin import and export](plugin-import-export.md) |
| Import of existing client files                   | Rulesync, APM  | A new command that converts rule files and a hand-written `AGENTS.md`               | [rule sync tools](rule-sync-tools.md)               |
| Release in the standard skills layout             | Vercel, GitHub | An output adapter of `pack`                                                         | [plugin import and export](plugin-import-export.md) |
| Release as an APM package                         | APM            | A trial first, then an output adapter of `pack`                                     | [plugin import and export](plugin-import-export.md) |
| A report of what each release format cannot carry | none           | A rule for every output adapter                                                     | [plugin import and export](plugin-import-export.md) |

## Findings of the upskill audit

The [audit of upskill](upskill.md) read the code on the same criteria. It
changes four points of this note.

- **The rule format needs no redesign.** upskill already has one canonical
  activation field, `scope.paths`, with an override per client. The comparison
  with the `globs` model is done.
- **The marked section in shared files is not needed.** upskill never writes
  into `AGENTS.md`, `CLAUDE.md` or `.github/copilot-instructions.md`. This
  changes when the Codex adapter writes rules into `AGENTS.md`, because Codex
  has no rules folder. The marked section belongs to the Codex adapter.
- **The report of loss has one case with weight.** Agent tools are dropped for
  Copilot without a report, and this can widen the permissions of an agent.
  (Closed on 2027-01-01: every agent tool now has a Copilot name.) A rule with a
  path scope becomes always active on opencode, also without a report, but
  almost no rule uses a path scope today. A `lint` warning covers the second
  case. The report of loss is therefore a small addition and not a work package.
- **`add` installs no commands and no hooks.** Only a plugin carries them. A
  consumer who uses `add` gets a part of the mix. This is a gap against goal 1
  and goal 2. At v0.10.2, `add` reports the skipped items.

The audit was compared with v0.10.2 on 2026-12-21. No weakness that the audit
lists is fixed.

Smaller findings: `update --check` exits 0 when updates exist, `fmt` has no
check mode, `remove` leaves two registration entries in the project scope, and
`requires.version` is not enforced.

## Findings of the interoperability trials

The [interoperability trials](interop-trials.md) ran `npx skills`, `gh skill`
and APM on the metapowers repository. They change three points of this note.

- **A release in the standard skills layout already exists.** The three tools
  install the skills of a `skills/` folder with no change. No output adapter is
  needed for skills.
- **A release as an APM package is not needed for skills and agents.** APM
  installs both from the marketplace that `upskill pack --catalog` writes, also
  for Cursor. Hooks are lost without a message.
- **Committed plugin output is a compatibility defect.** A repository that holds
  `skills/` and `packed/` has each skill several times. `npx skills` keeps one
  copy without a message, and `gh skill` refuses the install. The generated
  `init` skill has a different content per plugin under one name. A unique name
  for `init` and a decision on where plugin output belongs are new items for the
  plugin distribution stage.

Smaller findings: every tool drops rules, bundles and hooks without a message,
`gh skill` installs the latest tag and not `main`, and its validation asks for a
`license` field in each skill.

## Findings of the hook trial

The [hook trial](hook-rule-trial.md) ran a rule through a session-start hook of
a plugin on Claude Code and on Copilot CLI.

- **The mechanism works on both clients.** The model received the rule text and
  followed both test rules in every run with the hook, and in no run without a
  rule.
- **The hook was as effective as a rule file** on both clients, for single
  prompts, in a small sample.
- **The clients need different hook output.** Claude Code takes plain text.
  Copilot CLI takes JSON with `additionalContext`.
- **On Claude Code, the rule held through a session of several turns and a
  compaction.** A hook with the matcher `startup` gives the text once. A hook
  with no matcher gives it again at a resume and after a compaction.
- **Open points.** The compaction of a long conversation, `/clear`, a session of
  several turns on Copilot CLI, and a limit on the size of hook output were not
  tried.

The result supports a plugin that carries the whole mix on these two clients:
`pack` could write the rules of a bundle into the plugin and deliver them by the
hook, in place of the `init` skill that runs `upskill add`. This is a design
decision for an ADR, because ADR-0044 deferred it. A rule with a path scope
cannot be delivered this way.

## APM 1.0.0

APM released v1.0.0 on 2026-12-18. The notes on [APM](apm.md) and
[governance](governance.md) list the changes. Four points concern this note.

- **APM is now a published standard.** OpenAPM 1.0.0 fixes the manifest, the
  lockfile and the policy format, with a compatibility guarantee. A release of
  upskill content in this format would now have a stable target. The decision to
  keep an own schema is not changed by this.
- **APM has an answer to team content and personal content.** The team declares
  its clients in the manifest. A developer adds a personal client that never
  enters the lockfile. upskill v0.10.0 has a different answer: the project
  manifest `upskill.toml` lists global bundles and client plugins that the team
  recommends, and each developer installs them. upskill installs nothing from
  that list and pins no version in it. See the [audit of upskill](upskill.md).
- **The distance in governance and in CI checks is larger.** APM now has a
  machine policy, layers, a check of stale compiled instructions, an inventory
  command and an update preview per kind. The small governance step of the
  proposed order stays small, and it covers less of what APM offers.
- **The interoperability results are unchanged.** APM 1.0.0 still installs the
  skills and the agent of a packed plugin, still resolves the Copilot CLI
  variant, and still drops the hook with no message.

## Findings of the client study

Six notes record where the clients and the standards are going:
[Claude Code](client-claude-code.md), [Copilot](client-copilot.md),
[Codex](client-codex.md), [opencode](client-opencode.md),
[the other clients](client-others.md) and [the standards](standards.md). They
are based on documentation, changelogs and issues, read on 2026-12-21.

- **The clients take over the distribution of plugins.** Claude Code, Copilot
  and Codex each have plugins, marketplaces, versions, updates, settings per
  project, and controls for an organization: allowlists of marketplaces, forced
  and blocked plugins. For content that a plugin can carry, an installer of a
  third party adds little on these clients. The governance that this note
  proposed for upskill is, for plugins, a feature of the clients.
- **A second plugin format exists: Agent Plugins.** Amazon, Cursor, Google
  DeepMind, Microsoft, OpenAI and Vercel maintain it. Codex, Copilot and Cursor
  read it. Claude Code does not. It carries skills, MCP servers and, since
  version 1.1.0, hooks. `pack` writes the Claude Code format and a Copilot CLI
  format that is now the legacy one. One output in the Agent Plugins format
  would reach three clients, Codex included.
- **No plugin standard carries the whole mix.** Rules and agents are outside
  Agent Plugins. Claude Code and Codex have no way to put a rule in a plugin.
  Copilot has a folder for it that does not work as specified. Cursor does carry
  rules in a plugin. The mix remains the place where upskill adds what the
  clients and the standards do not.
- **A rule with a path scope and an agent stay different per client.** Skills
  and rules with no scope are standard. Commands disappear: three clients state
  that a command is a skill.
- **The clients read the folders of each other.** Copilot CLI, opencode and
  Cursor read `.claude/skills` and `.agents/skills`. upskill writes one copy of
  a skill per client, so a client can see the same skill two or three times.
- **opencode changed with version 2.** Its configuration keys and its plugin
  interface are new. The opencode output of upskill needs a check.
- **A generic install covers the clients that upskill does not support** for
  skills, through `.agents/skills/`, and for rules with no scope, through an
  `AGENTS.md` section. This supports the decision to add clients on request.

### What the studies change in the direction

The studies point to one reading of the position of upskill. The clients and the
standards now cover the install, the versions, the updates and the controls of a
plugin. They do not cover the source of the mix, the rules, the agents, and the
difference between clients. upskill is strongest as the tool that keeps one
source of the mix and releases it in the forms that the clients install by
themselves, and that deploys directly only what no plugin carries.

Changes to the proposed order that follow:

1. **Rules in the plugin, by a hook.** The [hook trial](hook-rule-trial.md)
   shows that this works on Claude Code and Copilot CLI. It removes the main
   reason for a separate install step, and most of the `init` skill.
2. **An Agent Plugins output of `pack`**, before or with the Codex adapter. It
   replaces the legacy Copilot CLI output and serves Codex and Cursor.
3. **The Codex adapter** is then small: the plugin output, an `AGENTS.md`
   section with a marker for rules, and the agent files.
4. **One location per skill.** A decision on the copies of a skill, because the
   clients read several folders.
5. **Governance is reduced** to what the clients do not do: a record of what a
   project installed across clients, a check mode for CI, and the checks of
   content in `lint`. A policy file of upskill is not needed for plugins.
6. **The direct deployment by `add`** stays for rules, for agents, for opencode,
   and for teams that do not use plugins. Its weight in the product decreases.

These are proposals for the decision session. They record no decision.

## Findings of the demand study

The [demand study](demand.md) read issue trackers, download and file counts,
practitioner accounts and the repositories of upskill.

- **The proposals that have demand:** one source for several clients; a release
  as a plugin marketplace; rules in a plugin; an install that can be reproduced,
  with a restore from the lockfile; a manifest on the consumer side, which
  `upskill.toml` begins.
- **The proposals with little demand:** a policy file, a call to a scanner, the
  approval of executables, import commands, and the evaluation command. They
  move to the end of the order or leave it.
- **The public data shows no user of upskill other than the maintainer.** The
  most useful next evidence is a second team that uses upskill, and not a
  further study.
- **Three quarters of the recent issues of upskill are debt and bugs** that
  reviews found in the direct deployment commands. A smaller direct deployment
  lowers this cost.

### The order after all studies

1. Rules in the plugin: decide in an ADR. The
   [trial of the techniques](rule-delivery-trial.md) supports two hooks, one at
   the start of a session and one at the start of a subagent, on Claude Code,
   Copilot CLI and Codex. Two limits need a design answer: the size limit of a
   hook output on Claude Code, and the trust that Codex requires before a hook
   runs.
2. An Agent Plugins output of `pack`.
3. The Codex adapter on top of the two points above.
4. A restore of a project from the lockfile, and the growth of `upskill.toml`
   toward a manifest, if a user asks.
5. One location per skill.
6. A check mode for CI and a `lint` warning for a lost agent tool list. (The
   warning is not needed since 2027-01-01: Copilot output keeps every tool.)
7. A first outside user, in parallel with all of the above.

Left out unless a user asks: a policy file, a scanner, import, evaluations, and
more clients.

This is a proposal for the decision session. It records no decision.

## What is not proposed

- A consumer manifest with a frozen install. Project output is committed, and
  plugins are the main route for shared content, so a check mode covers the
  need. upskill v0.10.0 added a project manifest, `upskill.toml`, that holds
  settings and recommendations. [ADR-0048](../../adr/0048-project-manifest.md)
  states the intent to make it a declarative manifest, so this point is open
  again and belongs to the decision session.
- A hosted registry.
- Scopes by team or user identity, as in sx.
- Derivation of commands from prompts, and a separate compile step for rules, as
  in APM.
- More clients before a user asks for them.
- A security scanner of our own.

## Proposed order

1. Finish the plugin distribution stage of the present roadmap. Add the unique
   name of the generated `init` skill and the decision on where plugin output
   belongs.
2. The rules work: the hook trial, the loss report, the marked section, the
   check mode. Import of existing client files belongs here, because both
   concern content that is already in a repository.
3. Small governance: approval of executables, the hidden-Unicode scan, the CI
   check.
4. The Codex adapter. The hook trial of step 2 informs how rules and plugins fit
   together for Codex.
5. The evaluation command.
6. Release formats. The trials show that skills and agents already reach the
   other installers, so this step is reduced to what the trials found missing.

The order is a proposal for discussion.

## Open questions and trials

| Question                                                                                                              | How to answer it                                                                        |
| --------------------------------------------------------------------------------------------------------------------- | --------------------------------------------------------------------------------------- |
| Does a session-start hook deliver an always-active rule as well as a rule file does, on each client?                  | A trial per client, with a rule that has an observable effect.                          |
| Does a bundle repository in the recommended `skills/` layout install with `npx skills` and `gh skill` without change? | Install `driftsys/metapowers` with each tool.                                           |
| How much of a plugin that `upskill pack` writes survives an install by APM?                                           | Install the metapowers marketplace with APM for a client that upskill does not support. |
| Which controls on plugin marketplaces do Claude Code and Copilot offer to an organization?                            | Read the documentation of each client and run a trial.                                  |
| Does `upskill` rewrite or break relative links between items at deployment?                                           | Read the generation code and add a test.                                                |
| What does upskill do with `tools` and `model` on an agent when a client cannot express them?                          | Read the generation code per client.                                                    |
| How does the rule format of upskill differ from the `globs` model?                                                    | A comparison table against Rulesync, sx and APM.                                        |

## Positioning statement

A proposed sentence that covers the three goals:

> upskill packages the mix of rules, skills, agents, commands, hooks and MCP
> servers that an agent needs into one versioned skillset, and deploys it to
> every client without damage to existing content, in standard formats.
