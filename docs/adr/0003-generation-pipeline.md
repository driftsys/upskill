# SSOT-to-client generation pipeline

**Status**: Proposed (2026-05-01)

## Context

[ADR-0002](0002-portable-content-format.md) defines the portable on-disk format.
This ADR addresses how SSOT becomes per-client output: paths, frontmatter
mapping, ancillary file handling, and the formatting guarantee required by the
spec.

Generation must be cheap (so it can run on every install/update), deterministic
(idempotent across re-runs), and produce output that passes markdown linting
without manual touch-up.

## Decision

### On-the-fly generation, not committed `dist/`

SSOT → per-client output happens on the developer's machine when they run an
install or update command. No CI generation step. No committed `dist/`
artifacts. Per-developer client detection works because generation runs locally.

Transform cost is negligible (milliseconds per item). Committing generated
output produces diff noise on every item change and makes per-developer client
targeting impossible.

### Embed `dprint-plugin-markdown`, exact-pinned at `=0.21.1`

`dprint-plugin-markdown` is added as a direct Rust crate dependency with an
exact version requirement (`=0.21.1`, not caret). Bumps are deliberate, each
gated on re-running golden-file fixtures. `dprint.json`'s WASM plugin pin is
aligned with the embedded crate version so contributors running `just lint` see
the same output as CI.

This decision originated as the Phase 0 spike outcome under ADR-0001 and moves
here as part of the umbrella refactor.

**Rationale.**

- Output is byte-identical to the `dprint` CLI on the 36 KB
  `docs/format-spec.md` test.
- Byte-identity holds across 4 minor versions (`0.17.8` → `0.21.1`, ~18 months
  apart) — formatter is effectively output-stable even though the API isn't.
- Marginal binary cost is ~+1 MB after dep overlap — inside the architecture
  target (~2-3 MB).
- Removes the `dprint` CLI as a runtime dep for upskill users.

**Phase 1 implementation notes.**

- Real signature:
  `format_text(text: &str, config: &Configuration, callback: impl FnMut(...) -> Result<Option<String>>) -> Result<Option<String>>`.
- `Ok(None)` means "input was already canonical, hand it back as-is" — must not
  be misread as "no output." A naive `unwrap()` will panic on already-formatted
  files.
- Default `text_wrap` is `Maintain`. `line_width` alone does not trigger
  re-wrapping; set `TextWrap::Always` to wrap.
- Pass `|_, _, _| Ok(None)` for the code-block callback to leave fenced blocks
  untouched.

### Per-client output paths and frontmatter mapping

Per format-spec §7:

| Item kind | Claude Code                             | Copilot                                                       | opencode                                           |
| --------- | --------------------------------------- | ------------------------------------------------------------- | -------------------------------------------------- |
| Rule      | `.claude/rules/<name>.md` with `paths:` | `.github/instructions/<name>.instructions.md` with `applyTo:` | `.agents/rules/<name>/RULE.md` (canonical-store)   |
| Skill     | `.claude/skills/<name>/SKILL.md`        | `.github/skills/<name>/SKILL.md`                              | `.agents/skills/<name>/SKILL.md` (canonical-store) |
| Agent     | `.claude/agents/<name>.md`              | `.github/agents/<name>.agent.md`                              | `.opencode/agents/<name>.md`                       |

In the global scope (root `$HOME`), Copilot content is written to the personal
directories of Copilot CLI instead:
`.copilot/instructions/<name>.instructions.md`,
`.copilot/skills/<name>/SKILL.md` and `.copilot/agents/<name>.agent.md`. The
Claude Code and opencode paths are the same in both scopes. Sources:
[Copilot CLI configuration directory](https://docs.github.com/en/copilot/reference/copilot-cli-reference/cli-config-dir-reference)
and
[custom instructions](https://docs.github.com/en/copilot/how-tos/copilot-cli/customize-copilot/add-custom-instructions).
`upskill update --global` moves an install from the earlier global paths
(`.github/...` under `$HOME`) and `upskill doctor` reports it as
`earlier_layout`.

### Copy, not symlink

All installation is file copy or generated output. No symlinks anywhere. One
code path; Windows portability without Developer Mode or `core.symlinks=true`.
The deliberate divergence from skills.sh's symlink-first default is documented
in [ADR-0005](0005-skills-sh-ecosystem-interop.md).

### Ancillary file handling

In the global scope, `add` and `update` write no `CLAUDE.md` or
`.vscode/settings.json` under `$HOME`, and `update --dry-run` does not preview
them (#518). Claude Code and Copilot CLI read their global rule directories
without these files. Files created by earlier versions stay in place and can be
deleted. The `CLAUDE.md` and VS Code steps below apply to the project scope.

Three ancillary files are managed idempotently:

- **`CLAUDE.md`** at repo root: created once with `@AGENTS.md` content if
  absent. Never overwritten — protects user customisations.
- **`.vscode/settings.json`**: read existing file, set
  `chat.instructionsFilesLocations`, write back. Other keys preserved.
- **`opencode.json`**: in the project scope, when the lockfile after the run
  records a rule of that run (including a skipped rule that keeps its previous
  entry), the current implementation creates the file if absent and adds
  `".agents/rules/**/RULE.md"` to `instructions[]` when missing. A later install
  can restore a removed glob; with the glob already present it leaves the file
  unchanged. Other keys and existing instruction entries are preserved. This
  2026-10-25 as-built clarification corrects the earlier first-install-only
  description without changing code or qualifying current OpenCode glob
  expansion ([implementation](../../src/ancillary.rs),
  [call site](../../src/pipeline/prepared.rs),
  [current-pin failure](../technotes/gate6-opencode-explicit-paths-retry.md)).

In the global scope the glob does not work: the global opencode config expands
no `**`, and it resolves a relative path against the project directory. The
global scope writes one absolute path per installed rule,
`<home>/.agents/rules/<name>/RULE.md`, to the `instructions` array of the global
opencode config ([ADR-0008](0008-plugin-install-shellout.md), issue #581).

Skills do not require an `opencode.json` entry — opencode walks
`.agents/skills/**/SKILL.md` natively (`EXTERNAL_SKILL_PATTERN` in opencode's
source). In the project scope, rules require the glob entry because opencode has
no equivalent `EXTERNAL_RULE_PATTERN`; rules reach opencode only via
`instructions[]`, in the global scope as absolute paths.

> **Note for Phase 3 implementation (project scope).** `.agents/` is
> dot-prefixed; some glob libraries exclude hidden directories by default.
> opencode's `instructions[]` glob does not pass `dot: true` (verified in
> opencode source). Phase 3 should include a fixture test that confirms
> `.agents/rules/**/RULE.md` actually matches files under `.agents/`.

### Native-first transition planned on 2026-10-24

> **Withdrawn on 2026-11-11 by
> [AD-0042](0042-resteer-customization-delivery.md).** This section is retained
> as history. The transition was not implemented: upskill writes a rule for
> Claude Code and Copilot to both client paths, generates no Codex output, and
> keeps the `CLAUDE.md` bridge and the project-scope OpenCode glob entry.

The tables above remain the current generation/installer contract. The selected
next rule routes are native Claude rules, one shared Claude/Copilot file with
per-item intended readers when both clients are selected, native Copilot modular
files otherwise, a trusted Codex static-index hook, and explicit OpenCode
instruction paths after Q5 PASS. Managed package ownership also covers native
files; it does not require every rule to load from a package. Package
root/registration and declared-reader persistence still need implementation
work; no new lockfile field is specified here
([AD-0040](0040-separate-customization-delivery-from-discovery.md#native-first-rules-and-implementation-order-2026-10-24),
[route and amendment inventory](../topics/0009-customization-delivery.md#slice-1-evidence-and-adoption-2026-10-25)).

The shipped bridge and OpenCode glob writes (the glob is a project-scope write)
remain until the separate step-8 code PR, gated on Q5 explicit-path PASS. That
future PR removes creation without a fallback/migration and requires doctor
reporting for existing generated entries rather than deletion. VS Code's
ancillary write remains pending a separate profile decision. This record does
not claim those future behaviors are implemented or that the historical OpenCode
glob description establishes current 2.1.4 conformance
([shipped specification](../specification/specification.md#34-ancillary-file-handling),
[Q5 retry](../technotes/gate6-opencode-explicit-paths-retry.md)).

### State file

`.upskill-lock.json` records what was installed, from where, at what resolved
git ref, with what content hashes. One shape, written as `schema: 3` for a new
lockfile (`schema: 1` and `schema: 2` lockfiles are still read), two possible
locations:

| Scope   | Location                   | Committed? |
| ------- | -------------------------- | ---------- |
| Project | `<cwd>/.upskill-lock.json` | Yes        |
| Global  | `$HOME/.upskill-lock.json` | No         |

Bundles themselves live only in source registries (per
[ADR-0002](0002-portable-content-format.md) / format-spec §3.7); the lockfile
captures, per installed bundle: bundle name, source registry URL, requested
version spec, resolved git ref, and the per-item content hashes resolved from
the bundle. Ad-hoc items (installed without a bundle) are recorded similarly.
Plays the same role as `package-lock.json` — guarantees deterministic
regeneration on another developer's machine and in CI for project scope, and
across-repo continuity for global scope.

The file is schema-versioned. Implementations refuse higher schema versions with
a clear upgrade message and a reset offer. There is no separate `~/.upskill/`
directory — the home-directory state is the same flat dotfile shape (see issue
#110 / PR #120).

## Consequences

**Positive.** Generated files are linter-clean by construction. dprint embedding
removes the runtime `dprint` CLI dependency. Copy-only installation eliminates
symlink portability issues. Schema-versioned state file enables future
migrations without ambiguity.

**Negative.** A generation bug forces a tool-wide release — no CI-side fix
possible. Dual-state (state file + agent paths on disk) requires explicit
`update` to refresh; not automatic via symlink. Manual dprint bumps with
golden-file revalidation add a small but recurring maintenance cost.

## Alternatives considered

**(a) CI-generated, committed `dist/` output.** Rejected: noisy diffs on every
item change, prevents per-developer client detection, requires CI infrastructure
per item-source repo. On-the-fly generation is simpler given negligible
transform cost.

**(b) Symlink-first installation.** Rejected: Windows portability requires
Developer Mode + `core.symlinks=true`, which cannot be guaranteed across all
developer machines.

**(c) Shell out to `dprint`.** Rejected (Phase 0 spike): forces a 6-9 MB
Homebrew dependency on users, turns formatting into a subprocess dance with
stdin/stdout error handling.

**(d) Wasmtime-host the `.wasm` plugin.** Rejected: pulls a 5-10 MB wasmtime
runtime, adds a second runtime to debug, reimplements what `dprint` already
does.

## References

- Format spec §7 (generation):
  [`docs/format-spec.md`](https://github.com/driftsys/upskill/blob/main/docs/topics/0001-content-format.md)
- Parent ADR: [ADR-0001](0001-multi-kind-compiler-architecture.md)
- Sibling ADRs: [ADR-0002](0002-portable-content-format.md),
  [ADR-0004](0004-cli-surface.md),
  [ADR-0005](0005-skills-sh-ecosystem-interop.md)
