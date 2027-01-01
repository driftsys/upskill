# Technical notes

These notes are informative. Requirements and architecture belong in the
[concern reference](../topics/README.md); decisions belong in
[ADRs](../adr/README.md). Note filenames identify their subject. Dates,
revisions, sources and limitations inside each note identify the evidence
snapshot; a stable name does not imply that external research remains current.

## Research

- [Ecosystem studies](ecosystem/README.md): studies of December 2026 of APM, sx,
  Tessl, the rule sync tools, the skill installers, the clients and the
  standards; trials of interoperability and of rule delivery from a plugin; a
  demand study; a synthesis with the decisions of 2026-12-22.

- [Codex CLI customization research](codex-client-research.md): where Codex
  0.172.0 loads rules, skills, agents, commands, hooks, MCP and LSP servers and
  plugins.

- [Codex project rules through a reader plugin](codex-rule-adapter-trial.md):
  reader hook trials on Codex 0.172.0 and the fresh-clone repeat on 0.179.0 with
  both plugin manifest layouts.

- [Bounded customization architecture decision](customization-baseline-adoption-decision.md):
  accepted A organizing baseline, explicit sharing and selection/lifecycle
  policies; native routes and production activation remain gated.

- [Copilot-local plugin exclusion profile](copilot-project-plugin-overlay-profile.md):
  source-backed, unexecuted proposal for a per-plugin local override after Q11b;
  matched masked/unmasked/remasked controls and a credit-gated process ceiling.

- [Customization delivery policy comparison](customization-delivery-policy-comparison.md):
  decision material after Q11b; separate outputs versus shared
  defaults/variants, four-client reader obligations, worked admission cases and
  mechanism gaps. AD-0041 subsequently selects the organizing baseline; exact
  paths and replacement entry gates remain undecided.

- [Project registration isolation](gate6-project-registration-isolation.md):
  Q11b observes automatic Copilot activation of a Claude-owned project plugin;
  clean baseline and post-removal, isolation FAIL and separate preservation
  failure.

- [Copilot native-name calibration](gate6-copilot-native-calibration.md): Q11b
  revised positive passes with provenance-bound native-name invocation. The
  completed [project registration cell](gate6-project-registration-isolation.md)
  records automatic activation and separate preservation failure.

- [Registration isolation calibration](gate6-registration-isolation.md): Q11b,
  Copilot 1.0.103; failed namespaced and exact-response positive on 2026-10-29.
  Owner registration and selector-free discovery controls were not run.

- [Cross-client package isolation](gate6-cross-client-package-isolation.md): Q11
  Claude activation of a Copilot-shaped package after calibration; Copilot's
  opposite direction remains blocked. Earlier failed positives remain retained.

- [Claude package scope overlap](gate6-claude-scope-overlap.md): Q10, Claude
  2.1.308; user-first overlap/removal PASS, with the initial HTTP 401 failure
  retained.
- [OpenCode explicit-path second retry](gate6-opencode-explicit-paths-retry.md):
  OpenCode 2.1.4 native positive stops at the provider free usage limit.
- [Codex package-owned agent registration](gate6-codex-agent-registration.md):
  Q7 native child boundary and plugin-only discovery controls on Codex 0.164.0.
- [Codex resume-only retry: failed positive](gate6-codex-resume-only.md): Q9
  retry on Codex 0.164.0; HTTP 401 blocks the positive and resume remains unrun.
- [OpenCode explicit-path retry](gate6-opencode-explicit-paths.md): Q5, OpenCode
  2.1.4; failed native positive, with downstream controls not run.

- [OpenCode current-route controls](gate6-opencode-current-routes.md): Q5,
  OpenCode 2.1.4; failed native positives, unrun component controls and rejected
  local-directory installation.

- [Claude unscoped rule hook controls](gate6-claude-rule-hooks.md): Q4, Claude
  2.1.308; startup, compaction and absence observations, with resume attribution
  limits.

- [Codex rule lifecycle controls](gate6-codex-rule-lifecycle.md): Q9, Codex
  0.164.0; repeated native bodies in a combined reopened-session/compaction
  window.

- [Copilot plugin component controls](gate6-copilot-plugin-components.md): Q3,
  Copilot 1.0.103; rules component failures at both scopes and bounded agent
  observations.

- [Claude managed-root controls](gate6-claude-managed-root.md): Q6, Claude
  2.1.308; local marketplace, fresh-session edit visibility and measured
  residue.

- [Copilot reader of restricted Claude agents](gate6-copilot-claude-agents-reader.md):
  Q2 catalog and real-child observations; restriction enforcement remains
  unqualified.
- [Session-start hook output in Claude Code and Copilot CLI](t2-session-notice-display.md):
  trial T2; documentation of both clients read on 2026-11-14; Claude Code
  2.1.308 in non-interactive mode: the model receives a plain line and
  `additionalContext`, does not mention them without being asked, and does not
  receive `systemMessage` (observed); Copilot CLI 1.0.112 in prompt mode: the
  repository hook runs only in a trusted folder, ignores a plain line, and gives
  the model `additionalContext` (observed); Claude Code 2.1.308 interactive
  terminal: only `systemMessage` is displayed (observed by the maintainer); both
  session-notice plugins print a set once when loaded from a directory (runs
  made before the rename and the last changes to the hook commands) and when
  installed through a marketplace (the plugin files of 2026-11-15, prompt mode,
  local marketplace directory); Copilot CLI 1.0.112 in prompt mode: the model
  reports the notice at the start of its reply when the context text asks for it
  (observed on 2026-11-18, 10 of 10 runs with a repository hook and 5 of 5 runs
  with the plugin loaded from a directory); a Copilot CLI plugin hook loads from
  `hooks.json` at the plugin root, starts in the plugin root and runs in an
  untrusted folder; Copilot CLI 1.0.112 interactive terminal, plugin with the
  request (2026-11-18): the model reported the notice in 0 of 3 runs and nothing
  on the screen showed it; the cause is not separated.
- [Trials of Copilot CLI plugin components](t4-copilot-plugin-component-trials.md):
  T4, Copilot CLI 1.0.112, 2026-11-24; a plugin skill is a slash command, the
  LSP file is `lsp.json`, rules in a plugin do not load, plugin MCP servers
  load, and four hook events add context text (`subagentStart` for the subagent
  only).
- [Smoke test of `upskill pack` output with a marketplace install](t3-pack-marketplace-smoke.md):
  Claude Code 2.1.308 and Copilot CLI 1.0.112, 2026-11-19; every check passed.
- [Smoke test of plugin output with a hosted git marketplace](t5-hosted-marketplace-smoke.md):
  T5, Claude Code 2.1.308 and Copilot CLI 1.0.116, 2026-11-28; every required
  check passed in both clients.
- [Smoke test of plugin rules with a hosted git marketplace](t6-plugin-rules-smoke.md):
  T6, Claude Code 2.1.358 and Copilot CLI 1.0.129, 2027-01-01; shared rules, a
  rule with a resource, a subagent, `/clear` and a rule that the project also
  holds; every case passed in both clients.
- [Copilot visibility of duplicate installs](t1-copilot-duplicate-visibility.md):
  T1, Copilot 1.0.109; a rule installed for Claude and Copilot is listed twice
  (observed); that it is applied twice rests on the model's own statement; the
  agent case is not determined.
- [Copilot reader of Claude rules](gate6-copilot-claude-rules-reader.md) — Q1,
  Copilot 1.0.103; plain rule read, paths variant fallback in a tool-free
  request.

- [Customization delivery choice evidence](https://github.com/driftsys/upskill/blob/archive/lifecycle-2026-11/docs/technotes/evidence/2026-10-23-delivery-choice/assessment.md):
  current skill experiments, verified retained native records and focused
  ownership checks; supports a proposal without claiming production
  qualification.

- [Shared customization roots and client adapters](shared-content-root-evaluation.md):
  alternative catalogs, compatibility exclusions and adoption controls.

- [Customization adapter capability refresh](customization-adapter-evidence.md):
  source-pinned client mapping and packaging evidence.
- [Updater plugin startup probes](updater-plugin-probes.md): partial
  installed-client evidence for issue #285.

- [Agent customization](agent-customization/README.md): client reports,
  standards and schema snapshots.
- [Documentation lifecycle comparison](agent-customization/documentation-refactor.md):
  historical audit and migration rationale.

## Static analysis

- [Rust CodeQL extraction coverage](codeql-rust-extraction.md): exact extraction
  diagnostics, conditional macro workaround and hosted verification boundaries.

## Filesystem qualification

- [Filesystem qualification validation](filesystem-validation.md): historical
  scope, source and destination checks.

## Execution and recovery validation

- [Guarded lifecycle application](m1-guarded-lifecycle-application.md):
  first-write backup and executor recovery integration.

- [M1 gate 4 validation evidence — 2026-10-15](m1-gate4-validation.md)
- [Guarded original-state backup validation](m1-guarded-backup-validation.md)

## State and lifecycle validation

- [Gate 6 Codex user rule session lifecycle observations](gate6-codex-user-session-controls.md):
  explicit resume policy, native compaction and failed duplicate-delivery
  control.

- [Gate 6 OpenCode user-configuration rule observations](gate6-opencode-user-rule-controls.md):
  local global configuration, paired removals and manual-settings preservation.

- [Gate 6 Codex user-registration rule observations](gate6-codex-user-rule-controls.md):
  ordinary hook trust, two-project native controls and selected preservation.

- [Gate 6 four-client skill coexistence observations](gate6-four-client-skill-coexistence.md):
  shared and installed-plugin resource routes, paired removals and frozen failed
  calibration controls.

- [Gate 6 Codex shared skills and runtime resources](gate6-codex-shared-resources.md):
  native skill expansion, relative reads, relocation and strict-output failures.

- [Gate 6 Codex project compaction observations](gate6-codex-compaction.md):
  retained native compaction, next-turn rule messages and preservation limits.

- [Gate 6 OpenCode shared skills and runtime resources](gate6-opencode-shared-resources.md):
  native relative-resource reads, missing-file controls and shared-route limits.

- [Gate 6 OpenCode policy-parity observations](gate6-opencode-policy-parity.md):
  child execution and path permission controls with unchanged declarations.

- [Gate 6 OpenCode child controls](gate6-opencode-child-controls.md): actual
  child execution, permission observations and calibration limits.

- [Gate 6 skill coexistence and duplicate observations](gate6-skill-coexistence-controls.md):
  bounded Claude/Copilot controls, failed expectations and helper preservation
  limits.

- [Gate 6 Claude skill-route observations](gate6-claude-skill-controls.md):
  bounded native, development and installed-plugin controls with configuration
  residue.

- [Gate 6 shared-skill and exclusion observations](gate6-shared-skill-controls.md):
  bounded Copilot invocation/resource controls and failed explicit isolation.

- [Gate 6 pinned profiles and reader inventory](gate6-plugin-profile-inventory.md)

- [Customization architecture reconciliation](customization-architecture-reconciliation.md)

- [Gate 6 native instruction discovery qualification](m1-gate6-native-qualification.md)

- [Gate 5 captured rule desired-set validation](m1-gate5-desired-validation.md)
- [Gate 5 selected-source resolution validation](m1-gate5-sources-validation.md)
- [Gate 5 reference reconciliation validation](m1-gate5-reference-validation.md)
- [Gate 5 reference removal validation](m1-gate5-retirement-validation.md)
- [Gate 5 selection validation — 2026-10-16](m1-gate5-selection-validation.md)
- [M1 Gate 5 combined-state validation](m1-gate5-state-validation.md)
- [Gate 5 upsert validation — 2026-10-16](m1-gate5-upsert-validation.md)
- [Per-owner contract validation](m1-owner-contracts-validation.md)
- [Explicit shared-output reconciliation validation](m1-shared-reconciliation-validation.md)
- [Read-only lifecycle inspection validation](m1-lifecycle-inspection.md)
- [Read-only lifecycle preview validation](m1-lifecycle-preview.md)
- [Captured lifecycle command adapter validation](m1-captured-lifecycle-commands.md)
- [Source-backed lifecycle command validation](m1-gate5-orchestration-validation.md)
- [Gate 5 final acceptance evidence](m1-gate5-final-acceptance.md)
- [Lifecycle state origin validation](m1-lifecycle-state-origin.md)

Validation records retain their individual revision and platform limits. They
are not proof of production activation or complete lifecycle qualification. The
library code and tests that the filesystem, execution, CodeQL extraction and M1
lifecycle and Gate 5 validation records describe were removed from `main` by
[AD-0042](../adr/0042-resteer-customization-delivery.md); each of those records
links to the branch `archive/lifecycle-2026-11`. Keep schema bytes, licenses and
provenance manifests together. Preserve the captured evidence that remains on
`main` and its hashes; update research explicitly when upstream contracts
change. Technical notes and evidence assets are outside the published book.

- [Gate 6 independent plugin fixture preparation](gate6-plugin-rule-probes.md) —
  Offline controls, bounded native installation observations and activation
  blockers.
- [Gate 6 authenticated project rule observations](gate6-authenticated-project-controls.md)
  — Bounded native controls; no profile qualification.

- [Codex plugin skill updates](gate6-codex-skill-updates.md) — Q8 on 0.164.0;
  source edits stay cached until native refresh.

- [Codex resume-only attribution](gate6-codex-resume-attribution.md): Codex
  0.164.0 adds one body per rule on resume, before compaction; recorded history
  only.

## Removed trial evidence

On 2026-11-13 the raw evidence of 28 trials was removed from `main`. The notes
in this directory remain and are the written results of those trials. The raw
evidence is preserved unchanged on the branch `archive/lifecycle-2026-11`, in
the same paths under `docs/technotes/evidence/`; links into the removed folders
point to that branch, and links into the thirteen remaining folders stay
relative.

Thirteen evidence folders remain in `docs/technotes/evidence/`:

- Codex trial results: `2026-10-23-gate6-codex-user-rules`,
  `2026-10-23-gate6-codex-user-sessions`, `2026-10-24-codex-rule-lifecycle` and
  `2026-10-25-codex-resume-attribution`.
- Evidence that the accepted records AD-0040 and AD-0041 rely on through their
  notes: `2026-10-25-opencode-explicit-paths-retry`,
  `2026-10-24-copilot-claude-rules-reader`,
  `2026-10-24-copilot-claude-agents-reader`, `2026-10-24-claude-rule-hooks`,
  `2026-10-24-codex-rule-lifecycle`, `2026-10-25-codex-resume-attribution` and
  `2026-10-21-gate6-shared-skill`.
- Evidence that a note links by a relative path:
  `2026-10-25-cross-client-package-isolation` (from
  `gate6-cross-client-package-isolation.md` and
  `gate6-plugin-profile-inventory.md`), `2026-10-30-q11b-registration-isolation`
  (from `copilot-project-plugin-overlay-profile.md`,
  `customization-delivery-policy-comparison.md` and
  `gate6-project-registration-isolation.md`) and `2026-10-30-q11b-native-name`
  (from `gate6-copilot-native-calibration.md`).
- The CodeQL baseline: `2026-11-04-codeql-rust-extraction`.
