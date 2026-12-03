# Stage 1 completion lane

Status: in progress, started on 2026-11-29. Scope agreed with the maintainer on
2026-11-29.

This lane closes the open issues that stage 1 of the
[roadmap](../../roadmap.md#stage-1--stabilize-the-shipped-features) still holds:
the K2 issues that the triage of 2026-11-23 kept, the debt filed by the stage 2
reviews, and the K1 bug #699. Stage 1 is the only stage that blocks stage 3 (the
Codex adapter). When every slice below is merged, stage 1 is complete.

Out of the lane: #626 (search and the registry index do not cover bundles). It
asks for new behaviour, not stabilization, and moves to a later stage.

## Resume here

A fresh session finishes the lane with this setup:

- **Driver:** Claude Opus, medium effort. It holds the lane, writes the brief of
  each slice, makes the design decisions listed below, and decides when a slice
  is done. The maintainer delegates every decision in this document to the
  driver (Opus or Fable); none of them comes back to the maintainer.
- **Implementer:** Codex CLI with the `sol` model (`codex exec`). The Codex
  sandbox cannot commit in a worktree, and a few tests fail only inside it: the
  driver commits, and runs `just verify` and `just sanity` outside the sandbox.
- **Review:** a code seat and a documentation seat (see the models below), then
  the driver verifies each finding against the code. Two passes per PR at most.
- **Merge:** the maintainer gave a standing permission on 2026-11-29: the driver
  merges each slice's PR without asking, when all three conditions hold. CI
  passes, the review is done (pass 1, and pass 2 when it runs), and every K0
  finding is fixed, with each other finding fixed or filed as a debt issue. The
  merge is an admin squash merge: `gh pr checks --watch --fail-fast`, then
  `gh pr merge --admin --squash` as a separate command. The first prompt of the
  fresh session repeats this permission, because the driftsys admin rules ask
  for it in the session.

Tools: run `just`, `gh`, `cargo` and `codex` through `bash -lc`, because the
default PATH of the agent shell lacks them. Use `cargo test --no-fail-fast` to
see every failing test binary.

Resume at the first slice in the table below whose state is not a pull request
number. v0.9.9 was released after slice 5. Release gate: the next release waits
for #712 item 1, #714 items 1 and 2, and #722 (K1 debt that review pass 2 left
open in slices 7, 8 and 10). From slice 7 on, the implementer is Codex CLI with
`gpt-6.2-sol`. The review seats are Copilot CLI with `gpt-6.2-sol` (code) and
Copilot CLI with `claude-sonnet-5.5` (documentation), both with the maintainer's
az account (`COPILOT_GITHUB_TOKEN`).

## Process for each slice

1. One branch and one worktree in `.claude/worktrees/<branch>`; run
   `./bootstrap` in it.
2. Acceptance tests first (ATDD), failing before the fix. Then the fix, the
   specification and the user guide in the same PR.
3. Check that each new test fails when the fix is reverted (mutation check).
   Restore each file byte for byte afterwards, and check that each mutant
   compiles and changes behaviour.
4. `just fmt`, `just verify` and `just sanity` pass before the push.
5. Review pass 1. Fix the K0 findings in the PR. File K1 and K2 findings that
   are not fixed as debt issues under the epic of the slice. Run pass 2 when
   pass 1 found a Critical or Important finding.
6. Merge under the standing permission above, then remove the worktree, delete
   the local and remote branch, and pull `main`.
7. Tick the slice in the table below in the same PR or in the next one.

## Slices

| Slice | Issues                 | Theme                                                                 | State   |
| ----- | ---------------------- | --------------------------------------------------------------------- | ------- |
| 1     | #644                   | One list of entry files                                               | #695    |
| 2     | #691, #663             | One bundle walk for lint and pack                                     | #696    |
| 3     | #642                   | Refuse a bundle item that resolves to no item                         | #698    |
| 4     | #518, #494             | Global hand-shake files, skipped items, case-only rename              | #700    |
| 5     | #699                   | `update` drops a renamed item (K1, P1)                                | #703    |
| 6     | #674, #675             | doctor and `remove-mcp` for an MCP record of a bundle that is gone    | #707    |
| 7     | #693, #694, #628       | `update` item filter and `requires` closure                           | #711    |
| 8     | #614, #618             | Exclude handling                                                      | #713    |
| 9     | #498, #519, #520       | doctor scans: pending paths, stage files, earlier output paths        | #716    |
| 10    | #483, #486, #493       | Write path (mode bits, hard links, empty directory) and summary lines | #720    |
| 11    | #491, #496, #501       | Line endings, schema-1 adoption, CRLF wording                         | Current |
| 12    | #482, #561, #545       | Windows `.\` sources, overlap refusals, opencode plugin removal       | Planned |
| 13    | #505, #512, #556       | `update` interrupt and message layout                                 | Planned |
| 14    | #566                   | doctor with a bundle-file source, plugin added to a bundle            | Planned |
| 15    | #594, #600, #630, #697 | Test, script and bootstrap upkeep                                     | Planned |
| 16    | #476, #485, #625       | Documentation and ADR corrections, last so that they match the code   | Planned |

The driver may split slice 9 or slice 10 when review pass 1 returns many
findings. Each issue's latest triage comment (#624) is authoritative over its
body. In #476 and #485, `skills/upskill-cli/SKILL.md` is now
`skills/upskill-managing-content/SKILL.md`.

## Decisions delegated to the driver

The driver decides these, records each decision in the PR body and in the
specification or user guide it changes, and does not ask the maintainer:

- #699: `update` installs a renamed item when it has the same source folder as
  the removed entry, or keeps the removal and prints the `add` command.
- #674, #675: what `doctor` reports and exits for an MCP record whose bundle is
  not installed; whether `remove-mcp` warns or removes per bundle.
- #628: the dependency provenance of its behaviour findings 1 to 4.
- #614, #618: the exclude removal moves into `commit` (one lockfile save);
  whether `--quiet` hides `kept — excluded`.
- #498 finding 4 (a stop between two saves); #519: whether anything deletes an
  unrecorded file at an earlier output path, and after which confirmation.
- #486: remove an empty directory at a recorded file path, or print a remedy.
- #493: the wording of the counts in the summary lines.
- #491: normalise line endings in both directions, or accept one direction;
  #496: what schema-1 adoption records.
- #561: refuse or allow `add` of an outer source over an installed inner one.
  #545 needs an opencode trial first.
- #505: the signal handling that removes the temporary clone on Ctrl-C.
- #594: retry without the token header, and how the token is passed.

## Slice 4: global hand-shake files and skipped items (#518, #494)

Decisions of 2026-11-29, made with the maintainer:

- **#518, first-time files.** A global install writes no `CLAUDE.md` and no
  `.vscode/settings.json` under `$HOME`, in `add`, in `update` and in the
  `update --dry-run` preview. Claude Code reads `~/.claude/rules` and Copilot
  CLI reads `~/.copilot/instructions` without a hand-shake file. The location of
  the VS Code user settings depends on the platform, and a `@AGENTS.md` bridge
  has no target in the global scope. Files that earlier versions created stay in
  place; the release notes say that they can be deleted.
- **#518, finding 4.** The opencode rule and agent paths of the global scope
  stay a documented limit. They belong to the later opencode design.
- **#494, finding 1.** No change. The bundle record lists the names of the
  bundle manifest, also the names that the run excludes, and no command reads it
  as the installed set. `update` resolves the bundle again and retries a skipped
  item. The documentation states this.
- **#494, finding 2.** The rule registration in `opencode.json` and
  `.vscode/settings.json` runs only when the lockfile after the run records a
  rule of the run. A new rule that the run skips is not recorded; a skipped rule
  that keeps its entry still counts.
- **#494, finding 3.** On a case-insensitive file system, a destination path
  that another entry records with a different case, and that is the same file on
  disk, is a takeover when both entries have the same source and the same source
  folder. The old file is deleted before the new file is written, so that the
  new case is the spelling on disk, and the old entry gives up the file (the
  entry is dropped when it has no file left). Otherwise the conflict message
  names the entry that owns the file. Same PR, own commit.

Notes for finding 3:

- Reproduction on macOS (APFS), before the fix: a rule renamed from `Guard` to
  `guard` (frontmatter `name`), and a skill folder renamed from `Tool` to
  `tool`, are both skipped by `add` as "exists and is not managed by upskill".
  With `--force`, two entries record one file, and `remove` of either deletes
  it. `update` does not reach this case: it removes `Guard` and does not install
  `guard` (#699).
- The planned path is decided in `decide_plan` (`src/pipeline/apply.rs`);
  `recorded_for` only looks at the entry of the same `(kind, name)`.
- `fs::canonicalize` does not give the on-disk case on macOS. Find the on-disk
  spelling by reading each parent directory and matching the component names,
  which works on macOS and Windows without file IDs. A skill directory differs
  in a directory component (`Tool/` and `tool/`), so the empty old directory
  must be removed before the new one is created.
- The case-insensitive tests run only where the file system is case-insensitive
  (detect it in the test; macOS and Windows CI).

Progress:

- [x] Acceptance tests for #518 and #494 finding 2
      (`cli_global_scope::global_install_writes_no_claude_md_and_no_vscode_settings`,
      `cli_ownership::a_skipped_rule_registers_no_rule_location`), failing
      before the fix.
- [x] Fix for #518 and #494 finding 2 (`src/ancillary.rs`,
      `src/pipeline/prepared.rs`).
- [x] Documentation: the limits of the global scope in `docs/book/commands.md`
      (the paragraph that starts "In the global scope, the first-time files"),
      the hand-shake files in the specification and format-spec §7.5, the bundle
      record statement (#494 finding 1), and the `AGENTS.md` install layout
      paragraph if it names these files.
- [x] Acceptance test and fix for #494 finding 3 (`tests/cli_case_rename.rs`,
      `src/pipeline/apply.rs`).
- [ ] `just verify`, `just sanity`, PR, review pass 1.
- [ ] Release notes: the global scope no longer writes `CLAUDE.md` and
      `.vscode/settings.json`.
