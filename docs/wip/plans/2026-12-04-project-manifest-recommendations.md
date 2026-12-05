# Project manifest `upskill.toml` with recommendations — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use
> superpowers:subagent-driven-development (recommended) or
> superpowers:executing-plans to implement this plan task-by-task. Steps use
> checkbox (`- [ ]`) syntax for tracking.

**Goal:** A root `upskill.toml` replaces `.upskill/config.yaml`, the global
config moves to `~/.config/upskill/config.toml`, and the session notice prints
the install command for each recommended global bundle or client plugin that the
person does not have.

**Architecture:** A new `manifest` module parses `upskill.toml`; `config` reads
the global `config.toml` and takes the project layer (`clients`, `registries`)
from the manifest. A new `recommend` module computes the missing recommendations
from the manifest, the global lockfile and a plugin-presence function;
`update --notice` and `doctor` in `main.rs` call it. The notice cache gains a
per-project-root recommendation state.

**Tech Stack:** Rust 2024, `toml` crate (toml-rs family, which also provides
`toml_edit`), serde, `assert_cmd` + `tempfile` integration tests.

**Spec:** `docs/wip/specs/2026-12-04-project-recommendations-design.md` (story
#731, debt #727)

## Global Constraints

- `update --notice`: exit 0 in every case after argument parsing, nothing on
  stderr, never fetches, run lock unchanged, print a set once unless `--repeat`.
- Plugin CLI calls in the notice share the existing `NOTICE_TIME_LIMIT` (5
  seconds); a failed or timed-out call reports nothing.
- Plugin presence is checked at most once in 24 hours per project root
  (`NETWORK_PERIOD_SECS`); bundles at every run.
- One new dependency: `toml`. Record the measured release-binary size increase
  in the ADR. No other new dependency.
- `.upskill/config.yaml` and `~/.config/upskill/config.yaml` are no longer read.
  `add` and `update` migrate an old file when its replacement does not exist
  (write TOML with the same `clients` and `registries`, delete the old file,
  print `migrated <old> to <new>` on stderr); when both exist they print
  `warning: <old> is no longer read; move its keys to <new>` and change nothing.
  `update --notice` neither migrates nor prints; `doctor` reports a leftover old
  file. The migration code is removed later (debt #727; see the end of this
  plan).
- TOML syntax error or wrong type on a known key: every command that reads the
  file fails with exit 1 and names the file. Unknown keys are ignored.
- Only `main.rs` writes to stdout/stderr. Zero warnings, `-D warnings`.
- Integration tests use `common::upskill_cmd(&home)`.
- Pre-1.0: no compatibility shims. Commits use Conventional Commits; the config
  move commit is marked breaking (`!`).
- Work in the worktree `.claude/worktrees/feat-project-manifest` on branch
  `feat/project-manifest`; run `./bootstrap` once after `git worktree add`. Use
  `bash -lc` for `just`, `cargo`, `gh`.

## Review Focus

1. **No global lockfile or no `HOME`:** every recommended bundle counts as
   missing and is printed; nothing panics. Test in Task 4.
2. **A plugin CLI that hangs:** the call is killed at the deadline, that plugin
   is not reported, and the notice still exits 0 within about 5 seconds. Test in
   Task 4.
3. **Source spelled differently in the manifest and the lockfile**
   (`driftsys/metapowers` versus `github:driftsys/metapowers@v1`, URL with
   `.git`, different case for GitHub): treated as the same source. Test in
   Task 3.
4. **A leftover `.upskill/config.yaml` with `clients: [claude]`:** ignored;
   `add` generates for the default clients. Test in Task 2.
5. **Current directory is `$HOME`** (project and global roots are the same): a
   `~/upskill.toml` is not read as a project manifest by the notice. Test in
   Task 4.

---

### Task 1: Copilot plugin-list trial (driver, not a subagent)

The Copilot trial needs a signed-in Copilot CLI (see the memory note on Copilot
CLI trials: temporary `COPILOT_HOME`, account token). The driver runs it.

**Files:**

- Modify: this plan, section "Task 1 result" below.

- [ ] **Step 1:** With a test `COPILOT_HOME`, register a marketplace and install
      one plugin: `copilot plugin marketplace add driftsys/metapowers` then
      `copilot plugin install upskill@metapowers`.
- [ ] **Step 2:** Run `copilot plugin list` and save the exact output.
      Uninstall, run it again, save that output too.
- [ ] **Step 3:** Decide: the check is reliable when one output line identifies
      `upskill` from marketplace `metapowers` and the line is absent after
      uninstall. Write the decision, both outputs, and the CLI version under
      "Task 1 result".

**Task 1 result (2026-12-05, Copilot CLI 1.0.121): `reliable`.** Task 3 adds
`check_copilot_plugin_installed_until`. Output with `upskill@metapowers`
installed (exit 0):

```text
Built-in plugins:
  • computer-use (v0.1.102) [disabled]
  • browser-use (v0.2.1) [disabled]

Installed plugins:
  • upskill@metapowers (v0.9.9)
```

After `copilot plugin uninstall upskill@metapowers` (exit 0):

```text
No plugins installed.

Use 'copilot plugin install <source>' to install a plugin.
Built-in plugins:
  • computer-use (v0.1.102) [disabled]
  • browser-use (v0.2.1) [disabled]
```

The check matches a line whose first token after `•` is exactly
`<plugin>@<marketplace>`, only in the `Installed plugins:` section (built-in
plugins are listed without a marketplace).

---

### Task 2: TOML config and the manifest's project settings

**Files:**

- Modify: `Cargo.toml` (add `toml`)
- Create: `src/manifest.rs`
- Modify: `src/lib.rs` (declare `manifest`)
- Modify: `src/config.rs` (global `config.toml`, project layer from manifest)
- Modify: `src/main.rs:288-300` (`resolve_selection` returns `Result`), its
  callers, and `src/main.rs:3041`, `src/main.rs:3296` (`search`, `index`)
- Create: `docs/adr/0048-project-manifest.md`; Modify: `docs/adr/README.md`
- Modify: `docs/book/commands.md` (the `clients:` paragraph near line 176 and
  every config path), `docs/specification/specification.md` (config paths),
  `AGENTS.md` (Stack: dependencies; module layout: `manifest.rs`)
- Test: unit tests in `src/manifest.rs` and `src/config.rs`;
  `tests/cli_client_filtering.rs`

**Interfaces:**

- Produces:
  - `pub const MANIFEST_FILE_NAME: &str = "upskill.toml";`
  - `pub struct Manifest { pub clients: Vec<SelectedClient>, pub registries: Vec<RegistryEntry>, pub recommend: Recommend }`
    (`#[serde(default)]`, no `deny_unknown_fields`). `Recommend` is defined in
    this task as an empty
    `#[derive(Default, Deserialize)] pub struct Recommend {}`; Task 3 fills it.
  - `pub fn parse_manifest(text: &str) -> anyhow::Result<Manifest>`
  - `pub fn load_manifest(project_root: &Path) -> anyhow::Result<Option<Manifest>>`
    (`Ok(None)` when the file is absent; the error context names the path)
  - `config::load_config(global_root: Option<&Path>, project_root: Option<&Path>) -> Result<Config>`
    keeps its signature; reads `<global_root>/.config/upskill/config.toml` and
    the manifest's `clients` and `registries`. `merge_configs` is unchanged.
  - `fn resolve_selection(...) -> anyhow::Result<ClientSelection>` in `main.rs`.
  - In a new `src/config/migrate.rs` (or `src/config_migrate.rs`; one file, so
    that the later removal is one deletion):
    `pub enum Migration { Migrated { from: PathBuf, to: PathBuf }, BothExist { old: PathBuf, new: PathBuf } }`
    and
    `pub fn migrate_yaml_configs(global_root: Option<&Path>, project_root: Option<&Path>) -> anyhow::Result<Vec<Migration>>`.
    It parses the old file with `serde_yaml_ng` into the existing
    `registries`/`clients` shape, writes the TOML file, then deletes the old
    file. A YAML parse error is returned as an error that names the old file.
    `main.rs` calls it at the start of `add` and `update` (not `--notice`)
    before the config is loaded, and prints one stderr line per `Migration`.
  - `doctor` lists each old file that still exists (existence check).

- [ ] **Step 1: Write failing unit tests**
  - `manifest::tests::parses_clients_and_registries`: input
    `clients = ["claude", "copilot"]` plus one `[[registries]]` with
    `name = "team"`, `source = "https://git.example.com/team/skills"` →
    `clients == [Claude, Copilot]`, one registry with those values.
  - `manifest::tests::ignores_unknown_keys`: `future = 1` and
    `[[recommend.bundles]]\nsource = "a/b"\nbundle = "x"\nref = "v1"` parse
    without error.
  - `manifest::tests::rejects_wrong_type`: `clients = "claude"` → `Err`.
  - `manifest::tests::rejects_syntax_error`: `clients = [` → `Err`.
  - `config::tests::load_config_reads_global_toml_and_manifest`: global
    `config.toml` with `clients = ["opencode"]` and a registry `global`; project
    `upskill.toml` with `clients = ["claude"]` and a registry `team` →
    `clients == [Claude]`, registries `team` then `global`.
  - `config::tests::load_config_ignores_yaml_files`: only `.upskill/config.yaml`
    and `.config/upskill/config.yaml` exist → default config.
- [ ] **Step 2:** Run `bash -lc 'cargo test manifest:: config::'`. Expected:
      FAIL (module and functions missing).
- [ ] **Step 3:** Add `toml` to `[dependencies]`; implement `src/manifest.rs`
      and the `config.rs` changes; delete `parse_config`'s YAML path (rename to
      `parse_config(text)` over TOML). Update the module docs of `config.rs`.
- [ ] **Step 4:** Run the same command. Expected: PASS.
- [ ] **Step 5: Write failing integration tests** in
      `tests/cli_client_filtering.rs`:
  - `clients_from_upskill_toml_restrict_add`: project `upskill.toml` with
    `clients = ["claude"]`; `upskill add <local source>` → Claude output exists,
    Copilot output (`.github/skills/...`) does not.
  - `add_migrates_project_yaml_config`: `.upskill/config.yaml` with
    `clients: [claude]` and a registry, no `upskill.toml` → after `add`,
    `upskill.toml` has `clients = ["claude"]` and the registry, the YAML file is
    gone, stderr contains `migrated .upskill/config.yaml to upskill.toml`, and
    no Copilot output exists (the migrated selection applied).
  - `update_migrates_global_yaml_config`: `$HOME/.config/upskill/config.yaml` →
    after `update --global`, `$HOME/.config/upskill/config.toml` exists and the
    YAML file is gone.
  - `both_configs_present_warns_and_keeps_both`: `.upskill/config.yaml` and
    `upskill.toml` both exist → both unchanged, stderr contains
    `warning: .upskill/config.yaml is no longer read; move its keys to upskill.toml`,
    and `upskill.toml`'s `clients` applies.
  - `malformed_yaml_config_fails_migration`: `.upskill/config.yaml` =
    `clients: [` → exit 1, stderr names the file, the file is kept.
  - `notice_does_not_migrate` (in `tests/cli_update_notice.rs`):
    `update --notice` with `.upskill/config.yaml` present → empty stderr, the
    YAML file still exists, no `upskill.toml` created.
  - `malformed_upskill_toml_fails_add`: `upskill.toml` = `clients = [` → exit
    code 1, stderr contains `upskill.toml`, no generated files.
- [ ] **Step 6:** Run `bash -lc 'cargo test --test cli_client_filtering'`.
      Expected: `clients_from_upskill_toml_restrict_add` PASSES; the migration
      tests and `malformed_upskill_toml_fails_add` FAIL.
- [ ] **Step 7:** Make `resolve_selection` return `Result` and propagate the
      error at each caller (exit 1 through the existing error printing). Add the
      migration module and call it from `add` and `update`, and the doctor line.
      Update any existing test that writes `.upskill/config.yaml` or a global
      `config.yaml` to the TOML files (`grep -rn "config.yaml" tests src`).
- [ ] **Step 8:** Measure: `bash -lc 'cargo build --release'` on `main` and on
      the branch; record both sizes of `target/release/upskill` and the
      difference.
- [ ] **Step 9:** Write `docs/adr/0048-project-manifest.md` (format of the other
      ADRs: Status, Context, Decision, Consequences, Alternatives considered)
      from the spec sections Intent, Approaches and Design, including the
      measured size and Task 1's result. Add it to `docs/adr/README.md`. Update
      the docs listed under Files. The ADR's Consequences and the commit body
      (which git-std turns into release notes) say: upgrade the whole team
      before committing a migrated `upskill.toml`, because an older upskill
      reads only `.upskill/config.yaml` and, without it, generates for every
      client.
- [ ] **Step 10:** Run `bash -lc 'just fmt && just verify && just sanity'`.
      Expected: all pass, zero warnings.
- [ ] **Step 11: Commit**

```bash
git add -A && git commit -m "feat(config)!: read upskill.toml and config.toml instead of the YAML config files"
```

---

### Task 3: Recommendation model and check

**Files:**

- Modify: `src/manifest.rs` (`Recommend` fields)
- Create: `src/recommend.rs`; Modify: `src/lib.rs`
- Modify: `src/plugin.rs` (deadline-bound presence checks)
- Modify: `AGENTS.md` (module layout: `recommend.rs`)
- Test: unit tests in `src/manifest.rs`, `src/recommend.rs`, `src/plugin.rs`

**Interfaces:**

- Consumes: `Manifest`, `parse_manifest` (Task 2); `lockfile::Lockfile`
  (`bundles: Vec<LockedBundle>` with `name`, `source`);
  `source::parse_install_source`, `source::parse_install_source_label`.
- Produces:
  - `pub struct Recommend { pub bundles: Vec<RecommendedBundle>, pub plugins: Vec<RecommendedPlugin> }`
  - `pub struct RecommendedBundle { pub source: String, pub bundle: String }`
  - `pub struct RecommendedPlugin { pub name: String, pub marketplace: String, pub clients: Option<Vec<PluginClient>> }`
  - `pub enum PluginClient { Claude, Copilot }` (serde lowercase)
  - `pub struct Missing { pub id: String, pub label: String, pub command: String }`
    — `id` is the stable identity used by the notice cache:
    `bundle:<source>#<bundle>` or `plugin:<client>:<name>`; `label` is the text
    for people: `bundle <bundle> from <source>` or
    `plugin <name> for Claude Code` / `for Copilot CLI`.
  - `pub fn missing_bundles(rec: &Recommend, global_lock: Option<&Lockfile>) -> Vec<Missing>`
  - `pub fn plugin_targets(rec: &Recommend, config_clients: &[SelectedClient]) -> Vec<(PluginClient, &RecommendedPlugin)>`
  - `pub fn missing_plugins(targets: &[(PluginClient, &RecommendedPlugin)], present: impl FnMut(PluginClient, &str) -> Option<bool>) -> Vec<Missing>`
    (`present` returns `None` when the CLI is absent, failed or timed out; such
    entries are not reported)
  - `pub fn same_source(manifest_source: &str, lock_label: &str) -> bool`
  - `plugin::check_claude_plugin_installed_until(name: &str, scope: PluginScope, deadline: Instant) -> PluginCheckResult`
    using `fetch::run_until`; and, only if Task 1 says `reliable`,
    `plugin::check_copilot_plugin_installed_until(name: &str, deadline: Instant) -> PluginCheckResult`.

- [ ] **Step 1: Write failing unit tests** in `src/recommend.rs`:
  - `bundle_missing_without_lockfile`: one bundle, `None` lock → one `Missing`,
    `id == "bundle:driftsys/metapowers#delegation-policies"`,
    `label == "bundle delegation-policies from driftsys/metapowers"`,
    `command == "upskill add driftsys/metapowers delegation-policies --global"`.
  - `bundle_satisfied_by_recorded_bundle_any_ref`: lock with bundle
    `delegation-policies` from `github:driftsys/metapowers@v1.2` → empty.
  - `same_source_forms`:
    `same_source("driftsys/metapowers", "github:driftsys/metapowers@v1")`,
    `same_source("https://github.com/Driftsys/metapowers.git", "github:driftsys/metapowers")`,
    `same_source("https://git.example.com/a/b", "https://git.example.com/a/b@main")`
    are true; `same_source("driftsys/metapowers", "github:driftsys/other")` and
    `same_source("driftsys/metapowers:sub", "github:driftsys/metapowers")` are
    false. (Compare parsed sources with `git_ref` cleared; GitHub owner and name
    case-insensitive.)
  - `plugin_targets_default_to_config_clients`: entry without `clients`, config
    `[Claude]` → only Claude; config empty → Claude and Copilot; config
    `[VsCode, OpenCode]` → none.
  - `plugin_targets_use_entry_clients`: `clients = [Claude]`, config `[Copilot]`
    → only Claude.
  - `missing_plugins_commands`: Claude absent →
    `id == "plugin:claude:upskill@metapowers"`,
    `command ==
    "claude plugin marketplace add driftsys/metapowers && claude plugin install upskill@metapowers --scope user"`;
    Copilot absent →
    `"copilot plugin marketplace add driftsys/metapowers && copilot plugin install upskill@metapowers"`;
    `present` returning `None` or `Some(true)` → not reported.
- In `src/manifest.rs`: `parses_recommendations` (the spec's TOML example,
  including the `clients = ["claude"]` entry) and
  `rejects_unknown_plugin_client` (`clients = ["opencode"]` → `Err`).
- In `src/plugin.rs`: `claude_check_until_returns_not_found_past_deadline` using
  a passed deadline → not `is_installed()`.
- [ ] **Step 2:** Run `bash -lc 'cargo test recommend:: manifest:: plugin::'`.
      Expected: FAIL.
- [ ] **Step 3:** Implement the types and functions above. Unit tests use a
      closure for `present`; no process is started in `recommend.rs`.
- [ ] **Step 4:** Run the same command. Expected: PASS.
- [ ] **Step 5:** Run `bash -lc 'just fmt && just verify && just sanity'`.
- [ ] **Step 6: Commit** —
      `feat(recommend): compute missing recommended bundles and plugins`

---

### Task 4: Recommendations in `update --notice`

**Files:**

- Modify: `src/notice.rs` (cache state, decision)
- Modify: `src/main.rs` (`notice_lines`, around lines 1327-1400)
- Modify: `docs/book/commands.md` (`update --notice` section),
  `docs/book/getting-started.md` (first setup: install the `upskill` plugin
  once; then the manifest), `AGENTS.md` (the `update --notice` paragraph)
- Test: unit tests in `src/notice.rs`; create `tests/cli_recommend.rs`

**Interfaces:**

- Consumes: `load_manifest`, `load_config` (Task 2); `missing_bundles`,
  `plugin_targets`, `missing_plugins`, `Missing`, the `*_until` checks (Task 3).
- Produces:
  - `pub struct RecommendState { pub plugins_checked_at: u64, pub missing_plugins: Vec<String>, pub reported: Vec<String> }`
    (`#[serde(default)]`; `missing_plugins` holds `Missing.id` values, sorted)
  - `NoticeCache` gains `pub recommend: BTreeMap<String, RecommendState>` (keyed
    like `scopes`)
  - `pub fn needs_plugin_check(cache: &NoticeCache, root: &Path, now: u64) -> bool`
  - `pub fn record_plugin_check(cache: &mut NoticeCache, root: &Path, missing_ids: Vec<String>, now: u64)`
  - `pub fn decide_recommend(cache: &mut NoticeCache, root: &Path, missing: &[Missing], repeat: bool) -> Vec<String>`
    — returns the lines to print: empty when `missing` is empty (and clears
    `reported`), or when the sorted ids equal `reported` and not `repeat`;
    otherwise sets `reported` and returns one line per entry:
    `upskill: this project recommends <label>. Run "<command>".`
  - `notice::prune` also removes `recommend` entries whose root has no
    `upskill.toml`; `merge_roots` copies this run's `recommend` entry onto the
    reloaded cache for the project root it handled.

- [ ] **Step 1: Write failing unit tests** in `src/notice.rs`:
      `recommend_prints_once`, `recommend_prints_again_when_set_changes`,
      `recommend_repeat_prints_every_time`, `recommend_empty_clears_reported`,
      `plugin_check_due_after_period_or_clock_back` — with the behaviors in the
      Interfaces block.
- [ ] **Step 2:** Run `bash -lc 'cargo test notice::'`. Expected: FAIL.
- [ ] **Step 3:** Implement the notice functions.
- [ ] **Step 4:** Run the same command. Expected: PASS.
- [ ] **Step 5: Write failing integration tests** in `tests/cli_recommend.rs`
      (fake `claude` / `copilot` scripts on `PATH`, as `write_fake_cli` in
      `tests/cli_doctor.rs`; `HOME` and `XDG_CACHE_HOME` in the tempdir):
  - `notice_prints_missing_bundle_command`: repo with `upskill.toml`
    recommending a bundle, no lockfile anywhere → stdout contains
    `Run "upskill add driftsys/metapowers delegation-policies --global"`, exit
    0, empty stderr. A second run prints nothing.
  - `notice_quiet_for_installed_bundle`: global lockfile records that bundle →
    no recommendation line.
  - `notice_prints_missing_claude_plugin`: fake `claude plugin list` prints no
    match → the Claude command line; fake prints `upskill@metapowers` → nothing.
  - `notice_skips_plugin_cli_not_on_path`: no `claude` on `PATH` → no Claude
    line.
  - `notice_plugin_check_cached_for_a_day`: second run with a fake `claude` that
    now lists the plugin still uses the cached result (no output change, fake
    not called — the fake writes a marker file when called).
  - `notice_repeat_prints_every_run`: `--repeat` → printed on both runs.
  - `notice_silent_on_malformed_manifest`: `upskill.toml` = `clients = [` → no
    recommendation line, exit 0, empty stderr.
  - `notice_kills_hanging_plugin_cli` (Review Focus 2): fake `claude` sleeps 30
    s → exit 0 in under 10 s, no Claude line.
  - `notice_without_home_lockfile_reports_all_bundles` (Review Focus 1): two
    bundles recommended, no `$HOME/.upskill-lock.json` → two lines.
  - `notice_ignores_manifest_in_home` (Review Focus 5): run with cwd = `$HOME`
    and `$HOME/upskill.toml` → no recommendation line.
  - `notice_ignores_subdirectory` : cwd = `repo/sub` → no recommendation line
    (no walk-up; spec call 8).
- [ ] **Step 6:** Run `bash -lc 'cargo test --test cli_recommend'`. Expected:
      FAIL.
- [ ] **Step 7:** Wire `notice_lines`: after the scope lines and before the
      release line, when the project root differs from the global root and holds
      `upskill.toml`: load manifest and config (any error → skip
      recommendations); compute bundle misses from the global lockfile; if
      `needs_plugin_check`, run the `*_until` checks with the existing deadline
      (create one if no scope was due) and `record_plugin_check`; build plugin
      `Missing` values from the cached ids; print `decide_recommend` lines
      unless `--quiet`. The project root counts without a lockfile.
- [ ] **Step 8:** Run the integration tests and
      `bash -lc 'cargo test --test cli_update_notice'`. Expected: PASS, existing
      notice tests unchanged.
- [ ] **Step 9:** Update the docs listed under Files.
- [ ] **Step 10:** Run `bash -lc 'just fmt && just verify && just sanity'`.
- [ ] **Step 11: Commit** —
      `feat(notice): print the commands of missing recommended bundles and plugins`

---

### Task 5: Recommendations and unknown keys in `upskill doctor`

**Files:**

- Modify: `src/manifest.rs` (unknown-key listing), `src/config.rs` (same for
  `config.toml`)
- Modify: `src/main.rs` (`run_doctor` near line 2106, `print_doctor_scopes`,
  `print_doctor_json`)
- Modify: `docs/book/commands.md` (`doctor` section)
- Test: unit tests in `src/manifest.rs`; `tests/cli_recommend.rs`

**Interfaces:**

- Consumes: Tasks 2-3; `plugin::check_claude_plugin_installed` (live, no
  deadline) and the Copilot check if Task 1 is `reliable`.
- Produces:
  - `pub fn manifest_unknown_keys(text: &str) -> Vec<String>` — dotted paths,
    e.g. `future`, `recommend.bundles[0].ref`; empty on a syntax error.
  - `pub fn config_unknown_keys(text: &str) -> Vec<String>` in `config.rs`.
  - Doctor JSON gains, at the top level next to the scope reports,
    `"manifest": { "unknown_keys": [...], "missing_recommendations": [{ "id": ..., "command": ... }] }`
    (omitted when there is no `upskill.toml`).

- [ ] **Step 1: Write failing tests**
  - `manifest::tests::lists_unknown_keys`: `future = 1` plus a bundle entry with
    `ref = "v1"` → `["future", "recommend.bundles[0].ref"]`.
  - `cli_recommend::doctor_lists_missing_recommendations_exit_unchanged`: clean
    project install plus a recommended bundle not installed → stdout names the
    bundle and its command; exit code 0.
  - `cli_recommend::doctor_names_unknown_keys`: `upskill.toml` with `future = 1`
    and global `config.toml` with `other = 2` → stdout names both keys with
    their files; exit 0.
  - `cli_recommend::doctor_fails_on_malformed_manifest`: `clients = [` → exit 1,
    stderr names `upskill.toml`.
  - `cli_recommend::doctor_json_has_manifest_section`: `--json` → the `manifest`
    object as above.
- [ ] **Step 2:** Run
      `bash -lc 'cargo test manifest:: && cargo test --test cli_recommend doctor_'`.
      Expected: FAIL.
- [ ] **Step 3:** Implement: walk the parsed `toml::Table` against the known
      keys of each level; in `run_doctor`, read the manifest of the project root
      (when reported), print an informational section, and exit 1 only on a
      parse error. Missing recommendations never change the exit code.
- [ ] **Step 4:** Run the same command. Expected: PASS.
- [ ] **Step 5:** Update `docs/book/commands.md`.
- [ ] **Step 6:** Run `bash -lc 'just fmt && just verify && just sanity'`.
- [ ] **Step 7: Commit** —
      `feat(doctor): report missing recommendations and unknown manifest keys`

---

### After the last task

- Debt issue #727: remove the YAML config migration (`migrate_yaml_configs`, its
  callers, its tests, the doctor line) in a later release, once users have
  moved.

- Whole-branch review (`/review` passes 1 and 2).
- `sdd-gardening` before the PR: the spec and this plan leave `docs/wip/`.
- PR to `main` with code, tests and docs; `just fmt` then `just verify` first.
