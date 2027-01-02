# upskill — Specification

> Upskill your coding agents.

This specification describes the released command behaviour. Sections 4.1 to
4.21 keep their headings for link compatibility; the library behaviour they
described was removed and withdrawn by
[AD-0042](https://github.com/driftsys/upskill/blob/main/docs/adr/0042-resteer-customization-delivery.md).

## 1. Overview

`upskill` is a single-binary CLI that lets authors **create, manage, and
prolong** AI-assistance content — rules, skills, agents — across multiple AI
coding clients (Claude Code, GitHub Copilot, opencode) from a single source of
truth.

The central abstraction is **generation**: the SSOT (Single Source of Truth) on
disk is portable; per-client output is produced on demand by a generation
pipeline.

<a id="11-three-item-kinds"></a>

### 1.1 Item kinds

| Kind  | Purpose                                          | Entrypoint file |
| ----- | ------------------------------------------------ | --------------- |
| Rule  | Always-on behavioural guidance.                  | `RULE.md`       |
| Skill | On-demand procedural content.                    | `SKILL.md`      |
| Agent | Persona definition with tool scope.              | `AGENT.md`      |
| Hook  | Event context or script. Only `pack` renders it. | `HOOK.md`       |

The on-disk contract is defined by the
[portable format spec](https://github.com/driftsys/upskill/blob/main/docs/topics/0001-content-format.md).
This document describes upskill's behaviour against that contract.

### 1.2 Two scopes

| Scope   | Root    | Use                                            |
| ------- | ------- | ---------------------------------------------- |
| Project | `<cwd>` | Content shared across the team via git.        |
| Global  | `$HOME` | Content available to a single user, all repos. |

The root of a scope holds its lockfile (§4) and the per-client output of its
items. The output paths relative to the root are in §3.1. `$HOME` is the value
of the `HOME` environment variable, or of `USERPROFILE` when `HOME` is not set.

### 1.3 Two roles

- **Source registry** — repository where SSOT items are authored. Holds the
  canonical `RULE.md` / `SKILL.md` / `AGENT.md` / `HOOK.md` files and
  `*.bundle.yaml` manifests. Author commands (`new`, `lint`, `fmt`, `pack`)
  operate here.
- **Consumer project** — repository where generated outputs are installed for
  use by AI clients. Holds only generated per-client files. Consumer commands
  (`add`, `remove`, `update`, `list`, `doctor`, `search`) operate here.

The same repository can be both, but SSOT and generated outputs do not mix in
the same tree.

## 2. CLI surface

No overlap between verbs.

| Command  | Role     | Purpose                                                      |
| -------- | -------- | ------------------------------------------------------------ |
| `add`    | Consumer | Install items or bundles from any source.                    |
| `remove` | Consumer | Remove installed content.                                    |
| `update` | Consumer | Pull latest, regenerate changed items.                       |
| `list`   | Consumer | Show installed content from the lock file.                   |
| `doctor` | Consumer | Verify installation consistency.                             |
| `search` | Consumer | Look up skills via the public registry.                      |
| `index`  | Consumer | Build or manage the local registry index cache.              |
| `new`    | Author   | Scaffold a rule, skill, agent, or hook.                      |
| `lint`   | Author   | Validate SSOT files against the format spec.                 |
| `pack`   | Author   | Build Claude Code, Copilot CLI and Codex plugin directories. |
| `fmt`    | Author   | Canonicalise YAML frontmatter (key order, quoting).          |

### 2.1 `add`

```text
upskill add <source> [items...] [--global|--project]
```

`add --kind <kind>` (short `-k`, repeatable) restricts items to `rule`, `skill`
or `agent`. A required item of another kind is not installed. It also applies
without item names. An unknown kind is a usage error (exit 2); filtering out
every named item is an error (exit 1). With any kind restriction, the plugin and
MCP steps are skipped: no plugin or MCP registration or lockfile record is
created by those steps. For example:
`upskill add owner/repo my-bundle --kind rule --project --claude`.

`<source>` accepts (parity with `npx skills add`):

- `owner/repo` — GitHub shorthand
- `owner/repo@ref` — pinned ref (branch, tag, or commit SHA)
- `owner/repo:path/to/items` — subfolder: the directory that contains the item
  directories (a subfolder that is itself one item directory is refused, see
  below)
- `owner/repo:path/to/name.bundle.yaml` — bundle file (resolves transitively,
  see §2.6)
- `owner/repo@ref:path` — combined
- `https://github.com/owner/repo[...]` — full HTTPS URL
- `https://<host>/<path>[...]` — any other https git host: GitLab (including
  self-hosted instances and subgroups at any nesting depth), Bitbucket, Gitea,
  or a plain git server
- `.`, `./path`, `../path`, `/abs/path`, `~/path` — local paths
- On Windows, `.\path`, `..\path`, `\\?\C:\path`, and
  `\\?\UNC\server\share\path` — local paths

`upskill add <source>` installs everything the source contains. Optional
`items...` after the source filter to a subset. There is no interactive picker;
install-all-by-default fits bundle curation.

`add` of a local path that does not exist fails with exit code 1 and writes
nothing. With no item name, `add` of a local path that exists and holds no item
(other than the refused item directory described below) installs no item, still
writes the lockfile and, in the project scope, creates `CLAUDE.md` when absent,
and exits with code 0.

A local path whose directory is itself an item directory (it holds `SKILL.md`,
`RULE.md` or `AGENT.md` at its root) is refused when it has no item in its child
or grandchild directories, holds no `*.bundle.yaml` file, and no item name given
to `add` matches a bundle in it. `add` then writes nothing, exits with code 1,
and prints an error that names the path. When the path is inside an output path
of the install, the error says that the path is an installed output of upskill,
not a source, and that the item must be added from its source registry.
Otherwise the error names the command to use instead,
`upskill add <parent> <item-name>`, with the parent path and the item name each
in single quotes when it holds a shell-special character (on Windows, the path
separator `\` is not one); for the file system root, which has no parent, the
error says so. A source is the directory that contains the item directories. A
git source is checked the same way after the fetch (`owner/repo:path`,
`owner/repo@ref:path`, a full URL with `:path`, and also a git source without a
subfolder), on the fetched directory, with the same exemptions; the subfolder is
first normalised: empty components (from a doubled or trailing `/`) and `.`
components are removed, and each `..` component removes the component before it.
When the subfolder is an item directory, the error names the source in the form
that `add` accepts (a github.com URL is shown as `owner/repo`), and the command
to use instead keeps the source form and the ref, with the parent subfolder in
place of the subfolder, for example `upskill add owner/repo@v1:skills foo` for
`owner/repo@v1:skills/foo`; when the parent is the repository root, the command
has no subfolder (`upskill add owner/repo foo`). When the repository root is one
item directory (no subfolder, or a subfolder that normalises to the root, such
as `:.`), the error says that the repository root is one item directory and that
upskill installs items from the directory that contains the item directories,
and names no command. The output-path case does not apply to a git source. With
item names given that match nothing in it, a git source that is one item
directory fails before this check, with exit code 1, nothing written, and the
error that says there are no matching items or bundles, not with the command to
use instead. This check applies to `add` only: `update` and the sources of
`requires` entries are not checked. `.` alone is a local path, the same as `./`.

A directory that holds `HOOK.md` and none of `SKILL.md`, `RULE.md` and
`AGENT.md` is refused in the same cases, for a local path and for a git source.
`add` then writes nothing, exits with code 1, and prints an error that names the
source, says that it is a hook item directory, and names `upskill pack` instead
of a command to run.

`--project` writes into the current directory; `--global` writes under `$HOME`.
Inside a git repository, `add` without a scope flag uses the project scope.
Outside a git repository, `add` without a scope flag writes nothing and stops
with exit code 2 and a message that asks for `--project` or `--global`. When the
current directory is the home directory, which is the root of the global scope,
the project scope is refused: `add` writes nothing and stops with exit code 2
and a message that asks for `--global`, with `--project` and with no flag, in or
outside a git repository. `update`, `remove` and `remove-mcp` do the same with
`--project`, and with no flag in a home directory that is a git repository; with
no flag in a home directory that is not a git repository, they use the global
scope. `update --check` and `update --notice` with no flag in a home directory
report the global scope, in a git repository or not; `update --check --project`
is refused there.

`add`, `update`, `remove` and `remove-mcp` print one line to stderr before they
change anything, `scope: <scope> (<root>)`. `--quiet` hides it. `update --check`
prints no such line; the block of each scope names the scope and its root.
`update --notice` prints no such line either.

**Source overlap.** Before any write, `add` refuses the install, with exit code
1 and without any change to a file or the lockfile, when the directory of an
item in a source that it reads is the same as, is inside, or contains a path
that it deletes or writes for an item that it installs: the entrypoint or the
resource directory of that item for any client in the target scope, and in the
global scope also the paths that released versions wrote. An item that is not
selected or that `--exclude` names has no such paths, but its directory is
compared too. The sources that `add` reads are the given source and every
dependency source of a `requires` closure. An `--as` alias is used as the
installed name of an item of the given source. The `audience` field and the
client selection are not applied. `add` also compares those output paths with
the item directories of other recorded local sources, using the same rules as
`update` (§2.2). The error names the item, its directory, the output path and
the item of that output path. On Windows, overlap errors show canonical paths
and remove the verbatim prefix from drive-letter and UNC paths. In the same way,
also with `--force`, `add` refuses a source whose item directory contains a file
that the lockfile of the scope records (`files` or `pending`, §4) for an item
from another source (for this check, two local paths that resolve to the same
directory are one source); the error names the file and that item. With a
`schema: 1` lockfile, the recorded files are those that the adoption (§4) would
record; the check saves nothing.

**Items already installed from another source.** If the lockfile records the
same item kind and installed name from another source, `add` fails before any
write with exit code 1. The error names each conflicting item and its installed
source. `--force` permits replacement. `--as <alias>` assigns a different
installed name to a single item, and the generated files declare that name, also
when a client block of the source sets `name`. References to the original name,
in the text of an item or in the `preload-skills` of an agent, do not change.
The repeatable form `--as <name>=<alias>` selects items of the given source to
rename, including bundle members. For multiple conflicts, the error also
suggests `--exclude` for individual items.

Before any write, `add` classifies every destination of every item against the
item's `files` and `pending` records (§4). A destination is a conflict when it
is **modified** (a recorded regular file with other content) or **unowned** (a
regular file that is not recorded), unless it has the planned content hash. A
destination is also a conflict when it is a case variant of a path that another
entry records, both spellings identify the same file on disk, and the source or
source folder differs, even when the content matches.

The content hash is SHA-256 over valid UTF-8 bytes after removing each run of
one or more carriage returns (`\r`) immediately before a line feed (`\n`).
Carriage returns elsewhere and bytes of files with invalid UTF-8 are hashed as
they are. A file matches its `files` or `pending` record when its content hash
equals the recorded hash or when its raw hash equals a legacy record. A regular
destination with the planned content hash is up to date and keeps its bytes
unless the command moves a case-only path. Source directory hashes apply the
same normalization to file contents. A source previously recorded with CRLF
bytes can report a hash change once after upgrade.

A destination that exists and is not a regular file (for example a directory or
a symbolic link) normally fails the command before any file is written. An empty
directory is replaced when the same item's `files` or `pending` record already
includes the planned file path. A layout change can also replace a directory by
deleting only stale recorded files of the same item and pruning the empty
directories they leave. This requires, in every directory, at least one such
file, or, after an interrupted run, at least one recorded stale path that is
already deleted. The path of the replaced directory itself then does not need a
record. A regular file where a planned file needs a directory can also be
deleted as a stale file (§2.2). When a directory at a destination is refused,
the error says `<path> is a directory; remove it, then run the command again`.
If creating a parent directory fails during a write, the error names the
destination file. For `update` over several sources, the sources updated before
are already applied; with a `schema: 1` lockfile, the adoption is already saved;
when the deletion of a file of an item that its source no longer contains fails,
the install of that source is already written and saved. A removal that is
refused when it is planned (a symbolic link above a recorded path, or a recorded
path that cannot be inspected) fails before the install of that source is
written. For `update`, a directory source that resolves to no item and no bundle
file while the lockfile records items from it, and a hand-shake file that cannot
be updated (for example an `opencode.json` whose `instructions` is not an
array), also fail the source before any file of that source is written, in every
mode. Without `--force`, an item with at least one conflict is skipped as a
whole: none of its files is written or deleted and its lockfile entry is not
changed, except its `required_by` (§2.2). The other items are written. `add`
then prints one line per conflict to stderr,
`skipped <kind> <name>: <path> was modified` or
`skipped <kind> <name>: <path> exists and is not managed by upskill`, followed
by `Use --force to replace.`, and exits with code 1. `--force` replaces these
files, deletes modified files that are no longer produced, and also replaces
items installed from another source; it then lists these files after
`Replaced or deleted <n> modified or unmanaged file(s) (--force)`, unless
`-q/--quiet` is given. An installed name or an `--as` alias that is empty, `.`
or `..`, or that contains `/` or `\`, is refused before any change, with an
error that names the item.

`Installed <n> files from <source>` counts the item files `add` writes,
including every rendered entrypoint and copied resource for each client. The
line is omitted when no item files are written.

On a case-insensitive file system, a planned destination that another entry
records with a different case is compared with the actual spelling on disk. When
both spellings identify the same file and both entries have the same `source`
and source folder (`group`, allowing a case-only folder rename), the new item
takes over the file. Modified files still require `--force`. Before the new file
is written, the old file and its directories are renamed to the new case on
disk; when that is not possible, the old file is deleted and directories left
empty are removed. For a skill, the old directory keeps its spelling when it
still holds a file that the takeover does not delete: an unmanaged file or a
stale file that the old entry keeps. The old entry gives up the transferred file
and is dropped when it has no file left; its other files stay recorded.
Otherwise the item is skipped and the conflict names the owning kind and name:
`skipped <kind> <name>: <path> is owned by <owner-kind> <owner-name>`. This
ownership conflict applies even when the bytes already match. With `--force`,
the file is replaced and its ownership is transferred. Distinct files on a
case-sensitive file system are not treated as one file.

An explicitly named item in a hidden directory at the root of a directory source
contributes its `requires` closure and `required_by` links in the same way as a
visible item. `update` keeps its required items while it still requires them. A
bare `--as <alias>` on a single explicitly named item applies only to that item.
The bare form is refused when the scan, which skips hidden directories, finds
more than one item. Its dependencies record the installed alias in their
`required_by` links.

### 2.2 `update`

```text
upskill update [name...] [--global|--project] [--dry-run] [--force]
upskill update --check [name...] [--global|--project]
upskill update --notice [--repeat]
```

Without a scope flag, `update` uses the project scope inside a git repository
and the global scope outside one; `update --check` and `update --notice` report
both scopes instead. `--project` uses the current directory. When the current
directory is the home directory, the project scope is refused with exit code 2
and a message that asks for `--global`; `update --check` and `update --notice`
with no flag report the global scope there.

Without `--check` and `--notice`, always fetches the latest source before
regenerating; `--check` and `--notice` fetch nothing. Absorbs the role of a
separate `sync` command — there is no `--offline` flag in v1; offline use is
covered by passing local paths to `add` / `update`.

`update` covers two distinct behaviours:

- **Absorb client drift.** When Copilot or Claude Code change a path or
  frontmatter field, `update` regenerates outputs from the same SSOT.
- **Track upstream evolution.** `update` git-pulls source repos and regenerates
  items whose source hash changed.

`update --global` also moves an install that a released version wrote at the
earlier global Copilot paths (`.github/skills`, `.github/instructions` and
`.github/agents` under `$HOME`): it writes the item at the path of §3.1 and
deletes the file at the earlier path when it is unchanged. An edited file at the
earlier path is kept by default and named in the output. If an earlier file is
missing, an applied update drops its earlier path from the record. An item whose
source hash stays the same and whose output moves gets the status
`moved to the current layout` and counts as changed. Writing the new output
while keeping its edited earlier copy also counts as a move. The item line then
includes `old copy kept`.

```text
Updated 1 of 1 item(s)
  skill foo                              moved to the current layout
```

The empty client root and kind directories that remain (for example
`$HOME/.github/skills`) are kept, as the pruning rule of §2.3 states.

Without `--force`, `update` applies the destination-file conflict rules of `add`
(§2.1). An item with a modified or unowned destination is not written and keeps
its lockfile entry (with its recorded commit, except under the rule that
follows), except its `required_by`.

When a source hash is recorded for the item and equals the source hash of the
item (an item with no recorded hash is skipped), the item has an empty `pending`
record, every such destination is modified (none is unowned), applying the item
would write or delete no other file, the item has no recorded file that the new
version no longer produces (present or absent), and its lockfile entry would not
change in any field other than `files`, `pending`, `required_by` and `commit`
(for example `clients`), nothing is withheld: `update` reports
`kept modified file: <path>` for each modified destination (in a terminal and
with `--dry-run`, in the block of its source; with `--yes` or without a
terminal, on stderr), and this note does not change the exit code. Otherwise the
item is reported as skipped (in a terminal and with `--dry-run`, as a `skip`
line of its block; with `--yes` or without a terminal, as
`skipped <kind> <name>: <path> was modified or is not managed by upskill` on
stderr). A skipped item of an applied source, or of a source whose preview
changes nothing, makes `update` print `Use --force to replace.` on stderr and
exit with code 1 after the other items are written; a `skip` line of
`--dry-run`, or of a source that the user declined, does neither. Known limit:
when a new version of upskill renders an unchanged source to different bytes in
the modified file only, the new rendering is not written and only the note is
printed, until `update --force`; `doctor` lists the modified files. A recorded
file that the new version of an item no longer produces, for example a file of a
client that a narrower selection no longer targets, is deleted when it is owned;
a modified one is kept, stays in the record, and is reported
(`keeps modified <path>` on the item line of a block when the item has another
change, otherwise a `kept modified file: <path>` note of the block;
`kept modified file: <path>` on stderr with `--yes` or without a terminal). An
item that its source no longer contains is removed with the rules of `remove`
(§2.3). `update --force` replaces modified and unowned destinations and deletes
modified regular files that are no longer produced. A block names each of these
files as `replaces <path> (--force)` or `deletes <path> (--force)`; a run with
`--yes` or without a terminal lists them after
`Replaced or deleted <n> modified or unmanaged file(s) (--force)`.

In the **prepare step**, `update` fetches every source once (a source of a
cross-source dependency is fetched again when the source that requires it is
reinstalled), runs the checks of §2.1 and plans it, without any change. The
source overlap check of §2.1 is then applied to the items of all these sources
together, and also protects the item directories of every local-path source
recorded in the lockfile that the run does not otherwise read. The same item
directories are also compared with every recorded file (`files` and `pending`)
of an item that the run removes because its source no longer contains it, also a
modified file that the removal keeps: a directory that contains such a file
refuses the run with exit code 1 and an error that names both items, also with
`--force` and in a dry run. With a `schema: 1` lockfile, the recorded files are
those that the adoption (§4) would record; the check saves nothing. A recorded
directory source that no longer exists is skipped. For a recorded bundle file,
also one that no longer exists, the items of the source directory that `add`
resolves for it (§2.6) are protected; when that directory does not exist,
nothing is protected for it. A recorded source that exists and cannot be read as
a directory fails the step with an error that names its source label; the error
suggests `upskill remove --source <label>` only when a lockfile item has that
source. A git source is not fetched for this check; a skipped source (below) is
protected by this rule as a recorded source that the run does not read. A source
whose content cannot be fetched (a `git clone` that fails, for example because
the host does not answer, the repository was deleted, the ref does not exist or
the authentication is refused, or a local-path source whose path does not exist)
is skipped, also when the source of a cross-source dependency that it requires
cannot be fetched: none of its files is written, and its lockfile entries do not
change, except the `files` record that the adoption of a `schema: 1` lockfile
writes for every entry (see below). In every mode and with `--quiet`, `update`
prints a diagnostic on stderr that names the source label, says that the source
could not be fetched and was skipped, and gives the cause. It omits blank
continuation lines and indents each remaining continuation line by two spaces. A
prepared source whose plan would write an item that the lockfile records from a
skipped source is skipped too. Its diagnostic names the source label, says that
it was skipped, and names the required item and the skipped source that the item
comes from. This repeats until no further source is skipped. In a terminal run
without `--yes` or `--dry-run`, the diagnostics appear after all skip verdicts
are known and before the first source block or question. In the other modes they
follow the update report. If a step fails, any skip diagnostics still pending
appear before the error. `update` handles the other sources and exits with code
1, including in a dry run. After an interrupt, the prepare step fetches no
further source and records no further skip, and the run exits with code 130. The
diagnostics for sources skipped before the interrupt are still printed. Any
other error in the prepare step stops the run before any source is applied. Then
`update` handles the sources one at a time, sorted by source label. For each
source it computes a preview from the fetched content, the files on disk and the
lockfile, just before the source is applied. A preview **changes something**
when applying the source writes or deletes a file, changes the lockfile record
of an item (any field except `pending`, `required_by` and `commit`), completes
an interrupted item (a non-empty `pending` record, §4), removes an item, creates
or changes a bundle record, drops the record of a vanished bundle, or creates or
changes a hand-shake file (§3.4). A plugin or MCP server line in the block also
counts as a change. A write of a file that already holds the planned bytes is
not a change. An owned resource whose bytes are kept counts as a change when its
executable bits (`0o111`) are set to the target executable bits (Unix only). The
target has each executable bit of the source resource for which the destination
has the matching read bit (owner, group, other). A `skip` item and a
`kept modified file` note are not changes.

- **Terminal, no `--yes`.** `update` starts each block with the source label. It
  prints one line per item that applying the source changes or skips, with the
  action `update`, `complete`, `remove` or `skip` and any removal hints. Next
  come `skipped <name>` lines for items whose audience shares no selected
  client, `remove   bundle <name>   no longer in source (<source>)` lines for
  vanished bundle records, and `update   bundle <name>   lockfile record` lines
  for new or changed bundle records. Then the block prints
  `install plugin <name> (<client>)` and `add MCP server <name> (<client>)`
  lines for declarations without a lockfile record for the same client and name.
  The plugin preview covers only the declared clients that the plugin selection
  selects (§2.6). The MCP preview covers only the selected clients. A source
  under a kind restriction omits the plugin and MCP lines. Finally, the block
  prints one `write <path>` line per hand-shake file. With none of these lines
  the block says `up to date`. The block ends with one
  `kept modified file: <path>` line per note. An item line counts the files that
  are written or deleted (`1 file`, `<n> files`) and names each kept modified
  file (`keeps modified <path>`), each file that `--force` replaces or deletes,
  and for `skip` each file that causes the skip. An `update` line whose item
  changes only in its lockfile record ends with `record only`. A `remove` line
  says `no longer in source`. A cross-source dependency that the reinstall
  writes has a line in the block of the source that requires it. When the
  preview changes something, `update` asks `Apply? [y/N/q]` on stderr: `y` or
  `yes` (any letter case) applies the source; `n`, `no`, an empty line or any
  other text does not apply it and continues; `q` or `quit` (any letter case),
  end of input or a read error does not apply it and stops the run, and earlier
  sources stay applied. Ctrl-C at the question exits with code 130 at once and
  omits the closing summary. Earlier sources stay applied. Ctrl-C during the
  apply of a source stops the run before the next source, with code 130. A
  source whose preview changes nothing is not applied and asks nothing. The
  apply decides again from the disk. After an applied source, `update` prints a
  result line with the non-zero counts of `<n> updated`,
  `<n> moved to the current layout`, `<n> completed`, `<n> removed`,
  `<n> skipped`, `<n> modified file(s) kept` and `<n> file(s) changed`, or
  `applied`; the counts include a dependency from another source that the apply
  updated, moved, completed or skipped. After the last source it prints
  `Updated <n> of <m> item(s) from <a> of <s> source(s).`: `<n>` is the number
  of items that the run updated, moved, completed or removed, also as a
  dependency of another source, and `<m>` is the number of items that the run
  covers (the lockfile entries that the run selects, which are all entries or
  with names only the named entries, also of skipped sources and of sources not
  examined after `q`, and the items that the plans of the sources that were
  fetched and not skipped install). Each item, by kind and installed name, is
  counted once in `<n>` and in `<m>`, and `<m>` does not depend on where the run
  stops. The line is followed by `<k> source(s) not applied.` when a source with
  changes was not applied, by `<u> source(s) skipped.` when sources were
  skipped, for either cause, and by `Stopped; <r> source(s) not examined.` or
  `Stopped.` when a preview stops the run. This happens after `q`, end of input
  or a read error, or when a preview detects an interrupt, including one during
  the preceding apply. The summary is followed by
  `Changed <n> file(s) written or deleted` when no item was updated, moved,
  completed or removed but files were written or deleted, followed by the
  affected paths, one indented path per line. It prints
  `everything is up to date — nothing to do` instead when no source was applied,
  no source with changes was declined, no file was kept with a note, no item was
  skipped, no source was skipped and any lockfile adoption recorded no paths. An
  adoption that records paths as the only change prints the adoption notice and
  omits the closing summary. The exit code is 1 when an item is skipped in an
  applied source or in a source whose preview changes nothing, when a source was
  skipped, or when a step fails; answers `n` and `q` do not change it, and a
  `skip` line of a source that was not applied does not cause exit code 1. With
  `--quiet`, the blocks, the result lines and the closing summary are not
  printed, and each `kept modified file` note is printed on stderr, as with
  `--yes`; the question is `Apply changes from <source>? [y/N/q]`, and the
  `skipped` lines of the skipped items that cause exit code 1,
  `Use --force to replace.` and the adoption notice are printed on stderr.
  Without `--quiet`, a terminal run prints no `skipped` line.
- **`--yes`, or stdin is not a terminal.** Every source is applied without a
  question, also a source whose preview changes nothing, so its plugin and MCP
  steps run unless the source has a kind restriction, which skips both steps. An
  interrupt during the apply of one source stops the run before the next source
  is applied and exits with code 130. `update` prints
  `Updated <n> of <m> item(s)` and one status line per item when an item changed
  or was skipped, files were written or deleted, a vanished bundle record was
  dropped, or a source was skipped (a run whose only output is
  `kept modified file` notes prints nothing on stdout), and reports a completed
  interrupted item as `completed — interrupted before`. `<n>` and `<m>` have the
  meaning of the terminal summary above; `<m>` can be larger than the number of
  status lines, because a dependency that the plan of a source installs
  unchanged has no status line. When no item was updated, moved, completed or
  removed but files were written or deleted, it prints
  `Changed <n> file(s) written or deleted` and the affected paths, one indented
  path per line. If the run only adopts a lockfile and records paths, it prints
  the adoption notice without an item summary. It prints
  `everything is up to date — nothing to do` when nothing changed, no item was
  skipped, no source was skipped, no file was kept with a note and no paths were
  recorded by a lockfile adoption. An item of a skipped source has the status
  line `skipped — source not reachable` when its source could not be fetched,
  and `skipped — requires a source that was skipped` when its source requires an
  item of a skipped source.
- **Recorded commit.** For a git source, `update` sets the fetched commit on the
  lockfile entries of the source that the run selected (the named items, or
  every item when no name is given): with the item records when the source is
  applied (also on an item that keeps its modified files), and alone when the
  source has no changes and is not applied; an entry of an item whose update is
  skipped keeps its recorded commit. An entry that the names did not select
  keeps its recorded commit when the source is not applied. When the source is
  applied, the reinstall covers the named items, the items that a named item
  requires (from the same source or from another one). For a directory source
  with recorded bundles, it reinstalls the bundle members and requests the items
  outside those bundles that the command line names, that are marked `direct` or
  that have no recorded requirers, with their `requires` closure. An item listed
  by a recorded bundle of its source follows that bundle even when marked
  `direct`. When a root bundle record restricts kinds, membership also requires
  a matching kind. `update` preserves a bundle's recorded kinds when the record
  names the same source. In a full `update`, a dependency bundle (a recorded
  bundle with `required_by`) is resolved through the `requires:` of its root
  bundles, and its entries join the block of the source that resolves them
  (§2.6). An orphaned dependency has a nonempty `required_by` list, no installed
  requirer and no `direct` flag. `doctor` reports it and `update` requests it
  unless a recorded bundle of its source lists it. If planned removals and
  refreshed requirements leave a dependency outside the recorded bundles
  orphaned, the run keeps it while its source still provides it, including in a
  hidden directory. A later update can refresh the newly orphaned dependency. A
  dependency that no bundle of its source listed before the run also stays when
  a recorded requirer was not evaluated, for example because the source of the
  requirer cannot be fetched. A dependency that a bundle of its source listed
  before the run follows that bundle: when the bundle stops listing it and no
  item of the run requires it, `update` removes it. `update` keeps it when an
  installed item that the run did not evaluate and does not remove requires it,
  unless the run read the source of the dependency and the source no longer
  holds it. A requirer that the rename rule replaces counts as evaluated, also
  when the replacement is blocked. The result does not depend on the source
  order. The reinstall also covers replacements identified by the rename rule
  below, but no unrelated item of the source. It applies a kind restriction only
  when every root bundle of the source (a recorded bundle of the source that is
  not a dependency bundle, §2.6) has recorded kinds, using their union together
  with the kinds of each dependency bundle that these roots reach. The kinds of
  a dependency bundle are the union of the recorded kinds of the root bundles
  that reach it, from any source; the kinds recorded on the dependency bundle
  itself are not used. Under the restriction, the update takes from each source
  only the kinds of the bundles of that source: the root bundles for the source
  itself, and the dependency bundles for each other source. With one
  unrestricted root bundle of the source, no kind restriction applies; a
  dependency bundle without kinds adds no kind and does not remove the
  restriction. An entry of a dependency bundle that joins the source is part of
  it for this rule. Every lockfile entry of that source whose kind is outside
  the restriction is left untouched and reported as up to date, regardless of
  bundle membership or `required_by`, unless its source is skipped. In that case
  it is reported as skipped with the cause of its source, also when the source
  is skipped later because it requires an item of a skipped source. To update
  such an item, run `upskill add <source> <item>` again. A `.bundle.yaml` source
  is reinstalled as a whole. It keeps and refreshes an orphaned dependency that
  the bundle still provides. `doctor` continues to report it. Recorded bundle
  names resolve only as bundles. A recorded root bundle that is missing from a
  directory source is dropped: its record and its plugin records are deleted,
  even if an item has that name, and the report says
  `bundle <name> removed — no longer in source (<source>)`. Its opencode plugin
  entries follow the config cleanup rules of `remove`. Its MCP records are kept,
  because MCP removal is explicit (`remove-mcp`); `doctor` reports them (issue
  #669). A member of that bundle stays installed when it is `direct` (§4) and
  the source still holds it, when another recorded bundle that stays lists it,
  or when an installed item still requires it; every other member is removed as
  an item that is no longer in source. The record is dropped when no member is
  left that only the bundle explains: `update <name>` of one member keeps the
  record while another such member stays installed, and the next full `update`
  removes that member and drops the record. An entry written before the field
  `direct` existed is never direct. An entry that another prepared source's plan
  provides (a dependency of an item of that source) is refreshed through that
  source and not removed. The source must still hold an item or a `.bundle.yaml`
  file; otherwise the update fails before any write (below). Before it decides
  that anything is no longer in source, `update` walks the source root and the
  directories one and two levels below it (hidden ones included), every
  directory for bundle files (hidden directories and symbolic links excluded),
  and every root of the dependency sources, and reads the entry file of every
  rule and agent it scans; an error other than not-found, or an entry file that
  does not parse, stops the run before any write. A dependency bundle that the
  run resolves through its roots is not looked up by name: when no root reaches
  it any more, its record is dropped (§2.6). Each reinstalled entry gets the
  commit of its own source (an entry from another source gets that source's
  commit), unless its update is skipped, and any other entry keeps its recorded
  commit. The lockfile is saved only when a value differs. This write is not a
  change of the source (see the preview above) and does not count in the output.
  A dry run, a declined source and a stopped run record no commit.
- **Renamed items.** For a directory source, when a recorded name is absent and
  exactly one unrecorded item of the same kind has its recorded source folder
  (`group`), the update requests that item as a replacement. Folder equality
  allows a difference in letter case. The replacement keeps the old entry's
  `clients` and `direct`; the old entry and its unchanged recorded files are
  removed under the usual removal rules only after the commit persists a
  replacement entry of the same kind and new name with at least one recorded
  file. An audience skip, a modified or unmanaged destination, or any other skip
  keeps the old entry and its files for a later retry, including a conflict that
  appears after the preview. The replacement gets the usual skip wording. One
  new-name status line says `installed — renamed from <old-name>` instead of the
  old-name removal line. The preview, including `--dry-run`, also reports the
  rename. A local directory source `--check` names the replacement without
  writing; bundle-file sources get no rename detection; a remote check fetches
  no content and reports only the recorded names. A target that would replace
  multiple missing entries is ambiguous and is not chosen. Without a unique
  replacement, removal stays unchanged. After the first removal line of the
  source, each unrecorded item of a removed kind that the run does not install
  gets one line:
  `hint: <kind> <name> is in the source and not installed: upskill add <source> <name> --<scope>`,
  using the recorded add source spelling and the run's scope. A different folder
  name does not identify a replacement, except for a case-only difference. An
  entry with `source_name` (installed with `--as`) or without `group` is not
  automatically renamed and gets removal hints. No removal means no hints. An
  item named by the lockfile's `excludes` is never a replacement or a hint.
- **`--dry-run`.** `update` prints the same blocks, asks nothing, writes nothing
  and does not adopt a `schema: 1` lockfile (the previews use an adoption held
  in memory). It then prints `Dry-run: would update <n> of <m> item(s)` (`<n>`
  is the number of selected lockfile entries that the block of their group lists
  with an action other than `skip`: the block of their own source, or for an
  entry of a dependency bundle the block of the source that resolves it (§2.6);
  a dependency from another source that is not such an entry, and an item that
  is not in the lockfile, are not counted; `<m>` has the meaning of the terminal
  summary) and
  `Each block is computed for the current state; a later block does not include the effect of an earlier one.`,
  and exits with code 0 when no step fails and no source was skipped, for either
  cause (code 1 otherwise). `update --dry-run --quiet` prints nothing on stdout,
  also no `kept modified file` note; to see in CI what an update would change,
  run `update --dry-run` without `--quiet`, or `update --check`. Because nothing
  is applied, a later block does not include the effect of applying an earlier
  source.

A `schema: 1` lockfile is adopted once per run, without a question, after every
source that was not skipped (because it could not be fetched, or because it
requires an item of a skipped source) passed the checks of the prepare step, for
the first such source that also resolves to items or, for a directory source,
holds an item or a bundle file (§4); in a terminal the adoption notice is
printed before the block of that source. The adoption stays when the run fails
or is stopped. The adoption covers the whole lockfile. For a skipped source that
was not fetched, only the existing entrypoint of each item and client is
recorded. An item from a local-path source can still get a full plan (§4). No
other field of a skipped entry changes and none of its files is written. When
every source is skipped, nothing is adopted. When a later step fails after a
source was skipped, the diagnostic of the skipped source is still printed,
before the error, unless a terminal run already printed it before the first
block.

`update` reports the hook items (`items.hooks`) and LSP servers of every bundle
it prepares in the same skip line as `add`, each name counted once per kind
across the run, including sources that are not applied and runs with
`--dry-run`. No skip line is printed with `--quiet` or for a source under a kind
restriction.

A failed plugin or MCP server install writes no lockfile record. If the record
is still absent on the next run, its preview shows the line again.

The plugin and MCP steps of a bundle source run when the source is applied
without a kind restriction. A lockfile record with any status suppresses the
preview line for that plugin or MCP server. A terminal run leaves a missing MCP
registration alone when the preview has no changes. `doctor` reports the missing
registration and `update --yes` repairs it for a source without a kind
restriction. A plugin that the lockfile records for a bundle of a source of the
run as installed, when the check of `doctor` reports it missing, or as skipped,
is installed again when the source is applied and also when its preview changes
nothing, in a terminal run as well, for a client that the plugin selection of
its bundle selects (§2.6); not for a source under a kind restriction, not for a
source that the answer did not apply, not with `--dry-run` and not with
`--check` (ADR-0008). A change of only `required_by` in an item record is not
shown and does not cause a question; it is saved when the source is applied, and
also when the preview of the source changes nothing, but not with `--dry-run` or
for a declined source. `required_by` is refreshed when `add` writes its install,
when `update` applies a source, and when `update` does not apply a source whose
preview changes nothing; a dry run, a declined source and a source at which the
run stops refresh nothing. A refresh computes `required_by` of every lockfile
entry again, and rewrites an entry only where the new value differs. An install
by item names, or of a whole directory source, evaluates every item in its item
closure as a requirer, including required items. A bundle install, and a request
that also names a bundle (resolved by name), evaluate no requirer. An update of
a directory source with recorded bundles evaluates every item in the merged
bundle and direct-item closure, including bundle members even when there are no
direct items. The bundle closure itself contributes no item-level `requires`
edges. A kind restriction retains only items of the selected kinds in the
closure; a kind-restricted `add` or `update` leaves `required_by` unchanged on
entries it does not plan, also in other sources. Requirers outside the kind
restriction keep their edges on planned entries as well, because they are not
evaluated. Within the entries being refreshed, an evaluated requirer is removed
and added back where it still requires the item; an excluded dependency gets no
link (see below). Every other requirer is kept, also when it is not installed.
The result does not depend on the order of the sources or of two `add` commands.
Each lockfile records one set of excluded item names, for its install scope
(§4). `add` and `update` skip every item of the set, also an excluded bundle
member and an excluded `requires:` dependency from another source, before they
link a `required_by` entry to it; an excluded dependency does not pull its own
`requires:` items, and a whole-source `add` skips excluded items too. An `add`
records its `--exclude` names in the set. The excludes of an `add` are the
recorded names, minus the item names that it installs by name, plus its own
`--exclude` names; an `update` uses the same rule, with the item names that are
installed by name in place of the item names of the command line, so an exclude
never removes an item that was installed by name. For this rule, `update` counts
every item that the lockfile records for the source as installed by name, also a
bundle member. An `update` never removes a name from the set. An item name given
on the command line of an `add` is removed from the set, unless the same `add`
also excludes it, so `add <source> <name>` installs an item that an earlier
`add` excluded. An `add` without item names and without `--exclude` keeps the
set and keeps the recorded items out. When `add <source> --exclude <name>` names
an item that is installed from the same source, and the same `add` does not also
name the item, `add` removes that item only, within the kinds that `--kind`
selects: its files and its lock entry, no other item of a co-located group, no
bundle record and no plugin entry. It keeps each `required_by` link that names
the item, as `remove` does. `doctor` reports the dependency as orphaned when all
its recorded requirers are absent and its entry has no `direct` flag. `add`
prints `removed — excluded <kind> <name>` on stdout. When a recorded file of the
item was modified, `add` removes nothing of the item: its files and its lock
entry stay, the exclude is recorded, and stderr gets
`kept — excluded <kind> <name>: <path> was modified` for each modified file. A
kept item is reported only by these warnings, which `--quiet` still prints, as
it prints the warning for a temporary file that cannot be deleted. Before any
write, `add` refuses an exclusion deletion that overlaps the source directory of
another installed item that will stay installed. `add` saves any pending
records, writes the planned outputs, and moves each excluded file to a temporary
name in its own directory. When it removes a global opencode rule, it removes
that instruction entry and registers the run's rules in one config write. If a
move, that config write, or the final lockfile save fails, or if `add` handles
an interrupt before that save, it restores the moved files and any instruction
entries changed for the removal. The lockfile retains the excluded items and any
pending records already saved. An exclusion-only failure leaves a lockfile of
the current schema unchanged. The final save records the removal and the
completed install together. `add` then deletes the temporary exclusion files. A
temporary file that cannot be deleted is reported as a warning and left unowned
for manual cleanup. The warning does not affect the exit status. The temporary
files are named `.upskill-excluded-*.tmp`. In recorded output directories, and
in the output directories of the recorded exclude names, `doctor` lists them in
`leftover_files`. `remove` cleans them up in the removed item's own directories.
Other leftovers need manual cleanup. When an item installs a file at the path of
a directory that holds only temporary files of upskill, the install deletes
them. The temporary name depends only on the file name, so a process that is
killed after the move and before the final save can be undone: the next `add`,
applied `update` of a source with changes, or `remove` renames a recorded file
that is absent back from its temporary name, when the content of the temporary
file matches the record. Running the same `add --exclude` again then completes
the removal. This recovery does not write a deleted global opencode instruction
entry again; `doctor` reports the missing entry and `update --global` writes it.
With `--exclude` names, `add` writes the hand-shake files before the final save,
and it installs plugins and configures MCP servers after that save, then saves
their records. A failed removal therefore leaves no plugin or MCP server change.
A hand-shake file that cannot be written, or a global `opencode.json` that
cannot be parsed and that the run must read, makes the run fail and restores the
files of the item. Hand-shake files that the run already wrote in the project
scope stay.

An `--exclude` name that matches no item of the entry source and no item that
the resolver skipped is a usage error (exit code 2) that writes nothing, so the
lockfile is unchanged. `add` and `update` print `excluded <kind> <name>` on
stderr, once for each item that an exclude kept out of the run; `--quiet` hides
the line, and `update` prints it with `--dry-run` too. `doctor` has no check for
the excludes themselves.

`update --check` reports, for each selected scope, the sources that have a newer
version. It changes no file, does not fetch and conflicts with `--dry-run`,
`--notice`, `--yes`, `--force` and the client flags (exit code 2). Without a
scope flag it reports both scopes, in the order project, global; the global
scope alone when the current directory is the home directory. A scope prints one
block, headed `<scope> (<root>):`, with one line for each source that is not up
to date, then `up to date` when it has sources and no such line, or
`nothing installed` when it has no source. A line starts with the status label
(`update available`, `no recorded commit`, `pinned to a commit`,
`not reachable`, `not checked`) and names the source label. The last line is
`No updates available.` or `<n> update(s) available. Run ...` with the command
of each scope that has updates. The rules for one source, tested in this order:

| Condition                                                                         | Status                                                    |
| --------------------------------------------------------------------------------- | --------------------------------------------------------- |
| The source label cannot be parsed                                                 | `not reachable` (the parse error)                         |
| Local path source that does not exist, or cannot be read                          | `not reachable` (`path not found`, or the read error)     |
| Local path source: an item directory has another hash than recorded, or is absent | `update available`, those items listed; else `up to date` |
| The ref is a full commit hash                                                     | `pinned to a commit`, not looked up                       |
| The time limit (10 seconds for all sources) passed before the lookup              | `not checked`                                             |
| `git ls-remote` timed out                                                         | `not reachable` (`time limit reached`)                    |
| `git ls-remote` failed                                                            | `not reachable` (the message of git)                      |
| The remote has no such ref, or no HEAD                                            | `not reachable` (`ref <ref> not found`, `HEAD not found`) |
| An item has no recorded commit                                                    | `no recorded commit`                                      |
| Every recorded commit equals the remote commit, without regard to case            | `up to date`                                              |
| Otherwise                                                                         | `update available`, every selected item listed            |

A git source is looked up at most once for all scopes, and a source that shares
a lookup with an earlier source gets its result also after the time limit. A
newer tag is not looked for. With names, only the entries with those names are
grouped by source, so the status and the item list of a source cover only those
items. An item of a git source that `update` skipped keeps its older commit, so
its source is `update available` until the item is resolved, except that an
entry without a recorded commit gives `no recorded commit`; a local path source
has no recorded commit and is compared by content. Exit code 0 when the check
ran, also when a source is not reachable; 1 when a lockfile cannot be read or
parsed. `--quiet` suppresses the output.

`update --notice` prints a session notice for a session-start hook. It accepts
no name and no other flag except `--repeat` (exit code 2). `--repeat` without
`--notice` is a usage error (exit code 2). Its roots are the scopes that
`update --check` reports without a flag; a root without a lockfile is left out.
It changes no lockfile and no installed file. It keeps the cache file
`notice.json` in the upskill cache directory (it writes the file through a
temporary file `notice.json.<pid>.tmp` and a rename): `$XDG_CACHE_HOME/upskill`
when `XDG_CACHE_HOME` is an absolute path (an empty or relative value is
ignored), else `~/.cache/upskill`. The cache file is a JSON object
`{"scopes": {<root path>: <state>}}`; the key is the path of the scope root, and
a state has these fields, each defaulting to zero or empty when absent:

| Field        | Type            | Meaning                                                                                                     |
| ------------ | --------------- | ----------------------------------------------------------------------------------------------------------- |
| `checked_at` | integer         | Unix time in seconds of the last check. A check that reached no source also sets it.                        |
| `updates`    | array of string | The updates found by the checks that reached a source, sorted: `<kind>:<name>@<commit>` or `<kind>:<name>`. |
| `reported`   | array of string | The set that the last printed notice reported, sorted.                                                      |

Before reading `notice.json`, the command creates `notice.lock` in the same
cache directory with create-only-if-absent semantics. Each run writes a unique
ownership token to its lock. A run that finds a lock dated less than 60 seconds
before or after the current time exits with code 0 without output, network
requests or cache changes, also with `--repeat`. A lock dated at least 60
seconds before or after the current time is removed only if the token read from
it is unchanged. The run then retries creation once. If the token has changed,
the run exits silently as for a busy lock. Other lock errors let the run
continue without a lock. A completed run removes the lock only if the file still
holds its own token; an interrupted or killed run can leave it until it expires.
Install, update and removal have no writer lock.

Three limits remain: the token check and removal are separate operations, so a
replacement between them can still be deleted and concurrent runs reclaiming an
expired lock can both print; a run that lasts 60 seconds or more can overlap its
replacement; sessions in different repositories sharing this cache also share
the lock, so one can print no notice until its next session start.

A file that is absent, unreadable or not valid JSON is an empty cache. The
rules, in order:

1. A root is checked when it has no state, when `checked_at` is 86 400 seconds
   or more before the current time, or when `checked_at` is after the current
   time. The check is `update --check` for the selected roots with a time limit
   of 5 seconds for all sources, and a source looked up for two roots once. The
   check sets `checked_at` to the current time. It sets `updates` as follows:
   when every source of the root answered (a root without a source counts as
   answered), `updates` becomes the set that the check found; when at least one
   source answered and at least one was `not reachable` or `not checked`, the
   check adds its entries and keeps every earlier entry whose `<kind>:<name>`
   part is not in the found set (the check cannot tell which source an earlier
   entry came from); when every source was `not reachable` or `not checked`,
   `updates` stays.
2. For each root, project then global, the command compares `updates` with
   `reported`. When `updates` is empty, it empties `reported` and prints
   nothing. When they are equal and `--repeat` is not given, it prints nothing.
   Otherwise it sets `reported` to `updates` and prints
   `upskill: <n> update(s) available (<scope>). Run "<command>".`, where `<n>`
   is the number of distinct entries of `updates` and `<command>` is
   `upskill update` for the project scope and `upskill update --global` for the
   global scope. `update --check` counts the items as it lists them.
3. The state of a root that has no lockfile is removed, and so is every state
   whose root directory holds no `.upskill-lock.json`. The command reads the
   cache file again, applies the states of the roots of this run to that copy,
   and writes the copy, through a temporary file and a rename, only when its
   content changed. For a root that this run did not check and that the copy
   holds, it keeps `checked_at` and `updates` of the copy and sets `reported` to
   the entries of those `updates` that the `reported` of the copy or of this run
   holds. An entry that is no longer in `updates` is dropped, so a removal by an
   `update` that saved during this run stays removed, a set that another run
   printed stays recorded as printed, and an entry of an older set does not keep
   `reported` different from `updates`. For a root that the copy does not hold,
   the state of this run is added. For a root that this run checked, its own
   state replaces the state of the copy: when an `update` of that root saved
   during the lookups, the entries that the `update` removed come back and stay
   until the next check in which every source of the scope answers. A failed
   write is ignored. An applying `update`, or another notice run that proceeds
   without a lock, loses its save when it saves between the second read and the
   rename of this run. This also applies to an `update` that removes entries:
   its removal is lost when a notice run renames after it, and a notice run is
   lost when the `update` saves between its own load and rename. A lost check of
   a notice run is made again at the next session start, because the root is
   still due. A lost removal is not: the root is not due, so the removed entries
   stay until the next check in which every source of the scope answers. The
   notice run lock does not cover applying `update` or notice runs that proceed
   without a lock.

Recommendations. Besides the scope roots, the command reads the `upskill.toml`
of the current directory when that directory is not the home directory and the
file exists; the root needs no lockfile, and no parent directory is searched.
For each `[[recommend.bundles]]` entry that the global lockfile does not record,
and each `[[recommend.plugins]]` entry that the client CLI does not list at user
scope, it prints `upskill: this project recommends <entry>. Run "<command>".`
once for each set (at every run with `--repeat`), and prints nothing for a
malformed manifest, config or lockfile. Each value of the entry in the command
is quoted for a POSIX shell when it needs it, and an entry in which a value
holds a control character is skipped without output. Besides `scopes` and
`release`, the cache file has the top-level object
`"recommend": {<project root path>: <state>}`, with the fields
`plugins_checked_at` (Unix time in seconds of the last plugin check; the check
is due after 86 400 seconds, as for rule 1, and uses the 5-second limit of the
run), `missing_plugins` (the plugin ids that check found missing) and `reported`
(the ids that the last printed line reported). A plugin check that fails or
times out keeps the cached state of that id, and a check in which no plugin gave
an answer is not recorded. The state of a project root whose directory holds no
`upskill.toml` is removed. On save, the plugin check fields come from the later
check and `reported` from the saving run; a saving run that holds no state for
the root removes the entry another run wrote, which the next run recomputes. The
rule 3 statement that the state of a root without a lockfile is removed applies
to `scopes` only.

Every failure after argument parsing gives exit code 0; nothing is written to
stderr. An interrupt (SIGINT) ends the command at once with exit code 0. During
the lookups it prints nothing and writes no cache file. After the line was
written and before the cache file was saved, the same line prints again in the
next session. A temporary file `notice.json.<pid>.tmp` can remain in the cache
directory. A failed installation of the signal handler is ignored. When no cache
directory is known (neither an absolute `XDG_CACHE_HOME` nor the home
directory), the command prints nothing. When the scope roots cannot be
determined or a lockfile cannot be parsed, it prints no update line for any root
and changes no entry of a root that has a lockfile; the recommendation lines and
the release check still run, can print their lines and save their state. Only a
root that is due has its lockfile read; when that lockfile cannot be parsed, the
command prints no line for any root, also not the cached line of a root that is
not due. A source that is not reachable adds no update, but the entries that
earlier checks stored stay in `updates` (rule 1) and rule 2 counts them; a
failed read or write of the cache file is ignored. When the cache directory
cannot be written, nothing is stored, so the check runs and the line is printed
at every session start. With `--quiet`, rule 1 and rule 3 apply, and rule 2
prints nothing and leaves `reported` unchanged.

An `update` that applies (not `--dry-run`, `--check` or `--notice`) and returns
its report, with exit code 0, 1 or 130 (an interrupt), removes from `updates`
and `reported` of its scope root every entry whose `<kind>:<name>` part is an
item that the run reports as updated, moved to the current layout, up to date,
completed after an interruption, or removed, and each old name of an applied
rename. It loads the file, applies the change and saves the file at once,
without a lookup between the load and the save. Without this step, `--repeat`
would print updates that are already installed until the next check. An `update`
that stops with an error removes nothing: the items that it had updated stay in
`updates` until the next check in which every source of the scope answers. A
failed read or write of the cache file does not change the exit code of `update`
and prints nothing.

Persisted schema-1 `gitlab:` and `gitlab+<host>:` source labels remain readable
for updates. Unambiguous historical labels decode to generic HTTPS sources,
preserving namespace, ref and subfolder. Applying `update` canonicalizes the
source labels of reinstalled items and bundles, even when their content is
unchanged. `update --dry-run`, `update --check`, `list` and `doctor` do not
rewrite lockfiles or generated output. Aliases, recorded selection, bundle
membership and unrelated item/plugin/MCP records remain intact. The label
canonicalization itself does not change the schema; the reinstall adopts a
`schema: 1` lockfile as described in §4 (State files).

The supported historical authority grammar and reconciliation limits are defined
in the
[ADR-0011 amendment](https://github.com/driftsys/upskill/blob/main/docs/adr/0011-generic-git-url-source.md#amendment-persisted-gitlab-source-labels-2026-10-12).
Unsupported or ambiguous labels fail before fetch with the recorded label and
guidance to reconcile a verified HTTPS URL, ref and subfolder. Modern `add`
still rejects the removed GitLab shorthands with exit 2; use a full HTTPS URL.

### 2.3 `remove`

```text
upskill remove [name...] [--source <label>] [--global|--project] [--force]
```

Removes installed items from the matching scope. Without a scope flag, `remove`
uses the project scope inside a git repository and the global scope outside one.
When the current directory is the home directory, the project scope is refused
with exit code 2 and a message that asks for `--global`. When a named item is
not in the lockfile of that scope but the other scope records it, `remove` fails
as for any unknown name and prints
`hint: '<name>' is installed in the <scope> scope (<root>); pass --<scope>` to
stderr, one line for each such name. A name that the current scope also holds
gets no such line. When no name qualifies, `remove` prints the `upskill doctor`
hint instead; `update <name>` does the same. Either name one or more items, or
pass `--source <label>` to remove every item that came from a single source. On
a terminal, `remove --source` checks the scope before it asks for confirmation.
`--yes` and non-interactive runs skip the prompt. Bare `upskill remove` is
rejected — be explicit. Ancillary files (`CLAUDE.md`, `opencode.json`,
`.vscode/settings.json`) are not touched, except that removing an item of a
bundle, or the source of a bundle with `--source`, deletes its installed
opencode `plugin_uri` entry from the `plugin` and `plugins` arrays of the config
for the scope. For a `module` plugin, global `remove` and a global `update` that
drops the plugin delete the exact module string from both arrays of the global
config. A project record without `config_write` is treated as a URI when the
project config lists its exact identifier and as a module otherwise. An entry
stays when another installed plugin record in the lockfile references it. In the
project scope, only a record of the same kind (URI or module) counts. A project
`remove` or `update` that drops the last module record leaves the global config
intact. If the exact identifier is still listed there, one notice per module
appears on stderr, including with `--quiet`.

```text
opencode plugin <module> stays in the global opencode config; run `opencode plugin remove <module>` if no other project uses it
```

In the global scope, removing a rule that is installed for opencode also deletes
its `instructions` entry from the global opencode config.

The lockfile can record a file in the item's `files` or `pending` list (§4). A
recorded file is **owned** when it is a regular file that matches the recorded
hash. `remove` deletes it. It is **modified** when neither its content hash nor
its raw hash matches (§2.1), or when it is no longer a regular file. `remove`
keeps it and prints `kept modified file: <path>` to stderr; `--force` deletes a
modified regular file, but never a path that is not a regular file. A recorded
regular file that cannot be read is handled as modified. An absent recorded file
is ignored. In the item's own output directories identified by the lockfile,
including resource subdirectories, `remove` also deletes unrecorded regular
files named `.upskill-stage-<16 hex digits>` or `.upskill-excluded-*.tmp`. These
names are reserved for temporary files. `remove` keeps other unrecorded files
and temporary files in shared kind directories or in directories that contain
another item's recorded paths, including through symbolic links. When `remove`
adopts only the entrypoints of a removed item (§4), it prints
`kept unrecorded file: <path>` to stderr for each unrecorded regular file it
finds still in the item's output directories, including with `--quiet`. It reads
local sources for adoption and does not fetch remote sources. Empty item
directories are deleted. Client roots and kind directories are kept. Before any
deletion, `remove` checks the `files` and `pending` records of every item in the
lockfile of the scope, also of items that it does not remove. A recorded path
outside the layout that upskill writes for its item (the entry file or the
resource directory of the item, for any client and scope, including the paths of
released versions) makes `remove` fail with exit code 1; the error names the
lockfile, the list, the item and the path, and nothing is deleted. Absolute
paths and paths with a `..` component are outside that layout. A symbolic link
in the item part of a recorded path's parent directories makes `remove` fail
before any deletion. An item whose `files` and `pending` records are both empty
has no file deleted. Before any deletion and before the adoption, also with
`--force`, `remove` fails with exit code 1 when the source directory of another
installed item recorded from a local-path source contains a recorded file of an
item being removed (including a modified file that `remove` keeps), or a
temporary file selected for deletion. The error names both items and asks to
remove the other item first. The command leaves the files and lockfile in place.
A git source is not fetched for this check, only the recorded local sources of
the items that stay installed are read, such a source that does not exist is
skipped, and such a source that exists and cannot be read fails `remove` with
exit code 1 and an error that names its source label, before any deletion. With
a `schema: 1` lockfile, the recorded files are those that the adoption (§4)
would record; the check runs before the adoption and saves nothing. The lockfile
entry of each removed item is dropped. `remove` adopts a `schema: 1` lockfile
and prints the adoption notice, except when a name is not in the lockfile, which
is an error, and when the check above refuses it.

### 2.4 `list` / `doctor`

- `list` — show installed content from `.upskill-lock.json`, grouped by kind.
  Bundles are surfaced in a separate section. The `--available` view (items
  discoverable from configured sources) is deferred for a future release.
  Without a scope flag, `list` and `doctor` report both scopes: the project
  scope (the current directory, in or outside a git repository) first, then the
  global scope (`$HOME`). `--global` or `--project` limits the report to that
  scope. When the current directory is the home directory, only the global scope
  is reported, and `--project` is refused with exit code 2 and a message that
  asks for `--global`. When neither `HOME` nor `USERPROFILE` is set, only the
  project scope is reported and stderr gets
  `note: the global scope is not shown: HOME is not set`. With `--json`, `list`
  prints `{"scopes": [{"scope", "root", <the buckets>}]}` and `doctor` prints
  `{"scopes": [...], "in_both_scopes": [...], "support": [...]}`; both also when
  one scope is selected. `list` prints `excluded: <names>` at the end of the
  block of a scope that has excluded item names, also when the scope has no
  items, and the `excludes` key of the scope in `--json` (omitted when empty).
- `doctor` — verify on-disk state matches the lock file. The per-scope buckets
  are missing per-client outputs (reinstall fixes), modified recorded files
  (content differs from the recorded hash, compared as in §2.1), recorded files
  that could not be inspected (`doctor` continues with the others), SSOT hash
  drift on `local:` sources (`update` fixes; for a recorded `.bundle.yaml`
  source, the items are looked up in the registry root that `add` resolves for
  the bundle file, see §2.6; `doctor` finds each item in the source the way
  `add` discovers items, in a child or grandchild directory with the entry's
  kind and recorded folder name; among several, the one with the recorded item
  name, else the entry is reported as missing in the source), lockfile entries
  with no recoverable source (`remove` fixes), installed plugins missing from
  the client (`update --yes` reinstalls them, also when no item changed, for a
  source without a kind restriction and a client that the plugin selection of
  the bundle selects (§2.6); a source under a kind restriction skips the plugin
  and MCP steps and this repair; an opencode plugin recorded with `config_write`
  is checked in the `opencode.json` of the scope only, and no opencode command
  is run for it; a project record without `config_write` is also treated as a
  URI when the project config lists its exact identifier; for a `module` plugin,
  `doctor` checks for the exact module string in the global config's `plugin`
  and `plugins` arrays in both scopes, then queries `opencode plugin list` if
  the entry is absent; with an opencode version below 2, no `opencode plugin`
  command is run and the plugin is not reported missing; for a plugin whose
  bundle's recorded source is the source of no recorded item, which `update`
  does not reach, and for a plugin of a source under a kind restriction,
  `doctor` names the `upskill add` command instead), skipped plugins
  (informational — CLI was absent, or opencode was below version 2, at install
  time; `update --yes` tries them again, for a client that the plugin selection
  of the bundle selects, and records `installed` when the install succeeds; a
  skipped plugin of a client outside that selection stays reported until a run
  selects the client; a plugin that needs a manual step, status `instructions`,
  is listed with them and keeps its instructions: `update` runs no install for
  it and prints its instructions again when it applies the source), orphaned
  dependencies (informational), MCP server reconciliation, MCP records whose
  bundle the lockfile does not record (`orphaned_mcps`, informational; `remove`
  and `update` keep them; one entry for each record, that is for each server and
  client, and each entry names the
  `upskill remove-mcp <name> --bundle <bundle> --<scope>` command, with the name
  and the bundle quoted for a POSIX shell when needed, the name after `--` when
  it starts with `-`, and the bundle written `--bundle=<bundle>` when it starts
  with `-`; that command removes only the records of that bundle and keeps the
  records of an installed bundle with the same server name; such a record is not
  part of the MCP server reconciliation, whatever its registration state, and
  does not cause exit 1, because `update --yes` cannot configure the server of a
  bundle that is no longer installed, issue #674), and interrupted items (an
  item with a non-empty `pending` record: run the same command again to complete
  it). The `leftover_files` array lists unrecorded regular files named
  `.upskill-stage-<16 hex digits>` or `.upskill-excluded-*.tmp` in recorded
  output directories and in the output directories of the recorded exclude
  names. It is advisory. The global scope also reports recorded earlier Copilot
  paths (`earlier_layout`). Entry files and resources are included. Each item
  lists every earlier path in `files`. When any are absent, it also lists them
  in `missing_files`. `upskill update --global` moves unchanged outputs and
  drops absent paths from the record. Update keeps edited copies by default.
  Make an unreadable file readable before updating. The scan lists regular files
  outside the lockfile's coverage under `$HOME/.github/skills`,
  `$HOME/.github/instructions` and `$HOME/.github/agents` in
  `unrecorded_earlier_layout`. Ownership comparisons use the on-disk spelling.
  The scan skips symbolic links and continues past unreadable paths, which it
  lists in `unreadable_earlier_layout` when present. Both lists are advisory.
  upskill leaves the unrecorded files in place. Delete them by hand if they are
  no longer needed. `earlier_layout` and `unrecorded_earlier_layout` are always
  present in JSON and hold empty arrays in the project scope. The earlier layout
  paths, leftover file paths and pending file paths in JSON use forward slashes.
  The global report also includes rules recorded for opencode whose absolute
  path is missing from the `instructions` array of the global opencode config
  (`missing_rule_entries`; `upskill update --global` writes them again, also
  when the file has no `instructions` array; it cannot repair a file that is not
  strict JSON or whose `instructions` is not an array), and entries of the form
  `<home>/.agents/rules/<name>/RULE.md` in that array for a name that the
  lockfile does not record as an opencode rule (`stale_rule_entries`; for a rule
  that the lockfile records for other clients, `recorded` is `true` and
  `upskill update --global` and `upskill add --global` delete the entry; for a
  name that the lockfile does not record, `recorded` is `false` and the user
  deletes the entry by hand; entries in another form are not reported). `doctor`
  also prints a note for each item that the lockfiles of both scopes record; the
  note does not change the exit code. After the scope reports, `doctor` prints
  the support level of each client and kind (`Support levels:`; the compiled
  table in `src/support.rs`, stated in the user guide page "Support levels");
  the section does not change the exit code and is not based on a detection of
  client versions (the plugin check runs `opencode --version` before any
  `opencode plugin list`, ADR-0008). Exit 0 when clean, 1 when any drift bucket
  is non-empty, including `earlier_layout`. Skipped plugins, temporary leftovers
  and unrecorded earlier global paths are advisory. `doctor` compares each
  recorded path against all of its hashes in `files` and `pending`. Paths
  outside the client roots, with fewer than three components or with a `..`
  component are skipped. When neither record contains files, `doctor` checks the
  per-client entry files. For schema 1 global items it also recognizes resources
  at their earlier Copilot layout paths. The `interrupted` bucket lists paths
  recorded only in `pending` under `pending_files`, with a scope-relative `path`
  and a `state` of `present`, `missing`, `modified` or `unreadable`. Unreadable
  paths include an `error` string. For a new item without completed file records
  the pending file findings appear under `interrupted`. An absent earlier-layout
  record of an existing item is reported under `earlier_layout`.

### 2.5 `new` / `lint` / `fmt`

Author commands. Run inside a source-registry working tree.

- `new <kind> <name>` — scaffold a new SSOT item directory (`<kind>` is one of
  `rule`, `skill`, `agent`, `hook`).
- `lint [paths...] [--strict]` — validate SSOT files. `--strict` is the CI mode
  (warnings become errors).
- `fmt [paths...]` — canonicalise YAML frontmatter and format Markdown bodies
  with dprint.

For directory paths, `lint` and `fmt` look for entry files in the root, in
immediate item directories, and one category level down. The item walk includes
hidden directories. The recursive bundle walk includes hidden bundle files such
as `.ok.bundle.yaml` and skips hidden subdirectories. It reports an error if it
cannot open the root directory, if iteration over an opened directory returns an
error for an entry, if it cannot read the file type of an entry, or if a
subdirectory walk fails. It skips a subdirectory that it cannot open. The item
walk can still report an unreadable kind or category directory.

### 2.6 Bundles

A **bundle** is a `*.bundle.yaml` manifest that names a curated set of items and
(optionally) other bundles to install together. Bundles contain no content of
their own; they reference items by `name`. Frontmatter shape is defined in
[format-spec §3.7](https://github.com/driftsys/upskill/blob/main/docs/topics/0001-content-format.md#37-bundle-schema).

`upskill add <source>:path/to/foo.bundle.yaml` installs a bundle. Implementation
behaviour:

- **Items.** Every entry in `items.rules`, `items.skills`, `items.agents` is
  resolved against the same source repository and installed. Entries of
  `items.hooks` are not installed. `add`, `update` and `pack` fail before any
  write when a bundle of the resolved closure lists a name, of any of the four
  kinds, that no item directory of its source provides, and the message names
  each one (issue #642). A skill is matched by its folder name, a rule, agent or
  hook by its frontmatter `name` when present, else by its folder name. A name
  that the run or the lockfile record excludes is not checked. Each distinct
  name per kind of the resolved bundles is counted on stderr, for example:

  ```text
  skipped N hook item(s): only `upskill pack` writes them
  ```

  LSP servers declared in `lsps` are counted in the same line as
  `N LSP server(s)`, after hooks when present. No line is printed with `--quiet`
  or any `--kind` restriction. A whole-source install without a resolved bundle
  ignores hook directories without a line. A positional name that matches only a
  hook item, when the source is a directory, fails with exit code 1 before any
  write and names `upskill pack`. A source that is a `*.bundle.yaml` file does
  not check positional names, and a name that matches both a bundle and a hook
  item resolves as the bundle. A source that is a hook item directory also fails
  with exit code 1 and names `upskill pack`. `--kind` still accepts only `rule`,
  `skill` and `agent`; `--kind hook` and excluding only a hook name are usage
  errors (exit code 2). Unresolved installable names error out before any write.
  The source of a bundle file is the registry root found upward from it: the
  first directory, starting at the directory of the bundle file, that holds an
  item in a child or grandchild directory, or the directory of the bundle file
  when no such directory exists. When bundle discovery from that root cannot
  reach the file (a directory between them starts with a dot), the source is the
  directory that holds its `bundles` directory, or the directory of the bundle
  file when that directory is not named `bundles`. A bundle that selects no item
  and only declares `requires:` is valid also when that source holds no item.
- **Plugin clients.** The plugin step installs each plugin of a bundle only for
  the declared clients that the plugin selection selects (#743). For `add`, the
  plugin selection is the client selection: the client flags (`--claude`,
  `--copilot`, `--vscode`, `--opencode`) or the `clients` setting, and every
  client without either. `update` with a client flag or the `clients` setting
  uses that selection. A bare `update` uses, for each bundle, the `clients` of
  its own lockfile record, and every client when the record has none. A bundle
  without a record, for example one that a new `requires:` reaches, gets the
  union of the `clients` of the source's bundle records, or every client when
  one of them has none. The same selection limits the plugin preview of `update`
  and its repair of a missing or skipped plugin (ADR-0008).
- **opencode plugins.** For a `module` plugin, opencode 2.1.4 writes the exact
  argument to the `plugins` array of the global config in both scopes, including
  any `@version` suffix. The file is `$XDG_CONFIG_HOME/opencode/opencode.json`
  when `XDG_CONFIG_HOME` is set and absolute, or
  `~/.config/opencode/opencode.json` otherwise. opencode accepts npm registry
  and Git package specifiers as modules and refuses local paths and `file:`
  specifiers. upskill writes `plugin_uri` plugins directly to the config file of
  the install scope.
- **Transitive `requires:`.** When the bundle declares `requires:`, every bundle
  in the transitive closure is installed. A bare `{ name }` entry is resolved
  against the same source; a `{ name, source }` entry is resolved cross-source
  (`source` reuses the `upskill add` DSL), and the closure MAY span sources.
  Each bundle and item is recorded in the lockfile under its own source.
  Circular `requires:` is rejected; the same bundle name resolving to two
  different sources within one closure is an error.
- **Lockfile.** Each installed bundle is recorded as a top-level `bundles[]`
  entry in `.upskill-lock.json` alongside its resolved items. Its `items` list
  contains the names declared by the bundle manifest, including names that the
  run excludes or skips. No command reads it as the installed set; installed
  items have separate entries. `update` resolves the bundle again and retries a
  skipped item. The same item may appear in multiple bundle `items[]` lists; it
  is installed once. A bundle that the closure reached through `requires:`
  records its requiring bundles in the optional `required_by` array
  (`bundle:<name>`, sorted, omitted when empty); a bundle requested by the user
  records none. A bundle recorded without `required_by` keeps none when a later
  install reaches it through `requires:`.
- **Update.** A full `update` resolves the root bundles again and reaches the
  other bundles through `requires:`, across sources too. A root bundle is a
  bundle without `required_by`, or one whose `required_by` chain reaches no
  recorded root. A dependency bundle is resolved from its own record, as a root,
  when the run does not read the source of each of its roots: in
  `update <name>`, or when a root source has no selected entry. Such a run keeps
  the `required_by` of the record. The entries of a dependency bundle join the
  block of the first source whose resolution provides them, otherwise the block
  of one of their root sources; an entry that several dependency bundles list
  has the root sources of all of them. After each applied source, a requirer
  that its resolution evaluated and that no longer reaches a dependency bundle
  leaves the `required_by` of that bundle, and a dependency bundle that no
  resolution of the run reaches is dropped from the lockfile once every one of
  its root sources is applied. Its plugin records are dropped with it. Its
  opencode entries follow the config cleanup rules of `remove`. Its MCP entries
  are kept. Each of its items that no resolution provides is removed, reported
  as `removed — no longer in source`; an item that another root still reaches is
  kept, and so is an item that an installed item requires when the run did not
  evaluate that requirer (§2.2). An item that the lockfile marks `direct` (§4)
  is kept when a dependency bundle that lists it is dropped, as long as its
  source still holds it. An entry written before the field `direct` existed is
  never direct: when such an item is also a member of a dropped dependency
  bundle, it is removed with that bundle, and `upskill add <source> <item>`
  installs it again. An item outside the kind restriction of the source that
  resolves it is kept unchanged. When a root source is skipped, the items of its
  dependency bundles are kept and reported as skipped, unless another resolution
  of the run provides them. A root bundle that lists no item can drop its
  `requires:`; its former dependency items are then removed. A root source
  resolves with the kinds of its root bundles when each of them has recorded
  kinds, together with the kinds of the dependency bundles that they reach (the
  union of the recorded kinds of the roots of each dependency bundle); a
  dependency bundle without kinds adds none. A lockfile written before
  `required_by` existed records every bundle as a root, so `update` keeps a
  dependency that its root no longer requires. To drop such a dependency once,
  run `upskill remove <item>...` with the items of the dependency bundle:
  removing an item also drops each bundle record that lists it. There is no
  `remove <bundle-name>` form. Removing and adding the root bundle again does
  not repair the record, because a bundle recorded without `required_by` keeps
  none.
- **Removal.** `upskill remove --source <label>` removes every item that came
  from that source, including those introduced via bundles. A
  bundle-name-targeted removal (`remove <bundle-name>` removing only items
  exclusive to that bundle) is not yet implemented.

### 2.7 Aliases

`add` does **not** alias to `install`. `remove` does **not** alias to
`uninstall`. The unified verb names are canonical.

### 2.8 `pack`

Build plugin directories from one or more named bundles of the current source
registry, or with `--all` from every bundle of it. Bundles are built in name
order, and a repeated name is built once. Each entry bundle is resolved in the
current directory; a `requires` entry with a `source` is fetched from that
source. `--out` is required. With no client flag, the Claude Code and Copilot
CLI outputs are written for each bundle. `--claude`, `--copilot` and `--codex`
select clients and can be combined. The text below describes the Claude Code and
Copilot CLI outputs; [Codex output](#codex-output-experimental) states the
differences for Codex. `--quiet` suppresses the result lines.

`--all` in a registry without bundles fails with exit code 1. `--all` together
with a bundle name is a usage error (exit code 2). Two bundle files that declare
one name fail the run with exit code 1, with a bundle name or with `--all`, even
when neither is named.

A client output that would hold only its manifest has nothing to pack. Examples
are the output of a bundle that only declares third-party plugins, because a
plugin cannot install another plugin, and the output of a bundle that holds only
rules with a path scope. `pack` does not write it and prints a warning on stderr
that names the bundle and the client. A named bundle with nothing to pack for
every selected client is a usage error (exit code 2), and nothing is written;
the error names the third-party plugins as the cause only when the bundle
declares plugins, and otherwise says that its plugin would hold only its
manifest. With `--catalog`, a skipped output gets no marketplace entry, and an
earlier entry of it is removed when its `source` is inside `--out` and names no
plugin directory packed in the run, in a named run as well as with `--all`;
`pack` reports the removal and deletes no plugin directory. An entry whose
`source` is outside `--out` is kept. `--all` skips such a bundle with the
warning and builds the others. `--all` that packs no output fails with exit code
1 before it writes a plugin directory or a marketplace file, so no marketplace
entry is removed (#678).

```bash
upskill pack my-bundle --out dist
upskill pack --all --out dist
```

| Content              | Claude Code output                 | Copilot CLI output                 |
| -------------------- | ---------------------------------- | ---------------------------------- |
| Directory            | `<out>/<bundle>-claude/`           | `<out>/<bundle>-copilot/`          |
| Manifest             | `.claude-plugin/plugin.json`       | `plugin.json`                      |
| Skills               | `skills/<name>/SKILL.md`           | `skills/<name>/SKILL.md`           |
| Agents               | `agents/<name>.md`                 | `agents/<name>.agent.md`           |
| MCP servers          | `.mcp.json`                        | `.mcp.json`                        |
| LSP servers          | `.lsp.json`                        | `lsp.json`                         |
| Third-party plugins  | `skills/<bundle>-plugins/SKILL.md` | `skills/<bundle>-plugins/SKILL.md` |
| Rule script          | `hooks/rule.sh`                    | `hooks/rule.sh`                    |
| Rule texts           | `rules/<name>.<event>.json`        | `rules/<name>.<event>.json`        |
| Rule resources       | `rules/<name>/`                    | `rules/<name>/`                    |
| Hook file            | `hooks/hooks.json`                 | `hooks.json`                       |
| Context hook texts   | `hooks/context/<event>.json`       | `hooks/context/<event>.json`       |
| Command hook scripts | `hooks/<name>/`                    | `hooks/<name>/`                    |

A skill that the user calls by name is an ordinary skill
([format-spec §3.9](https://github.com/driftsys/upskill/blob/main/docs/topics/0001-content-format.md#39-skills-that-a-user-calls-by-name)).
`pack` keeps `argument-hint`, `disable-model-invocation` and `$ARGUMENTS` in
both outputs. The user calls the skill as `/<plugin>:<name>`.

When a bundle of the closure declares a third-party plugin for the client, and
the output holds a file other than its manifest, `pack` writes the user-only
skill `skills/<bundle>-plugins/SKILL.md`. The skill lists the declared plugins
of that client in name order, each with its `install_url` or `instructions_url`
when it has one, and asks the model to give the list to the user. It does not
install them. If a skill in the same output already has the name
`<bundle>-plugins`, `pack` fails with exit code 1 before any output is written.

`pack` renders the always-on rules of the closure as hooks. Neither client loads
a rule file from a plugin, so a hook prints the text of the rule at the start of
a session and at the start of a subagent. The author writes no hook item for a
rule. A smoke test of these hooks with a hosted git marketplace passed in both
clients on 2027-01-01
([technote](https://github.com/driftsys/upskill/blob/main/docs/technotes/t6-plugin-rules-smoke.md),
[AD-0050](https://github.com/driftsys/upskill/blob/main/docs/adr/0050-plugin-rules-through-hooks.md),
Decision 15).

A rule with a path scope (`scope.paths`) is not in the plugin. `pack` prints one
warning on stderr for each bundle and client that has such rules, also with
`--quiet`:

```text
warning: bundle `<bundle>` for <client>: 1 rule with a path scope is not in the plugin (<name>); install it with `upskill add`
```

A rule whose only path is `**` has a path scope for Claude Code and is always-on
for Copilot CLI. A rule without text gives no file, no hook and no warning.

For each always-on rule and each of the events `session-start` and
`subagent-start`, `pack` writes the text of the generated rule file, without its
frontmatter, to `rules/<name>.<event>.json`, in the JSON form of a context hook
of that client, and one hook command:

```text
sh "${CLAUDE_PLUGIN_ROOT}/hooks/rule.sh" claude <event> <name> <hash>
sh "${COPILOT_PLUGIN_ROOT}/hooks/rule.sh" copilot <event> <name> <hash>
```

`<hash>` is the first 16 hexadecimal characters of the SHA-256 of the rule text.
Claude Code gets one entry for each event, which holds the commands of all
rules; the `session-start` entry has the matcher `startup|clear|compact`, and
the `subagent-start` entry has no matcher. Copilot CLI gets one entry for each
event and rule, without a matcher and without a `powershell` command.

The resources of an always-on rule are copied to `rules/<name>/` with their file
modes. The text of such a rule ends with an empty line and this line:

```text
Relative links in this rule start at the directory @UPSKILL_RULE_DIR@. The resource files of this rule are in its subdirectory `<name>`.
```

The script replaces the token with the absolute path of the directory `rules` of
the plugin. A link to a resource is written as in the generated rule file, where
it starts with `<name>/`, so the linked path starts at that directory.

The following errors of an always-on rule name the rule and fail with exit code
1 before any output is written:

- The larger of its two text files for the client, plus 256 bytes when the rule
  has resources, is above 10,000 bytes. A non-ASCII character is counted in its
  escaped form.
- Its name holds a character other than an ASCII letter, a digit, `-` or `_`, or
  starts with a hyphen.
- Its text holds the token `@UPSKILL_RULE_DIR@`.

`hooks/rule.sh` is a POSIX `sh` script that every rule command runs. It does not
call `upskill`. It exits with code 0 and prints the text of the rule, except in
these cases, in which it prints nothing:

- The client loads the rule from a file that `upskill add` writes. For Claude
  Code, at both events, this is `.claude/rules/<name>.md` in the project
  directory or in the home directory. For Copilot CLI, at `session-start` only,
  this is `.github/instructions/<name>.instructions.md` in the project directory
  or `.copilot/instructions/<name>.instructions.md` in the home directory. The
  script does not look in the home directory when `CLAUDE_CONFIG_DIR` (Claude
  Code) or `COPILOT_HOME` (Copilot CLI) is set, because the client then reads
  another directory. The script checks only that the file exists, not its
  content. The project directory is `CLAUDE_PROJECT_DIR` or
  `COPILOT_PROJECT_DIR`, else the `cwd` of the hook input, else the current
  directory.
- The same text of the rule was printed in the last 10 seconds for the same
  event, with the same session identifier, event source and agent identifier.
  Two installed plugins that hold the same rule therefore give it one time. The
  script records each delivery in a marker file in
  `${TMPDIR:-/tmp}/upskill-rules-<uid>/`. It prints the text when it cannot use
  a marker, for example when the hook input has no session identifier, or no
  agent identifier at `subagent-start`. upskill does not delete the marker
  files.
- The text file of the rule is missing.

`pack` renders the hook items in the bundle's `requires` closure. For context
hooks, it writes static JSON files. The
[content format, §3.10](format-spec.md#310-hook-specific-fields) maps portable
event names to client event names. For each context event and each distinct
resolved matcher, it processes `@client` directives, trims each text and joins
nonempty texts in closure order with one blank line. Required bundles come
first, followed by each bundle's `items.hooks` order. The first matcher group
writes `hooks/context/<event>.json`; later groups write `<event>-2.json`,
`<event>-3.json`, and so on, in creation order for that client. Empty text
produces no entry or context file.

Claude Code context JSON contains `hookSpecificOutput.hookEventName` and
`hookSpecificOutput.additionalContext`. Copilot CLI context JSON contains only
`additionalContext`. Every non-ASCII character in these files is escaped as
lowercase `\uXXXX` UTF-16 units, with a surrogate pair above U+FFFF; each
context file is ASCII only. A generated context hook prints this static file and
does not call `upskill`.

The Claude Code entry runs `cat "${CLAUDE_PLUGIN_ROOT}/hooks/context/<file>"`.
The Copilot CLI entry sets `bash` to
`cat "${COPILOT_PLUGIN_ROOT}/hooks/context/<file>"` and `powershell` to
`Get-Content -Raw -Encoding UTF8 -LiteralPath "$env:COPILOT_PLUGIN_ROOT/hooks/context/<file>"`.
Copilot CLI sets `COPILOT_PLUGIN_ROOT` to the installation directory of the
plugin in the environment of a plugin hook (Copilot CLI changelog, 1.0.26;
technote T4, trial 5). The paths do not depend on the working directory of the
hook: Copilot CLI 1.0.88 runs a hook without `cwd` in the project root, but one
local-install observation saw the plugin directory (technote T4, trial 5).

A matcher string applies unchanged to every client. A context hook on
`prompt-submit` or `stop` cannot have a matcher, because Claude Code ignores a
matcher on these events; a command hook on them may have one. A matcher map
selects the `claude`, `copilot` and `codex` values; a client without a key gets
no hook for that event. A `session-start` context hook without a matcher gets
`startup|clear|compact` in Claude Code and no matcher in Copilot CLI. Other
context events without a matcher get no matcher in either client. Each event
array holds the rule entries first, in rule name order, then context entries in
matcher-group creation order, then command entries in closure order. A rule
entry and a context entry stay separate even if they have the same matcher.

For each hook item with a command event (`run`), `pack` copies the item
resources to `hooks/<name>/`, excluding entry files and `ignore` matches and
preserving file modes. It copies the directory only into the output of a client
that gets at least one command entry for that item. Each command event writes
one entry, in closure order, after the context entries. Events of one item are
sorted by portable event name.

The Claude Code command is
`UPSKILL_CLIENT=claude "${CLAUDE_PLUGIN_ROOT}/hooks/<name>/<run>"`. The Copilot
CLI `bash` command is
`UPSKILL_CLIENT=copilot "${COPILOT_PLUGIN_ROOT}/hooks/<name>/<run>"`; it has no
`powershell` command. The Copilot CLI changelog of 1.0.115 lists a fix for
plugin hooks whose executable path uses `${COPILOT_PLUGIN_ROOT}`, so an earlier
version may not run this command. No trial has run a packed hook with these
Copilot paths in a live Copilot CLI session. A fixture plugin with the same
command forms ran in Copilot CLI 1.0.116, from the project root and from a
subdirectory, once the project directory was a trusted folder (technote T4,
section 6; issue #671). The shell prefix sets `UPSKILL_CLIENT` to `claude` or
`copilot`. `timeout` is written as `timeout` in Claude Code and `timeoutSec` in
Copilot CLI, in seconds. A command hook has no default matcher, including on
`session-start`.

Every `run` must name a copied resource. A missing file, an entry file, an
`ignore` match, a symbolic link, or (on Unix) a file without an executable bit
fails with exit code 1 before any output is written, even when a matcher
excludes the selected client. The error identifies the hook and its bundle and
lists the problems that the hook check finds, one per line. It checks the
directives of the whole hook body only when it found no other problem.

A hook file is written when the client output has an always-on rule or hook
items produce an entry. Without either, no hook file is written. Two bundles
that list one hook name fail with exit code 1 and identify both bundles. A
listed hook without a directory holding `HOOK.md`, an unreadable or invalid
`HOOK.md`, or any hook validation problem also fails with exit code 1 before any
output is written. Reading and validation errors identify the hook and its
bundle; validation errors include the source path of each problem. Hook
validation includes the effective name rule, the reserved name `context`, event
settings, body sections, text and client directives.

Skills and agents include the bundle's `requires` closure and use the existing
client generators. Skill resources are copied beside their `SKILL.md`. The
manifest takes `name`, `description`, optional `license` and optional
`metadata.version` (as `version`) from the bundle. No README and no LICENSE file
is written, so `claude plugin validate` reports both as missing.

`pack` writes the MCP servers of the bundle closure under `mcpServers` in
`.mcp.json` at the root of each client directory. A local server contains
`command`, `args` and `env`; a remote server contains `type`, `url` and
`headers`. Empty `args`, `env` and `headers` are omitted. `requires-env` is not
written. An output without MCP servers has no `.mcp.json`. The client loads the
servers from the plugin. No trial has confirmed that a client removes them when
a plugin from a hosted marketplace is uninstalled. Equal server objects declared
under one name in several bundles produce one entry. If two bundles of the
closure declare one server name with different written content, `pack` fails
with exit code 1 before writing output. A difference only in `requires-env` does
not cause a conflict.

`pack` also writes the
[`lsps` map](https://github.com/driftsys/upskill/blob/main/docs/topics/0001-content-format.md#lsps-map)
of the bundle closure. Each entry requires a non-empty `command` and a non-empty
`extensions` map from file extensions (a dot followed by at least one character)
to non-empty language identifiers; `args` and `env` are optional. The bundle
parser checks these rules, so `add`, `update` and `lint` also refuse a bundle
with an invalid entry. Claude Code uses `.lsp.json` at the plugin root, with one
top-level key per server and `extensionToLanguage` for the extensions map.
Copilot CLI uses `lsp.json` at the plugin root, with the servers below
`lspServers` and `fileExtensions` for the same map. Both formats contain
`command`, `args` and `env`; empty `args` and `env` are omitted. An output
without LSP servers has no LSP file. Equal declarations of one name produce one
entry. Different `command`, `args`, `env` or `extensions` values fail with exit
code 1 before writing output:

```text
LSP server `<name>` is declared with different content by the bundles `<first>` and `<second>`
```

The plugin does not install the server binary. `upskill add` and
`upskill update` do not configure LSP servers or record them in the lockfile.
They report their count in the same stderr skip line as hook items, unless
`--quiet` or a kind restriction applies.

All selected output directories are checked before writing. A non-empty client
directory is refused with exit code 1 unless `--force` is set. `--force`
replaces that directory, including removal of files from an earlier run. A file
or symbolic link at the client directory path is refused even with `--force`. An
unknown bundle fails with exit code 1 before any write. Each client directory is
first written in full to a staging directory next to it,
`.<bundle>-<client>.upskill-stage`. When all are written, each existing client
directory is renamed to `.<bundle>-<client>.upskill-old`, its staging directory
is renamed into place, and `pack` then tries to remove the `.upskill-old`
directories; one that cannot be removed is left in place. A failure while
writing or renaming tries to undo the renames already made, so every client
directory keeps its earlier content, and tries to remove the staging
directories. If an undo rename also fails, the earlier content is at the
`.upskill-old` path; the next `pack` run of that bundle deletes it, so copy it
away first. A file, directory or link left at a staging or `.upskill-old` path
by an earlier run is removed. An existing empty client directory is replaced by
a new one, also without `--force`.

The bundle name must be nonempty, must not start with a hyphen and may contain
only ASCII letters, digits and `- _ .`. A name selected by `--all` that fails
this rule stops the run with exit code 1; an invalid name given on the command
line is a usage error (exit code 2).

With `--catalog <root>`, `pack` writes the marketplace files
`<root>/.claude-plugin/marketplace.json` for Claude Code and
`<root>/.github/plugin/marketplace.json` for Copilot CLI, one file for each
selected client. The file for Codex is in
[Codex output](#codex-output-experimental). An excluded client's file is not
read or changed. `--out` must equal `<root>` or be below it, else exit code 2.
Both paths are made absolute and normalized by removing `.` and `..` components
without following symbolic links, so a `..` after a symbolic link names the
parent of the link. The plugin directories are written to the normalized
`--out`, the same path that `source` is computed from, so the plugin directories
and the marketplace files are always in one tree. The `Wrote` line of a plugin
directory then prints that normalized absolute path, also when `--out` is
relative.

Each packed entry holds `name` (the bundle name), `source` (the path from the
catalog root to the plugin directory, prefixed with `./`, with `/` separators)
and `description` (the bundle description), with no `version`. Entries are
sorted by name. An existing file keeps its top-level fields and entries of other
names; a packed bundle replaces its whole earlier entry, including any
`version`. An entry whose string `source` is inside `--out` and names no plugin
directory of that client packed in the run is removed with `--all`, and also in
a run with named bundles when its name is a bundle whose output for that client
the run skipped because it had nothing to pack. An `--all` run that packs no
output fails with exit code 1 and removes no entry. Each removal prints
`Removed <name> from <path>`. A source is inside `--out` when, after ignoring
empty and `.` components, it starts with the components of `--out` relative to
the root and has at least one more component. Absolute paths, sources containing
`..` and object sources are kept. When `--out` equals `--catalog`, `--all`
removes every entry whose `source` is a string that is not an absolute path, has
no `..` component and has at least one component other than `.`; that includes
string shorthand such as `owner/repo` and URL sources such as
`https://example.com/owner/repo`, unless the run packs it. No plugin directory
is deleted by catalog pruning. Keep hand-written plugins outside `--out` if
their entries must stay.

A new file needs both `--catalog-name` and `--catalog-owner`, which set `name`
and `owner.name`; a missing flag is a usage error (exit code 2). Both flags need
`--catalog` and non-empty values. They do not change an existing file's header.
An invalid existing file fails with exit code 1 before any write: it must be a
JSON object, `plugins`, if present, must be an array, and each entry must have a
string `name`. A file without `plugins` starts with an empty list.

Marketplace bytes are computed before any write. The files are written after all
plugin directories are in place and their `Wrote` lines have been printed. Each
marketplace file is written through `marketplace.json.tmp` in its own directory
and renamed into place; a failure removes the temporary file, exits with code 1
and leaves the plugin directories in place. Marketplace updates need no
`--force`. After successful writes, each file's removal lines in name order
precede its `Wrote <path>` line, Claude Code first. `--quiet` suppresses these
lines.

Top-level keys other than `plugins` are written in sorted order, followed by
`plugins`. Each entry has `name`, `source`, `description`, then any other keys
in sorted order; absent fields of kept entries stay absent. Nested object keys
are sorted. JSON uses two-space indentation and one trailing newline.

```bash
upskill pack --all --out market/plugins \
  --catalog market --catalog-name my-market --catalog-owner my-org
```

`pack` reads no lockfile and writes plugin directories below `--out`, plus the
selected marketplace files below `--catalog` when given. It does not install,
register or publish the plugin. The bundle schema adds the optional `lsps` map
without changing its version. Build the outputs in a marketplace repository and
install through the client. A smoke test with a hosted git marketplace passed in
both clients on 2026-11-28, before `pack` wrote rules as hooks. `doctor` gains
no row.

#### Codex output (experimental)

`--codex` writes `<out>/<bundle>-codex/`, a plugin in the
[Agent Plugins 1.0.0](https://agent-plugins.org/schemas/1.0.0/plugin.schema.json)
format. It combines with `--claude`, `--copilot`, `--all` and `--catalog`. Only
this flag selects the output. It has no row in the support table.

Codex CLI 0.179.0 installed this output from a generated catalog on 2027-01-02,
and listed its skills, hooks and MCP servers, except the servers named below. In
a
[trial](https://github.com/driftsys/upskill/blob/main/docs/adr/0050-plugin-rules-through-hooks.md#trial-of-the-codex-output-2027-01-02)
with a local stand-in for the model, its rules and context hooks reached the
request after the hooks were trusted. A trial with a hosted model and the smoke
test are open.

| Content             | Codex output                                      |
| ------------------- | ------------------------------------------------- |
| Manifest            | `plugin.json`                                     |
| Skills              | `skills/<name>/SKILL.md`                          |
| User-only skills    | also `skills/<name>/agents/openai.yaml`           |
| MCP servers         | `mcp.json`                                        |
| Hook file           | `hooks/hooks.json`                                |
| Rules, hook content | the paths of the Claude Code output               |
| Marketplace file    | `<root>/.agents/plugins/marketplace.json`         |
| Agents, LSP servers | not in the plugin; `pack` names them in a warning |
| Scoped rules        | not in the plugin; `pack` names them in a warning |
| Third-party plugins | no list; a bundle has no Codex plugin descriptor  |

- **Trust.** Codex does not run a hook before the user trusts it, and the rules
  arrive through hooks. Until then the rules are absent, and `codex exec` prints
  no message about it. After a plugin update the user must trust the hooks
  again, also when no rule changed.
- **Name.** The bundle name must have 1 to 64 characters of `a-z`, `0-9`, `.`
  and `-`, start and end with a letter or digit, and not contain `--` or `..`.
  Another name fails the whole run and writes nothing, also with `--all` or with
  another client flag. The exit code is 1, or 2 when the general name rule
  already refuses a name of the command line.
- **Catalog name.** The `name` of the marketplace file must be nonempty and hold
  only ASCII letters, digits, `_` and `-`, because Codex refuses another name.
  `pack` checks `--catalog-name` when it creates the file, and the name in the
  file when it exists. Another name fails the whole run with exit code 1 and
  writes nothing. An empty `--catalog-name` is a usage error (exit code 2).
- **Manifest.** It has `$schema`, and `extensions.com.openai.hooks` when the
  output has a hook file.
- **User-only skills.** Codex ignores `disable-model-invocation: true`. `pack`
  therefore writes `policy.allow_implicit_invocation: false` to
  `agents/openai.yaml` of such a skill. A file of the author at that path is
  kept when it holds this policy. Otherwise `pack` fails with exit code 1.
- **Rules.** The commands are
  `sh "${PLUGIN_ROOT}/hooks/rule.sh" codex <event> <name> <hash>`, and the JSON
  form is the one of Claude Code. The `session-start` matcher is
  `^(startup|clear|compact)$`, also for a context hook without a matcher. The
  script does not look for a rule file of the project or the home directory. The
  10,000-byte limit of a rule applies. A subagent that inherits the history of
  its parent, which is the default of Codex, gets each rule again, in addition
  to the copies in that history.
- **Context limit.** Each rule hook and each context hook has
  `additionalContextLimit: 5000`, in tokens. Codex turns longer text into a
  preview.
- **Hook items.** The event names are those of Claude Code. Commands use
  `PLUGIN_ROOT` and `UPSKILL_CLIENT=codex`. A matcher map without the key
  `codex` gives no Codex hook and no warning. Codex reduces a longer timeout of
  a `session-end` hook to 3 seconds.
- **MCP servers.** The types are `stdio` (a local server), `streamable-http`
  (from `http`) and `sse`. A server that sets `PLUGIN_ROOT` or `PLUGIN_DATA` in
  `env` fails the run with exit code 1, because the format reserves these names.

`pack` prints one warning for each bundle and each of these kinds, also with
`--quiet`: agents, LSP servers and rules with a path scope. MCP servers that
Codex does not fully use give up to three warnings. It prints none for
third-party plugins, and none for a hook whose matcher map has no key `codex`.
The warning about rules with a path scope does not name `upskill add`, which has
no Codex client. With `--codex` alone, different LSP declarations of one name
are not an error, because the output has no LSP file. For MCP servers, which
stay in `mcp.json`, there are three warnings:

- Codex ignores a server with the type `sse`, and a local server whose command
  holds `/` or `\` and does not start with `./`.
- Codex replaces `${PLUGIN_ROOT}` and `${PLUGIN_DATA}` in `args` and `env`, and
  no other `${...}` variable there. In the command, the URL and the headers it
  replaces none.
- Codex does not list an `Authorization` header. It is not known whether Codex
  sends it.

See
[AD-0049](https://github.com/driftsys/upskill/blob/main/docs/adr/0049-codex-project-rules-reader.md)
and
[AD-0050](https://github.com/driftsys/upskill/blob/main/docs/adr/0050-plugin-rules-through-hooks.md).

#### Known limits

A skill with `disable-model-invocation: true` (such as `<bundle>-plugins`)
cannot be started in Copilot CLI prompt mode (`-p`), which does not process
slash commands (technote T4, trial 1). The user starts it in an interactive
session. The rule hooks need `sh` on the host. Installing the same skills with
both a plugin and `add` exposes duplicates; references by short skill name are
not verified to resolve to `<plugin>:<skill>`. When both outputs are published
together, check that Copilot does not also load the Claude directory. OpenCode,
VS Code, hooks outside a plugin, third-party plugin packaging, and the detection
of duplicates other than rules are outside this command's scope.

Command hook limits:

- A script must be executable, read `UPSKILL_CLIENT` and handle each client's
  input and output format. `pack` does not translate hook input or output.
- A command hook does not run in PowerShell in Copilot CLI.
- Claude Code on Windows requires Git Bash for command hooks, according to the
  Claude Code documentation; this has not been tested.

Context hook limits:

- The Claude Code documentation states a limit of 10,000 characters for the
  context text of a hook. In a trial with plain text, one output of 15,067 bytes
  reached the model as a preview of about 2 KB, and two outputs of 7,049 and
  6,454 characters from two hook commands of one entry delivered a rule at the
  end of the second one
  ([trial](https://github.com/driftsys/upskill/blob/main/docs/technotes/ecosystem/rule-delivery-trial.md#size-on-claude-code)).
  It is not verified whether the limit counts the text or the whole JSON output,
  or whether it holds at the start of a subagent. No limit is known for Copilot
  CLI.
- Copilot CLI documents `matcher` only for `notification`, `permissionRequest`,
  `postToolUse`, `preCompact`, `preToolUse` and `subagentStart`; no trial has
  used it.
- The PowerShell command and a new `sessionStart` after compaction in Copilot
  CLI are not verified.
- The text of a `subagent-start` hook reaches the subagent only: for Copilot CLI
  from technote T4, trial 5; for Claude Code from its documentation.
- A user who installs the plugins of a bundle and of a bundle that it requires
  gets the context text two times (AD-0046, Consequences).

## 3. Generation pipeline

SSOT → per-client output runs on the developer's machine, on every install or
update. No CI generation step. No committed `dist/` artifacts.

### 3.1 Per-client output paths

Paths relative to the root of the scope, in the project scope and in the global
scope, except where the global scope is stated.

| Item kind | Claude Code                             | GitHub Copilot                                                | opencode                                           |
| --------- | --------------------------------------- | ------------------------------------------------------------- | -------------------------------------------------- |
| Rule      | `.claude/rules/<name>.md` with `paths:` | `.github/instructions/<name>.instructions.md` with `applyTo:` | `.agents/rules/<name>/RULE.md` (canonical-store)   |
| Skill     | `.claude/skills/<name>/SKILL.md`        | `.github/skills/<name>/SKILL.md`                              | `.agents/skills/<name>/SKILL.md` (canonical-store) |
| Agent     | `.claude/agents/<name>.md`              | `.github/agents/<name>.agent.md`                              | `.opencode/agents/<name>.md`                       |

In the global scope, Copilot content is written to the personal directories of
Copilot CLI under `$HOME`:

| Item kind | GitHub Copilot, global scope                   |
| --------- | ---------------------------------------------- |
| Rule      | `.copilot/instructions/<name>.instructions.md` |
| Skill     | `.copilot/skills/<name>/SKILL.md`              |
| Agent     | `.copilot/agents/<name>.agent.md`              |

Sources:
[Copilot CLI configuration directory](https://docs.github.com/en/copilot/reference/copilot-cli-reference/cli-config-dir-reference)
(`skills/` and `agents/` under `~/.copilot`) and
[custom instructions](https://docs.github.com/en/copilot/how-tos/copilot-cli/customize-copilot/add-custom-instructions)
(`$HOME/.copilot/instructions/**/*.instructions.md`). The Claude Code paths and
the opencode paths are the same in both scopes. upskill does not read
`COPILOT_HOME` or `CLAUDE_CONFIG_DIR`.

Per-client frontmatter mapping is defined in
[format-spec §7](https://github.com/driftsys/upskill/blob/main/docs/topics/0001-content-format.md#7-generation-client-specific-output)
and Appendix B.

### 3.2 Copy, not symlink

All installation is file copy or generated output. No symlinks anywhere. One
code path; Windows portability without Developer Mode or `core.symlinks=true`.

### 3.3 Markdown formatting

Generated output passes through embedded `dprint-plugin-markdown` (exact-pinned
at `=0.21.1`) before writing. This guarantees idempotence under the same
formatter in `dprint.json`. Authors who run `dprint` locally see no diffs on
generated files.

### 3.4 Ancillary file handling

Files outside the per-item path tree are managed idempotently. In the global
scope, `add` and `update` write no `CLAUDE.md` or `.vscode/settings.json` under
`$HOME`, and `update --dry-run` does not preview them. Claude Code reads
`~/.claude/rules` and Copilot CLI reads `~/.copilot/instructions` without a
hand-shake file. Files that earlier versions created stay in place and can be
deleted. The global opencode rule and agent output paths remain a documented
limit (§3.1).

In the project scope, rule registration in `opencode.json` and
`.vscode/settings.json` runs only when the lockfile after the run records a rule
of that run. A new rule that the run skips is not recorded; a skipped rule that
keeps its entry still counts. In the global scope, opencode `instructions`
entries are written only for the rules that the run writes for opencode. A
skipped rule gets no new entry, even when it keeps its lockfile entry. The
scope-specific files are:

- **`CLAUDE.md`** at repo root, project scope only — created once with
  `@AGENTS.md` content if absent. Never overwritten.
- **`.vscode/settings.json`**, project scope only —
  `chat.instructionsFilesLocations` is set; other keys preserved.
- **`opencode.json`**: in the project scope, the glob `.agents/rules/**/RULE.md`
  is checked when the lockfile after the run records a rule of that run. In the
  global scope upskill writes, for each rule that the run writes for opencode,
  the absolute path `<home>/.agents/rules/<name>/RULE.md` to the `instructions`
  array of the global opencode config, and no glob, because opencode expands no
  `**` there (ADR-0008, issue #581). `remove` and `add --exclude` delete the
  entry of a rule that they remove, `update` writes the entries of the rules it
  installs and deletes those of the rules that left the source, an install that
  records a rule for fewer clients deletes the entry of that rule, an `add` or
  `update` deletes a stale entry (an entry for a rule that the lockfile records
  for other clients than opencode, which `remove` keeps), and `doctor` reports a
  missing entry and a stale entry. `doctor` also reports an entry of the same
  form for a name that the lockfile does not record; upskill keeps that entry,
  and keeps every entry that it does not delete as described above. The rules
  step reads and parses the file whenever the run installs an opencode rule or
  deletes an entry, so a file that is not strict JSON fails such an `add` or
  `update` (`remove` ignores that error and leaves the entry), and `add` and
  `update` (not `remove`) read it also to find a stale entry when the lockfile
  records a rule for other clients than opencode (a file that cannot be read as
  JSON adds no deletion and no error there); the plugin and MCP steps read it
  when the run writes an entry of theirs. The plugin and MCP writers of both
  scopes use the opencode config file of the scope: the project root in the
  project scope, and `$XDG_CONFIG_HOME/opencode/` (when set and absolute) or
  `~/.config/opencode/` in the global scope. `doctor`, `update` and `remove` use
  the file of the scope whose lockfile they work on, not the scope that an entry
  of that lockfile records. A trial with opencode 2.1.4 confirmed that opencode
  reads `~/.config/opencode/opencode.json` and ignores `~/opencode.json`. The
  `XDG_CONFIG_HOME` location is used when set and absolute. In the trials of
  issue #581, opencode loaded the `instructions` of that location; no trial
  tested the plugin or MCP entries there. A `plugin_uri` plugin is written to
  the `plugins` array. upskill neither reads nor changes `$HOME/opencode.json`,
  which earlier versions wrote. In the project scope, the entry
  `".agents/rules/**/RULE.md"` is added to `instructions[]` when absent,
  including when a later install finds that it was removed. An existing entry
  leaves the file unchanged; unrelated entries and keys are preserved
  ([implementation](https://github.com/driftsys/upskill/blob/main/src/ancillary.rs),
  [call site](https://github.com/driftsys/upskill/blob/main/src/pipeline/prepared.rs)).
  In the project scope the installer relies on client glob expansion; this is a
  shipped write contract, not qualification of OpenCode 2.1.4 runtime behavior
  ([retained retry](https://github.com/driftsys/upskill/blob/main/docs/technotes/gate6-opencode-explicit-paths-retry.md)).

## 4. State files

Item entries in `.upskill-lock.json` have an optional boolean `direct`. `add`
sets it to `true` for an item that the user named as a positional item name, and
for every item of a directory source that is installed without names; it is
`false`, and omitted on write, for an item that was installed only as a bundle
member or as a `requires` dependency, and for an entry written before the field
existed. A later `add` that names the item sets it, and only `remove` clears it;
`update` keeps the recorded value and never sets it. `update` keeps a `direct`
item that its source still holds in two cases: when a recorded bundle that lists
it is no longer in its source (§2.2), and when a dependency bundle that lists it
is dropped (§2.6).

Bundle entries in `.upskill-lock.json` have an optional `kinds` array, for
example `"kinds": ["rule"]`, recording the restriction from `add --kind`. Absent
or empty means unrestricted; an empty list is omitted on write. Recorded kinds
are sorted without duplicates. `update` preserves them when the record names the
same source. Bundle entries are sorted by name. This field does not change the
bundle source schema.

Bundle entries also have an optional `clients` array, for example
`"clients": ["claude"]`, recording the plugin selection of the install (§2.6):
the client flags or the `clients` setting. Absent or empty means every client;
an empty list is omitted on write. Each run that installs the bundle writes it;
a bare `update` writes the selection that it read from the record.

`.upskill-lock.json` records what was installed, from where, at what resolved
git ref, with what content hashes. Both locations use the same schema. A save
uses CRLF when the existing lockfile contains CRLF line endings and LF
otherwise. A new lockfile is written with `schema: 3`; a `schema: 1` or
`schema: 2` lockfile is still read. A `schema: 2` lockfile has the same shape as
`schema: 3` and is written back as `schema: 3` without other change. The number
changed with the top-level `excludes` list: an upskill version that reads at
most `schema: 2` refuses the file instead of rewriting it without that list.
Each item entry may carry `files` and `pending` lists of records with `client`,
`path` and `sha256` fields. New `files` and `pending` records store the content
hash (§2.1). `add` and `update` fill `files` with the planned files of each
applied item and delete the recorded files that a reinstall no longer produces
and that are unchanged, unless another item installed by the same command writes
that path; a modified recorded file is kept and stays in `files`, unless
`--force` deletes it (§2.1, §2.2). File ownership and temporary file cleanup are
described in §2.3.

An `add` or `update` runs in this order. (1) It checks every destination and
decides which items are written; nothing is changed yet. (2) For each item that
is written and that writes at least one file or deletes at least one stale file,
it adds the planned files to `pending` (an item new to the lockfile is added
with an empty `files` list); the records already in `pending` stay. It saves the
lockfile when at least one item got a `pending` record. (3) For each item, it
deletes stale recorded files, removes accepted empty directories at file
destinations and writes each file to a new file `.upskill-stage-<16 hex digits>`
in its destination directory. After writing the stage file, it copies the
existing file's permissions, including its executable bits and any read-only
mode. When a file replaces a differently spelled file, that file is first
renamed to the new spelling, so its permissions are kept; when the rename is not
possible, the command reads its permissions and deletes it. A new resource gets
the source resource's mode and a new generated file gets the default mode of a
new file. The atomic rename makes the destination a separate file. Any hard link
to the replaced generated file or copied resource keeps its old content. On an
error the command deletes the stage file and stops. For an existing file, the
planned executable bits (§2.2) apply only when the file has the planned content
hash (§2.1) and is left in place. They do not apply to a file that an
interrupted run rewrote (its content matches `pending` and not `files`, and
other content is recorded for its path): that run kept its permissions. The
other permission bits are preserved. (4) An `add` that removes excluded items
moves their files aside and updates the global opencode instructions when a
removed rule targeted opencode. For each written item the command sets `files`
to the planned files and the records of its kept stale files, clears `pending`
(older `pending` hashes of a planned path are dropped), and saves the lockfile
with the bundle, plugin and MCP records from the install. The final save also
records the excludes and drops the entries of removed excluded items. After the
save, `add` deletes the files moved aside for exclusions. With `--exclude`, the
hand-shake files are written before this save; plugins and MCP servers follow
it, and a second save records them. If the command fails or is stopped between
(2) and (4), the lockfile keeps the `pending` records: a file that matches a
`pending` or `files` hash is owned, so running the same command again, without
`--force`, completes the operation, also after a second command that failed;
`doctor` reports the item as interrupted, and `remove` deletes the files of both
records. `update` completes an interrupted item also when its source did not
change: the block of its source has a `complete` line for it, and in a terminal
without `--yes` that source is asked about as for any other change (§2.2). A
path of a `pending` record that the command that completes the operation does
not plan is a stale recorded path: deleted when it matches its `pending` or
`files` hash, kept and still recorded when modified. Before the first write of a
run, `add` and `update` (also `update --dry-run`) check the `files` and
`pending` records of every item in the lockfile of the scope, also of items that
the run does not select. A recorded path outside the layout of its item (§2.3)
fails the command with exit code 1, and no file and no lockfile is written or
deleted. `doctor` uses the path checks of §2.4. Step (4) saves promotion with
the completed install records. During `update`, removing items gone from the
source and reconciling vanished bundles and dependencies can require later
saves. If the process stops after (4) and before those saves, the promoted items
have no pending record for `doctor` to report. Two upskill processes that change
one scope at the same time are not supported. `add`, `update` and `remove` (not
`update --dry-run`, not `doctor`, not a `remove` that fails on an unknown name,
not a `remove` that is refused because a removed file overlaps the source
directory of another installed item or because the recorded local source of an
item that stays installed exists and cannot be read, not an `add` or an `update`
that is refused for a source item that overlaps an output path of the run or
that contains a recorded file that the check of §2.1 or §2.2 compares, for a
conflict with another source (only `add`, because `update` does not refuse it),
for two items with one installed name, or for an installed name that is empty,
`.` or `..` or that has a path separator, and not an `update` whose first source
is a directory that resolves to no item and no bundle file while the lockfile
records items from it) adopt a `schema: 1` lockfile: they keep the old bytes as
`.upskill-lock.json.v1` (an existing `.upskill-lock.json.v1` is kept and not
replaced), record the content hash of each existing regular file in the item's
current project-layout plan for each client, save `schema: 3`, and print the
adopted paths to stderr. Adoption uses the recorded source folder when
available. It records only the legacy entrypoints when the source is missing,
unreadable, or has not been fetched, the item is missing from the source, the
name does not identify a unique item, or planning that item fails. Files beside
those outputs stay unrecorded unless the plan includes them. For
`add --exclude`, the adoption is computed in memory and saved with the pending
journal if needed, or else before the first excluded file is moved. Before that
first save, `add` backs up the old lockfile.

Two possible locations:

| Scope   | Location                   | Committed? |
| ------- | -------------------------- | ---------- |
| Project | `<cwd>/.upskill-lock.json` | Yes        |
| Global  | `$HOME/.upskill-lock.json` | No         |

The lockfile plays the same role as `package-lock.json`: deterministic
regeneration on another developer's machine and in CI for project scope, and
across-repo continuity for global scope.

```json
{
  "schema": 3,
  "items": [
    {
      "kind": "skill",
      "name": "code-review",
      "source": "github:driftsys/skills",
      "ref": "v1.2.0",
      "commit": "<40 hex digits>",
      "hash": "sha256:..."
    }
  ],
  "bundles": [
    {
      "name": "platform-defaults",
      "source": "github:driftsys/bundles",
      "ref": "v0.4.0",
      "items": ["code-review", "secret-scanner"]
    },
    {
      "name": "review-tools",
      "source": "github:driftsys/bundles",
      "ref": "v0.4.0",
      "items": ["lint-helper"],
      "required_by": ["bundle:platform-defaults"]
    }
  ],
  "plugins": []
}
```

The optional top-level `excludes` array holds the excluded item names of the
lockfile, so of one install scope: strings, sorted and without duplicates, with
no source key. The array is omitted when empty and does not change the schema
number. The rules for the set are in §2.2.

Each entry of `plugins` records one plugin for one client: `name`, `client`,
`identifier`, `scope`, `bundle` and `status` (`installed`, `skipped` or
`instructions`), and the optional `config_write`. `config_write` is `true` for
an opencode plugin installed by a write of `identifier` to the `plugins` array
of the `opencode.json` of the scope (a `plugin_uri` descriptor); it is omitted
for every other install form, and a record without it reads as `false`. For a
record with `config_write`, `doctor` and the repair of `update` check that file
only and run no opencode command (ADR-0008). A project record without the marker
is treated as a URI when the project config lists its exact identifier and as a
module otherwise. `update` sets the field when it applies or repairs a
`plugin_uri` plugin whose record lacks it.

### 4.1 Pure legacy-state projection

This library behaviour was withdrawn by
[AD-0042](https://github.com/driftsys/upskill/blob/main/docs/adr/0042-resteer-customization-delivery.md);
the
[historical record](https://github.com/driftsys/upskill/blob/main/docs/topics/0004-state-and-ownership.md#41-pure-legacy-state-projection)
is retained as history.

### 4.2 Pure owned instruction planning

This library behaviour was withdrawn by
[AD-0042](https://github.com/driftsys/upskill/blob/main/docs/adr/0042-resteer-customization-delivery.md);
the
[historical record](https://github.com/driftsys/upskill/blob/main/docs/topics/0006-artifact-planning.md#42-pure-owned-instruction-planning)
is retained as history.

### 4.3 Strict captured source manifests

This library behaviour was withdrawn by
[AD-0042](https://github.com/driftsys/upskill/blob/main/docs/adr/0042-resteer-customization-delivery.md);
the
[historical record](https://github.com/driftsys/upskill/blob/main/docs/topics/0003-sources.md#43-strict-captured-source-manifests)
is retained as history.

### 4.4 Owned whole-file operation plans

This library behaviour was withdrawn by
[AD-0042](https://github.com/driftsys/upskill/blob/main/docs/adr/0042-resteer-customization-delivery.md);
the
[historical record](https://github.com/driftsys/upskill/blob/main/docs/topics/0006-artifact-planning.md#44-owned-whole-file-operation-plans)
is retained as history.

### 4.5 Captured item compilation

This library behaviour was withdrawn by
[AD-0042](https://github.com/driftsys/upskill/blob/main/docs/adr/0042-resteer-customization-delivery.md);
the
[historical record](https://github.com/driftsys/upskill/blob/main/docs/topics/0002-generation.md#45-captured-item-compilation)
is retained as history.

### 4.6 Mixed owned-artifact operation plans

This library behaviour was withdrawn by
[AD-0042](https://github.com/driftsys/upskill/blob/main/docs/adr/0042-resteer-customization-delivery.md);
the
[historical record](https://github.com/driftsys/upskill/blob/main/docs/topics/0006-artifact-planning.md#46-mixed-owned-artifact-operation-plans)
is retained as history.

### 4.7 Qualified scope roots and advisory writer locking

This library behaviour was withdrawn by
[AD-0042](https://github.com/driftsys/upskill/blob/main/docs/adr/0042-resteer-customization-delivery.md);
the
[historical record](https://github.com/driftsys/upskill/blob/main/docs/topics/0007-filesystem-access.md#47-qualified-scope-roots-and-advisory-writer-locking)
is retained as history.

### 4.8 Qualified destination observations

This library behaviour was withdrawn by
[AD-0042](https://github.com/driftsys/upskill/blob/main/docs/adr/0042-resteer-customization-delivery.md);
the
[historical record](https://github.com/driftsys/upskill/blob/main/docs/topics/0007-filesystem-access.md#48-qualified-destination-observations)
is retained as history.

### 4.9 Qualified source tree observations

This library behaviour was withdrawn by
[AD-0042](https://github.com/driftsys/upskill/blob/main/docs/adr/0042-resteer-customization-delivery.md);
the
[historical record](https://github.com/driftsys/upskill/blob/main/docs/topics/0003-sources.md#49-qualified-source-tree-observations)
is retained as history.

### 4.10 Explicit file permission selection

This library behaviour was withdrawn by
[AD-0042](https://github.com/driftsys/upskill/blob/main/docs/adr/0042-resteer-customization-delivery.md);
the
[historical record](https://github.com/driftsys/upskill/blob/main/docs/topics/0007-filesystem-access.md#410-explicit-file-permission-selection)
is retained as history.

### 4.11 Ordered recovery checkpoint model

This library behaviour was withdrawn by
[AD-0042](https://github.com/driftsys/upskill/blob/main/docs/adr/0042-resteer-customization-delivery.md);
the
[historical record](https://github.com/driftsys/upskill/blob/main/docs/topics/0008-execution-and-recovery.md#411-ordered-recovery-checkpoint-model)
is retained as history.

### 4.12 Qualified file execution and recovery

This library behaviour was withdrawn by
[AD-0042](https://github.com/driftsys/upskill/blob/main/docs/adr/0042-resteer-customization-delivery.md);
the
[historical record](https://github.com/driftsys/upskill/blob/main/docs/topics/0008-execution-and-recovery.md#412-qualified-file-execution-and-recovery)
is retained as history.

### 4.13 Combined lifecycle state foundation

This library behaviour was withdrawn by
[AD-0042](https://github.com/driftsys/upskill/blob/main/docs/adr/0042-resteer-customization-delivery.md);
the
[historical record](https://github.com/driftsys/upskill/blob/main/docs/topics/0004-state-and-ownership.md#413-combined-lifecycle-state-foundation)
is retained as history.

### 4.14 Captured rule desired sets

This library behaviour was withdrawn by
[AD-0042](https://github.com/driftsys/upskill/blob/main/docs/adr/0042-resteer-customization-delivery.md);
the
[historical record](https://github.com/driftsys/upskill/blob/main/docs/topics/0002-generation.md#414-captured-rule-desired-sets)
is retained as history.

### 4.15 Authoritative lifecycle reference reconciliation

This library behaviour was withdrawn by
[AD-0042](https://github.com/driftsys/upskill/blob/main/docs/adr/0042-resteer-customization-delivery.md);
the
[historical record](https://github.com/driftsys/upskill/blob/main/docs/topics/0005-lifecycle-planning.md#415-authoritative-lifecycle-reference-reconciliation)
is retained as history.

### 4.16 Reference-driven shared-owner removal planning

This library behaviour was withdrawn by
[AD-0042](https://github.com/driftsys/upskill/blob/main/docs/adr/0042-resteer-customization-delivery.md);
the
[historical record](https://github.com/driftsys/upskill/blob/main/docs/topics/0005-lifecycle-planning.md#416-reference-driven-shared-owner-removal-planning)
is retained as history.

### 4.17 Captured lifecycle selection preflight

This library behaviour was withdrawn by
[AD-0042](https://github.com/driftsys/upskill/blob/main/docs/adr/0042-resteer-customization-delivery.md);
the
[historical record](https://github.com/driftsys/upskill/blob/main/docs/topics/0005-lifecycle-planning.md#417-captured-lifecycle-selection-preflight)
is retained as history.

### 4.18 Complete single-owner lifecycle upsert planning

This library behaviour was withdrawn by
[AD-0042](https://github.com/driftsys/upskill/blob/main/docs/adr/0042-resteer-customization-delivery.md);
the
[historical record](https://github.com/driftsys/upskill/blob/main/docs/topics/0005-lifecycle-planning.md#418-complete-single-owner-lifecycle-upsert-planning)
is retained as history.

### 4.19 Per-owner recorded contract evidence

This library behaviour was withdrawn by
[AD-0042](https://github.com/driftsys/upskill/blob/main/docs/adr/0042-resteer-customization-delivery.md);
the
[historical record](https://github.com/driftsys/upskill/blob/main/docs/topics/0004-state-and-ownership.md#419-per-owner-recorded-contract-evidence)
is retained as history.

### 4.20 Explicit shared-output reconciliation

This library behaviour was withdrawn by
[AD-0042](https://github.com/driftsys/upskill/blob/main/docs/adr/0042-resteer-customization-delivery.md);
the
[historical record](https://github.com/driftsys/upskill/blob/main/docs/topics/0005-lifecycle-planning.md#420-explicit-shared-output-reconciliation)
is retained as history.

### 4.21 Complete selected-set preflight reporting

This library behaviour was withdrawn by
[AD-0042](https://github.com/driftsys/upskill/blob/main/docs/adr/0042-resteer-customization-delivery.md);
the
[historical record](https://github.com/driftsys/upskill/blob/main/docs/topics/0005-lifecycle-planning.md#421-complete-selected-set-preflight-reporting)
is retained as history.

## 5. Source format and authentication

Source format: see [§2.1](#21-add).

upskill never injects credentials into clone URLs. Clones use the bare
`https://<host>/...` URL and rely entirely on git's own configuration —
credential helpers, `url.<base>.insteadOf` rewrites, and SSH. A private
repository works whenever a manual `git clone <url>` would; configure git the
same way. upskill resolves no tokens and reads no token env vars.

Any https host is treated as an opaque git remote
(`https://git.mycompany.com/team/repo`), including projects nested under groups
to any depth (`https://git.mycompany.com/group/subgroup/team/repo`).

## 6. CLI compliance

### 6.1 Exit codes

| Code  | Meaning                                                                                                                |
| ----- | ---------------------------------------------------------------------------------------------------------------------- |
| `0`   | Success.                                                                                                               |
| `1`   | General error (network, parse, I/O), or `add` / `update` skipped an item because of a modified or unowned file (§2.1). |
| `2`   | Usage error (invalid args or flags).                                                                                   |
| `130` | Interrupted (Ctrl+C / SIGINT).                                                                                         |

### 6.2 Conventions

- POSIX/GNU long flags (`--flag-name`) and short flags (`-f`).
- Stdout for data, stderr for progress and errors.
- Honors `NO_COLOR` and TTY detection (no color in pipes/CI).
- Global `-q` / `--quiet` suppresses informational stdout. Errors on stderr and
  exit codes are unaffected.
- Single static binary, no runtime dependencies.

### 6.3 Environment variables

| Variable         | Purpose                                                                                                                                                                |
| ---------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `NO_COLOR`       | Disable colored output.                                                                                                                                                |
| `HTTPS_PROXY`    | HTTP proxy for network requests.                                                                                                                                       |
| `XDG_CACHE_HOME` | Override cache directory (an absolute path) for registry indexes and the notice cache file, which `update --notice` reads and writes and an applying `update` updates. |

## 7. Out of scope

- Runtime invocation of installed content (each AI client's responsibility).
- Hosting a registry server or central marketplace.
- Content quality review (delegated to AI workflows outside upskill).
- Telemetry, analytics, or usage tracking.
- Publishing to non-Git destinations (npm, crates.io, PyPI).

## 8. References

- Format spec:
  [`docs/specification/format-spec.md`](https://github.com/driftsys/upskill/blob/main/docs/topics/0001-content-format.md)
- User guide:
  [Getting started](https://driftsys.github.io/upskill/getting-started.html),
  [Commands](https://driftsys.github.io/upskill/commands.html),
  [Recipes](https://driftsys.github.io/upskill/recipes.html)
- Agent Skills open standard: <https://agentskills.io>
- skills.sh ecosystem: <https://skills.sh>
