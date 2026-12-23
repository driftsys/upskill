# Plugin Rule Hooks Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use
> superpowers:subagent-driven-development (recommended) or
> superpowers:executing-plans to implement this plan task-by-task. Steps use
> checkbox (`- [ ]`) syntax for tracking.

**Goal:** `upskill pack` delivers the always-on rules of a bundle closure
through hooks of the Claude Code and Copilot CLI plugins, and no longer writes
the `init` skill.

**Architecture:** The bundle plan gives `pack` each rule as rendered text with
its resources. A new module `src/pack/rules.rs` turns each always-on rule into
two static JSON files (one for each event) and one hook command for each event.
Every hook command runs one embedded POSIX `sh` script, `hooks/rule.sh`, which
decides whether to print the file.

**Tech Stack:** Rust 2024 (MSRV 1.85), `serde_json`, `sha2`, POSIX `sh`. No new
dependency.

**Spec:** `docs/adr/0050-plugin-rules-through-hooks.md` (AD-0050). Story:
[#765](https://github.com/driftsys/upskill/issues/765).

## Global Constraints

- Scope: the Claude Code and Copilot CLI outputs of `pack`. The Codex output and
  the reader of AD-0049 (AD-0050 Decisions 4 for Codex, and 13) do not exist yet
  and are not part of this plan.
- Only `main.rs` writes to stdout and stderr. Library modules return data.
- Zero warnings: compiler, clippy (also on test code: run `just sanity`).
- No new dependency. No back-compat code: delete removed shapes outright.
- Code comments, test names, messages and docs use plain, literal English.
- The script must run under `dash` and under `bash` in POSIX mode. It uses no
  Python and no `upskill` binary.
- Shell tools need a login shell: run `bash -lc 'just ...'` and
  `bash -lc 'cargo ...'`.
- Integration tests build the binary with `common::upskill_cmd(&home)`.
- Commits use Conventional Commits and end with
  `Co-Authored-By: Claude Fable 5.2 <noreply@anthropic.com>`.
- Size limit of one rule output: 10,000 bytes. Marker window: 10 seconds.
  Session-start matcher for Claude Code: `startup|clear|compact`.

## Decisions that AD-0050 leaves to the implementation

- Script path in each client output: `hooks/rule.sh`, mode `0o755`.
- Text files: `rules/<name>.session-start.json` and
  `rules/<name>.subagent-start.json`. Resources: `rules/<name>/<rel>`.
- Hook command, Claude Code:
  `sh "${CLAUDE_PLUGIN_ROOT}/hooks/rule.sh" claude <event> <name> <hash>`.
  Copilot CLI:
  `sh "${COPILOT_PLUGIN_ROOT}/hooks/rule.sh" copilot <event> <name>
  <hash>`,
  with no `powershell` value. `<event>` is `session-start` or `subagent-start`.
  `<hash>` is the first 16 hexadecimal characters of the SHA-256 of the rule
  text.
- The text of a rule is the body of the rule file that `add` would write for the
  client, without frontmatter, trimmed. A rule with an empty text is not
  rendered.
- A rule has a path scope when its rendered frontmatter holds the key `paths`
  (Claude Code) or an `applyTo` value other than `**` (Copilot CLI).
- A rendered rule name must match `[A-Za-z0-9_-]+` and must not start with `-`,
  because the name is a shell argument and a file name. Another name is an error
  of `pack` that names the rule.
- A rule with resources ends with the sentence
  `The resource files of this rule are in the directory @UPSKILL_RULE_DIR@.`
  after one empty line. The script replaces the token with the absolute path. A
  rule text that already holds the token is an error of `pack`.
- Size check: each client output measures its own largest text file of the rule,
  plus 256 bytes when the rule has resources (room for the path). Above 10,000
  is an error. AD-0050 names Claude Code only; the same limit is applied to both
  outputs so that one bundle gives one result.
- The script reads `session_id` or `sessionId`, `agent_id` or `agentId`,
  `source` and `cwd` from the hook input, because the field names of Copilot CLI
  are not verified.
- The skill `<bundle>-plugins` is written only when the output holds another
  file besides the manifest, so that "nothing to pack" (AD-0046 Decision 13)
  keeps its meaning.
- The directory `plugins/` and `tests/plugins_notice_hook.rs` are removed: after
  this change no code embeds those files, and the plugin `upskill@metapowers`
  gets its notice from the script of `skills/upskill-setup`.
- The stderr line for rules with a path scope is not silenced by `--quiet`, as
  the existing `pack` warning.

## Review Focus

1. A rule name with a space, a quote or `$`: `pack` must fail with the rule
   name, not write a broken hook command. (Task 3)
2. A plugin installed in a directory whose path holds a space, a quote or a
   backslash, with a rule that has resources: the script output must stay valid
   JSON. (Task 2)
3. A temporary directory that the user cannot write, or a marker directory that
   is a symbolic link: the script must print the rule. (Task 2)
4. A bundle whose only rules have a path scope and that has no other content:
   `pack` must report "nothing to pack", not write an empty plugin. (Task 3)
5. A bundle that declares third-party plugins and has no other content: still
   "nothing to pack", with no `<bundle>-plugins` skill. (Task 4)

---

### Task 1: The bundle plan gives each rule with its text and resources

**Files:**

- Modify: `src/pipeline/bundle_plan.rs` (struct `BundleOutput`, the loop over
  `planned`)
- Modify: `src/pipeline/mod.rs` (re-export `BundleRule`)
- Modify: `src/pack.rs` (the two uses of `output.rules`)

**Interfaces:**

- Produces:

  ```rust
  /// One rule that generates output for the client.
  pub struct BundleRule {
      pub name: String,
      /// The rule file that `add` writes for the client, with frontmatter.
      pub rendered: String,
      /// Files beside the rule, relative to its resource directory.
      pub resources: Vec<CommandResource>,
  }
  // in BundleOutput, replacing `pub rules: Vec<String>`:
  /// Rules that generate output for the client, sorted by name.
  pub rules: Vec<BundleRule>,
  ```

- [ ] **Step 1: Write the failing test** in the `tests` module of
      `src/pipeline/bundle_plan.rs`: build a temporary registry with one bundle
      `b` that lists rule `r`; `r/RULE.md` has body `Use tabs.` and the
      directory holds `check.sh`. Assert for `Client::Claude`: one rule,
      `name
      == "r"`, `rendered` ends with `Use tabs.\n` and starts with
      `---`, `resources` has one entry with `rel == Path::new("check.sh")`.
      Name: `plan_gives_a_rule_with_its_rendered_text_and_resources`.
- [ ] **Step 2: Run** `bash -lc 'cargo test plan_gives_a_rule'`. Expected: it
      does not compile.
- [ ] **Step 3: Implement.** In the loop, a planned file of a rule item for the
      client is the rule file when its path equals
      `crate::legacy::layout::output_path(ItemKind::Rule, <legacy client>, name)`
      and a resource when it is below `resource_base_path(...)`; strip that base
      for `rel`. Look at how the module already converts `Client` to the legacy
      client. Keep `pack.rs` compiling: `!output.rules.is_empty()` is unchanged.
- [ ] **Step 4: Run** `bash -lc 'cargo test bundle_plan'` and
      `bash -lc 'cargo test --test cli_pack'`. Expected: pass.
- [ ] **Step 5: Commit**
      `refactor(pack): give each rule of a bundle plan with
      its text and resources`.

### Task 2: The rule script

**Files:**

- Create: `src/pack/rule.sh`
- Create: `tests/pack_rule_script.rs` (starts with `#![cfg(unix)]`)

**Interfaces:**

- Produces: `src/pack/rule.sh`, which Task 3 embeds with `include_str!`. Usage:
  `rule.sh <claude|copilot> <session-start|subagent-start> <rule> <hash>`, hook
  input on stdin. The script is at `<plugin>/hooks/rule.sh` and reads
  `<plugin>/rules/<rule>.<event>.json`.

- [ ] **Step 1: Write the failing tests.** A helper builds a plugin directory in
      a tempdir (`hooks/rule.sh` copied from `src/pack/rule.sh`, a text file
      given by the test) and runs `sh hooks/rule.sh <args>` with `HOME` and
      `TMPDIR` set to tempdirs, `CLAUDE_PROJECT_DIR` and `COPILOT_PROJECT_DIR`
      removed, and the given stdin. Every test asserts exit code 0. "Prints"
      means stdout equals the bytes of the text file. Tests:
  - `prints_the_file_two_times_without_a_session_identifier`
  - `prints_one_time_for_one_session_event` (stdin
    `{"session_id":"s1","source":"startup"}`; second run prints nothing)
  - `prints_again_for_another_source_agent_rule_or_hash` (four second runs, each
    with one value changed)
  - `prints_again_when_the_marker_is_older_than_10_seconds` (after the first
    run, overwrite the one file in `$TMPDIR/upskill-rules-<uid>` with the
    current time minus 11; the run prints and the file holds a newer time)
  - `reads_the_camel_case_identifiers` (`{"sessionId":"s1"}` two times)
  - `subagent_start_without_an_agent_identifier_prints_two_times`
  - `claude_prints_nothing_when_the_project_holds_the_rule` (file
    `.claude/rules/r.md` below `CLAUDE_PROJECT_DIR`; both events)
  - `claude_uses_the_cwd_of_the_input_without_the_variable`
  - `claude_prints_nothing_when_the_home_directory_holds_the_rule`
  - `copilot_prints_nothing_at_session_start_when_the_project_or_home_holds_the_rule`
    (`.github/instructions/r.instructions.md` below `COPILOT_PROJECT_DIR`;
    `.copilot/instructions/r.instructions.md` below `HOME`)
  - `copilot_prints_at_subagent_start_when_the_project_holds_the_rule`
  - `replaces_the_token_with_the_escaped_absolute_path` (the plugin directory
    name is `a "b\c d`; the text file is
    `{"additionalContext":"T @UPSKILL_RULE_DIR@."}`; parse stdout with
    `serde_json` and assert the value equals `T <root>/rules/r.`)
  - `prints_when_the_marker_directory_is_a_symbolic_link` (two runs print; the
    link target stays empty)
  - `prints_when_the_temporary_directory_is_not_writable` (mode `0o555`; two
    runs print)
  - `creates_the_marker_directory_with_mode_700`
  - `prints_nothing_and_exits_0_when_the_text_file_is_missing`
- [ ] **Step 2: Run** `bash -lc 'cargo test --test pack_rule_script'`. Expected:
      fail, the script does not exist.
- [ ] **Step 3: Write `src/pack/rule.sh`** with this content:

  ```sh
  #!/bin/sh
  # Print the hook output of one rule of this plugin. Written by `upskill pack`.
  # Usage: rule.sh <claude|copilot> <session-start|subagent-start> <rule> <hash>
  # The script prints the text in every case that it does not handle.

  client=$1 event=$2 name=$3 hash=$4
  root=$(CDPATH= cd -- "$(dirname -- "$0")/.." 2>/dev/null && pwd) || exit 0
  file=$root/rules/$name.$event.json
  [ -f "$file" ] || exit 0

  emit() {
    text=$(cat "$file")
    case $text in
      *@UPSKILL_RULE_DIR@*)
        path=$(printf '%s' "$root/rules/$name" | LC_ALL=C tr -d '\001-\037' |
          sed 's/[\\"]/\\&/g')
        printf '%s%s%s\n' "${text%%@UPSKILL_RULE_DIR@*}" "$path" \
          "${text#*@UPSKILL_RULE_DIR@}"
        ;;
      *) printf '%s\n' "$text" ;;
    esac
    exit 0
  }

  input=$(cat 2>/dev/null)
  field() {
    printf '%s' "$input" | tr '\n' ' ' |
      sed -n 's/.*"'"$1"'"[[:space:]]*:[[:space:]]*"\([^"]*\)".*/\1/p'
  }
  session=$(field session_id)
  [ -n "$session" ] || session=$(field sessionId)
  agent=$(field agent_id)
  [ -n "$agent" ] || agent=$(field agentId)
  source=$(field source)
  cwd=$(field cwd)

  # The client loads the rule from a file that `upskill add` wrote.
  case $client in
    claude)
      project=${CLAUDE_PROJECT_DIR:-${cwd:-.}}
      [ -f "$project/.claude/rules/$name.md" ] && exit 0
      [ -n "$HOME" ] && [ -f "$HOME/.claude/rules/$name.md" ] && exit 0
      ;;
    copilot)
      if [ "$event" = session-start ]; then
        project=${COPILOT_PROJECT_DIR:-${cwd:-.}}
        [ -f "$project/.github/instructions/$name.instructions.md" ] && exit 0
        [ -n "$HOME" ] &&
          [ -f "$HOME/.copilot/instructions/$name.instructions.md" ] && exit 0
      fi
      ;;
  esac

  # One delivery for each session event, also when two plugins hold the rule.
  [ -n "$session" ] || emit
  [ "$event" != subagent-start ] || [ -n "$agent" ] || emit
  now=$(date +%s 2>/dev/null)
  case $now in '' | *[!0-9]*) emit ;; esac
  uid=$(id -u 2>/dev/null) || emit
  markers=${TMPDIR:-/tmp}/upskill-rules-$uid
  mkdir -m 700 "$markers" 2>/dev/null
  { [ -d "$markers" ] && [ ! -L "$markers" ] && [ -O "$markers" ]; } || emit
  key=$(printf '%s' "$session-$event-$source-$agent-$name-$hash" |
    LC_ALL=C tr -c 'A-Za-z0-9._-' '_')
  marker=$markers/$key
  if (set -C && printf '%s\n' "$now" >"$marker") 2>/dev/null; then
    emit
  fi
  before=$(cat "$marker" 2>/dev/null)
  case $before in '' | *[!0-9]*) before=0 ;; esac
  [ $((now - before)) -le 10 ] && exit 0
  printf '%s\n' "$now" >"$marker" 2>/dev/null
  emit
  ```

  Change the script only where a test fails, and report each change.
- [ ] **Step 4: Run** `bash -lc 'cargo test --test pack_rule_script'`. Expected:
      pass. Also run the test binary's script cases with `dash` if `dash` is
      installed (`command -v dash`); report if it is not.
- [ ] **Step 5: Commit**
      `feat(pack): add the script that prints a rule from a
      plugin hook`.

### Task 3: `pack` renders always-on rules as hooks

**Files:**

- Create: `src/pack/rules.rs`
- Modify: `src/pack.rs` (`mod rules;`, `PluginDir`, `build`)
- Modify: `src/pack/hooks.rs` (`hook_files` takes the rules)
- Modify: `src/main.rs` (`run_pack`: the stderr line)
- Modify: `tests/fixtures/pack/expected/**` (new files and hook entries)
- Test: `tests/cli_pack.rs`, unit tests in `src/pack/rules.rs`

**Interfaces:**

- Consumes: `BundleRule` (Task 1), `src/pack/rule.sh` (Task 2).
- Produces:

  ```rust
  // src/pack/rules.rs
  pub(super) struct PackRule {
      pub name: String,
      /// Text with the resource sentence when the rule has resources.
      pub text: String,
      /// First 16 hexadecimal characters of the SHA-256 of `text`.
      pub hash: String,
      pub resources: Vec<CommandResource>,
  }
  pub(super) struct PackRules {
      pub rendered: Vec<PackRule>,
      /// Names of the rules with a path scope, sorted.
      pub scoped: Vec<String>,
  }
  pub(super) fn read_pack_rules(rules: &[BundleRule], client: PackClient) -> Result<PackRules>;
  /// `hooks/rule.sh`, the two text files of each rule, and the resources.
  pub(super) fn rule_files(rules: &[PackRule], client: PackClient) -> Result<Vec<PackFile>>;
  // src/pack/hooks.rs
  pub(super) fn hook_files(hooks: &[PackHook], rules: &[PackRule], notice: bool, client: PackClient) -> Result<Vec<PackFile>>;
  // src/pack.rs, new field of PluginDir
  /// Rules with a path scope, which the plugin does not hold.
  pub scoped_rules: Vec<String>,
  ```

- [ ] **Step 1: Write the failing integration tests** in `tests/cli_pack.rs`,
      using the existing helpers (`Fixture`, `hook_json`, `write_bundle`):
  - `pack_writes_one_rule_command_for_each_event_and_rule`: pack `demo` (rules
    `naming` and `style`) for both clients. Claude `hooks/hooks.json`:
    `SessionStart` holds a group with matcher `startup|clear|compact` whose
    `hooks` are two commands, in name order,
    `sh "${CLAUDE_PLUGIN_ROOT}/hooks/rule.sh" claude session-start naming <hash>`
    and the same for `style`; `SubagentStart` holds a group without matcher with
    the two `subagent-start` commands. Copilot `hooks.json`: `sessionStart` and
    `subagentStart` each hold two entries with `bash` equal to
    `sh "${COPILOT_PLUGIN_ROOT}/hooks/rule.sh" copilot <event> <name> <hash>`
    and no `powershell` key. `<hash>` is 16 lowercase hexadecimal characters.
  - `pack_writes_the_text_of_a_rule_in_the_form_of_each_client`:
    `rules/style.session-start.json` for Claude parses to
    `{"hookSpecificOutput":{"hookEventName":"SessionStart","additionalContext":<body of style, trimmed>}}`,
    the subagent file has `SubagentStart`, and both Copilot files parse to
    `{"additionalContext":<body>}`. The text holds no frontmatter.
  - `pack_writes_the_rule_script_as_an_executable_file`: `hooks/rule.sh` equals
    `src/pack/rule.sh` and has mode `0o755` (mode check under `cfg(unix)`).
  - `pack_copies_the_resources_of_a_rule_and_names_their_directory`: add
    `check.sh` beside a rule; the output holds `rules/<name>/check.sh` and the
    text ends with
    `\n\nThe resource files of this rule are in the directory @UPSKILL_RULE_DIR@.`
  - `pack_writes_nothing_for_a_rule_with_a_path_scope_and_names_it_on_stderr`: a
    bundle with one skill, an always-on rule `a` and a rule `b` with
    `scope: {paths: ["src/**"]}`. No file `rules/b.*`, no command that names
    `b`, and stderr holds, for each client,
    `` warning: bundle `<bundle>` for Claude Code: 1 rule with a path scope is not in the plugin (b); install it with `upskill add` ``
    (plural form:
    `2 rules with a path scope are not in the plugin (b, c);
    install them with`upskill
    add``).
  - `pack_of_a_bundle_with_only_scoped_rules_has_nothing_to_pack`: exit code 2
    and the existing "nothing to pack" message.
  - `pack_refuses_a_rule_above_the_size_limit`: a rule body of 10,001 `x`
    characters; failure, stderr holds ``rule `<name>` gives a hook output of``
    and `the limit is 10000 bytes`, and no output directory is written.
  - `pack_accepts_a_rule_of_9000_bytes`.
  - `pack_refuses_a_rule_name_that_is_not_safe_in_a_command`: a rule with
    frontmatter `name: "a b"`; stderr holds `` rule `a b` `` and
    `letters, digits, - and _`.
  - `pack_refuses_a_rule_text_that_holds_the_directory_token`.
- [ ] **Step 2: Run** `bash -lc 'cargo test --test cli_pack pack_'`. Expected:
      the new tests fail.
- [ ] **Step 3: Implement `src/pack/rules.rs`.** Parse `rendered` with
      `crate::parse::frontmatter::parse::<serde_yaml_ng::Value>`. Serialize the
      text files with the same structs and helpers that `hooks.rs` uses for a
      context file (`ClaudeContext`, `CopilotContext`, `json_bytes`,
      `ascii_escape`; make them `pub(super)`). Unit tests in the module:
      `a_rule_is_scoped_by_paths_for_claude_and_by_apply_to_for_copilot`,
      `the_hash_changes_with_the_text`,
      `the_size_check_adds_256_bytes_for_a_rule_with_resources` (a rule that
      passes without a resource and fails with one).
- [ ] **Step 4: Implement the hook entries.** In `hook_files`, before the
      context groups of hook items and after the notice entry, add for
      `SessionStart` and `SubagentStart`: Claude Code, one `ClaudeGroup` whose
      `hooks` holds one command for each rule; Copilot CLI, one `CopilotCommand`
      for each rule with `powershell: None`. No entry when `rules` is empty.
- [ ] **Step 5: Wire `build` and `run_pack`.** `build` calls `read_pack_rules`,
      extends the files with `rule_files`, passes the rendered rules to
      `hook_files`, and fills `scoped_rules`. `run_pack` prints the warning line
      for each built directory with scoped rules, before the "nothing to pack"
      check, with `style::warn("warning:")`.
- [ ] **Step 6: Update the golden trees** under `tests/fixtures/pack/expected/`
      by copying real `pack` output, then read the diff of each changed file and
      confirm that it holds only the rule files, the script and the new hook
      entries.
- [ ] **Step 7: Run** `bash -lc 'just check'` and `bash -lc 'just sanity'`.
      Expected: pass.
- [ ] **Step 8: Commit**
      `feat(pack): render the always-on rules of a bundle as
      plugin hooks`.

### Task 4: Remove `init`, `--source` and the embedded notice hook; add the plugins skill

**Files:**

- Modify: `src/pack.rs` (delete `init_command`, `init_body`, `validate_source`,
  the `init` check of `check_command_names`, the `source` parameter of `build`;
  add the plugins skill)
- Modify: `src/pack/hooks.rs` (delete the `notice` parameter and both
  `include_str!` of `plugins/`)
- Modify: `src/cli.rs` (`PackArgs.source`), `src/main.rs` (`run_pack`)
- Delete: `plugins/`, `tests/plugins_notice_hook.rs`
- Modify: `tests/cli_pack.rs`, `tests/cli_plugin_smoke_fixture.rs`,
  `tests/fixtures/pack/expected/**`, the unit tests of `src/pack.rs` and
  `src/pack/hooks.rs`

**Interfaces:**

- Consumes: Task 3.
- Produces:
  `pub fn build(registry_root: &Path, bundle: &str, client: PackClient) -> Result<PluginDir>`
  and `hook_files(hooks: &[PackHook], rules: &[PackRule], client: PackClient)`.

- [ ] **Step 1: Write the failing tests** in `tests/cli_pack.rs`:
  - `pack_writes_no_init_skill_for_a_bundle_with_rules`
  - `pack_refuses_the_source_option` (exit code 2, clap names `--source`)
  - `pack_hook_file_of_a_bundle_with_rules_holds_no_notice_command` (no command
    of either client holds `update --notice`)
  - `pack_accepts_a_command_and_a_skill_named_init_in_a_closure_with_rules`
  - `pack_writes_the_plugins_skill_with_the_list_of_third_party_plugins`:
    `skills/demo-plugins/SKILL.md` exists for each client that has a descriptor,
    is user-only in the same way as a rendered command, has the description
    `List the third-party plugins that the demo bundle needs`, and its body is
    ``The plugin `demo` does not install the following plugins. Give this list to the user:``
    then one empty line and one line for each plugin, in name order:
    ``- plugin `<name>`: <<url>>`` or `` - plugin `<name>` `` without a URL. Use
    the descriptor cases that the removed test
    `pack_init_lists_plugins_and_no_mcp_server_for_both_clients` covered.
  - `pack_writes_no_plugins_skill_without_a_third_party_plugin_for_the_client`
  - `pack_of_a_bundle_that_only_declares_plugins_still_has_nothing_to_pack`
  - `pack_refuses_a_skill_or_command_named_like_the_plugins_skill` (stderr holds
    `skills/<bundle>-plugins/SKILL.md`)
- [ ] **Step 2: Run** `bash -lc 'cargo test --test cli_pack'`. Expected: the new
      tests fail.
- [ ] **Step 3: Implement the removals.** Remove `--source` from every test
      helper and test. Delete the tests whose only subject is removed (`init`
      rendering, the `init` name refusal, the source validation, the notice
      plugin equality, `notice_hook_files_round_trip_byte_for_byte`). Adjust the
      tests that counted or indexed hook entries after the notice entry. Keep
      `validate_bundle_name`.
- [ ] **Step 4: Implement the plugins skill.** Reuse the descriptor walk of
      `init_body` for the list. Build the skill with `command_files` and a
      `Command` named `<bundle>-plugins`. Add it only when `files` holds a file
      other than the manifest. Extend `check_command_names` with the name clash.
- [ ] **Step 5: Update the golden trees** by copying real output, and read the
      diff: `skills/init/` is gone, the notice entry is gone, and
      `skills/demo-plugins/` is new where the fixture declares plugins. Update
      the file count in `pack_without_a_client_flag_writes_both_directories`.
- [ ] **Step 6: Search for leftovers:**
      `grep -rn 'validate_source\|init_body\|plugins/upskill-\|update --notice' src tests`
      must show no reference to removed code (the notice code of `src/notice.rs`
      and its tests stay).
- [ ] **Step 7: Run** `bash -lc 'just check'` and `bash -lc 'just sanity'`.
      Expected: pass.
- [ ] **Step 8: Commit**
      `feat(pack)!: remove the init skill, the source option
      and the embedded notice hook`.

### Task 5: Documents

**Files:**

- Modify: `docs/specification/specification.md` (the `pack` section: lines near
  1327, 1357, 1370, 1389, 1601, 1612-1627)
- Modify: `docs/book/commands.md` (near 1818-1885, 2096-2122),
  `docs/book/recipes.md` (249-302), `docs/topics/0001-content-format.md`
  (1011-1012)
- Modify: `skills/upskill-managing-content/SKILL.md` (428-459)
- Modify: `AGENTS.md` (the `plugins/` paragraph, the `pack` command of
  metapowers, the module layout lines of `pack.rs` and `pack/`, the test list)
- Modify: `CONTRIBUTING.md` (85-95), `docs/roadmap.md` (the AD-0050 paragraph of
  stage 2), `docs/adr/0050-plugin-rules-through-hooks.md` (one status sentence),
  `docs/adr/README.md` if the status text changes

- [ ] **Step 1: Rewrite each listed passage** to describe the behaviour of Tasks
      3 and 4: the rule hooks, the script and its two silent cases, the files
      `hooks/rule.sh` and `rules/`, the size limit, the name rule, the line for
      rules with a path scope, the skill `<bundle>-plugins`, no `init`, no
      `--source`, no embedded notice. State that plugin rules are experimental
      until the smoke test of AD-0050 Decision 15, that the rule hooks have no
      PowerShell entry, and that the Codex output is not written. Do not change
      `docs/book/support-levels.md` line 203 or the stage 2 history of the
      roadmap: they record past events.
- [ ] **Step 2: Roadmap and record.** In the roadmap paragraph about ADR-0050,
      say which changes are implemented by #765 and which wait (Codex, smoke
      test). In AD-0050, replace "When it is accepted, no change that it decides
      is implemented." with a sentence that names #765 and what waits. In the
      status lines of AD-0044, AD-0046 and AD-0047, the words "the decisions
      below describe the released behaviour" must stay true: say "the behaviour
      before #765" where they refer to `init`, `--source` or the notice hook.
- [ ] **Step 3: Check every statement against the code.** For each sentence
      added or changed, find the line of `src/` or the test that proves it.
      Search all Markdown outside `docs/adr`, `docs/archive`, `docs/technotes`
      and `docs/wip` for `init`, `--source` and `notice` and confirm that no
      remaining sentence is false.
- [ ] **Step 4: Run** `bash -lc 'just fmt'` then `bash -lc 'just verify'`.
      Expected: pass.
- [ ] **Step 5: Commit** `docs: describe the rules of a plugin through hooks`.
