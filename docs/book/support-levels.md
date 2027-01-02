# Support levels

Each client and kind has one support level. The levels are a table that is
compiled into the binary. [`upskill doctor`](commands.md#upskill-doctor) prints
the same table, and this page states it.

## The levels

| Level        | Meaning                                                                  |
| ------------ | ------------------------------------------------------------------------ |
| Supported    | The smoke test passed on the recorded client version                     |
| Experimental | Implemented; the smoke test is missing, failing or older than the client |
| Unsupported  | Not implemented, or known not to work                                    |

For a client that is not implemented, `add` and the other consumer commands have
no client flag: they reject `--codex` as an unknown flag. Only `pack` has
`--codex`; see [Bundle plugin output](#bundle-plugin-output).

A failed or outdated cell changes the level of that cell only. It does not block
a release and does not affect another cell.

## The table

A supported cell holds the client version of the smoke run that passed and the
date of that run. `-` marks an absent version or date.

| Client   | Kind  | Level        | Client version | Checked    |
| -------- | ----- | ------------ | -------------- | ---------- |
| claude   | rule  | supported    | 2.1.308        | 2026-11-14 |
| claude   | skill | supported    | 2.1.308        | 2026-11-14 |
| claude   | agent | supported    | 2.1.308        | 2026-11-14 |
| copilot  | rule  | supported    | 1.0.112        | 2026-11-15 |
| copilot  | skill | supported    | 1.0.112        | 2026-11-15 |
| copilot  | agent | supported    | 1.0.112        | 2026-11-15 |
| opencode | rule  | experimental | -              | -          |
| opencode | skill | experimental | -              | -          |
| opencode | agent | experimental | -              | -          |
| codex    | rule  | unsupported  | -              | -          |
| codex    | skill | unsupported  | -              | -          |
| codex    | agent | unsupported  | -              | -          |

`upskill doctor` prints this table after the report of the scopes, in the
section `Support levels:`, and `upskill doctor --json` holds it in the key
`support`. The table does not depend on the version of an installed client: the
recorded version is the one of the smoke run. For an opencode module plugin,
`doctor` checks the global config in both scopes and runs `opencode --version`
if the exact identifier is absent. URI plugins are checked in the config for
their scope. An unmarked project record is checked as a URI when the project
config lists its exact identifier.

## Known limits of the experimental OpenCode level

`.agents/skills` is a documented personal location of OpenCode.
`.agents/rules/<name>/RULE.md` and `.opencode/agents/` are not documented
personal locations. In the global scope, upskill writes one `instructions` entry
per rule, the absolute path of its `RULE.md`, to the opencode config file that
opencode reads. The global config is `$XDG_CONFIG_HOME/opencode/opencode.json`
when `XDG_CONFIG_HOME` is absolute, or `~/.config/opencode/opencode.json`
otherwise. In opencode 2.1.4, `opencode plugin add` writes module entries to
that file in both scopes. upskill writes URI plugin and MCP entries to the
config for their scope. The trials of issue #581 confirmed that opencode loads
`instructions` from the XDG location. Those trials did not test MCP entries.
OpenCode stays experimental until its design settles these paths.

## Run the smoke test

A maintainer runs the smoke test against the real clients. It needs
authenticated clients and makes paid model calls, so hosted CI does not run it.

Three smoke runs are recorded. On 2026-11-14, on Claude Code 2.1.308, all six
cells passed (rule, skill and agent, each at project and global scope), so the
three `claude` cells are `supported`. On 2026-11-14, a run on GitHub Copilot CLI
1.0.110 gave no result because the monthly quota of the signed-in account was
used up (HTTP 402). The script of that run, before it handled the quota, printed
`fail` for every Copilot cell. The script now prints `unavailable` for that
case, with a note that names the quota. On 2026-11-15, the command
`just smoke --run --clients copilot --allow-real-home` ran on GitHub Copilot CLI
1.0.112 with an account that had quota left, with upskill built from commit
71baa0a. All six Copilot cells passed (rule, skill and agent, each at project
and global scope). The smoke mode reported `copilot rule supported`,
`copilot skill supported` and `copilot agent supported`, so the three `copilot`
cells are `supported`. After the run with `--allow-real-home`,
`upskill list --global` showed no item whose name starts with `upskill-smoke-`;
this was checked on 2026-11-15. The tool names that the smoke mode allows for
the skill and agent cells (`SMOKE_TOOLS` in the script) are `Skill` and `Agent`
for Claude Code 2.1.308, and `skill` and `task` for Copilot CLI 1.0.112. Each
name is confirmed for the client version that is named here.

```bash
just smoke                  # print the cells; no model call
just smoke --run            # run every cell of claude and copilot
just smoke --run --clients claude --kinds skill --scopes project
```

`just smoke` builds the release binary and runs
`scripts/qualify-native-instructions.py --smoke --upskill target/release/upskill`.
Without `--run` the script prints the cells it would run, with the result
`not-run`, and starts no command and makes no model call. With `--run` it
installs a generated source of one rule, one skill and one agent, asks the
client one question for each kind in a new session, and checks that the answer
holds the marker of that kind. A project cell runs in a temporary repository
that the script deletes at the end. A global cell removes the items with
`upskill remove`, as described below. The marker appears only in the installed
item, never in the question.

| Flag                | Meaning                                                                                                                    |
| ------------------- | -------------------------------------------------------------------------------------------------------------------------- |
| `--run`             | Make the model calls                                                                                                       |
| `--clients`         | `claude`, `copilot`; default both                                                                                          |
| `--kinds`           | `rule`, `skill`, `agent`; default all                                                                                      |
| `--scopes`          | `project`, `global`; default both                                                                                          |
| `--allow-real-home` | Allow the global cells to write to the real home directory                                                                 |
| `--timeout`         | Seconds for each client, `upskill add` and `upskill remove` call; default 90; the `<client> --version` call always uses 15 |

The flags `--kinds`, `--scopes`, `--allow-real-home` and `--upskill` are valid
only with `--smoke`; without it the script exits with code 2.

A project cell runs in a new temporary git repository. `HOME` is not changed, so
the client stays authenticated. The path of `--upskill` may be relative; the
script resolves it, and refuses a path that is not a file when `--run` is set.

A global cell installs into the real home directory, under the item name
`upskill-smoke-<12 hex digits>`. It runs only with `--allow-real-home`; without
the flag the cell is `unavailable`. The script removes the three items with
`upskill remove --global --yes <name>` after the cell, also after a timeout or
an error. It runs `remove` after every attempt of `add`, also a failed or
timed-out one, because `add` is not atomic and a failed `add` can leave files
and the lockfile entry. When `remove` reports that the name is not in the
lockfile, nothing was left and the script prints no warning. After that removal,
a global cell leaves the files below in the home directory. This description
comes from the code of `add` and `remove`; no recorded run of the smoke script
with a home that held these files backs it. The smoke script runs the clients
`claude` and `copilot` only, so the opencode bullets below come from the
integration tests `tests/cli_opencode_rules.rs` and
`tests/cli_opencode_plugins.rs`, not from the smoke cell:

- Global `add` and `update` write no `$HOME/CLAUDE.md`, and `update --dry-run`
  does not preview it. A file that an earlier version created stays in place and
  can be deleted.
- `$HOME/opencode.json`: a global `add` no longer reads or changes it, and
  writes no rules glob for opencode. The global add writes one `instructions`
  entry per rule to the global opencode config file, and `remove` deletes it.
  Global URI plugin and MCP entries go to that file. Module plugins use the
  global config in both scopes.
- Global `add` and `update` write no `$HOME/.vscode/settings.json`, and
  `update --dry-run` does not preview it. A file that an earlier version created
  stays in place and can be deleted. Claude Code reads `~/.claude/rules` and
  Copilot CLI reads `~/.copilot/instructions` without these hand-shake files.
- The item files are deleted. The empty directories
  `.claude/{agents,rules,skills}` or `.copilot/{agents,instructions,skills}`
  stay.

A global cell restores the global lockfile to its bytes from before the cell.
Before `add`, the script reads `.upskill-lock.json` and notes whether
`.upskill-lock.json.v1` exists. After the removal it writes the saved bytes
back, or deletes the lockfile when it did not exist, and deletes
`.upskill-lock.json.v1` when it did not exist. The reason: `add` adopts a
`schema: 1` lockfile to `schema: 3` and writes the copy `.upskill-lock.json.v1`
unless that copy exists, and an installed upskill that predates `schema: 3`
cannot read the adopted file. The script does not restore in two cases. When the
removal fails, the lockfile then stays as the run changed it, and the warning
says so. When the script could not read the lockfile before the cell, it prints
`warning: the global lockfile was not restored: the global lockfile could not be read: <reason>`.
When both cases occur, the script prints only the removal warning. When the
restore itself fails, the script prints a `warning:` line and goes on.

If the script is killed hard during a global cell, the items stay in the home
directory. `upskill list --global` shows the name, which is `upskill-smoke-`
followed by 12 hexadecimal digits. Remove the items with
`upskill remove --global --yes <name>`.

The result of a cell is `pass`, `fail`, `timeout`, `unavailable` or
`install-failed`. A cell is `unavailable` when the client binary is missing, its
version cannot be read, the client reports an authentication failure, GitHub
Copilot CLI reports that the monthly quota is exceeded, or a global cell has no
`--allow-real-home`. A cell is `install-failed` when `upskill add` fails; the
client is not asked, and the level stays `experimental`. The output has one line
for each cell:

```text
<client> <kind> <scope> <result> <client version>
```

Each cell that has a reason adds a line
`note: <client> <kind> <scope> <reason>`. When the removal of a global item
fails, the script prints
`warning: global items <name> were not removed: <reason>; the global lockfile was left as the run changed it`.
When the restore of the lockfile fails, it prints
`warning: the global lockfile was not restored: <reason>`. With `--run`, one
line for each client and kind follows, `<client> <kind> <level>`; without
`--run` no level line appears. The level is `supported` when both scopes passed
and `experimental` otherwise. The script writes no file in the repository and
exits with code 0 whenever it ran, whatever the results.

After a run, a maintainer sets each client and kind with the level `supported`
in `src/support.rs`, with the client version and the date of the run, and
updates the table above to match. A test fails when the two differ.

## Bundle plugin output

`upskill pack` output for Claude Code and GitHub Copilot CLI is released. A
smoke test with a hosted git marketplace passed every required check in both
clients on 2026-11-28 (Claude Code 2.1.308, Copilot CLI 1.0.116, macOS), with
one component of each type, the `init` skill and a generated catalog
([technote](https://github.com/driftsys/upskill/blob/main/docs/technotes/t5-hosted-marketplace-smoke.md)).
An earlier smoke test with a local marketplace directory passed on 2026-11-19
([technote](https://github.com/driftsys/upskill/blob/main/docs/technotes/t3-pack-marketplace-smoke.md)).
Other platforms and a plugin update through the client were not tested. `doctor`
gains no row for plugin output; the item support levels above do not qualify
marketplace-installed plugins.

Context hooks and command hooks of hook items are written only by `pack`. They
have no row in the support table or in `doctor`. The T5 smoke test observed a
generated context hook and command hooks in both clients.

`pack` also writes the rules without a path scope as hooks. A smoke test of
these hooks with a hosted git marketplace passed in both clients on 2027-01-01
(Claude Code 2.1.358, Copilot CLI 1.0.129, macOS)
([technote](https://github.com/driftsys/upskill/blob/main/docs/technotes/t6-plugin-rules-smoke.md)).
On Claude Code, the model sessions loaded the installed plugin directories with
`--plugin-dir`; the technote states what the installed plugins themselves
showed. This part of the output has no row in the support table or in `doctor`.

`pack --codex` writes an experimental Codex plugin. Codex CLI 0.179.0 installed
it on 2027-01-02, and its rules reached the request in a trial with a local
stand-in for the model. No hosted model has used it, and no smoke test exists.
The rows `codex` of the table above are about `add`, which writes nothing for
Codex. See [Codex output](commands.md#codex-output-experimental).
