# AD-0048 — Project manifest `upskill.toml`

Status: **accepted**. Date: 2026-12-05. Amends
[AD-0012](0012-consumer-client-filtering.md). The design is
[the project recommendations design](../archive/specs/2026-12-04-project-recommendations-design.md).

## Context

A team needs content that a clone of the repository does not give: client
plugins that each person installs through Claude Code or Copilot CLI, and
global-scope bundles in each person's `$HOME`. Each team member must know about
this content and install it by hand. The project settings `clients` and
`registries` lived in `.upskill/config.yaml`, and the global ones in
`~/.config/upskill/config.yaml`. A later `upskill add` is meant to write the
project settings, and no known Rust YAML library keeps comments and key order on
a rewrite.

## Decision

1. **One root manifest.** `upskill.toml` at the project root holds the project
   settings `clients` and `registries`. It replaces `.upskill/config.yaml`. The
   file is meant to grow into a declarative manifest like `Cargo.toml`. It also
   holds the `[recommend]` table (decision 6). Only the migration (decision 5)
   writes the file.
2. **TOML for configuration.** The global config moves to
   `~/.config/upskill/config.toml`, with the keys of the old `config.yaml`.
   Configuration has one format. Content formats (bundles, frontmatter,
   `HOOK.md`) stay YAML.
3. **One new dependency, `toml` 1.** It belongs to the toml-rs family, whose
   `toml_edit` crate edits a file and keeps its comments and order. This
   decision uses only `toml`. Release binary, `opt-level = "z"`, measured with
   `cargo build --release` on commit `4c93f18` and on the complete change:
   3,782,272 bytes before and 3,915,712 bytes after, an increase of 133,440
   bytes (3.5 %). The increase covers the `toml` dependency and all code of this
   change.
4. **Errors.** A TOML syntax error, or a known key with a wrong type, stops
   every command that reads the file with exit 1 and a message that names the
   file. This removes the silent fallback of `resolve_selection`, which ignored
   a broken config. An unknown key is ignored, so that an older upskill can read
   a manifest that uses later keys. An unknown value in a `clients` list is
   ignored for the same reason, in the top-level list of `upskill.toml` and of
   `config.toml` as in the list of a plugin entry (decision 6).
5. **Migration.** `add` and `update` (not `update --notice`) convert an old YAML
   file whose replacement does not exist: they write `upskill.toml` or
   `config.toml` with the same `clients` and `registries`, copying each
   `clients` value unchanged (an unknown value too, so the deleted file loses
   nothing; the readers of the new file then ignore it, see decision 4), delete
   the old file, and print `migrated <old> to <new>` on stderr. Comments in the
   old file are not kept. When both files exist, nothing is merged or deleted,
   and upskill prints
   `warning: <old> is no longer read; move its keys to <new>`. A YAML parse
   error stops the command with exit 1, names the old file, and keeps it.
   `update --dry-run` writes and deletes nothing: it prints
   `would migrate <old> to <new>` and uses the settings of the old file in
   memory. `doctor` lists each old file that still exists, as a note (and in
   `leftover_configs` with `--json`) that does not change its exit code. This is
   a deliberate exception to the pre-1.0 no-migration rule, because a leftover
   `clients:` setting would otherwise vanish silently and `update` would
   generate for every client. The code is in `src/config/migrate.rs` and its
   calls in `main.rs`, so that one deletion removes it; debt issue #727 tracks
   that.
6. **Recommendations.** The `[recommend]` table lists what the project wants
   each person to have, in two arrays. `[[recommend.bundles]]` has `source` (a
   source that `upskill add` accepts, without `@ref`) and `bundle`; the scope is
   always global. `[[recommend.plugins]]` has `name` (`<plugin>@<marketplace>`),
   `marketplace` (the argument of `<cli> plugin marketplace add`) and an
   optional `clients` list (`claude`, `copilot`); without it, the entry applies
   to the clients of the merged config, limited to those two. An unknown value
   in `clients`, such as `codex`, is dropped, so that an older upskill can read
   a manifest written for a later upskill; `add` and `update` do not fail on it.
   An entry whose list has values but no known one applies to no client; it does
   not fall back to the clients of the merged config. The top-level `clients`
   list of `upskill.toml` and of `config.toml` follows the same rule: an unknown
   value is dropped and the known values keep their meaning. A list with no
   known value is empty, which behaves as `clients = []` does: the layer sets no
   selection, so the global list applies to an empty project list, and the
   built-in default of every client applies when both are empty. A value that is
   not a string is still an error (decision 4). Each value that is printed in a
   command (`source`, `bundle`, `name`, `marketplace`) is quoted for a POSIX
   shell. An entry in which a value holds a control character (a newline, a
   carriage return, a tab, any other character below U+0020, or DEL) is invalid:
   the notice skips it without output and `doctor` notes it. There are no pins:
   a global install is shared by every repository on the machine, so two
   repositories that pin different refs would conflict. `upskill` installs
   nothing from the table; it prints the command for each missing entry.
7. **The recommendation check.** `update --notice` reads the `upskill.toml` of
   the current directory when that directory is not the home directory. The
   directory counts as a root without a lockfile, and no parent directory is
   searched. A bundle is present when the global lockfile records a bundle of
   that name from the same source (compared as lockfile source labels, whatever
   the recorded ref); this is checked at every run and reads only a file. A
   plugin is present for a client when `claude plugin list --scope user` or
   `copilot plugin list` lists it. This check runs at most once in 24 hours for
   each project root, under the 5-second limit that the notice shares between
   the source lookups and the plugin checks (the release lookup has its own
   3-second limit), and only a client whose CLI is on `PATH` is checked. A check
   in which no plugin gave an answer, because the limit passed or every CLI
   failed, is not recorded, so the next run asks again. The cache `notice.json`
   keeps, under `recommend`, the time of the check and only the ids found
   missing. A set of missing ids prints once and prints again when the set
   changes; with `--repeat` it prints at every run. A failed or timed-out check
   keeps the earlier cached result of that id, and an absent CLI drops it (on
   Unix only; on Windows an absent CLI counts as a failed check, debt #737). A
   malformed manifest, config or lockfile prints nothing, so the contract of the
   notice (exit 0, nothing on stderr, no fetch) holds. A plugin installed after
   the check can stay reported for up to 24 hours.
8. **`doctor` and recommendations.** `doctor` names each unknown key of
   `upskill.toml` and of the global `config.toml`, each unknown value in a
   top-level `clients` list (`unknown_clients` in the `manifest` object and
   `config_unknown_clients` in `--json`), each unknown value in a plugin
   `clients` list (with the plugin name; `unknown_plugin_clients` in `--json`),
   each invalid entry (`invalid_entries`), and each missing recommendation, as
   notes. The notes do not change the exit code, because a CI runner has no
   global bundles or client plugins. `doctor` runs the plugin CLIs live, with a
   limit of 60 seconds in total, and does not use the notice cache. A malformed
   `upskill.toml` or `config.toml` stops `doctor` with exit 1, also when no
   `upskill.toml` exists.
9. **Plugin CLI deadline.** A plugin CLI that reaches its deadline is stopped.
   On Windows the whole process tree is stopped (`taskkill /T /F`), because the
   CLI is a wrapper that starts other processes.

## Consequences

- Upgrade the whole team before committing a migrated `upskill.toml`. An older
  upskill reads only `.upskill/config.yaml`; without it, an older upskill
  generates for every client.
- The release binary grows by 133,440 bytes.
- upskill uses TOML for configuration and YAML for content, as Cargo does.
- Open debt: #727 (remove the migration code), #737 (one exact plugin list per
  client), #738 (normalise bundle sources before the lockfile comparison), #740
  (`search` and `index` do not migrate and print no message for an old YAML
  config file), #741 (the notice cache can drop an entry when two runs proceed
  without the lock), #742 (`doctor` prints no note for an unreadable global
  lockfile).
- A repository with a broken `upskill.toml` or `config.toml` fails `add`,
  `update` and `doctor`, which ignored a broken config before, and `search` and
  `index`, which already failed on a broken YAML config.
- A recorded trial found `copilot plugin list` reliable for the Copilot check
  (Copilot CLI 1.0.121): its `Installed plugins:` section lists each
  `<plugin>@<marketplace>`, and the check matches the exact first token of a
  line in that section. The Claude Code check matches the plugin name as a
  substring of a line of `claude plugin list --scope user`, so a longer name
  that contains it also counts as present.
- The session notice recommends only through the `upskill` plugin hook (or a
  packed bundle plugin that has rules, ADR-0047). A person without that plugin
  sees no recommendation; the documentation names installing it as the one
  manual step per machine.

## Alternatives considered

- **Keep YAML for `upskill.toml`.** Rejected: `serde_yaml_ng` drops comments on
  rewrite, and changing the format after teams adopt the file would rename it.
- **Keep `.upskill/config.yaml` beside the manifest.** Rejected: its only keys
  are committed team decisions, and `apm.yml` also holds `targets` and
  `registries`.
- **A `recommend:` key in `.upskill/config.yaml`.** Rejected: the file is meant
  to grow into a manifest.
- **No migration (pre-1.0 rule).** Rejected for the silent loss of `clients`
  described in decision 5.
