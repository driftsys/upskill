# AD-0048 — Project manifest `upskill.toml`

Status: **accepted**. Date: 2026-12-05. Amends
[AD-0012](0012-consumer-client-filtering.md). The design is
[the project recommendations design](../wip/specs/2026-12-04-project-recommendations-design.md).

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
   file is meant to grow into a declarative manifest like `Cargo.toml`; later
   changes add the `[recommend]` table.
2. **TOML for configuration.** The global config moves to
   `~/.config/upskill/config.toml`, with the keys of the old `config.yaml`.
   Configuration has one format. Content formats (bundles, frontmatter,
   `HOOK.md`) stay YAML.
3. **One new dependency, `toml` 1.** It belongs to the toml-rs family, whose
   `toml_edit` crate edits a file and keeps its comments and order. This
   decision uses only `toml`. Release binary, `opt-level = "z"`, measured with
   `cargo build --release` on commit `4c93f18` and on this change: 3,782,272
   bytes before and 3,882,256 bytes after, an increase of 99,984 bytes (2.6 %).
4. **Errors.** A TOML syntax error, or a known key with a wrong type, stops
   every command that reads the file with exit 1 and a message that names the
   file. This removes the silent fallback of `resolve_selection`, which ignored
   a broken config. An unknown key is ignored, so that an older upskill can read
   a manifest that uses later keys.
5. **Migration.** `add` and `update` (not `update --notice`) convert an old YAML
   file whose replacement does not exist: they write `upskill.toml` or
   `config.toml` with the same `clients` and `registries`, delete the old file,
   and print `migrated <old> to <new>` on stderr. Comments in the old file are
   not kept. When both files exist, nothing is merged or deleted, and upskill
   prints `warning: <old> is no longer read; move its keys to <new>`. A YAML
   parse error stops the command with exit 1, names the old file, and keeps it.
   `update --dry-run` writes and deletes nothing: it prints
   `would migrate <old> to <new>` and uses the settings of the old file in
   memory. `doctor` lists each old file that still exists, as a note (and in
   `leftover_configs` with `--json`) that does not change its exit code. This is
   a deliberate exception to the pre-1.0 no-migration rule, because a leftover
   `clients:` setting would otherwise vanish silently and `update` would
   generate for every client. The code is in `src/config/migrate.rs` and its
   calls in `main.rs`, so that one deletion removes it; debt issue #727 tracks
   that.

## Consequences

- Upgrade the whole team before committing a migrated `upskill.toml`. An older
  upskill reads only `.upskill/config.yaml`; without it, an older upskill
  generates for every client.
- The release binary grows by 99,984 bytes.
- upskill uses TOML for configuration and YAML for content, as Cargo does.
- A repository with a broken `upskill.toml` or `config.toml` fails `add`,
  `update`, `search` and `index` instead of ignoring the file.
- Task 1 of the plan found the Copilot CLI check `copilot plugin list` reliable
  (Copilot CLI 1.0.121). The recommendation check that uses it is a later
  change.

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
