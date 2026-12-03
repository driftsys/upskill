# Rule sync tools

These tools generate the rule files of many clients from one source. Three were
read. See the [evidence snapshot](README.md#evidence-snapshot) for the method
and its limits.

| Tool             | Repository                                 | Version read         | Stars       | Clients with rules |
| ---------------- | ------------------------------------------ | -------------------- | ----------- | ------------------ |
| Rulesync         | <https://github.com/dyoshikawa/rulesync>   | v43.19.0, 2026-12-02 | about 1,700 | about 65           |
| Ruler            | <https://github.com/intellectronica/ruler> | v0.3.46, 2026-10-22  | about 3,000 | about 34           |
| agent-rules-sync | PyPI `agent-rules-sync`                    | v1.5.3, 2026-05-25   | 7           | 5                  |

All three are MIT licensed. Rulesync and Ruler are TypeScript. agent-rules-sync
is Python.

## Rulesync

### Source format

Rules are Markdown files in `.rulesync/rules/`. The frontmatter has:

- `root`: true for the root rule of a client.
- `localRoot`: a personal root file such as `CLAUDE.local.md`.
- `targets`: the clients that get the rule.
- `description` and `globs`: `globs` is the one canonical field for activation.
  A rule without `globs` is always active.
- Blocks per client that override the canonical value: `claudecode.paths`,
  `cursor.alwaysApply`, `copilot.excludeAgent`, `antigravity.trigger`,
  `kiro.inclusion` and others.
- `agentsmd.subprojectPath`: places a rule in a nested `AGENTS.md`.

### Mapping

| Client      | Root rule                         | Other rules                                                                     |
| ----------- | --------------------------------- | ------------------------------------------------------------------------------- |
| Claude Code | `CLAUDE.md`                       | `.claude/rules/*.md` with `paths`                                               |
| Copilot     | `.github/copilot-instructions.md` | `.github/instructions/*.instructions.md` with `applyTo`                         |
| Cursor      | `.cursor/rules/*.mdc`             | the same, with `alwaysApply` and `globs` kept apart                             |
| Codex       | `AGENTS.md`                       | folded into `AGENTS.md`, or a nested `AGENTS.md` with `subprojectPath`          |
| opencode    | `AGENTS.md`                       | `.opencode/memories/*.md`, each registered in `instructions` of `opencode.json` |

Generation warns when the Codex file comes near the 32 KiB limit of
`project_doc_max_bytes`. An option, `includeRoot: false`, skips `CLAUDE.md` so
that Claude Code reads `AGENTS.md`.

### Shared files

- The default overwrites the whole generated file.
- Several root rules for one client are joined in the order of discovery.
- An option, `preserveUnmanagedRuleContent`, puts the generated text between two
  markers. Text outside the markers is kept. Import reads only the text between
  the markers.
- When several clients write one `AGENTS.md`, the last client listed owns the
  file.
- JSON files such as `opencode.json` are merged without loss of other keys.

### Scope

- `--global` writes under the home directory, for example `~/.claude/CLAUDE.md`.
- Cursor has no global rules. The feature is skipped with a warning.
- A monorepo uses nested `AGENTS.md` files.

### Distribution

- `sources` in `rulesync.jsonc` names GitHub, git or npm sources, with a ref.
- Fetched rules go to `.rulesync/rules/.curated/`. A local rule wins over a
  fetched rule with the same name. The first source declared wins between
  sources.
- `rulesync.lock` records the commit. `install --frozen` exists.
- Only flat Markdown files directly under the rules path are fetched.

### Life cycle

- `import --targets <tool>` reads existing client files into `.rulesync/`.
- `convert --from X --to Y` converts without a source tree.
- `generate --delete` removes stale outputs. `--retire-targets` removes the
  outputs of a client that was dropped.
- `--check` exits 1 when the outputs differ from a fresh generation.
- `rulesync gitignore` writes ignore entries.

## Ruler

- Rules are plain Markdown files under `.ruler/`. There is no frontmatter and no
  activation control. Every rule is always active.
- All files are joined into one body. Each client gets that body in one file:
  `CLAUDE.md` for Claude Code, `AGENTS.md` for Copilot, Codex, Cursor, opencode
  and Gemini CLI.
- The root `AGENTS.md` of the repository is both an input and an output. The
  code skips a file that has the Ruler header. This is a heuristic, so
  hand-written text in the root `AGENTS.md` is at risk.
- An existing output is overwritten after a `.bak` copy. `ruler revert` restores
  the copies.
- Generated files are ignored by git by default.
- There is no remote source, no lockfile, no import command and no check mode.

## agent-rules-sync

- A personal tool for one machine. The master file is
  `~/.config/agent-rules-sync/RULES.md`, a list of bullets with a shared section
  and a section per agent.
- It writes the global files of each agent, for example `~/.claude/CLAUDE.md`
  and `~/.codex/AGENTS.md`.
- Sync runs in both directions. The merge is the union of the bullets of all
  files. A deletion is found by comparison with the stored state of the previous
  run, and is then applied to all files.
- A background process watches the files and syncs within about 3 seconds.
- Only bullet lines are parsed, so other text is not kept.

## Strengths and weaknesses

| Tool             | Strengths                                                                                                                                    | Weaknesses                                                                                                                                        |
| ---------------- | -------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------- |
| Rulesync         | One canonical activation field with overrides per client; import and convert; check mode; remote sources with a lockfile; widest client list | Overwrites shared files by default; no record of what it wrote, so ownership is by regeneration only; remote sources fetch flat files; no plugins |
| Ruler            | Simple; many clients                                                                                                                         | No activation control; no distribution; fragile handling of a hand-written `AGENTS.md`                                                            |
| agent-rules-sync | Deletions propagate correctly in a two-way sync                                                                                              | Global scope only; bullets only; no distribution                                                                                                  |

## Ideas for upskill

- One canonical `globs` field with an override per client.
- A marked section in shared files, on by default.
- A warning for the size limit of the Codex file.
- A field that places a rule in a nested `AGENTS.md`.
- `import` from existing client files, and `--check` for CI.

[Rule delivery](rule-delivery.md) compares these designs with APM, sx and Tessl.
The [synthesis](synthesis.md) lists the ideas with the others.
