# Design: Codex output of `pack`

Status: approved by the maintainer on 2027-01-02. Roadmap: stage 4, item 1.
Epic: [#291](https://github.com/driftsys/upskill/issues/291).

Satisfies: [AD-0049](../../adr/0049-codex-project-rules-reader.md), Decision 7;
[AD-0050](../../adr/0050-plugin-rules-through-hooks.md), Decisions 2 to 8 for
Codex.

## Intent

An author packs a bundle and also gets a plugin that Codex installs, with the
skills, always-on rules, hooks and MCP servers of the bundle.

- **Goals:** a Codex plugin directory for each bundle, a Codex catalog, and no
  silent loss: `pack` names each part that the Codex output leaves out.
- **Not in this change:** project rules through `add` and the reader (AD-0049),
  agent files for Codex, a Codex output that also serves Copilot CLI, and the
  update of `driftsys/metapowers`.
- **Must not happen:** a change of the Claude Code or Copilot CLI output bytes.

## Facts from the probe of 2027-01-02

Codex CLI 0.179.0 on macOS, a plugin written by hand, a disposable `HOME` and
`CODEX_HOME`, no model call. "Listed" means that Codex showed the part; no model
has used it.

- A root `plugin.json` with the 1.0.0 `$schema` and
  `extensions.com.openai.hooks: "./hooks/hooks.json"` installs, and `hooks/list`
  shows its `SessionStart` and `SubagentStart` hooks as untrusted. Codex expands
  `${PLUGIN_ROOT}` in the command.
- `additionalContextLimit: 5000` is accepted on a handler. The documentation
  gives a default of about 2,500 tokens; longer text becomes a preview. The
  setting applies to `additionalContext`, so the hook must print JSON.
- The `currentHash` of a hook has two parts. The second part changed after a
  change to a skill, to `rule.sh` or to the manifest version, and after a new
  file under `rules/`. It did not change when only the directory name changed.
  The documentation says that a changed bundled script needs a new review. It is
  therefore likely that every plugin update needs one. This is not tested with a
  trusted hook.
- The program text holds the choices "Trust all and continue" and "trust all".
  They were not used in the probe.
- With both catalogs in one repository, Codex read only
  `.agents/plugins/marketplace.json`. An entry that was only in
  `.claude-plugin/marketplace.json` was not listed. A string `source` such as
  `./plugins/demo-codex` works.
- A skill with `agents/openai.yaml` that holds
  `policy.allow_implicit_invocation: false` was absent from the prompt. A skill
  with only `disable-model-invocation: true` was present.
- `mcp.json` without its `$schema` gave no server, in a run where the `stdio`
  entry also had no `type`. With
  `https://agent-plugins.org/schemas/1.0.0/mcp.schema.json`:

| Server entry                                             | Result                  |
| -------------------------------------------------------- | ----------------------- |
| `stdio`, command `false` (a name on PATH)                | Listed                  |
| `stdio`, command `/usr/bin/false` (an absolute path)     | Dropped, no message     |
| `streamable-http`, with or without a literal header      | Listed                  |
| `streamable-http`, header `Bearer ${TOK}`, `TOK` not set | Listed without a header |
| Type `http`                                              | Dropped, no message     |

## Approaches

1. **A separate Codex output. Chosen.** It does not touch the output of the two
   supported clients, and it follows AD-0049.
2. **One output for Codex and Copilot CLI now.** Less code, but the format
   defines no agents and no LSP servers, and the two clients may need different
   hook files. It stays a trial, the next roadmap item.
3. **Codex reads the Claude Code output.** Rejected: a user-only skill loses its
   restriction, and AD-0049 decides another layout.

## Design

1. **Command.** `upskill pack <bundle> --codex` writes `<bundle>-codex/`. It
   combines with `--claude`, `--copilot`, `--all` and `--catalog`. Without a
   client flag, `pack` writes Claude Code and Copilot CLI only, while Codex is
   experimental.
2. **Manifest.** Root `plugin.json` with `$schema`, the present fields, and
   `extensions.com.openai.hooks` only when the output has hooks.
3. **Skills.** `skills/<name>/` as for the other clients. A skill with
   `disable-model-invocation: true` also gets `agents/openai.yaml` with
   `policy.allow_implicit_invocation: false`. When the author already ships that
   file without this policy, `pack` stops with an error that names the file.
4. **Rules.** One hook for each rule and event, run by the same `rule.sh` with
   the client name `codex`. The output form is the one of Claude Code
   (`hookSpecificOutput`). The `SessionStart` matcher is
   `^(startup|clear|compact)$`. The script does not look for project files
   (AD-0050, Decision 6). The 10,000-byte limit of a rule stays.
5. **Limit.** Each rule hook and each context hook has
   `additionalContextLimit: 5000`.
6. **Hook items.** The event names are those of Claude Code. Commands use
   `PLUGIN_ROOT` and `UPSKILL_CLIENT=codex`. The matcher map gets the key
   `codex`; a map without it skips the hook for Codex, as for the other clients.
   The hook file is `hooks/hooks.json`.
7. **MCP servers.** Root `mcp.json` with its `$schema`. The types are `stdio`,
   `streamable-http` (from `http`) and `sse`. An absolute command path gives a
   warning that names the server, because Codex drops it.
8. **Catalog.** `.agents/plugins/marketplace.json`, with the present merge
   rules.
9. **Left out.** Agents, LSP servers and rules with a path scope are not in the
   output. `pack` prints one warning for each bundle and kind with the names,
   also with `--quiet`, as it does today for a rule with a path scope.
10. **Third-party plugins.** A bundle has no Codex descriptor today, so the
    output has no `<bundle>-plugins` skill. No key is added.
11. **Documentation.** The guide says that the rules are absent until the user
    trusts the hooks, that an update probably needs a new trust, and that
    `codex exec` prints no message about it. The output is called experimental.
    AD-0049 and AD-0050 get the facts above.

Points 3 (the error), 5 (the value), 7 (the warning) and 10 are choices of the
designer that the maintainer did not discuss one by one.

## For the builder

- The generator has no Codex client. `Client::ALL` is the list of clients for
  other code, so a new value there must not make a `codex` client appear outside
  `pack`. Decide in the plan how the pack generator names Codex.
  `Audience::Codex` exists.
- `@client:codex` blocks must be kept in the Codex output.
- `has_content` in `src/pack.rs` knows the manifest paths. The Codex path is the
  same as the Copilot CLI one, `plugin.json`.
- The existing tests for the Claude Code and Copilot CLI output must pass
  unchanged.

## Verification

1. Tests first: the CLI flag and its defaults, the manifest, a user-only skill,
   the rule hooks, a hook item with each matcher form, each MCP type, the
   catalog merge, and each warning.
2. A free check with the built output: install it in a disposable `CODEX_HOME`,
   then read `hooks/list` of `codex app-server`, `codex debug prompt-input` and
   `codex mcp list`.
3. Free checks that are still open: a header and an `env` value with a variable
   that is set, and a stdio server with arguments.
4. A paid trial, only after the maintainer agrees: the rules in the main session
   and in a subagent, two plugins that share a rule, a resource of a rule, a
   clear, and the trust after an update. This is not the hosted smoke test of
   AD-0050, Decision 15.
