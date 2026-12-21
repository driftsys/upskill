# Codex rules after the October trial

On 2026-11-29, the latest stable upstream release and the installed macOS arm64
CLI were both 0.172.0. The October hook/index design still has a discoverable
CLI route. Use the Codex compatibility manifest for the experiment. The October
measurements of duplicated rule text apply to 0.164.0. The release notes give no
basis for carrying those counts forward. [Latest release][172]

## Which requirements still apply?

The October design gave priority to unconditional rules, kept team instruction
files under team ownership, and selected a trusted package hook for Codex. Q9
used two reviewed user registrations with a project guard. It measured one body
per rule at startup, two after reopen and the first automatic compaction, and
one after the second. The separate resume-only control saw another body appended
even without compaction. Neither control inspected the actual provider request.
[October decision][decision], [Q9][q9], [resume][resume]

The November re-steer retained separate client output and withdrew the old Codex
support disposition. Current `pack` keeps rules with `init` and rejects
automatic conversion of rules to hooks for its shipped clients. Stage 4 calls
for its own Codex design and smoke run. This experiment exercises the old
Codex-specific exception outside production `pack`. It does not restore the
withdrawn support claim. [Re-steer][steer], [plugin MVP][mvp], [epic][epic]

## Release and documentation check

We checked the stable releases after 0.164.0 through 0.172.0, including the
0.167.1, 0.167.2 and 0.169.1 patches. The changes that affect interpretation of
Q9 are below.

| Release     | Change                                                     | Consequence for the trial                |
| ----------- | ---------------------------------------------------------- | ---------------------------------------- |
| 0.164.0     | Plugin content participates in hook trust.                 | Review changed bytes.                    |
| 0.165–0.166 | Hook execution and inventory gained environment scope.     | Pin cwd.                                 |
| 0.167–0.168 | Compaction token accounting and guidance warnings changed. | Observe actual compaction events.        |
| 0.169–0.170 | Marketplace refresh and replay handling changed.           | Record the installed version.            |
| 0.171.0     | Active client context can survive compaction.              | Test actual hook output separately.      |
| 0.172.0     | First-turn context publication is serialized.              | This fixes a different duplication race. |
| 0.172.0     | Batch resume restores saved cwd, roots and permissions.    | Check the resumed project guard.         |

The 0.168 instruction-budget change also resolves a documentation ambiguity. The
byte limit truncates project files. Global and thread instructions can
contribute to a warning about total size. This does not establish a separate
global file cap. [Instruction-budget change][budget]

The 0.171 compaction regression test supplies client additional context. The
0.172 duplicate-prefix regression test races a first turn against raw item
injection. Neither test exercises two rule hooks returning the same bodies on
resume and compact. [Compaction change][active], [first-turn fix][prefix]

The 0.172.0 source has a closer test,
`resumed_thread_runs_resume_then_compact_session_start_hooks`. It checks the
mock provider request for **both** the resume output and compact output. It uses
distinct strings and asserts presence, so it cannot settle the number of
identical bodies in Q9. The hook guide still lists startup, resume, clear,
compact and fork, and says compact output reaches the immediate continuation.
These behaviors make the October duplication concern relevant today.
[Tagged upstream test][upstream], [current hook guide][hooks]

The current guide requires review of non-managed hooks and describes a
plugin-relative hook definition. The package guide specifically names manual
desktop installation for lifecycle hooks. That wording alone cannot establish
which manifest the terminal CLI will discover. [Hook guide][hooks],
[packaging guide][packages], [content-bound trust][trust]

## Installed CLI experiment

From the worktree run:

```sh
python3 scripts/try-codex-rules.py
```

The Rust example parses real `RULE.md` inputs and builds a disposable plugin
with an ordered static context payload and one SessionStart hook. It accepts a
single project root. The handler compares the working tree's Git root with the
declared root and emits the payload only on a match. This is a user-installed
package with a project guard. The trial uses two temporary repositories, a
temporary home and Codex home, and no credentials. It leaves hook approval to
the normal Codex UI.

| Check on 0.172.0                                               | Result                           |
| -------------------------------------------------------------- | -------------------------------- |
| Portable root manifest and default hook path                   | Installed, no plugin hook listed |
| Portable manifest with explicit OpenAI hook path               | Same result                      |
| Compatibility manifest and default hook path                   | One plugin SessionStart listed   |
| Initial trust state from native `hooks/list`                   | Untrusted                        |
| Reinstall updated version while previous version is installed  | One hook, new hash               |
| Invoke installed command directly in root and nested directory | Both rules in order              |
| Invoke the same command in a second repository                 | Empty stdout                     |
| Remove plugin and query native inventory                       | Plugin hook absent               |
| Manual root, nested and user instructions                      | Preserved                        |
| Path-scoped input                                              | Refused before output creation   |

For the manifest comparison we installed the same fixture with
`codex plugin marketplace add` and `codex plugin add lane@trial --json`. The
portable root used the Agent Plugins 1.0 schema. Adding
`extensions.com.openai.hooks: "./hooks/hooks.json"` still yielded no plugin hook
in the app-server `hooks/list` result. A user hook was visible as a positive
inventory control. Switching the fixture to `.codex-plugin/plugin.json` exposed
the plugin hook beside that control. Both package installation and the presence
of files in the cache had already succeeded with the portable manifest.

The repeatable smoke uses the compatibility manifest. It installs 0.1.0, changes
one of two rule bodies, installs 0.2.0 and removes it. It calls the command from
the discovered hook record under `/bin/sh` with the installed root. The native
inventory and command behavior are observations at different boundaries. The
subsequent human-reviewed trial measured outgoing requests.

## Requests after human review

On 2026-11-29 the user reviewed and enabled the compatibility-manifest package
through the CLI. The installed SessionStart hook had no matcher. We captured the
complete JSON bodies sent by Codex CLI 0.172.0 to a loopback Responses endpoint.
The endpoint returned a fixed answer and synthetic token usage. It never
repeated either rule marker in its answer or summary.

| Request                                                     | Copies of rule A | Copies of rule B |
| ----------------------------------------------------------- | ---------------: | ---------------: |
| Target project, reviewed hook disabled                      |                0 |                0 |
| Target project, fresh thread with hook active               |                1 |                1 |
| Resume that thread without compaction                       |                2 |                2 |
| Separate fresh thread before compaction experiment          |                1 |                1 |
| Summarization request during automatic compaction on resume |                1 |                1 |
| Task request immediately after that compaction              |                2 |                2 |
| Second repository, fresh thread with hook active            |                0 |                0 |

Two runs with independent fresh threads gave the same active-hook counts. Each
positive occurrence was in a developer message. Where a rule appeared twice, the
request carried two developer messages with the rule pair. The disabled control
also stayed at zero during compaction and continuation. We checked all 15
request bodies and verified zero compaction records for each resume-only thread
and one for each automatic-compaction thread.

Fresh runs used read-only sandboxing and approvals set to never. We resumed by
explicit thread ID. The fixture returned 6,000 input tokens in its usage data.
The normal limit was 100,000 tokens. Lowering the limit to 1,000 on the separate
resume produced a real CLI compaction. The endpoint exercised the CLI's local
summarization path. Hosted-provider compaction and a live model's response to
duplicate instructions remain unmeasured.

## Resuming with injection disabled

We started fresh threads with the reviewed original hook active, then resumed by
explicit thread ID with Codex's per-process `--disable hooks` flag. The
installed package and saved trust stayed the same. Two repetitions gave the same
counts for each rule in the outgoing request:

| Request                                                    | Copies per rule |
| ---------------------------------------------------------- | --------------: |
| Fresh session, hook active                                 |               1 |
| Fresh session, hooks disabled                              |               0 |
| First and second resume without compaction, hooks disabled |          1 each |
| Summarization on a separate resumed thread, hooks disabled |               1 |
| Task request after that compaction, hooks disabled         |               0 |

A separate attempt to disable the plugin through a per-process plugin config
override failed its fresh negative control. It still delivered a rule on
startup, so its results cannot establish disabled behavior.

The passing control shows that history alone carries the original rule through
ordinary resume. Silencing the hook cannot revoke that historical text. The
local compaction endpoint returns a fixed summary without rule text, so a hook
on startup alone is insufficient in this fixture. A real model may summarize
instructions differently.

## Reviewed startup and compaction matcher

Package 0.2.0 changed the hook matcher to `^(startup|compact)$`. The script and
rule payload stayed byte-identical. After the user reviewed the changed hook,
the CLI reported it trusted and enabled. We repeated the same capture with two
independent sets of threads on 0.172.0.

| Request                                         | Copies per rule, run 1 | Copies per rule, run 2 |
| ----------------------------------------------- | ---------------------: | ---------------------: |
| Fresh thread                                    |                      1 |                      1 |
| Resume without compaction                       |                      1 |                      1 |
| Separate fresh thread                           |                      1 |                      1 |
| Summarize during automatic compaction on resume |                      1 |                      1 |
| Continue the task immediately after compaction  |                      1 |                      1 |
| Fresh thread in the other repository            |                      0 |                      0 |

All 12 request bodies were complete. Every marker occurred in developer
messages. Each resume-only thread had zero recorded compactions and each
compaction thread had one. The fixed summary contained neither marker.

## Project trust and a user-installed plugin

In three fresh read-only sessions, we set the trial Git root's saved
`trust_level` to trusted, untrusted and trusted again in the disposable Codex
home. A unique `developer_instructions` marker in project `.codex/config.toml`
appeared once, disappeared, then appeared once again in the outgoing requests.
Both reviewed plugin rule markers appeared once in all three. We restored the
fixture configuration. An earlier attempt with a per-command trust override
failed to suppress the project control and was inconclusive.

This tests project configuration and a reviewed user-installed plugin with a
package-owned rule index. It does not test an untrusted checkout supplying its
own rule bytes. An adapter that reads repository data through a global hook
cannot assume that Codex automatically suppresses the hook there.

## Fresh clone with one installed plugin

Version 0.3.0 keeps the hook code in the installed package. The hook resolves
the Git root of the current directory and reads `.upskill/codex-rules.md` as
UTF-8 text. It serializes that text as SessionStart additional context. A
missing index yields no output. It skips symlinks at the index and at its
containing directory. The Python hook and its fixed path are macOS trial
fixtures. The experiment introduces no production dependency or file format.

`codex_rules render-index` renders unconditional SSOT rules for the two source
repositories. The trial commits each generated index and clones A at a different
path. No upskill command runs in the clone. A fresh Codex process uses the same
disposable profile for every request. The local endpoint returns a fixed reply
and counts unique markers in full request bodies.

To repeat the experiment, choose an unused absolute path for the trial profile
and run from the experiment worktree:

```sh
trial=/private/tmp/upskill-project-rules-trial
python3 scripts/try-codex-clone.py --prepare "$trial"
python3 scripts/try-codex-clone.py --pending-review-control "$trial"
"$trial/review"
# Review and enable lane@trial, then exit the terminal.
python3 scripts/try-codex-clone.py "$trial"
```

Direct handler controls passed for a new clone, its nested directory, distinct
working-tree edits, absent data, and symlink rejection. The first native
negative control captured ten first requests with the package pending review.
They all contained the fixture's team guidance and zero rule markers.

After native review, two independent runs on macOS with Codex CLI 0.172.0 passed
all ten first-request checks each. Each selected rule marker appeared exactly
once in developer context, and each request retained one copy of the team
guidance from `AGENTS.md`. A and B received their respective rules. The
unconfigured project and the clone with hooks disabled received neither. The
fresh clone received A's rule at its root and in a nested directory. After A
changed, the clone kept its original rule until a pull. Its next fresh session
received the updated rule. Removing B's rule removed it from B's next fresh
request. The installed package hash stayed the same, and Codex continued to
report the hook as trusted and enabled.

## Repeat on Codex CLI 0.179.0

On 2026-12-21 the fresh-clone trial ran again on macOS with Codex CLI 0.179.0,
the `codex-aarch64-apple-darwin.tar.gz` asset of release [rust-v0.179.0][179].
Two plugin layouts were tested, each in its own disposable profile:

- **A:** the 0.3.0 fixture unchanged, with `.codex-plugin/plugin.json`.
- **B:** the same hook file and handler, with no `.codex-plugin/` directory and
  this root `plugin.json`:

```json
{
  "$schema": "https://agent-plugins.org/schemas/1.0.0/plugin.schema.json",
  "name": "lane",
  "version": "0.3.0",
  "description": "Experimental project rule reader for Codex CLI",
  "extensions": { "com.openai": { "hooks": "./hooks/hooks.json" } }
}
```

Codex 0.175.0 added hooks to the root manifest ([#65316][65316]). The root
manifest must declare them under the `com.openai` extension; without that key
Codex ignores them. Without `$schema`, `codex plugin add` failed with "missing
plugin.json". On 0.172.0 the root manifest gave no hook (see "Installed CLI
experiment").

| Check on 0.179.0                                                                  | A         | B         |
| --------------------------------------------------------------------------------- | --------- | --------- |
| `hooks/list` before review: one SessionStart hook, matcher `^(startup\|compact)$` | Untrusted | Untrusted |
| Ten first requests before review: rule markers                                    | 0         | 0         |
| Projects A and B each receive only their own rule                                 | Pass      | Pass      |
| Unconfigured project and clone with hooks disabled receive none                   | Pass      | Pass      |
| Fresh clone at its root and in a nested directory receives rule A                 | Pass      | Pass      |
| Changed rule after a pull, in the next fresh session                              | Pass      | Pass      |
| Removed rule absent in the next fresh session                                     | Pass      | Pass      |
| Team guidance from `AGENTS.md` once in every request                              | Pass      | Pass      |
| Plugin hash and trust kept across clone, update and removal                       | Pass      | Pass      |

The review step ran through the native TUI, driven with `tmux` by the agent at
the maintainer's request, not by a human at the keyboard. In `/hooks` the
SessionStart entry showed the source `Plugin - lane@trial`, the matcher and the
command, with the state "New hook - review required". The `t` key changed the
state to "Trusted". No trust hash was written by hand. Two interface changes
since 0.172.0 affected this step:

- The interactive CLI from the release archive refused to start without its
  background server ("this CLI has no complete local package"). The review ran
  with `--no-daemon`. `codex exec` needed no flag.
- The TUI asked to trust the folder before the first prompt. The review folder
  is the disposable `project` folder of each profile.

Folder trust did not gate the reader. The profile config held a trust entry only
for the review folder. The trial clones are in other temporary folders, and
`codex exec` in them loaded `AGENTS.md` and ran the trusted plugin hook.

Plain text output is also accepted: in
`codex-rs/hooks/src/events/session_start.rs` at tag rust-v0.179.0, a
SessionStart handler that exits 0 with stdout that does not start with `{` or
`[` gives that text to the model as additional context. Stdout that starts with
`{` or `[` is parsed as JSON and fails the hook when it is not valid hook
output. The trial handler printed JSON, so plain text output is documented by
the source, not observed.

Release 0.178.0 places additional context before the `AGENTS.md` instructions
([#67353][67353]). The runner counts each marker once in developer context and
does not check the order.

## Adapter disposition

For experimental unconditional project rules, use one reviewed reader plugin and
a generated index committed in each participating repository. The fresh-clone
trial verified startup. Earlier lifecycle trials exercised the startup and
compact matcher with a package-bound index. Ordinary resume retains rule text in
history. Start a fresh thread when updates, disablement or removal must take
effect immediately. Fork, clear, hosted-provider compaction and path-scoped
rules remain outside this result.

[172]: https://github.com/openai/codex/releases/tag/rust-v0.172.0
[decision]: ../archive/specs/2026-10-23-customization-delivery-proposal.md
[q9]: gate6-codex-rule-lifecycle.md
[resume]: gate6-codex-resume-attribution.md
[steer]: ../adr/0042-resteer-customization-delivery.md
[mvp]: ../adr/0046-plugin-mvp-components.md
[epic]: https://github.com/driftsys/upskill/issues/291
[budget]: https://github.com/openai/codex/pull/59445
[active]: https://github.com/openai/codex/pull/61390
[prefix]: https://github.com/openai/codex/pull/62206
[trust]: https://github.com/openai/codex/pull/54619
[upstream]: https://github.com/openai/codex/blob/rust-v0.172.0/codex-rs/core/tests/suite/hooks.rs#L2470
[hooks]: https://learn.chatgpt.com/docs/hooks#sessionstart
[packages]: https://developers.openai.com/plugins/build/plugins
[179]: https://github.com/openai/codex/releases/tag/rust-v0.179.0
[65316]: https://github.com/openai/codex/pull/65316
[67353]: https://github.com/openai/codex/pull/67353
