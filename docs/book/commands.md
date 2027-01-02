# Commands

`upskill` ships twelve commands. They split cleanly into **consumer** (run
inside a project that consumes AI-assistance content) and **author** (run inside
a source-registry repo).

| Command      | Role     | Purpose                                                      |
| ------------ | -------- | ------------------------------------------------------------ |
| `add`        | Consumer | Install content from any source.                             |
| `remove`     | Consumer | Remove installed content.                                    |
| `remove-mcp` | Consumer | Unregister an MCP server configured by a bundle.             |
| `update`     | Consumer | Pull latest, regenerate changed items.                       |
| `list`       | Consumer | Show installed content from the lock file.                   |
| `doctor`     | Consumer | Verify installation consistency.                             |
| `search`     | Consumer | Look up skills via the public registry.                      |
| `index`      | Consumer | Build or manage the local registry index cache.              |
| `new`        | Author   | Scaffold a rule, skill, agent, or hook.                      |
| `lint`       | Author   | Validate SSOT files against the format spec.                 |
| `pack`       | Author   | Build Claude Code, Copilot CLI and Codex plugin directories. |
| `fmt`        | Author   | Canonicalise YAML frontmatter and format the markdown body.  |

## Global flags

These work on every subcommand:

| Flag              | Effect                                                                                 |
| ----------------- | -------------------------------------------------------------------------------------- |
| `--no-color`      | Disable colored output. Honored alongside `NO_COLOR`, `UPSKILL_NO_COLOR`, `TERM=dumb`. |
| `-q`, `--quiet`   | Suppress informational stdout. Errors and exit codes are unchanged.                    |
| `-h`, `--help`    | Show help.                                                                             |
| `-V`, `--version` | Show version.                                                                          |

## Consumer commands

### `upskill add <source> [items...]`

Install content from any source.

```bash
upskill add owner/repo                              # GitHub shorthand
upskill add owner/repo:path/to/items                # subfolder
upskill add owner/repo@v1.2                         # pin to tag
upskill add owner/repo@main                         # pin to branch
upskill add owner/repo@abc123                       # pin to commit SHA
upskill add https://gitlab.com/owner/repo           # GitLab.com
upskill add https://git.example.com/owner/repo      # any https git host (self-hosted, Gitea, …)
upskill add https://gitlab.com/group/subgroup/repo  # nested groups (any depth)
upskill add ./path/to/local                         # local directory
upskill add owner/repo:platform.bundle.yaml         # bundle file (explicit path)
upskill add owner/repo platform-baseline            # bundle by name (resolves .bundle.yaml)
```

`upskill add <source>` installs **everything** the source contains. Append item
names to filter:

```bash
upskill add driftsys/skills code-review secret-scanner
```

When you name an item in a hidden directory at the source root, for example
`upskill add ./registry .x`, `add` installs the items it requires and records
which item required them. While `.x` still requires them, `update` keeps them
installed. With `upskill add ./registry .x --as alias`, the bare alias applies
only to `.x`. A bare alias still needs a source whose scan finds one item, and
the scan skips hidden directories; in other cases, use `--as .x=alias`. Its
dependencies keep their names and record `alias` as the requirer.

On Windows, `add` also accepts `.\path`, `..\path`, and verbatim absolute paths
such as `\\?\C:\path` and `\\?\UNC\server\share\path`.

`add` of a local path that does not exist fails with exit code 1 and writes
nothing. With no item name, `add` of a local path that exists and holds no item
(other than the refused item directory described below) installs no item, still
writes the lockfile and, in the project scope, creates `CLAUDE.md` when absent,
and exits with code 0.

`add` of a source (for a bundle file, of its registry root) in which a
`skills/`, `rules/` or `agents/` directory cannot be listed (for example because
of a permission error), or, when the source is such a directory, a category
directory in it cannot be listed, fails with exit code 1, writes nothing, and
prints an error that names the directory. Any other unreadable directory in the
source is skipped.

`add` of a bundle, by name, as a bundle file, or reached through `requires`,
fails with exit code 1 and writes nothing when the bundle lists a name, of any
of the four kinds, that no item directory of its source provides. The error
names the bundle and each such name. A skill is matched by its folder, a rule,
agent or hook by its frontmatter `name` when present, and a name only by an item
of its own kind. A name excluded with `--exclude` is not checked; `--exclude`
accepts only a name that some rule, skill or agent of the source has, for
example a skill `alpha` when the bundle lists a missing hook `alpha`.
`upskill lint` reports the same names (rule `bundle-item`).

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
Inside a git repository, `add` without a flag uses the project scope. Outside a
git repository, `add` without a flag installs nothing and stops with exit code 2
and a message that asks for `--project` or `--global`. When the current
directory is the home directory, which is the root of the global scope, the
project scope is refused: `add` installs nothing and stops with exit code 2 and
a message that asks for `--global`, with `--project` and with no flag, in or
outside a git repository. `update`, `remove` and `remove-mcp` do the same with
`--project`, and with no flag in a home directory that is a git repository; with
no flag in a home directory that is not a git repository, they use the global
scope. `update --check` and `update --notice` with no flag in a home directory
report the global scope, in a git repository or not; `update --check --project`
is refused there.

`add`, `update`, `remove` and `remove-mcp` print one line to stderr that names
the scope and its root, for example `scope: global (/home/alice)`. `--quiet`
hides it. `update --check` and `update --notice` print no such line: the block
of each scope in `update --check` names the scope and its root.

`add --kind <kind>` (short `-k`, repeatable) restricts items to `rule`, `skill`
or `agent`. A required item of another kind is not installed. It also applies
without item names. An unknown kind is a usage error (exit 2); filtering out
every named item is an error (exit 1). With any kind restriction, the plugin and
MCP steps are skipped: no plugin or MCP registration or lockfile record is
created by those steps. For example:
`upskill add owner/repo my-bundle --kind rule --project --claude`.

**Client selection.** By default `add` emits output for **every** client.
Restrict it to the clients you actually use with one or more of `--claude`,
`--copilot`, `--vscode`, `--opencode` (an allowlist — naming any restricts to
exactly those):

```bash
upskill add owner/repo --claude               # only .claude/**
upskill add owner/repo --copilot --vscode     # only .github/** (+ VS Code MCP)
```

`--vscode` writes the same Copilot rules/skills/agents as `--copilot` (VS Code
reads Copilot's tree: `.github/**` in the project scope, `.copilot/**` in the
global scope) plus VS Code's own MCP config; `--copilot --vscode` writes the
Copilot tree once and forks only the MCP config. To persist a selection across
runs, set `clients` in config (the project manifest `upskill.toml` at the
project root for the project, `~/.config/upskill/config.toml` globally):

```toml
clients = ["claude", "opencode"]
```

A value that upskill does not know, such as `codex`, is ignored, so that an
older upskill can read a file written for a later one; `doctor` prints a note
for it. A list in which no value is known is empty, as `clients = []` is: the
project list then yields to the global list, and with both empty every client is
selected. A value that is not a string, or a syntax error, stops the command
with exit 1.

An older `.upskill/config.yaml` or `~/.config/upskill/config.yaml` is converted
by the next `add` or `update` (it prints `migrated <file> to <file>` on stderr)
and then deleted. `update --dry-run` changes no file: it prints
`would migrate <file> to <file>` and previews with the settings of the old file.
When the new file exists too, upskill leaves both files and prints a warning.
`search` and `index` convert no file: they read the old file in place of a
missing new file and print a note that names it on stderr, or the warning above
when the new file exists too. In `search` and `index`, `--quiet` hides both.
Upgrade every team member before you commit a migrated `upskill.toml`: an older
upskill reads only `.upskill/config.yaml` and, without it, generates for every
client.

The selection also limits the plugins of a bundle: `add` installs a plugin only
for the selected clients that the plugin declares, and records the selection in
the `clients` array of the bundle's lockfile record. A bare `update` installs
the plugins of the bundle for the recorded clients; a flag or the `clients`
setting on `update` replaces them.

Precedence is **flag > project config > global config > all clients**. A
per-invocation flag scopes that run only and never rewrites config. An item
whose author `audience:` excludes every selected client is warn-skipped. See
[ADR-0012](https://github.com/driftsys/upskill/blob/main/docs/adr/0012-consumer-client-filtering.md).

Supporting files in an item directory — anything besides the entrypoint, e.g.
`scripts/`, `references/`, `assets/` — are copied into each client's output
alongside the rendered item. For rules and agents that render to a flat file
(Claude Code, GitHub Copilot), resources go into a sibling `<name>/` directory
and the body's relative links are rewritten to match. See
[format-spec §2.4](format-spec.md).

`Installed <n> files from <source>` counts the item files written, including
entrypoints and supporting files for each client. The line is omitted when `add`
writes no item files.

`add` refuses an install when a source item directory is the same as, is inside,
or contains a path that the install deletes or writes for an item that it
installs: the entrypoint or the resource directory of that item for any client
in the target scope, and in the global scope also the paths that released
versions wrote (for example `upskill add ./.claude/skills`). An item renamed
with `--as` is checked only under its installed (alias) name, because nothing is
written under its source name. The paths of each installed item are compared
with the directory of that item and with the directory of every other item of
every source that the install reads: the source given to `add`, also the source
of a bundle file whose bundle selects no item and only declares `requires`, and
each dependency source. The source of a bundle file is the registry root that a
search upward from the bundle file finds: the first directory that holds an item
in a child or grandchild directory. When bundle discovery from that directory
cannot reach the bundle file because a directory between them starts with a dot
(for example a bundle file in `.agents/skills/bundles/` whose directory tree
holds no item), the source is the directory that holds its `bundles` directory,
or the directory of the bundle file when that directory is not named `bundles`.
When no directory above the bundle file holds an item, the source is the
directory of the bundle file. A bundle file whose bundle selects no item and
only declares `requires` is valid also when its source holds no item. The
directory of an item that is not installed (not named, excluded with
`--exclude`, not in the bundle, or an item of a dependency source that the
`requires` closure does not select) is protected in the same way, but such an
item has no paths in the check, also when it is at its own output path. The
`audience` field and the client selection are not applied: an item whose
`audience` shares no client with the selected clients is still treated as
installed, its paths for every client are compared, and it can cause a refusal
although nothing would be installed for the item. The error names the item, the
source directory and the output path, and for an overlap with another item also
that item. On Windows, the error shows canonical paths and removes the verbatim
prefix from drive-letter and UNC paths. `add` fails with exit code 1 before any
file or lockfile is changed. `upskill update` is refused in the same way,
including for recorded aliases. It compares the items of all the sources that it
reads with each other: every lockfile source of the entries that it updates and
the dependency sources that it reads for them. Each command also protects the
item directories of each local source recorded in the lockfile that it does not
otherwise read, for example the source of the bundle that pulled a dependency
item into the lockfile. A recorded directory source that no longer exists is
skipped. For a recorded bundle file, also one that no longer exists, both
commands protect the items of the same source directory that `add` resolves for
it (see above); when that directory does not exist, nothing is protected for it.
A git source is not fetched for this check. Such a source that exists but cannot
be read as a directory (for example a plain file that is not a bundle file)
fails the command with exit code 1 and an error that names its source label; the
error suggests `upskill remove --source <label>` only when a lockfile item has
that source. The refusal comes before any file or lockfile is changed, also with
`--force` and `--dry-run`. The check also covers every recorded file of an item
that `update` removes because its source no longer contains it, also a modified
file that the removal would keep: when the directory of an item of a source that
the run reads, or of a recorded local-path source, contains such a file,
`update` fails with exit code 1 and an error that names both items, also with
`--force` and `--dry-run`.

`add` also fails with exit code 1, before any change and also with `--force`,
when an item directory of the source contains a file that the lockfile of the
scope records for an item from another source. For this check, two spellings of
one local path, for example with a trailing slash or through a symbolic link,
are the same source. The error names the file and the item that it is recorded
for.

**Items already installed from another source.** If the lockfile already records
the same item kind and installed name from another source, `add` stops before
writing any files and exits with code 1. The error names each conflicting item
and its installed source. Use `--force` to replace the installed item or
`--as <alias>` to keep both when adding a single item: the alias is the
installed name and the `name` in the generated files. References to the original
name, in the text of an item or in the `preload-skills` of an agent, do not
change. Use the repeatable `--as <name>=<alias>` form to select which items from
the given source to rename, including bundle members. For multiple conflicts,
the error also suggests `--exclude` to skip individual items.

**Modified and unmanaged files.** Before `add` writes anything, it checks every
destination of every item against the item's `files` and `pending` records (see
[State files](#state-files)). A modified or unmanaged file is a conflict when
its content differs from the planned content. A case variant of a path that
another entry records is also a conflict when both spellings identify the same
file on disk and the source or source folder differs.

upskill hashes valid UTF-8 after removing every run of one or more carriage
returns (`\r`) immediately before a line feed (`\n`). It preserves carriage
returns elsewhere and hashes files with invalid UTF-8 byte for byte. A recorded
file is unchanged when its content hash matches the record. A match against the
raw bytes also counts for older records. The same normalization applies to
source registry content, so changing only LF and CRLF line endings does not
change the source hash. An existing source hash from a registry with CRLF may
change once when you first update with this version.

A destination with the same content hash as the planned file is up to date.
upskill keeps its bytes and line endings, except when it has to move a case-only
spelling as described below. An item with at least one conflict is skipped as a
whole: none of its files is written and its lockfile entry is not changed,
except its `required_by` (see the refresh rule under `update`). The other items
are written. For each conflict, `add` prints one line to stderr, then a hint:

```text
skipped rule api-conventions: .claude/rules/api-conventions.md was modified
skipped skill review: .claude/skills/review/SKILL.md exists and is not managed by upskill
Use --force to replace.
```

and exits with code 1. A printed path is relative to the install root and uses
`/` as separator. `add --force` replaces these files, deletes a modified file
that the source no longer contains, and also replaces an item installed from
another source. It then lists the replaced or deleted files after
`Replaced or deleted <n> modified or unmanaged file(s) (--force)`; `-q/--quiet`
hides this list.

On a case-insensitive file system, a destination that another lockfile entry
records with a different case is checked against the actual file on disk. When
both entries have the same source and source folder (`source` and `group`,
allowing a case-only folder rename), the new item takes over that file. Modified
files still require `--force`. Before writing, `add` renames the old file and
its directories to the new case on disk; when that is not possible, it deletes
the old file and removes any directories left empty. For a skill, the old
directory keeps its spelling when it still holds a file that the takeover does
not delete: an unmanaged file or a stale file that the old entry keeps. The old
entry gives up the transferred files and is dropped when it has no file left.
Other files of that entry stay recorded. When the source or source folder
differs, `add` skips the item and names the owner, for example:

```text
skipped rule guard: .claude/rules/guard.md is owned by rule Guard
Use --force to replace.
```

This ownership conflict also applies when the bytes already match. With
`--force`, the file is replaced and its ownership is transferred.

An installed name, or an `--as` alias, must not be empty, `.` or `..`, and must
not contain a path separator (`/` or `\`). `add` refuses such a name before it
changes any file and names the item in the error.

A source rooted in a client directory (for example `~/.claude`) or one that
contains a client output directory is not supported. The first `add` succeeds,
but its output is inside the source, so the next `add` and every `update` of
that source are refused with a message that names the source root and the client
directory. Move the source items to a directory outside the client directories
and add them from there. When the client directory, or a directory below it on
the output path of an item, is a symbolic link made by hand into the source
root, the error names that output path, its client directory and the source
root, and asks to remove the symbolic link. This also applies when the client
directory itself is a symbolic link to a directory that contains the source root
(for example `~/.claude` linked into a dotfiles directory that holds the
registry): the error then asks to remove the symbolic link, not to move the
source items.

**Bundle plugins.** When a bundle declares a `plugins:` map
([format-spec §3.7](format-spec.md#37-bundle-schema)), `add` installs those
client-native plugins by shelling out to each client's own CLI
(`claude plugin install`, `copilot plugin install`, `code --install-extension`,
`opencode plugin add`, which needs opencode 2 or later) — they are **not**
rendered through the generation pipeline. A `plugin_uri` opencode plugin is
written into the `plugins` array of the `opencode.json` of the scope instead. In
the project scope that file is at the project root. In the global scope it is
`$XDG_CONFIG_HOME/opencode/opencode.json`, or `~/.config/opencode/opencode.json`
when `XDG_CONFIG_HOME` is unset, empty or not an absolute path. A trial showed
that opencode 2.1.4 reads `~/.config/opencode/opencode.json` and ignores
`~/opencode.json`. The `XDG_CONFIG_HOME` location is used when set and absolute.
In the trials of issue #581, opencode loaded the `instructions` of that
location. MCP servers for opencode are written to the config file of the scope.
For a `module` descriptor, opencode 2.1.4 writes the exact argument to the
`plugins` array of the global config in both scopes, including any `@version`
suffix. It accepts npm registry and Git package specifiers and refuses local
paths and `file:` specifiers. If a client's CLI is not on `PATH`, or
`opencode --version` reports a major version below 2, the plugin is skipped (not
an error, with a warning) and recorded as `skipped` in the lockfile;
`upskill doctor` reports skipped and missing plugins.

**Bundle MCP servers.** When a bundle declares an `mcps:` map
([format-spec §3.7](format-spec.md#37-bundle-schema)), `add` configures those
Model Context Protocol servers into each targeted client's MCP configuration —
CLI-first (`claude mcp add ...`), falling back to writing the client config file
(e.g. `.mcp.json`) when the CLI is absent. MCP configuration is idempotent, and
a single MCP failure or skip never fails the rest of the bundle install.
Configured and warn-skipped servers are recorded in the lockfile; remove one
with [`upskill remove-mcp`](#upskill-remove-mcp-name). If an MCP server needs an
environment variable that is unset, `add` warns so you can export it.

**Bundle hook items.** `add` does not install entries of `items.hooks`. It
counts each name once per kind across the resolved bundles and prints one line
to stderr, for example:

```text
skipped 1 hook item(s): only `upskill pack` writes them
```

LSP servers declared in `lsps` are also skipped. Their count appears in the same
line as `<n> LSP server(s)`, after the hook count when present. No skip line is
printed with `--quiet` or any `--kind` restriction. A whole-source install
without a resolved bundle ignores hook directories without a skip line. When the
source is a directory, `add <source> <name>` with a hook item name fails with
exit code 1 and names `upskill pack`; a source that is a `*.bundle.yaml` file
does not check positional names, and a name that matches both a bundle and a
hook item resolves as the bundle. A source that is a hook item directory also
fails with exit code 1 and names `upskill pack`. When several positional names
include a hook item, the error occurs before any write. `--kind hook` and an
`--exclude` that names only a hook item remain usage errors (exit code 2).

### `upskill update [name...]`

Pull latest sources and regenerate changed items.

```bash
upskill update                       # update everything
upskill update code-review           # update one item
upskill update --dry-run             # preview changes without applying
upskill update --check               # report newer versions, without a fetch
upskill update --notice              # one line per scope for a session start
upskill update --notice --repeat     # the same, also for a set printed before
```

Without a scope flag, `update` uses the project scope inside a git repository
and the global scope outside one; `update --check` and `update --notice` report
both scopes instead. `--project` uses the current directory and `--global` uses
`$HOME`. When the current directory is the home directory, the project scope is
refused with exit code 2 and a message that asks for `--global`;
`update --check` and `update --notice` with no flag report the global scope
there.

`update` always fetches before regenerating; there is no separate `sync`.
[`update --check`](#update---check) and [`update --notice`](#update---notice)
are the exceptions: they never fetch. `update` also re-runs the generation
pipeline against the current upskill version, so client-format updates land
without a separate command.

```bash
upskill update --force               # also replace modified and unmanaged files
```

**Earlier global Copilot paths.** A released version wrote global Copilot
content to `.github/skills`, `.github/instructions` and `.github/agents` under
`$HOME`. `upskill update --global` moves such an install to the
[global paths](#per-client-output-paths): it writes the new file and deletes the
file at the earlier path when that file is unchanged. An edited file at the
earlier path is kept by default and named in the output. If the earlier file is
missing, update drops its earlier path from the record. When at least one file
moves and the source hash stays the same, update reports the item as
`moved to the current layout` and counts it as changed. Writing the new output
while keeping its edited earlier copy also counts as a move. The item line then
includes `old copy kept`.

```text
Updated 1 of 1 item(s)
  skill foo                              moved to the current layout
```

The empty client root and kind directories that remain, for example
`$HOME/.github/skills`, are kept.

`update` honours the same [client-selection](#upskill-add-source-items) flags
and `clients` config as `add` (`--claude`, `--copilot`, `--vscode`,
`--opencode`). With no flag and no config, `update` **preserves the recorded
selection of each item** — a bare `update` of a `--claude`-only install stays
Claude-only rather than re-expanding to all clients, and an item recorded for
other clients than its neighbours in the same source keeps its own clients. Pass
a flag (or set `clients`) to change the selection on update. The files that a
narrower selection no longer writes are deleted when they are unchanged; a
modified one is kept, stays in the record, and is reported as described below
(when the item is skipped, nothing of it changes, except its `required_by`).

`update` protects files in the same way as `add`. An item with a destination
that was modified, or that upskill does not manage, is not written and keeps its
lockfile entry, except its `required_by`. When all of these hold, nothing is
withheld from the item: a source hash is recorded for the item and the source
hash of the item equals it (an item with no recorded hash is skipped), the item
has no interrupted operation (no `pending` record), every such destination is a
recorded file that was modified (not a file that upskill does not manage),
applying the item would write or delete no other file, the item has no recorded
file that the new version no longer contains (present or absent), and its
lockfile entry would not change in any field other than its file records,
`required_by` and the recorded source commit (for example `clients`). `update`
then reports `kept modified file: <path>` for each modified destination: in a
terminal and with `--dry-run`, in the block of its source (see below); with
`--yes` or without a terminal, on stderr. This note does not change the exit
code. In every other case (for example the source changed, or the flags no
longer select a client of the item), `update` reports the item as skipped. In a
terminal and with `--dry-run`, the block of the source has a `skip` line for the
item that names each such file. With `--yes` or without a terminal, `update`
prints `skipped <kind> <name>: <path> was modified or is not managed by upskill`
on stderr for each such file. A skipped item of a source that is applied, or of
a source whose preview changes nothing, makes `update` print
`Use --force to replace.` on stderr and exit with code 1 after it has written
the other items. A `skip` line of `--dry-run`, or of a source that the user
declined, does neither. The limit of this rule: when a new version of upskill
renders an unchanged source to different bytes in the edited file only, the new
rendering is not written and only the note is printed, until `update --force`;
`upskill doctor` lists the modified files. A recorded file that the new version
of an item no longer contains is deleted when it is unchanged; a modified one is
kept and stays in the record. When the item has another change, a block names
the file on the item line as `keeps modified <path> (no longer produced)`; when
it has none, the block has a `kept modified file: <path>` note. A run with
`--yes` or without a terminal reports it as `kept modified file: <path>` on
stderr. An item that its source no longer contains is removed with the rules of
[`upskill remove`](#upskill-remove-name---source-label---force): unchanged
recorded files are deleted, modified ones are kept and reported, and the
lockfile entry is dropped. `update --force` replaces modified and unmanaged
files and deletes modified regular files that are no longer produced. A terminal
run names each of these files in the block, as `replaces <path> (--force)` or
`deletes <path> (--force)`. A run with `--yes` or without a terminal lists them
after `Replaced or deleted <n> modified or unmanaged file(s) (--force)`.

`update` first fetches every source once (a source of a cross-source dependency
is fetched again when the source that requires it is reinstalled), checks it and
plans it, without any change. A source that cannot be fetched (the `git clone`
fails, or a local-path source no longer exists), or whose cross-source
dependency source cannot be fetched, is skipped: none of its files is written
and its lockfile entries do not change, except the `files` record that the
adoption of a `schema: 1` lockfile writes for every entry. A source that would
write an item of a skipped source is skipped too. `update` reports each skipped
source on stderr, including with `--quiet`. For a source that could not be
fetched, the diagnostic names the source label, says that it could not be
fetched and was skipped, and gives the cause. It omits blank continuation lines
and indents each remaining continuation line by two spaces. For a source that
requires an item of a skipped source, the diagnostic names the source label, the
required item and the skipped source that the item comes from. In a terminal run
without `--yes` or `--dry-run`, the diagnostics appear before the first source
block or question. In the other modes they follow the update report. If a step
fails, any skip diagnostics still pending appear before the error. `update`
handles the other sources and exits with code 1. Each lockfile entry of the
skipped source that the run selected is counted in the closing summary of a
terminal run, and has a status line in the item list of a run with `--yes` or
without a terminal. For a source that could not be fetched, the status line is:

```text
skipped — source not reachable
```

For a source that requires an item of a skipped source, the status line is:

```text
skipped — requires a source that was skipped
```

A dry run prints no per-item status line. Any other error in this step stops the
run before any source is applied. To update only the reachable sources without
exit code 1, name their items: `update <name>` does not fetch a source that the
names do not select. It still fetches the dependency sources of the named items,
so a named item whose dependency source cannot be fetched is still skipped, with
exit code 1. After Ctrl-C during this step, no further source is fetched and the
run exits with code 130. Then `update` handles the sources one at a time, sorted
by source label. For each source it computes a preview: what applying this
source now does to the files on disk and to the lockfile. The preview is
computed just before the source is applied, so it includes the effect of the
sources applied before it. The modes differ in what they do with the preview:

| Mode                                | Behaviour                                                                                                                                                              |
| ----------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Terminal, no `--yes`                | Prints one block per source. Asks `Apply? [y/N/q]` for each source whose preview changes something. Applies the source only on `y` or `yes`.                           |
| `--yes`, or stdin is not a terminal | Prints no block and asks nothing. Applies every source, also a source whose preview changes nothing.                                                                   |
| `--dry-run`                         | Prints one block per source. Asks nothing, applies nothing, and does not adopt a `schema: 1` lockfile. Exits with code 0 when no step fails and no source was skipped. |

With `--yes` or without a terminal, an interrupt during the apply of one source
stops the run before the next source is applied and exits with code 130.

A terminal run looks like this:

```text
$ upskill update
github:driftsys/skills
  update   skill tech-diagramming   4 files
  remove   skill old-skill   no longer in source, 1 file
Apply? [y/N/q] y
  1 updated, 1 removed, 5 file(s) changed

local:/home/me/local-rules
  up to date
  kept modified file: .claude/rules/style.md

Updated 2 of 12 item(s) from 1 of 2 source(s).
```

A block starts with the source label. It has one line per item that applying the
source changes or skips, with one of these actions:

| Action     | Meaning                                                                                                                                                                                                                                                         |
| ---------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `update`   | Files of the item are written or deleted, or only its lockfile record changes (the line then ends with `record only`).                                                                                                                                          |
| `complete` | The item has an interrupted `add` or `update` (a non-empty `pending` record, see [State files](#state-files)) and its source hash did not change.                                                                                                               |
| `remove`   | The source no longer contains the item (`no longer in source`). A line `remove   bundle <name>   no longer in source (<source>)` announces the drop of a vanished bundle record. A recorded bundle that still lists the item stops the run instead (see below). |
| `skip`     | The item is not written: `modified or not managed by upskill: <path>, ...` names the files that cause the skip.                                                                                                                                                 |

An item line counts the files that are written or deleted (`1 file`,
`<n> files`). It names each modified file that is kept (`keeps modified <path>`)
and, with `--force`, each modified or unmanaged file that is replaced or
deleted. A cross-source dependency that the reinstall of the source writes has a
line in the block of that source. The block lists new and changed bundle records
as `update   bundle <name>   lockfile record`. It shows
`install plugin <name> (<client>)` for each declared plugin client that the
plugin selection selects and `add MCP server <name> (<client>)` for each
selected MCP client when there is no lockfile record for the same client and
name. It has one `write <path>` line for each hand-shake file (`CLAUDE.md`,
`opencode.json`, `.vscode/settings.json`) that applying the source creates or
changes. `CLAUDE.md` and `.vscode/settings.json` appear only in the project
scope. With none of these lines the block says `up to date`. The block ends with
one `kept modified file: <path>` line for each note.

A preview changes something when applying the source writes or deletes a file
(also an owned resource whose bytes are kept and whose executable bits need to
change on Unix), changes the lockfile record of an item, completes an
interrupted item, removes an item, creates or changes a bundle record, drops the
record of a vanished bundle, or creates or changes a hand-shake file. A plugin
or MCP server line in the block also counts as a change. A `skip` line and a
`kept modified file` note are not changes. A source whose preview changes
nothing is printed without a question and is not applied. The target executable
bits are the executable bits of the source resource for which the destination
has the matching read bits.

The answers to `Apply? [y/N/q]`:

| Answer                                   | Effect                                                                                                                                            |
| ---------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------- |
| `y` or `yes`, any letter case            | Apply this source, then continue with the next source.                                                                                            |
| `n`, `no`, an empty line, any other text | Do not apply this source. Continue with the next source.                                                                                          |
| `q` or `quit`, any letter case           | Do not apply this source. Stop the run. Earlier sources stay applied.                                                                             |
| End of input, or a read error            | Same as `q`.                                                                                                                                      |
| Ctrl-C                                   | At the question, stop at once with exit code 130. During an apply, stop before the next source, with exit code 130. Earlier sources stay applied. |

The apply checks the files on disk again; it does not rely on the preview. After
an applied source, `update` prints one result line with the non-zero counts of
`<n> updated`, `<n> moved to the current layout`, `<n> completed`,
`<n> removed`, `<n> skipped`, `<n> modified file(s) kept` and
`<n> file(s) changed`, or `applied` when every count is 0; a dependency from
another source that the apply writes is counted in that line. After the last
source, it prints one closing summary:
`Updated <n> of <m> item(s) from <a> of <s> source(s).` `<n>` counts the items
that the run updated, moved, completed or removed, also a dependency from
another source that the apply of a source updated. `<m>` counts the items that
the run covers: the lockfile entries that the run selects (all entries, or with
names only the named entries), also of the sources that were skipped or not
examined after `q`, and the items that the plans of the sources that were
fetched and not skipped install. An item (by kind and installed name) is counted
once in each number, and `<m>` is the same whether or not the run stops. The
summary is followed by `<k> source(s) not applied.` when a source with changes
was not applied, by `<u> source(s) skipped.` when sources were skipped, for
either cause (the item count `<m>` includes the items of these sources), and by
`Stopped; <r> source(s) not examined.` (or `Stopped.` when no source remained)
when a preview stops the run. This happens after `q`, end of input or a read
error, or when a preview detects an interrupt, including one during the
preceding apply. An interrupt exits with code 130. Ctrl-C while waiting for an
answer exits immediately with code 130 and omits the closing summary. When no
item was updated, moved, completed or removed but files were written or deleted
(for example the files of a client that the flags no longer select), the summary
is followed by `Changed <n> file(s) written or deleted` and an indented list of
the paths, one per line. The line `everything is up to date — nothing to do`
replaces the summary when no source was applied, no source with changes was
declined, no file was kept with a note, and no item or source was skipped,
provided no paths were recorded by a `schema: 1` adoption. When only the
adoption records paths, the run prints the adoption notice and omits the closing
summary.

A terminal run exits with code 1 when an item is skipped in a source that was
applied or in a source whose preview changes nothing, when a source could not be
fetched, or when a step fails. Answers `n` and `q` do not change the exit code,
and a `skip` line in a source that was not applied does not cause exit code 1.
Sources applied before a failure in the apply of a later source stay applied.
With `--quiet`, a terminal run does not print the blocks, the result lines or
the closing summary; it prints each `kept modified file` note on stderr, as
`update --yes --quiet` does. The question names the source
(`Apply changes from <source>? [y/N/q]`). The `skipped` lines of the skipped
items that cause exit code 1, `Use --force to replace.` and the adoption notice
of a `schema: 1` lockfile are printed on stderr; without `--quiet`, a terminal
run prints no `skipped` line, because the blocks name these files.
`update --dry-run --quiet` prints nothing on stdout, also no
`kept modified file` note; to see in CI what an update would change, run
`update --dry-run` without `--quiet`, or `update --check`. A terminal run prints
the adoption notice before the block of the source that adopted the lockfile.

A run with `--yes`, or without a terminal, prints `Updated <n> of <m> item(s)`
and one status line per item when an item changed or was skipped, files were
written or deleted, a vanished bundle record was dropped (one
`bundle <name> removed — no longer in source (<source>)` line per bundle), or a
source was skipped. A run whose only output is `kept modified file` notes prints
nothing on stdout. It reports a completed interrupted item as
`completed — interrupted before` and counts it. `<n>` and `<m>` have the meaning
of the terminal closing summary; `<m>` can be larger than the number of status
lines, because a dependency that the plan of a source installs unchanged has no
status line. When no item was updated, moved, completed or removed, but files
were written or deleted, it prints `Changed <n> file(s) written or deleted` and
an indented list of the paths, one per line. An update whose only change is an
adoption that records paths prints the adoption notice without an item summary.
A run with no changes to report prints
`everything is up to date — nothing to do`, including when the adoption records
no paths. `update` prints the plugin results of the plugin step of each applied
source and of the plugin repair (a recorded plugin that `doctor` reports
missing, or one recorded as skipped, that the apply did not attempt) with the
printer of `add`, once per attempted plugin: `Plugins: <n> plugin(s) installed`
with one line per plugin on stdout, and on stderr, one line per plugin:
`info: plugin <name> (<client>) — manual step required` followed by its
instructions line, `warning: plugin <name> skipped — <client> CLI not found`,
`warning: plugin <name> skipped — opencode 2 or later is needed, found: <version>`,
and `warning: plugin <name> (<client>) failed (exit <code>): <stderr>`. A plugin
install is not an item change, so a run whose only change is a plugin install
prints these lines and then `everything is up to date — nothing to do`. A plugin
install that fails prints a warning on stderr and does not change the exit code,
as for `add`. An item of a skipped source has the status line
`skipped — source not reachable` when its source could not be fetched, and
`skipped — requires a source that was skipped` when its source requires an item
of a skipped source.

For a git source, `update` records the commit that it fetched in the lockfile
entries of the source that the run selected, also when the source has no changes
and is not applied, except the entry of an item whose update is skipped, which
keeps its recorded commit. With names, an entry that the names did not select
keeps its commit when the source is not applied. In an applied source, the
reinstall covers the named items and the items that a named item requires. For a
directory source with recorded bundles, it reinstalls the bundle members and
requests items outside those bundles that you name on the command line, that are
marked `direct` in the lockfile or that have no recorded requirers. It also
resolves their `requires` closure. An item listed by a recorded bundle of its
source follows that bundle even if you also installed it by name. When a root
bundle record restricts kinds, membership also requires a matching kind.
`update` preserves the recorded kinds of a bundle when the record names the same
source.

`doctor` reports an installed dependency as orphaned when it has recorded
requirers and none of them is still installed. Items marked `direct` in the
lockfile are independent of their requirers. For a directory source, `update`
also requests orphaned dependencies outside its recorded bundles. When the run's
planned removals and refreshed requirements leave such a dependency orphaned,
`update` keeps it while its source still contains it, even in a hidden
directory. The next update can refresh the newly orphaned dependency. A
dependency that no bundle of its source listed before the run also stays when a
recorded requirer was not evaluated, for example because the source of the
requirer cannot be fetched. A dependency that a bundle of its source listed
before the run follows that bundle: when the bundle stops listing it and no item
of the run requires it, `update` removes it. `update` keeps it when an installed
item that the run did not evaluate and does not remove requires it, unless the
run read the source of the dependency and the source no longer holds it. A
requirer that the rename rule replaces counts as evaluated, also when the
replacement is blocked. The result does not depend on the source order. `update`
also installs replacements identified by the rename rule below, but no unrelated
item of the source. It applies a kind restriction only when every root bundle of
the source (a recorded bundle of the source that is not a dependency bundle, see
**Dependency bundles** below) has recorded kinds, using their union together
with the kinds of each dependency bundle that these roots reach. The kinds of a
dependency bundle are the union of the recorded kinds of the root bundles that
reach it, from any source; the kinds recorded on the dependency bundle itself
are not used. Under the restriction, the update takes from each source only the
kinds of the bundles of that source: the root bundles for the source itself, and
the dependency bundles for each other source. With one unrestricted root bundle
of the source, no kind restriction applies; a dependency bundle without kinds
adds no kind and does not remove the restriction. An entry of a dependency
bundle that joins the source is part of it for this rule. Every lockfile entry
of that source whose kind is outside the restriction is left untouched and
reported as up to date, regardless of bundle membership or `required_by`, unless
its source is skipped. Such an item is reported as skipped with the cause of its
source, also when the source is skipped later because it requires an item of a
skipped source. To update such an item, run `upskill add <source> <item>` again.
A `.bundle.yaml` source is reinstalled as a whole. An orphaned dependency that
the bundle still provides is kept and refreshed, and `doctor` continues to
report it. Each reinstalled entry gets the commit of its own source unless its
update is skipped. Any other entry keeps its commit. If a recorded root bundle
is missing from a directory source, for example after a rename, `update` drops
its record, even if an item has that name, and reports
`bundle <name> removed — no longer in source`. A member of that bundle stays
installed when the source still holds it and you also added it by name (the
lockfile marks it `direct`), when another recorded bundle that stays lists it,
or when an installed item requires it; every other member is removed
(`removed — no longer in source`). The record goes once every member is
reconciled: `update <name>` of one member keeps the record while another member
that nothing explains stays installed, and the next full `update` removes that
member and drops the record. A lockfile entry written before upskill recorded
`direct` is never direct, so an item that you added by name before that change
is removed when its bundle vanishes; run `upskill add <source> <item>` again to
keep it. Add the renamed bundle again with `upskill add <source> <bundle>`. The
opencode plugin entries follow the config cleanup rules of `remove`. The MCP
records of the bundle are kept: `upskill doctor` reports them, and
`upskill remove-mcp <name>` removes an MCP server. The run reads every directory
that its walk reaches (the source root and the directories one and two levels
below it, also hidden ones; every bundle file below the root, outside hidden
directories and symbolic links; every root of the dependency sources) and stops
before any write when one cannot be inspected or when an entry file of a rule or
agent cannot be read or parsed; it does not remove an item that it could not
look up. It also stops before any write when a bundle that it resolves lists a
name that no item directory of its source provides and that the lockfile record
does not exclude, as `add` does. A dependency bundle that a full update resolves
through its roots is not looked up by name (see below). For a source that is not
applied, only a changed commit value, or a changed `required_by` value, causes a
lockfile write. This write is not a change: it does not count in the output
above, and `update --dry-run` and a declined source record no commit.

**Renamed items.** When a recorded name disappears from a directory source,
`update` installs its replacement if exactly one unrecorded item of the same
kind has the same source folder (`group` in the lockfile). Folder comparisons
also allow a difference in letter case, so `Guard` to `guard` and skill folder
`Tool` to `tool` are recovered. The replacement keeps the old entry's clients
and `direct` flag. Unchanged files of the old name are removed; modified files
are kept under the usual file protection rules. The old entry and its files are
kept unless the commit persists a replacement entry of the same kind and new
name with at least one recorded file. An audience skip, a modified or unmanaged
destination, or any other skip keeps the old entry for a later retry, including
a conflict that appears after the preview. The replacement is reported with the
usual skip wording. The report prints one line for the new name, for example
`rule Warden installed — renamed from Guard`, instead of a removal line for the
old name. The dry-run preview and `update --check` of a local directory source
also name the replacement. Remote checks fetch no content and cannot identify a
rename.

A different folder name, such as skill folder `tool` to `hammer`, or multiple
candidates in the recorded folder do not identify a replacement. The old entry
is removed. Each unrecorded item of a removed kind is named once, after the
first removal line of the source, with an install command, for example:

```text
hint: skill hammer is in the source and not installed: upskill add /path/to/source hammer --project
```

The command uses the recorded source and the scope of the run (`--project` or
`--global`). No hint is printed when no item is removed. Items in the lockfile's
`excludes` list are never rename targets or hints. An entry installed with
`--as` is not automatically renamed: it is removed and gets the same hints.
Entries without a recorded source folder cannot identify a replacement either.

A bundle record's `items` list contains the names declared by its manifest,
including names that the run excludes or skips. No command reads that list as
the installed set; installed items have their own lockfile entries. `update`
resolves the bundle again and retries a skipped item.

**Dependency bundles.** `add` records in the lockfile, for each bundle that a
bundle's `requires:` reached, the requiring bundles (`required_by`). A bundle
that you named records none: it is a root. A full `update` resolves the root
bundles again and reaches their dependency bundles through `requires:`, also
across sources, so the items of a dependency are refreshed in the block of the
source that resolves them. When a bundle stops requiring a dependency bundle,
`update` drops the record of that dependency once every one of its root sources
was applied (the sources of the bundles that you named and that reach it), drops
its plugin entries as `remove` does (MCP entries are kept for `remove-mcp`), and
removes each of its items that no remaining bundle provides
(`removed — no longer in source`). An item that another bundle still provides is
kept, and an item outside the kind restriction is kept unchanged. An item that
an installed item requires is also kept when the run did not evaluate that
requirer, as described above for a bundle that stops listing an item. An item
that you also added by name (the lockfile marks it `direct`) stays when the
dependency is dropped, while its source still holds it. A lockfile entry written
before upskill recorded `direct` is never direct, so an item that you added by
name before that change is removed with the dependency; run
`upskill add <source> <item>` again to keep it. `update <name>` resolves a
dependency bundle from its own record and drops nothing.

A lockfile written before upskill recorded `required_by` treats every bundle as
a root, so `update` keeps a dependency that its root no longer requires. To drop
it once, run `upskill remove <item>...` with the items of the dependency bundle:
removing an item also drops each bundle record that lists it. Adding the root
bundle again does not repair the record, because a bundle recorded without
`required_by` keeps none.

`update --dry-run` prints the blocks, then
`Dry-run: would update <n> of <m> item(s)`. `<n>` is the number of selected
lockfile entries that the block of their group lists with an action other than
`skip`: the block of their own source, or for an entry of a dependency bundle
the block of the source that resolves it (a dependency from another source that
is not such an entry, and an item that is not in the lockfile, are not counted),
and `<m>` has the meaning of the terminal closing summary. Then it prints the
line
`Each block is computed for the current state; a later block does not include the effect of an earlier one.`
Each block is exact for the files on disk, but because nothing is applied, a
later block does not include the effect of applying an earlier source. With a
`schema: 1` lockfile, the previews are computed from an adoption held in memory,
and nothing is written.

`update` reports hook items and LSP servers of every bundle it prepares in the
same skip line as `add`, each name counted once per kind across the run. It
reports them also for sources that are not applied and with `--dry-run`. No skip
line is printed with `--quiet` or for a source under a kind restriction.

A failed plugin or MCP server install writes no lockfile record. If the record
is still absent on the next run, its preview shows the line again.

The plugin and MCP steps of a bundle source run when the source is applied
without a kind restriction. A kind restriction omits both steps and their
preview lines. A lockfile record with any status suppresses the preview line for
that plugin or MCP server. A terminal run leaves a missing MCP registration
alone when the preview has no changes. `upskill doctor` reports it and
`update --yes` repairs it for a source without a kind restriction. A plugin that
`doctor` reports missing, or that the lockfile records as `skipped`, is
installed again also for a source whose preview changes nothing, in a terminal
run as well, but not for a source under a kind restriction, not for a source
that the answer did not apply and not with `--dry-run` or `--check`. A change of
only the `required_by` field of an item record is not shown as a change and does
not cause a question; it is saved when the source is applied, and also when the
preview of the source changes nothing. It is not saved with `--dry-run` or for a
source that the answer did not apply. `required_by` is refreshed when `add`
writes its install, when `update` applies a source, and when `update` does not
apply a source whose preview changes nothing; a dry run, a declined source and a
source at which the run stops refresh nothing. A refresh computes `required_by`
of every lockfile entry again, and rewrites an entry only where the new value
differs. An install by item names, or of a whole directory source, evaluates
every item in its item closure as a requirer, including required items. A bundle
install, and a request that also names a bundle (resolved by name), evaluate no
requirer. An update of a directory source with recorded bundles evaluates every
item in the merged bundle and direct-item closure, including bundle members even
when there are no direct items. The bundle closure itself contributes no
item-level `requires` edges. A kind restriction retains only items of the
selected kinds in the closure; a restricted `add` or `update` leaves
`required_by` unchanged on entries it does not plan, also in other sources.
Requirers outside the kind restriction keep their edges on planned entries as
well, because they are not evaluated. Within the entries being refreshed, an
evaluated requirer is removed and added back where it still requires the item;
an excluded dependency gets no link (see below). Every other requirer is kept,
also when it is not installed. The result does not depend on the order of the
sources or of two `add` commands. Each lockfile records one set of excluded item
names, for its install scope. `add` and `update` skip every item of the set,
also an excluded bundle member and an excluded `requires:` dependency from
another source, before they link a `required_by` entry to it; an excluded
dependency does not pull its own `requires:` items, and a whole-source `add`
skips excluded items too. An `add` records its `--exclude` names in the set. The
excludes of an `add` are the recorded names, minus the item names that it
installs by name, plus its own `--exclude` names; an `update` uses the same
rule, with the item names that are installed by name in place of the item names
of the command line, so an exclude never removes an item that was installed by
name. For this rule, `update` counts every item that the lockfile records for
the source as installed by name, also a bundle member. An `update` never removes
a name from the set. An item name given on the command line of an `add` is
removed from the set, unless the same `add` also excludes it, so
`add <source> <name>` installs an item that an earlier `add` excluded. An `add`
without item names and without `--exclude` keeps the set and keeps the recorded
items out. When `add <source> --exclude <name>` names an item that is installed
from the same source, and the same `add` does not also name the item, `add`
removes that item only, within the kinds that `--kind` selects: its files and
its lock entry, no other item of a co-located group, no bundle record and no
plugin entry. It keeps each `required_by` link that names the item, as `remove`
does. `doctor` reports the dependency as orphaned when all its recorded
requirers are absent and its entry has no `direct` flag. `add` prints
`removed — excluded <kind> <name>` on stdout. When a recorded file of the item
was modified, `add` removes nothing of the item: its files and its lock entry
stay, the exclude is recorded, and stderr gets
`kept — excluded <kind> <name>: <path> was modified` for each modified file. A
kept item is reported only by these warnings, which `--quiet` still prints, as
it prints the warning for a temporary file that cannot be deleted. Before it
writes anything, `add` refuses an exclusion deletion that overlaps the source
directory of another installed item that will stay installed. `add` writes the
planned outputs after saving any pending records, then moves the excluded files
to temporary names in their own directories. When it removes a global opencode
rule, it removes that instruction entry in the same config write that registers
this run's rules. If a move, that config write, or the final lockfile save
fails, or if `add` handles an interrupt before that save, it restores the moved
files and any config it changed for the removal. The lockfile retains the
excluded items and any pending records already saved. An exclusion-only run
leaves a lockfile of the current schema unchanged on failure. The final save
records the successful removals and the completed install together. `add` then
deletes the temporary exclusion files. If it cannot delete one, it warns and
leaves the unowned file for manual cleanup. The cleanup warning does not affect
the exit status. The temporary files are named `.upskill-excluded-*.tmp`. In
recorded output directories, and in the output directories of the recorded
exclude names, `doctor` lists them in `leftover_files`. `remove` cleans them up
in the removed item's own directories. Other leftovers need manual cleanup. When
an item installs a file at the path of a directory that holds only temporary
files of upskill, the install deletes them. The temporary name depends only on
the file name, so a process that is killed after the move and before the final
save can be undone: the next `add`, applied `update` of a source with changes,
or `remove` renames a recorded file that is absent back from its temporary name,
when the content of the temporary file matches the record. Running the same
`add --exclude` again then completes the removal. This recovery does not write a
deleted global opencode instruction entry again; `doctor` reports the missing
entry and `update --global` writes it. With `--exclude` names, `add` writes the
hand-shake files before the final save, and it installs plugins and configures
MCP servers after that save, then saves their records. A failed removal
therefore leaves no plugin or MCP server change. A hand-shake file that cannot
be written, or a global `opencode.json` that cannot be parsed and that the run
must read, makes the run fail and restores the files of the item. Hand-shake
files that the run already wrote in the project scope stay.

An `--exclude` name that matches no item of the entry source and no item that
the resolver skipped is a usage error (exit code 2) that writes nothing, so the
lockfile is unchanged. `add` and `update` print `excluded <kind> <name>` on
stderr, once for each item that an exclude kept out of the run; `--quiet` hides
the line, and `update` prints it with `--dry-run` too. `doctor` has no check for
the excludes themselves.

A destination that exists and is not a regular file (for example a directory or
a symbolic link) normally fails the command before any file of that source is
written. `add` and `update` replace an empty directory with the planned file
when the path is already in that item's `files` or `pending` record. When a
directory at a destination is refused, the error says
`<path> is a directory; remove it, then run the command again`.

A layout change can first delete stale recorded files of the same item and prune
the directories they leave empty. This also applies when an old resource
directory becomes a file, provided every entry in the directory tree leads to a
stale recorded file, or to one that an interrupted run already deleted. The path
of the replaced directory itself then does not need a record. A regular file
where the new version needs a directory is accepted when it is such a stale
file. An unchanged stale file is deleted. A modified stale file is kept and the
item is skipped unless `--force` allows its deletion. If a parent directory
cannot be created, the error names the destination file. Three cases are not
"before any change": an `update` over several sources has already applied the
sources it updated before, a `schema: 1` lockfile has already been adopted and
saved, and when the deletion of a file of an item that its source no longer
contains fails, the install of that source has already been written and saved. A
removal that is refused when it is planned (a symbolic link above a recorded
path, or a recorded path that cannot be inspected) fails before the install of
that source is written. This applies also with `--force`. For `update`, two
other cases also fail a source before any file of that source is written, in
every mode: a directory source that resolves to no item and no bundle file while
the lockfile records items from it, and a hand-shake file that cannot be updated
(for example an `opencode.json` whose `instructions` is not an array).

Older installations may record `gitlab:org/repo` or
`gitlab+gitlab.example.com:org/team/repo:skills/team.bundle.yaml` source labels.
`update` reads unambiguous historical labels and writes the corresponding HTTPS
labels after a successful reinstall. Installed aliases, pinned refs and bundle
membership survive. `update --dry-run`, `update --check`, `list` and `doctor`
leave recorded labels and generated bytes unchanged. New `add` commands still
require modern syntax.

For an explicit port, historical state must separate the port from the
namespace: `gitlab+gitlab.example.com:8443:org/team/repo`. Malformed or
ambiguous authorities receive reconciliation guidance before fetch. See the
[historical grammar and limits](https://github.com/driftsys/upskill/blob/main/docs/adr/0011-generic-git-url-source.md#amendment-persisted-gitlab-source-labels-2026-10-12)
before correcting a label; verify the intended HTTPS remote, ref and subfolder.
This label compatibility step does not itself change the schema; the reinstall
adopts a `schema: 1` lockfile as described in [State files](#state-files).

#### `update --check`

```bash
upskill update --check [name...] [--global | --project]
```

Reports which sources have a newer version. It changes no file, fetches nothing
and takes no other flag (`--dry-run`, `--notice`, `--yes`, `--force` and the
client flags are refused with exit code 2). Without a scope flag it reports both
scopes, as `list` does; `--global` or `--project` limits it to one. With names,
it checks only the items with those names, grouped by source: the status and the
item list of a source cover only those items. Output goes to stdout, and
`--quiet` suppresses it:

```text
project (/path/to/repo):
  update available    https://example.invalid/team/skills  1a2b3c4 -> 5d6e7f8
    skill alpha
    skill beta
  not reachable       owner/other: <reason>
global (/home/user):
  up to date
2 updates available. Run "upskill update".
```

A scope with no source prints `nothing installed`; so does a scope where the
given names match no item. The number in the last line counts items, not
sources. The last line is `No updates available.` when no source has an update.
Otherwise it names the command for each scope that has updates:
`Run "upskill update".`, `Run "upskill update --global".`, or both, joined by
`and`.

A git source is compared by commit. `upskill` runs `git ls-remote` against the
clone URL of the source, for the ref of the source (the default branch when it
has none), and compares the result with the commit recorded in the lockfile. A
source that appears in both scopes is looked up once. A newer tag is not looked
for: a source pinned to `@v1` is up to date while `v1` points to the recorded
commit. Credentials come from the git configuration, as for `add`. A local path
source is compared by content: an item whose directory hash differs from the
recorded hash is listed, and no commit is printed. For a local directory source,
a unique replacement in the recorded folder is shown as
`rule Warden — renamed from Guard`, using the item's kind and names. This rename
line is not shown for `.bundle.yaml` sources or remote sources.

| Label                | Meaning                                                                                                                                                                                                       |
| -------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `up to date`         | Every recorded commit equals the remote commit, or no item of a local path source changed.                                                                                                                    |
| `update available`   | A recorded commit differs from the remote commit (every selected item of the source is listed), or an item of a local path source changed.                                                                    |
| `pinned to a commit` | The ref is a full commit hash. The source is not looked up.                                                                                                                                                   |
| `no recorded commit` | An item of a git source has no recorded commit, as when it was installed by an earlier version. Run `upskill update` once.                                                                                    |
| `not reachable`      | The source label cannot be parsed, the lookup failed, the remote has no HEAD or no such ref, the local path does not exist or cannot be read, or the time limit passed during the lookup. The reason follows. |
| `not checked`        | The time limit passed before the lookup of this source started.                                                                                                                                               |

The lookups of all sources share a time limit of 10 seconds. A source that gets
no answer by then is `not reachable`, and later sources that need a lookup are
`not checked`; a source that shares a lookup with an earlier source gets the
result of that lookup also after the time limit.

After an `update` that skipped an item of a git source because of a modified or
unmanaged file, the item keeps its older commit, so `update --check` reports its
source as `update available` until you resolve the skipped item (for example
with `update --force`). An entry that has no recorded commit is reported as
`no recorded commit` instead. A local path source has no recorded commit: it is
compared by content.

Exit code: 0 when the check ran, also when a source is not reachable or has an
update. 1 when a lockfile cannot be read or parsed. 2 for a usage error.

#### `update --notice`

```bash
upskill update --notice
upskill update --notice --repeat
```

Prints one line for each scope that has available updates, for a session-start
hook of an AI client. It takes no item name and no other flag except `--repeat`
(any other is refused with exit code 2). `--repeat` without `--notice` is
refused with exit code 2. It uses the scopes that `list` uses, in the order
project, global, and leaves out a scope that has no lockfile. It prints no scope
line and writes nothing to stderr. A line has one of two forms:

```text
upskill: 2 updates available (project). Run "upskill update".
upskill: 1 update available (global). Run "upskill update --global".
```

The number counts distinct items: an item that two sources list with the same
target commit counts once. `update --check` counts the items as it lists them.

The command is quiet by design:

- A set of updates is printed once. The command prints the line again only when
  the set of available updates changes. When no update is available, it prints
  nothing.
- With `--repeat`, the line is printed at every run that passes the run lock
  while the cache holds available updates for the scope, also when the set was
  printed before. This is for a client that gives the line to the agent and does
  not show it to the user: the Copilot CLI plugin uses it. The run still records
  the set as printed, so a later run without `--repeat` prints it only when it
  changes. Nothing else changes.
- An `upskill update` that applies (not `--dry-run`, `--check` or `--notice`)
  and returns its report, with exit code 0, 1 or 130 (an interrupt), removes
  from the cached updates of its scope the items that it reports as updated,
  moved to the current layout, up to date, completed after an interruption, or
  removed, and the old names of applied renames, so the notice does not report
  updates that are already installed. An `update` that stops with an error
  removes nothing: the items that it had updated stay in the notice until the
  next check in which every source of the scope answers. A failure to read or
  write the cache file does not change the result of `update` and prints
  nothing. When a session-start run of `--notice` and an `update` of the same
  scope save the cache file at the same time, the notice can list installed
  updates until the next check in which every source of the scope answers. A
  check that reaches only some sources keeps such an entry.
- It contacts the sources at most once in 24 hours for each scope, with the same
  lookups as `update --check` and a time limit of 5 seconds for all sources.
  Between two lookups, it uses the result of the last one. A lookup that reaches
  no source (for example when the session has no network access) also counts:
  the next attempt waits for the 24 hours, and the stored updates stay. A lookup
  that reaches all sources replaces the stored updates with the ones it found. A
  lookup that reaches some sources but not all adds the updates it found and
  keeps every earlier stored update whose item (kind and name) it did not find
  again; it cannot tell which source an earlier update came from.
- It also prints one line for each bundle or plugin that the `upskill.toml` of
  the current directory recommends (`[[recommend.bundles]]`,
  `[[recommend.plugins]]`) and that this machine lacks. The current directory
  counts as the project root without a lockfile; no parent directory is
  searched, and a manifest in the home directory is ignored. A bundle is missing
  when the global lockfile records no bundle of that name from that source; the
  lockfile is read at every run. A plugin is missing when
  `claude plugin list --scope user` or `copilot plugin list` does not list it;
  the check runs at most once in 24 hours, under the same 5-second limit as the
  source lookups, and the result is cached in `notice.json` under `recommend`. A
  malformed or unreadable manifest, config or lockfile prints no recommendation.
  A failed or timed-out plugin check keeps the earlier result of that plugin
  (reported missing stays missing, otherwise nothing is reported). A check in
  which no plugin gave an answer is not recorded, so the next run asks again. A
  CLI that is not on `PATH` reports nothing for its plugins; bundle lines still
  print. The line reads
  `upskill: this project recommends <entry>. Run "<command>".`, where the
  command is `upskill add <source> <bundle> --global` for a bundle and the
  marketplace add and plugin install commands of the client for a plugin. Each
  value of the manifest in the command (`source`, `bundle`, `name`,
  `marketplace`) is quoted for a POSIX shell when it needs it. An entry in which
  a value holds a control character (a newline, a carriage return, a tab, any
  other character below U+0020, or DEL) is invalid and is skipped without
  output. A set is printed once, and with `--repeat` at every run, as for
  updates.
- It also checks for a newer upskill release. At most once in 24 hours, it runs
  one `git ls-remote --tags` against `https://github.com/driftsys/upskill` with
  a time limit of 3 seconds, separate from the limit of the source lookups, and
  stores the latest `vX.Y.Z` tag under the key `release` of `notice.json`. A
  failed lookup keeps the stored tag, and the next attempt waits for the 24
  hours. It prints one line, once for each version, when that version is greater
  than the running one (with `--repeat`, at every run). The install command
  depends on the platform the binary was built for. On macOS and Linux:

  ```text
  upskill 0.10.0 is available (you have 0.9.4): curl -fsSL https://raw.githubusercontent.com/driftsys/upskill/main/install.sh | sh
  ```

  On Windows the line ends with this command instead:
  `irm https://raw.githubusercontent.com/driftsys/upskill/main/install.ps1 | iex`.

  A failed or timed-out lookup prints nothing. Setting `UPSKILL_NO_UPDATE_CHECK`
  to a nonempty value skips the check. `update --check` does not include it.
- It exits with code 0 in every case after the arguments are parsed (a usage
  error exits with code 2). An interrupt ends the command at once with exit
  code 0. An interrupt during the lookups prints nothing and writes no cache
  file. An interrupt after the line was written and before the cache file was
  saved lets the same line print again in the next session, and a temporary file
  `notice.json.<pid>.tmp` can remain in the cache directory. It prints nothing
  when no cache directory is known. It prints no update line when the scope
  roots cannot be determined or when a lockfile of a scope that is due cannot be
  parsed. Only a scope that is due has its lockfile read: when that lockfile
  cannot be parsed, the command prints nothing for either scope, also not the
  cached line of the other scope, and changes no cache entry of a scope that has
  a lockfile. In both cases the recommendation lines above and the release check
  below still run and can print their lines. A source that is not reachable adds
  no update, but the updates stored from earlier lookups stay and are counted
  and printed as described above. A cache file that cannot be read or written
  does not stop the command: an invalid cache file is treated as an empty one,
  and a failed write is ignored. When the cache directory cannot be written,
  nothing is stored, so the check runs and the line is printed at every session
  start.
- It changes no lockfile and no installed file. It keeps the cache file
  `notice.json` in the upskill cache directory (it writes it through a temporary
  file `notice.json.<pid>.tmp` and a rename), which is `$XDG_CACHE_HOME/upskill`
  when `XDG_CACHE_HOME` is an absolute path (an empty or relative value is
  ignored) and `~/.cache/upskill` otherwise. The file records for each scope
  root the time of the last lookup, the updates found and the set that was
  printed. The entry of a root that has no lockfile is removed; the `recommend`
  entry of a project root (the recommendation state, see above) is removed when
  that directory holds no `upskill.toml`. Before the command saves the file, it
  reads the file again and applies only the entries of its own roots, preserving
  entries saved before that read. An applying `update`, or another notice run
  that proceeds without a lock, can still lose its save when it saves between
  that read and the save of the command. A lost check is made again at the next
  session start; a lost removal by `update` stays lost until the next check in
  which every source of the scope answers. When neither directory is known, the
  command uses no cache and prints nothing.
- With `--quiet` it prints no line. The lookups and the cache update still run,
  and the set stays unreported, so a later run without `--quiet` prints it.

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

### `upskill remove [name...] [--source <label>] [--force]`

Remove installed items.

```bash
upskill remove code-review                         # remove one item
upskill remove code-review secret-scanner          # remove several
upskill remove --source github:driftsys/skills     # remove every item from a source
upskill remove --global code-review                # global scope
upskill remove --project code-review               # current directory
upskill remove --force code-review                 # also delete modified files
```

Bare `upskill remove` is rejected — be explicit. Ancillary files (`CLAUDE.md`,
`opencode.json`, `.vscode/settings.json`) are not touched, except that removing
an item of a bundle, or the source of a bundle with `--source`, deletes the
installed opencode `plugin_uri` entry of that bundle from the `plugin` and
`plugins` arrays of the config for the scope. For a `module` plugin,
`remove --global` deletes the exact module string from both arrays of the global
config, as does a global `update` that drops the plugin. A project record
without `config_write` is treated as a URI when the project config lists its
exact identifier and as a module otherwise. An entry stays when another
installed plugin record in the lockfile references it. In the project scope,
only a record of the same kind (URI or module) counts. A project `remove` or
`update` that drops the last module record leaves the global config intact. If
the exact identifier is still listed in that config, the command prints a notice
on stderr, including with `--quiet`.

```text
opencode plugin <module> stays in the global opencode config; run `opencode plugin remove <module>` if no other project uses it
```

In the global scope, removing a rule that is installed for opencode also deletes
its `instructions` entry from the global opencode config. The MCP records of a
bundle are kept, because MCP removal is explicit: `upskill doctor` reports them,
and [`upskill remove-mcp`](#upskill-remove-mcp-name) removes a server.

Without a scope flag, `remove` uses the project scope inside a git repository
and the global scope outside one. When the current directory is the home
directory, the project scope is refused with exit code 2 and a message that asks
for `--global`. When a named item is not in the lockfile of that scope but the
other scope records it, `remove` fails with `not in lockfile` and prints one
line for each such name, to stderr:

```text
hint: '<name>' is installed in the <scope> scope (<root>); pass --<scope>
```

A name that the current scope also holds gets no such line. When no name
qualifies, `remove` prints the `upskill doctor` hint instead. `update <name>`
does the same.

The lockfile can record a file in the item's `files` or `pending` list (see
[State files](#state-files)). Each recorded file is in one of three states:

- **Owned** — a regular file whose content matches the recorded hash. `remove`
  deletes it.
- **Modified** — the content differs from the recorded hash, or the path is no
  longer a regular file (for example a symbolic link or a directory). The
  comparison uses the content hash or the raw hash for an older record (see
  [Modified and unmanaged files](#upskill-add-source-items)). `remove` keeps it
  and prints `kept modified file: <path>` to stderr. With `--force`, `remove`
  deletes a modified regular file; a path that is not a regular file is kept
  even with `--force`. A recorded regular file that `remove` cannot read (for
  example because of its permissions) is handled as modified.
- **Absent** — the path does not exist. `remove` ignores it.

In the item's own output directories identified by the lockfile, including
resource subdirectories, `remove` also deletes unrecorded regular files named
`.upskill-stage-<16 hex digits>` or `.upskill-excluded-*.tmp`. These names are
reserved for temporary files. `remove` keeps other unrecorded files and
temporary files in shared kind directories such as `.claude/rules` or in
directories that contain another item's recorded paths, including through
symbolic links. It deletes item directories left empty and keeps client roots
and kind directories. Before it deletes anything, `remove` checks the `files`
and `pending` records of every item in the lockfile of the scope, also the items
that it does not remove. A recorded path that is outside the layout that upskill
writes for its item (another item's directory, a path outside the client roots,
an absolute path or a path with a `..` component) makes `remove` fail with exit
code 1. The error names the lockfile, the list, the item and the path; no file
is deleted. If a directory inside the item part of a recorded path (below the
kind directory) is a symbolic link, `remove` fails before it deletes anything.
An item whose `files` and `pending` records are both empty has nothing deleted.
The lockfile entry of every removed item is dropped, including when files were
kept.

`remove` reads local sources for schema-1 adoption and does not fetch remote
sources. When it adopts only the entrypoints of a removed item, it prints
`kept unrecorded file: <path>` to stderr for each unrecorded regular file it
finds still in that item's output directories, including with `--quiet`.

Before it deletes anything, and also with `--force`, `remove` fails with exit
code 1 when the source directory of another installed item, recorded from a
local-path source, contains a file covered by the removal check. The check
covers the temporary files selected for deletion and every file in the `files`
and `pending` records, including modified files that `remove` would keep. The
error names both items and asks you to remove the other item first. No file is
deleted and the lockfile is not changed. A git source is not fetched for this
check. `remove` reads only the recorded local sources of the items that stay
installed. Such a source that does not exist is skipped; one that exists and
cannot be read makes `remove` fail with exit code 1 and an error that names the
source. With a `schema: 1` lockfile, this check and the checks of `add` and
`update` above use the files that the adoption would record, without saving the
adoption.

`remove` adopts a `schema: 1` lockfile and prints the adoption notice, as
described in [State files](#state-files). A name that is not in the lockfile is
an error, and in that case `remove` does not adopt.

On a terminal, `remove --source` checks the scope before asking for
confirmation. Pass `-y` or `--yes` to skip the prompt. Non-interactive runs skip
the prompt automatically.

### `upskill remove-mcp <name>`

Unregister an MCP server that a bundle install configured (see the `mcps:` note
under [`upskill add`](#upskill-add-source-items)).

```bash
upskill remove-mcp drawio            # in a git repository: the project scope
upskill remove-mcp drawio --global   # remove from the $HOME scope
upskill remove-mcp drawio --bundle old --project  # only the records of bundle old
```

`<name>` is the upskill-level MCP name recorded in the lockfile. `remove-mcp`
unregisters the server from the client (`claude mcp remove <name>`, falling back
to deleting the entry from the client config file when the CLI is absent) and
drops the `LockedMcp` entry from the lockfile. Without a scope flag,
`remove-mcp` uses the project scope inside a git repository and the global scope
outside one. When the current directory is the home directory, the project scope
is refused with exit code 2 and a message that asks for `--global`.

Without `--bundle`, `remove-mcp` removes every record of the server, for every
client and every bundle. With `--bundle <bundle>`, it removes only the records
of the server whose bundle is `<bundle>`, and unregisters the server only from
the clients of those records. The records of other bundles, and their client
registrations, are kept. This is the form that `upskill doctor` prints for an
MCP record of a bundle that is no longer installed, so that the command does not
remove the server of an installed bundle that has the same name. When no record
of the server has that bundle, `remove-mcp` exits 1 with a message that names
the server and the bundle, and removes nothing.

### `upskill list`

Show installed content from `.upskill-lock.json`, grouped by kind. Bundles, when
present, are surfaced as a separate section.

Without a scope flag, `list` reports both scopes: the project scope (the current
directory, in or outside a git repository), then the global scope (`$HOME`).
When at least one reported scope has items or excluded item names, each scope is
a block that starts with `<scope> (<root>)`, and a scope without items shows
`No items installed.` in its block. When every reported scope has no items and
no excluded item names, there is no block header: the output is
`No items installed.` followed by two hint lines. A scope with excluded item
names ends its block with `excluded: <name>, <name>`, also when it has no items.
A scope without excluded names prints no such line. `--global` or `--project`
limits the report to that scope. When the current directory is the home
directory, only the global scope is reported, and `--project` is refused with
exit code 2 and a message that asks for `--global`. When neither `HOME` nor
`USERPROFILE` is set, only the project scope is reported and stderr gets
`note: the global scope is not shown: HOME is not set`.

The `--available` view (items discoverable from configured sources) is deferred
for a future release; v0.2.0 ships the installed-state view only.

Pass `--json` for a stable machine-readable document:

```json
{
  "scopes": [
    {
      "scope": "project",
      "root": "/path/to/project",
      "rules":   [{ "kind": "rule",  "name": "...", "source": "...", "git_ref": null }],
      "skills":  [{ "kind": "skill", "name": "...", "source": "...", "git_ref": null }],
      "agents":  [{ "kind": "agent", "name": "...", "source": "...", "git_ref": null }],
      "bundles": [{ "name": "...", "source": "...", "git_ref": null, "items": [] }],
      "excludes": ["..."]
    }
  ]
}
```

`scopes` has one element for each reported scope, in the order project, global,
also when `--global` or `--project` selects one scope. `scope` is `"project"` or
`"global"`. `excludes` is the sorted array of the excluded item names of the
scope; it is omitted when empty.

`kind` is one of `"rule"`, `"skill"`, `"agent"`. `git_ref` is the pinned
ref/tag/branch when the source is a git URL, otherwise `null`. `source` matches
the lockfile label (`local:/path` or `github:owner/repo` etc.). A bundle's
`items` lists manifest names, including excluded or skipped names; it is not the
installed set. `update` resolves the bundle again and retries skipped items.

### `upskill doctor`

Verify on-disk state matches `.upskill-lock.json`. Without a scope flag,
`doctor` checks both scopes, in the order and with the same rules as
[`list`](#upskill-list); `--global` or `--project` limits the check to that
scope. Each scope has the following findings.

- **Missing per-client output files** — reinstall with `upskill add <source>`.
  This includes missing paths in `files` and `pending` for items with a
  completed file record. When neither record has files, `doctor` checks for the
  per-client entry files. A recorded path that `remove` would never delete
  (outside the client roots, fewer than three components, or with a `..`
  component) is skipped without a report, in this bucket and in the modified and
  unreadable buckets.
- **Modified files** — recorded files whose content hash and raw hash both
  differ from the record, or that are no longer regular files. Causes exit 1.
- **Unreadable files** — recorded files that could not be inspected (for example
  a permission error). `doctor` continues with the other files and items. Causes
  exit 1.
- **SSOT hash drift on `local:` sources** — `upskill update` fixes. For a
  `.bundle.yaml` source, the lockfile records the bundle file, and `doctor`
  looks for the items in the registry root that `add` resolves for that file.
  `doctor` finds each item in the source the way `add` discovers items: in a
  child or grandchild directory of the source, such as `skills/<name>`, with the
  kind of the entry and the recorded folder name. When several such directories
  exist, the one whose item name is the recorded name is used; when none of them
  has that name, the entry is reported as missing in the source.
- **Lockfile entries with no recoverable source** (the local path went away, the
  named item was removed in the source, or the source directory exists but it, a
  `skills/`, `rules/` or `agents/` directory in it, or a category directory of a
  source that is such a directory, cannot be listed, for example because of a
  permission error; the read error is printed) — `upskill remove` to clear.
- **Orphaned dependencies** (informational) — items installed only as a
  dependency of items that are no longer installed. Does **not** cause exit 1.
- **Orphaned MCP servers** (informational) — MCP records whose bundle the
  lockfile no longer records. `remove` and `update` keep the MCP records of a
  bundle they drop, because MCP removal is explicit. The lockfile records no
  source for an MCP record, so a bundle removed by `remove` and a bundle that
  left its source are both reported. `doctor` prints one line for each record
  (server and client), so a server configured for two clients gets two lines.
  Each line names the server, the client, the bundle and the command that
  removes the records of that bundle
  (`upskill remove-mcp <name> --bundle <bundle> --<scope>`; a name or bundle
  that needs it is quoted for a POSIX shell, a name that starts with `-` follows
  `--`, and a bundle that starts with `-` is written `--bundle=<bundle>`). The
  command does not remove the records of another bundle with the same server
  name. Such a record is reported only here, and not under **MCP servers**
  below, whatever its registration state: `update --yes` cannot configure the
  server of a bundle that is no longer installed. Does **not** cause exit 1,
  also when the server is not registered in the client.
- **Missing plugins** — recorded as `installed` in the lockfile but no longer
  found in the client. Likely uninstalled out-of-band; `upskill update --yes`
  reinstalls them, also when no item changed, for a source without a kind
  restriction (a source under a kind restriction skips the plugin and MCP
  steps). An opencode plugin installed by a write to `opencode.json`
  (`plugin_uri`, recorded with `config_write`) is checked in the `opencode.json`
  of the scope only, and `doctor` runs no opencode command for it, with any
  opencode version or none. A project record without `config_write` is also
  treated as a URI when the project config lists its exact identifier. For a
  `module` plugin, `doctor` checks for the exact module string in the global
  config's `plugin` and `plugins` arrays in both scopes. If the string is
  absent, `doctor` runs `opencode plugin list`. With opencode below version 2,
  `doctor` runs no `opencode plugin` command and does not report that plugin
  missing. `update` runs over the sources of the recorded items, so it does not
  reach a plugin whose bundle's recorded source is the source of no recorded
  item (for example a bundle with `items: {}`); for such a plugin, and for a
  plugin of a source under a kind restriction, `doctor` names, on the plugin's
  line, the `upskill add` command that installs it again. That command has no
  `--kind`, so it also removes the kind restriction of the bundle. Causes
  exit 1.
- **Skipped plugins** (informational) — recorded as `skipped` because the client
  CLI was not on PATH at install time, or `opencode --version` reported a major
  version below 2 (or no version). Install the CLI, or opencode 2 or later, then
  run `upskill update --yes`: it tries again every skipped plugin of a bundle
  that the lockfile records for a source of the run, also when no item changed
  and not for a source under a kind restriction, and records it as `installed`
  when the install succeeds. When the CLI is still absent or opencode is still
  below 2, the plugin stays `skipped` and the warning of `add` is printed again.
  `update <name>` covers only the sources of the named items. A plugin that
  needs a manual step (status `instructions`) is listed here too and keeps its
  instructions: `update` runs no install for it, and prints its instructions
  again when it applies the source. Does **not** cause exit 1.
- **MCP servers** — each MCP entry in the lockfile whose bundle the lockfile
  records is checked (an entry of a bundle that is no longer installed is
  reported only under **Orphaned MCP servers** above). An entry for Claude is
  checked against `claude mcp list`. An entry for Copilot, VS Code or opencode
  is checked against the config file of that client. A server in the lockfile
  but **not registered** in the client causes exit 1 (`upskill update --yes`
  reconfigures it; a run in a terminal applies a source only when its preview
  changes something. The recorded MCP server adds no preview line, and a source
  under a kind restriction skips the MCP step). A missing `claude` CLI, a failed
  query, or a client config file that is missing or cannot be read is advisory
  and does **not** cause exit 1.
- **Interrupted** — items with a non-empty `pending` record: an `add` or
  `update` failed or was stopped before it completed. Run the same command again
  to complete it. Paths recorded only in `pending` are listed as present
  (matching a recorded hash), missing, modified, or unreadable. A new item
  without completed file records gets its pending path findings here. Causes
  exit 1.
- **Leftover temporary files** — unrecorded regular files in recorded output
  directories named `.upskill-stage-<16 hex digits>` or
  `.upskill-excluded-*.tmp`. `remove` cleans them up in the removed item's own
  output directories. This finding is advisory. Output directories of the
  recorded exclude names are also scanned.
- **Missing rule entries** (global scope only) — a rule that the lockfile
  records for opencode, and whose absolute path is not in the `instructions`
  array of the global opencode config. opencode does not load such a rule.
  `upskill update --global` writes the entry again, also when the file has no
  `instructions` array. When the file is not strict JSON (for example JSONC with
  comments), `doctor` reports every such rule as missing and `update` fails with
  a parse error on the file; when `instructions` is not an array, `update` fails
  too. The user fixes the file by hand in both cases. Causes exit 1.
- **Stale rule entries** (global scope only) — an entry of the form
  `$HOME/.agents/rules/<name>/RULE.md` in the `instructions` array of the global
  opencode config, for a name that the lockfile does not record as an opencode
  rule. An earlier removal of the entry can have failed after the lockfile was
  saved. When the lockfile records the rule for other clients than opencode
  (`recorded: true`), `upskill update --global` and `upskill add --global`
  delete the entry. When the lockfile records no rule of that name
  (`recorded: false`), the entry is reported but not deleted, because upskill
  cannot tell it from an entry written by hand; delete it by hand. Entries in
  another form are not reported. Causes exit 1.
- **Earlier layout** (global scope only) — recorded entry files and resources at
  earlier global Copilot paths. Run `upskill update --global` to move unchanged
  files and drop records for missing earlier files. Update keeps edited copies
  by default. Make an unreadable file readable before updating. This bucket
  includes missing paths and causes exit 1.
- **Unrecorded earlier layout** (global scope only) — regular files outside the
  lockfile's coverage under `$HOME/.github/skills`, `$HOME/.github/instructions`
  and `$HOME/.github/agents`. The scan skips symbolic links. upskill does not
  own these files. Delete them by hand if you no longer need them. This finding
  is advisory. The scan lists unreadable paths in a separate advisory and
  continues scanning the other paths.

After the scope reports and the `Support levels:` section, `doctor` prints notes
about the configuration files. The notes are advisory and do not change the exit
code. The `upskill.toml` of the current directory is the one that counts, as for
`update --notice`: it is read when the current directory is not the home
directory, and not read with `--global` alone. A malformed `upskill.toml` or a
malformed global `config.toml` is not a note: it stops `doctor` with exit 1 and
an error that names the file, before the scope reports. The notes are:

- each key of `upskill.toml` or of the global `config.toml` that this version of
  upskill does not read, written as a dotted path such as `future` or
  `recommend.bundles[0].ref`;
- each value in the top-level `clients` list of `upskill.toml` or of the global
  `config.toml` that this version does not know (only `claude`, `copilot`,
  `vscode` and `opencode` are known). upskill ignores the value, and a list with
  no known value is empty, as `clients = []` is;
- each value in the `clients` list of a `[[recommend.plugins]]` entry that this
  version does not know (only `claude` and `copilot` are known), with the name
  of the plugin. upskill ignores the value: an entry whose list has no known
  client applies to no client;
- each recommended bundle or client plugin of `upskill.toml` that this machine
  lacks, with the command that adds it. `doctor` runs `claude plugin list` and
  `copilot plugin list` live for this, with a limit of 60 seconds in total, and
  does not use the cache of the notice. A missing CLI, a failed query or a
  timeout gives no note for that plugin;
- each `[[recommend.bundles]]` or `[[recommend.plugins]]` entry of
  `upskill.toml` with a value that holds a control character, written as
  `recommend.bundles[0]`. upskill skips such an entry, and `doctor` prints no
  recommendation for it;
- the read error of the global lockfile, when it cannot be read: `doctor` then
  does not check the recommended bundles. Without `--project`, the check of the
  global scope fails first with exit 1;
- each old YAML config file that still exists in a reported scope:
  `.upskill/config.yaml` in the project scope and
  `~/.config/upskill/config.yaml` in the global scope.

`doctor` also prints a note for each item that the lockfiles of both scopes
record, `note: <kind> <name> is installed in both scopes`. The note does not
change the exit code.

After the reports of all scopes, also when a scope flag limits the report and
when nothing is installed, `doctor` prints the section `Support levels:`: one
line for each client and kind with its level, as in
[Support levels](support-levels.md). A supported cell ends with
`(<client> <version>, <date>)`. The section does not change the exit code, and
`--quiet` hides it with the rest of the report.

Exits 0 when clean, 1 when any drift bucket is non-empty (missing outputs,
modified files, unreadable files, stale hashes, orphan entries, missing plugins,
unregistered MCP servers, interrupted items, files at earlier global paths,
missing rule entries, or stale rule entries). Skipped plugins, unverifiable MCP
entries, orphaned MCP servers, temporary leftovers, unrecorded earlier paths and
incomplete earlier layout scans are advisory. `doctor` never fetches;
remote-source drift detection is `update --check` (a lookup of the remote
commit, without a fetch) and `update --dry-run` (a fetch and a preview).

Pass `--json` for a stable machine-readable document. Exit code is unchanged.
The document has one element in `scopes` for each checked scope (also when
`--global` or `--project` selects one scope), the list `in_both_scopes`, and the
list `support`, which holds one object for each client and kind with the keys
`client`, `kind`, `level`, `client_version` and `checked` (the last two are
`null` unless the level is `supported`). The example shows one element of
`scopes`; the keys `scope` and `root` come first. `earlier_layout`,
`unrecorded_earlier_layout` and `leftover_files` are always present. The two
earlier layout arrays are empty for the project scope.
`unreadable_earlier_layout` appears when the global scan could not inspect one
or more paths. These path fields and the paths in `pending_files` are relative
to the scope root and use forward slashes.

At the top level, next to `scopes`, the document can also have these keys, each
present only when it applies, in this order after `support`. `manifest` is an
object with the keys `unknown_keys` (the dotted paths), `unknown_clients` (the
unknown values of the top-level `clients` list), `unknown_plugin_clients`
(objects with `plugin` and `client`), `invalid_entries` (such as
`recommend.bundles[0]`), `missing_recommendations` (objects with `id` and
`command`) and `lockfile_error` (the read error of the global lockfile, present
only when it cannot be read), in this order; it is present when `doctor` read an
`upskill.toml`. `config_unknown_keys` lists the unknown keys of the global
`config.toml` and `config_unknown_clients` its unknown `clients` values; each is
present when its list is not empty. `leftover_configs` lists the paths of the
old YAML config files that still exist; it is present when the list is not
empty.

```json
{
  "scopes": [ { "scope": "project", "root": "/path/to/project", "...": "..." } ],
  "in_both_scopes": [ { "kind": "skill", "name": "..." } ],
  "support": [
    {
      "client": "claude", "kind": "rule", "level": "supported",
      "client_version": "2.1.308", "checked": "2026-11-14"
    }
  ]
}
```

Each element of `scopes` has these keys besides `scope` and `root`:

```json
{
  "missing_outputs": [
    { "kind": "skill", "name": "...", "missing_files": ["..."] }
  ],
  "modified_files": [
    { "kind": "rule", "name": "...", "files": ["..."] }
  ],
  "unreadable_files": [
    { "kind": "skill", "name": "...", "files": ["..."],
      "error": "..." }
  ],
  "stale_hashes": [
    { "kind": "rule",  "name": "...", "source": "local:...",
      "stored_hash": "...", "current_hash": "..." }
  ],
  "orphan_entries": [
    { "kind": "agent", "name": "...", "source": "local:...",
      "reason": "local-path-gone" }
  ],
  "orphaned_dependencies": [
    { "kind": "skill", "name": "...", "former_requirers": ["skill:..."] }
  ],
  "missing_plugins": [
    { "name": "superpowers", "client": "vscode",
      "identifier": "anthropic.superpowers", "bundle": "baseline",
      "repair_command": "upskill add ./registry baseline --project" }
  ],
  "skipped_plugins": [
    { "name": "superpowers", "client": "claude",
      "identifier": "superpowers@anthropics/claude-plugins",
      "bundle": "baseline" }
  ],
  "mcp_entries": [
    { "name": "drawio", "client": "claude", "bundle": "baseline",
      "status": "not-registered" }
  ],
  "orphaned_mcps": [
    { "name": "kroki", "client": "claude", "bundle": "diagrams",
      "remove_command": "upskill remove-mcp kroki --bundle diagrams --project" }
  ],
  "interrupted": [
    { "kind": "skill", "name": "...",
      "pending_files": [{ "path": "...", "state": "present" }] }
  ],
  "earlier_layout": [
    { "kind": "skill", "name": "...",
      "files": [".github/skills/<name>/SKILL.md"],
      "missing_files": [".github/skills/<name>/SKILL.md"] }
  ],
  "unrecorded_earlier_layout": [".github/agents/local.agent.md"],
  "unreadable_earlier_layout": [".github/skills/unreadable"],
  "leftover_files": [".claude/skills/<name>/.upskill-stage-0123456789abcdef"],
  "missing_rule_entries": [
    { "name": "...", "client": "opencode",
      "config": "/home/user/.config/opencode/opencode.json" }
  ],
  "stale_rule_entries": [
    { "name": "...", "config": "/home/user/.config/opencode/opencode.json",
      "recorded": true }
  ]
}
```

`reason` is `"local-path-gone"`, `"item-missing-in-source"` or
`"source-unreadable"`; a `"source-unreadable"` entry also has an `error` string
with the read error. Hashes may be `null` when the SSOT can't be hashed (e.g.
unreadable). MCP `status` is one of `"ok"`, `"not-registered"`,
`"cli-not-found"`, `"config-missing"`,
`{ "query-failed": { "stderr": "..." } }`, or
`{ "config-unreadable": { "detail": "..." } }`. The plugin and item arrays are
always present (possibly empty); `mcp_entries` is omitted when no MCP server of
an installed bundle is recorded (a record of a bundle that the lockfile does not
record is listed only in `orphaned_mcps`), `orphaned_mcps` is omitted when
empty, and `missing_rule_entries` and `stale_rule_entries` are omitted when
empty. An entry of `missing_plugins` or `skipped_plugins` has the key
`repair_command` only when `update` does not install the plugin (no recorded
item comes from the recorded source of its bundle, or that source is under a
kind restriction); the value is the `upskill add` command that installs it
again.

An interrupted item has `pending_files` when at least one path is recorded only
in `pending`. Each entry has a scope-relative `path` and a `state` of `present`,
`missing`, `modified` or `unreadable`. Only unreadable entries have an `error`
string. Earlier layout items list all earlier paths in `files`. They include
`missing_files` when some of those paths are absent.

### `upskill search <query>`

Search the public skills registry and any configured registries.

```bash
upskill search code-review
upskill search code-review --limit 20
upskill search auth --registry corp
upskill search auth --kind rule
```

| Flag                | Description                                             |
| ------------------- | ------------------------------------------------------- |
| `--registry <name>` | Search only a specific configured registry.             |
| `--kind <kind>`     | Filter results by item kind (`skill`, `rule`, `agent`). |
| `--limit <n>`       | Maximum number of results (default 10).                 |

### `upskill index`

Build or manage the local registry index cache.

```text
upskill index [--registry <name>] [--clear]
```

| Flag                | Description                       |
| ------------------- | --------------------------------- |
| `--registry <name>` | Rebuild only a specific registry. |
| `--clear`           | Remove all cached indexes.        |

Without flags, rebuilds the index for all configured registries.

## Author commands

Run inside a **source-registry** working tree. `new`, `lint` and `fmt` refuse to
run inside a consumer project (detected by `.upskill-lock.json` at the path's
root) so you don't accidentally lint generated outputs or scaffold into the
wrong tree.

### `upskill pack <bundle>... --out <dir>`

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
([format-spec §3.9](format-spec.md#39-skills-that-a-user-calls-by-name)). `pack`
keeps `argument-hint`, `disable-model-invocation` and `$ARGUMENTS` in both
outputs. The user calls the skill as `/<plugin>:<name>`.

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
both clients on 2026-11-28, and a separate smoke test of the rule hooks passed
on 2027-01-01. `doctor` gains no row.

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

### `upskill new <kind> <name>`

Scaffold a new SSOT item directory. `<kind>` is one of `rule`, `skill`, `agent`,
or `hook`; `<name>` is both the item name and the directory name (lowercase
letters, digits, hyphens; max 64 chars).

```bash
upskill new rule  no-direct-database-access
upskill new skill code-review
upskill new agent security-reviewer
upskill new hook team-reminder
```

Creates `<name>/<KIND>.md` **relative to the current directory** with the
minimum frontmatter the format spec requires — there is no `<kind>` parent
folder and no separate "destination" argument. The folder is the `<name>` you
pass, so to place an item under `skills/` you run the command from inside
`skills/` (see [Conventions](conventions.md#scaffolding-under-the-convention)).
Agents get `mode: subagent` and `model: sonnet` so the file is generation-ready
out of the box. The scaffold round-trips through `upskill fmt` as a no-op and
passes `upskill lint --strict`.

**Co-location.** Run `new` again with a different kind and the same `<name>` to
add that kind as a sibling entrypoint inside the existing item directory
([format-spec §2.1](format-spec.md#21-item-directory-structure)):

```bash
upskill new skill api-handler   # → api-handler/SKILL.md
upskill new rule  api-handler   # → api-handler/RULE.md (added alongside)
```

This expresses one capability across multiple kinds (for example a skill paired
with its enforcing rule). A hook may share a directory with any kind.
Co-location is refused when an existing skill entrypoint's `name:` differs from
`<name>`; rule, agent and hook siblings MAY carry a different name.

`upskill new` is an author command — it refuses to run inside a consumer project
(one with a `.upskill-lock.json`).

### `upskill lint [paths...]`

Validate SSOT files against the [format spec](format-spec.md). Thirteen rules
are available:

| Rule ID            | Severity | Source                                    |
| ------------------ | -------- | ----------------------------------------- |
| `frontmatter`      | error    | format-spec §3                            |
| `name-matches-dir` | error    | format-spec §2.1                          |
| `body-h1`          | warning  | format-spec §5.1                          |
| `fence-lang`       | warning  | format-spec §5.2                          |
| `body-format`      | warning  | format-spec §3.8                          |
| `directive`        | error    | format-spec §6.3                          |
| `hook-event`       | error    | format-spec §3.10                         |
| `hook-text`        | error    | format-spec §3.10                         |
| `hook-heading`     | error    | format-spec §3.10                         |
| `hook-run`         | error    | format-spec §3.10                         |
| `hook-name`        | error    | format-spec §3.10                         |
| `name-collision`   | error    | Bundle/item conflict; hooks are excluded. |
| `bundle-item`      | error    | format-spec §3.7                          |

```bash
upskill lint                # lint everything in the working tree
upskill lint my-skill/      # lint a single item directory
upskill lint --strict       # CI mode: warnings become errors
```

For a directory path, `lint` checks the entry files of the path itself, of each
item directory below it (`<path>/<item>/`), and of each item directory one
category level down (`<path>/<category>/<item>/`, for example `items/<name>/`),
hidden directories included: these are the item directories that `pack` finds.
It finds bundle files at any depth, as `pack` does: it skips hidden directories
and does not follow symbolic links to bundle files or to directories that hold
them. A path that cannot be read is an error. So is a `skills`, `rules` or
`agents` directory directly below the path that cannot be read, and, when the
path is itself such a directory, a directory directly below it that cannot be
read. Another directory that cannot be read is skipped. The `name-collision`
rule names a skill by its folder, and a rule or agent by its frontmatter `name`
when present, as `add` does. `fmt` uses the same search.

The `bundle-item` rule reports each name in `items` of a bundle that no item
directory provides. It searches the registry root that
`upskill add <bundle file>` uses for that bundle, so `add <source> <bundle>`
with another source root can find other items. A skill is matched by its folder,
a rule, agent or hook by its frontmatter `name` when present, and a name only by
an item of its own kind. `add`, `update` and `pack` refuse such a bundle, unless
the name is excluded for that run or in the lockfile record (see
[`add`](#upskill-add-source-items)).

### `upskill fmt [paths...]`

Canonicalise YAML frontmatter (key order, indentation, alphabetised unknown
keys) and format the markdown body via dprint (the same formatter the generation
pipeline uses). The frontmatter↔body seam is normalised to a single blank line;
YAML comments and prose wrapping are preserved.

```bash
upskill fmt                  # format everything in the working tree
upskill fmt my-skill/        # format a single item directory
```

Files whose frontmatter and body are already canonical are left untouched (no
`mtime` thrash).

## State files

A save uses CRLF when the existing lockfile contains CRLF line endings. A new
lockfile and other saves use LF.

Bundle entries in `.upskill-lock.json` have an optional `kinds` array, for
example `"kinds": ["rule"]`, recording the restriction from `add --kind`. Absent
or empty means unrestricted; an empty list is omitted on write. Recorded kinds
are sorted without duplicates. `update` preserves them when the record names the
same source. Bundle entries are sorted by name. This field does not change the
bundle source schema.

Bundle entries also have an optional `clients` array, for example
`"clients": ["claude"]`, recording the client selection that limits the plugins
of the bundle. Absent or empty means every client; an empty list is omitted on
write.

`.upskill-lock.json` lives in one of two places depending on scope:

| Scope   | Location                   | Committed? | Purpose                                    |
| ------- | -------------------------- | ---------- | ------------------------------------------ |
| Project | `<cwd>/.upskill-lock.json` | Yes        | Deterministic regeneration in CI.          |
| Global  | `$HOME/.upskill-lock.json` | No         | Cross-repo continuity for global installs. |

The lockfile carries a top-level `schema` field for forward compatibility. A new
lockfile is written with `schema: 3`. A `schema: 2` lockfile is read and written
back as `schema: 3`, so an upskill version older than the `excludes` list
refuses it instead of dropping that list. Each item entry may carry `files` and
`pending` lists. Both lists record the client, path and content hash of each
file. Older records hold the raw hash, which is still accepted. `add` and
`update` record the planned files of each applied item in `files`. An item of a
git source also carries `commit`, the commit of the source at the last `add` or
`update` of the item; an item that `update` skips keeps its older commit (see
[`upskill update`](#upskill-update-name)). When they reinstall an item, they
delete the recorded files that the new version no longer produces, unless
another item installed by the same command writes that path, and only when the
file is unchanged: a modified recorded file is kept and stays in the record. A
file that the record does not list is kept, with the temporary-file cleanup
exception described under
[`upskill remove`](#upskill-remove-name---source-label---force). Before it
writes or deletes anything, the command (`add`, `update` and `update --dry-run`
alike) checks the `files` and `pending` records of every item in the lockfile of
the scope, also the items that it does not select. A recorded path that is
outside the layout that upskill writes for its item fails the command with exit
code 1; the error names the lockfile, the list, the item and the path, and no
file and no lockfile is written or deleted. A file at a path that the new
version writes may be created when absent or replaced when unchanged. A
destination with the planned content hash keeps its bytes. Other files at
planned paths block the item (see [`upskill add`](#upskill-add-source-items) and
[`upskill update`](#upskill-update-name)) unless `--force` is given. An item
that its source no longer contains is removed by `update` with the rules of
`remove`. File ownership and temporary file cleanup are described in
[`upskill remove`](#upskill-remove-name---source-label---force).

`add` and `update` run in this order:

1. Check every destination and decide which items are written. Nothing is
   changed yet.
2. For each item that is written and that changes something on disk (it writes
   at least one file or deletes at least one stale file), add the planned files
   to `pending` (an item new to the lockfile is added with an empty `files`
   list), and save the lockfile. The records already in `pending` stay, so a
   file written by an earlier command that failed stays recorded. An item that
   writes and deletes nothing gets no `pending` record; when no item gets one,
   the lockfile is not saved in this step.
3. For each item, delete the stale recorded files, remove any accepted empty
   directory at a destination, and write each file to a new file
   `.upskill-stage-<16 hex digits>` in its destination directory. After writing
   the stage file, copy the existing file's permissions, including its
   executable bits and any read-only mode. When a file replaces a differently
   spelled file, that file is first renamed to the new spelling, so its
   permissions are kept; when the rename is not possible, read its permissions
   and delete it. A new resource gets the source resource's mode and a new
   generated file gets the default mode of a new file. The atomic rename makes
   the destination a separate file. Any hard link to the replaced generated file
   or copied resource keeps its old content. For an existing file, the planned
   executable bits apply only when the file already has the planned content hash
   as described in [`upskill add`](#upskill-add-source-items) and is left in
   place. They do not apply to a file that an interrupted run rewrote: that run
   kept its permissions. Each executable bit of the source resource requires the
   matching read bit in the destination. The other permission bits are
   preserved. On an error, delete that stage file and stop.
4. For `add` with removals due to `--exclude`, move the excluded files aside and
   update the global opencode instruction entries when a removed rule targeted
   opencode. For each written item, set `files` to the planned files and the
   records of its kept stale files, clear `pending` (so the older `pending`
   hashes of a planned path are dropped), and save the lockfile with the bundle,
   plugin and MCP records from the install. This save also records the excludes
   and drops the entries of removed excluded items. After the save, delete the
   files moved aside for exclusions. With `--exclude`, the hand-shake files are
   written before this save; plugins and MCP servers follow it, and a second
   save records them.

If the command fails or is stopped between steps 2 and 4, the lockfile keeps the
`pending` records. A file that holds the bytes of its `pending` record or of its
`files` record counts as unchanged, so running the same command again, without
`--force`, completes the operation. If that command fails too, the `pending`
records of the earlier command stay next to its own, so a file written by either
command still counts as unchanged. `doctor` reports such an item as interrupted,
and `remove` deletes the files of both records. `update` also completes an
interrupted item when its source did not change: the block of its source has a
`complete` line for it, so a terminal run without `--yes` asks `Apply? [y/N/q]`
for that source, and an applied update reports it as `completed`. When the
command that completes the operation no longer plans a file that a failed
command wrote (for example a narrower client selection, or a source that dropped
a resource), that file is handled as a stale recorded file: deleted when
unchanged, kept and still recorded when modified. `doctor` reports temporary
files left in recorded output directories. `remove` cleans them up in an item's
own output directories.

Step 4 saves the promotion with the completed install records. During `update`,
removing items gone from the source and reconciling vanished bundles and
dependencies can require later saves. If the process stops after step 4 and
before those saves, the promoted items have no pending record for `doctor` to
report. Two upskill processes that change one scope at the same time are not
supported.

A `schema: 1` lockfile is still read. The first `add`, `update` or `remove`
adopts it before writing planned outputs or removing items with `remove`. An
`add --exclude` adopts in memory and saves the adoption with the pending journal
when one is needed, or else before it moves the first excluded file. Adoption
keeps a copy of the old lockfile as `.upskill-lock.json.v1` (when that file
already exists, from an earlier adoption, it is kept unchanged and not
replaced), records the content hash of each existing file in the item's current
project-layout plan for each client, saves the lockfile as `schema: 3`, and
prints the adopted paths to stderr. Adoption uses the recorded source folder
when available. It records only the legacy entrypoints when the source is
missing, unreadable, or has not been fetched, the item is missing from the
source, the name does not identify a unique item, or planning that item fails. A
hand-written file beside the planned files stays unrecorded. If you edited a
file at a planned path before adoption, its current content becomes the
baseline. A later update or removal can replace or delete it. For an item that
still has at least one file, `doctor` therefore no longer reports the other
outputs of that item that were already missing before adoption. The adopted
paths are printed also when the command fails after the adoption was saved.
`update --dry-run` and `doctor` do not adopt, and neither does a `remove` that
fails because a name is not in the lockfile, or a `remove` that is refused
because the source directory of another installed item overlaps a file that it
would delete, or because the recorded local source of an item that stays
installed exists and cannot be read. An `add` does not adopt when it is refused
because a source item overlaps an output path of the run or contains a recorded
file of an item from another source, because an item conflicts with an item
installed from another source, because two items would install under one name,
or because an installed name is empty, `.` or `..` or contains a path separator.
An `update` refused for one of these reasons does not adopt, because it checks
every source before it adopts, and neither does an `update` whose first source
is a directory that resolves to no item and no bundle file while the lockfile
records items from it.

## Per-client output paths

| Item kind | Claude Code                | GitHub Copilot                                | opencode                       |
| --------- | -------------------------- | --------------------------------------------- | ------------------------------ |
| Rule      | `.claude/rules/<name>.md`  | `.github/instructions/<name>.instructions.md` | `.agents/rules/<name>/RULE.md` |
| Skill     | `.claude/skills/<name>/`   | `.github/skills/<name>/`                      | `.agents/skills/<name>/`       |
| Agent     | `.claude/agents/<name>.md` | `.github/agents/<name>.agent.md`              | `.opencode/agents/<name>.md`   |

These paths are relative to the root of the scope: the current directory for the
project scope and `$HOME` for the global scope. In the global scope, the Claude
Code and opencode paths are the same, and Copilot content is written to the
personal directories of Copilot CLI:

| Item kind | GitHub Copilot, global scope                   |
| --------- | ---------------------------------------------- |
| Rule      | `.copilot/instructions/<name>.instructions.md` |
| Skill     | `.copilot/skills/<name>/SKILL.md`              |
| Agent     | `.copilot/agents/<name>.agent.md`              |

The locations are those of the
[Copilot CLI configuration directory reference](https://docs.github.com/en/copilot/reference/copilot-cli-reference/cli-config-dir-reference)
and of the
[custom instructions guide](https://docs.github.com/en/copilot/how-tos/copilot-cli/customize-copilot/add-custom-instructions).

Limits of the global scope:

- upskill does not read `COPILOT_HOME` or `CLAUDE_CONFIG_DIR`. Global paths are
  relative to `$HOME`.
- opencode output in the global scope uses the same paths as in the project
  scope. Of these paths, only `.agents/skills` is a location that opencode
  documents for the whole machine.
- In the global scope, the first-time files `CLAUDE.md` and
  `.vscode/settings.json` are not written under `$HOME` by `add` or `update`,
  and `update --dry-run` does not preview them. Claude Code reads
  `~/.claude/rules` and Copilot CLI reads `~/.copilot/instructions` without a
  hand-shake file. Files that earlier versions created stay in place and can be
  deleted. The opencode rules entries, plugin entries and MCP entries go to the
  global opencode config file, not to `$HOME/opencode.json`. For each rule that
  is installed for opencode, the `instructions` array of that file lists the
  absolute path of the generated file, `$HOME/.agents/rules/<name>/RULE.md`;
  opencode expands no `**` glob in the global config. `remove` and
  `add --exclude` delete the entry of a rule that they remove, and `update`
  writes the entries of the rules it installs and deletes those of the rules
  that left the source, and an install that records a rule for fewer clients
  deletes the entry of that rule. An `add` or `update` also deletes a stale
  entry (`doctor` reports it): an entry for a rule that the lockfile records for
  other clients than opencode. `remove` keeps such an entry. Other entries of
  the file are kept; `doctor` reports an entry of the same form for a name that
  the lockfile does not record, and upskill does not delete it. The rules step
  reads and parses the file whenever the run installs an opencode rule or
  deletes an entry, so a file that is not strict JSON (for example one with
  comments) fails such an `add` or `update`. `remove` ignores that error and
  leaves the entry in the file. When the lockfile records a rule for other
  clients than opencode, `add` and `update` (not `remove`) also read the file to
  find an entry of that rule (see `doctor`, stale rule entries); a file that
  cannot be read as JSON adds no deletion and no error there.

All output is **copy** (not symlink) — Windows portability without Developer
Mode.

## Exit codes

| Code | Meaning                                                                                                                                                                                        |
| ---- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 0    | Success                                                                                                                                                                                        |
| 1    | General error; or `add` / `update` skipped an item because of a modified or unmanaged file; or `update` skipped a source (it could not be fetched, or it requires an item of a skipped source) |
| 2    | Usage error (bad args)                                                                                                                                                                         |
| 130  | Interrupted (Ctrl+C)                                                                                                                                                                           |
