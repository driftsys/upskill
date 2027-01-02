# Recipes

## CI usage

```bash
# Install without prompts (auto-detects NO_COLOR, non-TTY)
upskill add owner/repo

# Lint in CI (fail on warnings)
upskill lint --strict
```

In a non-TTY environment, `upskill` skips interactive prompts and disables
coloured output when `NO_COLOR` is set.

## Private repositories

upskill never injects credentials into clone URLs — it clones the bare
`https://<host>/...` URL and relies entirely on git's own configuration. A
private source works whenever a manual `git clone <url>` would; set up whichever
git mechanism you already use:

```bash
# Credential helper (stores the token in your OS keychain)
git config --global credential.helper osxkeychain   # macOS

# Or rewrite HTTPS → SSH for a host you have keys for
git config --global url."git@github.com:".insteadOf "https://github.com/"
```

`gh auth setup-git` and `glab auth login` both configure a git credential
helper, which upskill then picks up transparently.

Any https git host works via the full URL form
(`https://git.mycompany.com/team/repo`), including projects nested under groups
to any depth (`https://git.mycompany.com/group/subgroup/team/repo`).

## Pin a source to a specific version

```bash
upskill add owner/repo@v1.2.0
```

The pinned ref is recorded in `.upskill-lock.json`. `upskill update` re-fetches
from the same ref unless you bump it explicitly.

## Install a curated bundle

```bash
upskill add owner/bundles:platform-baseline.bundle.yaml
```

A bundle is a YAML manifest (`*.bundle.yaml`) that names the items it includes
plus any other bundles it depends on. The dependency closure is resolved
transitively before any items are written.

The lockfile records the bundle entry alongside the items, so you can later
remove everything that came from it:

```bash
upskill remove --source github:owner/bundles:platform-baseline.bundle.yaml
```

## See whether a source has a newer version

```bash
upskill update --check              # both scopes
upskill update --check --global     # the global scope only
```

The check asks each git remote for the commit of the recorded ref with
`git ls-remote` and compares it with the commit in `.upskill-lock.json`. It
fetches nothing and changes no file. When it reports `update available`, run
`upskill update` (project) or `upskill update --global`. A source reported as
`no recorded commit` needs one `upskill update` first. An item of a git source
that `update` skipped because of a modified file keeps its older commit, so its
source stays `update available` until you resolve that item (a local path source
is compared by content and has no commit).

## Report available updates when a session starts

`upskill update --notice` prints one line for each scope that has updates,
prints a given set of updates once (with `--repeat`, at every run until
`upskill update` runs), contacts the sources at most once in 24 hours, and exits
with code 0 in every case after the arguments are parsed (also when it is
interrupted), so that it cannot make a hook fail. When it has nothing to report
it prints nothing.

The recommended way to call it from a session-start hook is the `upskill`
plugin, which the `driftsys/metapowers` marketplace publishes. Install it for
Claude Code:

```bash
claude plugin marketplace add driftsys/metapowers
claude plugin install upskill@metapowers
```

or for Copilot CLI:

```bash
copilot plugin marketplace add driftsys/metapowers
copilot plugin install upskill@metapowers
```

What you get depends on the client:

- Claude Code shows one line at session start. You see it, and the agent
  receives it.
- Copilot CLI gives the notice to the agent. It has no documented way to show
  the output of a session-start hook to you. The plugin therefore asks the agent
  to tell you at the start of its first reply. **In Copilot CLI you see the
  notice only when the agent follows the request.** In 5 runs in prompt mode
  with Copilot CLI 1.0.112 and the plugin loaded from a directory, the agent did
  so each time. In 3 runs in the interactive terminal of the same version, the
  agent did not do so in any run. For this reason the Copilot plugin calls
  `upskill update --notice --repeat`: the notice is given to the agent at every
  session start until `upskill update` runs. The repeat ends for an item when an
  applied `update` reports it as updated, moved to the current layout, up to
  date, completed after an interruption, or removed, or applies its rename and
  clears the old name from the cache. A dry run, an `update` that stops with an
  error, and a modified item that `update` skips do not end it. Issue
  [#530](https://github.com/driftsys/upskill/issues/530) records the trials.

In Claude Code a given set of updates is announced once.

The plugin needs an `upskill` binary on `PATH` that has `update --notice`.
Release 0.9.0 is the first release that has it. The Copilot plugin needs a
binary that has `update --notice --repeat`, and release 0.9.0 does not have it:
with release 0.9.0, the Copilot hook prints nothing. When no `upskill` binary is
on `PATH`, the hook prints the command that installs it, at most once a day.
When the binary does not have the option, the hook prints nothing.

A hand-written hook that only runs `upskill update --notice` does not show the
notice to you in either client. Claude Code gives a plain line to the agent and
does not display it. Copilot CLI ignores a plain line: it reads only a JSON
object with `additionalContext`, and gives that text to the agent. To write your
own hook, start from the script `skills/upskill-setup/upskill-setup.sh` of the
upskill repository, which wraps the line in the JSON that each client reads.

See [`update --notice`](commands.md#update---notice) for the output, the cache
file and the exit codes. A session without network access records the attempt
and tries again after 24 hours.

## Bisect drift

If a teammate's `.upskill-lock.json` shows different content than yours after
pulling main:

```bash
upskill doctor              # see which bucket the drift is in
upskill update --dry-run    # see which sources would change
upskill update              # apply
```

`update` is always-fetch and idempotent; running it twice produces no diffs the
second time.

## Author workflow

```bash
# Inside a source-registry repo, under the recommended skills/ root
# (see docs/conventions.md — items and *.bundle.yaml both live here).
cd skills/
upskill new skill my-skill
$EDITOR my-skill/SKILL.md

# Validate as you go (run from the registry root)
cd ..
upskill lint
upskill fmt

# Pre-publish guard rail
upskill lint --strict
```

`upskill fmt` is idempotent — files already in canonical form aren't rewritten,
so you can run it on every commit hook without churn.

## Shipping an MCP that needs a local install

A bundle's `mcps:` map configures an MCP server into the consumer's client (see
[format-spec §3.7](format-spec.md) and
[ADR-0010](https://github.com/driftsys/upskill/blob/main/docs/adr/0010-mcp-config-write.md)).
For most servers that is all you need. This recipe covers the one case that
needs more: a **local server that is a bare binary with no self-fetching
launcher**, so the binary must be installed on the consumer machine.

**First — do you even need an installer?**

- Remote server (`remote: { type, url }`) → no installer; it is already running.
- Local server launched by `npx -y <pkg>`, `uvx <pkg>`, or `docker run …` → no
  installer; the launcher fetches and caches the server on first run.
- Local server that is a **bare binary** (a compiled tool, a Homebrew formula) →
  continue below.

**The pattern.** upskill has no way to install the binary itself — it is a CLI,
not an agent. Instead, ship the install knowledge as content and let the
consumer's AI agent run it:

1. **Author a per-MCP installer agent.** Scaffold one with
   `upskill new agent <name>-mcp-installer`. Its body is the install recipe for
   that one server — detect the OS, check the version, install via the right
   channel (`brew install …`, download + `chmod`, `cargo install …`), run any
   one-time setup. Give it the `Bash` tool, and state in its body that it must
   get the user's approval before running install commands.

2. **Add a trigger to the skill that uses the MCP.** Near the top of the skill
   body, add one line of plain prose:

   > If the `<name>` MCP server is not responding (a tool call fails because the
   > binary is missing), dispatch the `<name>-mcp-installer` agent to install
   > it, then retry.

3. **Bundle the three together** so one install brings them all:

   ```yaml
   # <name>-mcp.bundle.yaml
   schema: 1
   name: <name>-mcp
   description: <name> MCP server, its skill, and its local-install agent
   items:
     skills: [<name>-diagrams]
     agents: [<name>-mcp-installer]
   mcps:
     <name>:
       local: { command: <binary>, args: [...] }
   ```

```bash
upskill add owner/registry:<name>-mcp.bundle.yaml --claude
```

The `--claude` flag restricts this install to Claude Code (see
[client selection](commands.md#upskill-add-source-items)); drop it to target
every client. This installs the skill, installs the `<name>-mcp-installer` agent
into the client's agents directory, and configures the MCP — in one step.

**At runtime:** the consumer uses the skill, the model reads the trigger line,
and if the MCP tool is missing it dispatches `<name>-mcp-installer` — which
installs the binary under the client's own "allow this command?" prompts — then
retries. upskill is never in this loop after `add`: it configures the server and
ships the installer agent as content, but the client's agent does the
installing, gated by the client's permission prompts.

## Publish a bundle as client plugins

From the source registry, build both client directories:

```bash
upskill pack my-bundle --out dist
```

Several bundle names can be given in one run; `--all` builds every bundle of the
current source registry.

Use one repository as both the source registry and the marketplace. Run every
command below from the root of that repository. The first run creates the
marketplace files, so it needs a name and an owner:

```bash
upskill pack --all --out packed \
  --catalog . --catalog-name my-market --catalog-owner my-org
```

Later runs rebuild the packed plugins and update the marketplace files:

```bash
upskill pack --all --force --out packed --catalog .
```

`--out` must be inside `--catalog`. The packed plugins are below `packed/`.
`--all` removes a marketplace entry whose source is inside `--out` and names no
packed directory. When no bundle has anything to pack, `--all` fails with exit
code 1 and changes no marketplace file. `pack` deletes no plugin directory, so
remove the directories of bundles that left the registry yourself. A
hand-written plugin that must stay in the catalog has its directory outside
`--out`, for example below `plugins/`, and keeps its entry.

If the write of the second marketplace file fails in CI, the first file and the
plugin directories stay as written. Rerun the same command with `--force` to
repair the run.

Configure publication in that repository. upskill does not install, register or
publish these plugins. Add README and LICENSE files yourself if needed;
`pack --force` replaces the selected output directories, so files that you add
there are deleted.

Install with the client's marketplace command. The plugin delivers the rules of
the bundle closure that have no path scope: a hook gives their text to the agent
at the start of a session and of a subagent. This needs `sh`, and no `upskill`
binary and no step in the project. When the project or the home directory
already holds a rule file with that name from `upskill add`, the hook prints
nothing; in Copilot CLI this applies only at the start of a session. `pack`
leaves out a rule with a path scope and names it on stderr; install it in each
project with `upskill add`. When the bundle needs third-party plugins for the
client, call `/<plugin>:<bundle>-plugins` in an interactive session to list
them, and install them separately. Call a skill of the plugin as
`/<plugin>:<name>`. The plugin also holds the context hooks of the hook items in
the bundle closure as static JSON files and entries that print them, plus
command hook scripts and entries that set `UPSKILL_CLIENT` and run them. It also
holds the MCP servers in `.mcp.json` and its LSP servers in `.lsp.json` for
Claude Code or `lsp.json` for Copilot CLI. Declare LSP servers in the bundle's
[`lsps` map](https://github.com/driftsys/upskill/blob/main/docs/topics/0001-content-format.md#lsps-map).
The plugin does not install the server binary. `upskill add` and
`upskill update` do not configure LSP servers. They report their count in the
same stderr skip line as hook items, unless `--quiet` or a kind restriction
applies. The client marketplace manages plugin content, including the rules;
`upskill update` updates only what `upskill add` installed.

A smoke test with a hosted git marketplace passed in both clients on 2026-11-28,
and a separate smoke test of the rule hooks passed on 2027-01-01. Check for
duplicate skills from an existing `add` install and check that Copilot does not
also load the Claude directory. See
[pack](commands.md#upskill-pack-bundle---out-dir) for the output layout and
limits.

### Add a Codex plugin (experimental)

Name every client that you want, because `--codex` alone writes only the Codex
output:

```bash
upskill pack --all --force --out packed --catalog . \
  --claude --copilot --codex
```

The first run with `--codex` creates `.agents/plugins/marketplace.json`, so it
also needs `--catalog-name` and `--catalog-owner`. Tell your users these points:

- They must trust the hooks of the plugin in Codex. Before that, the rules are
  absent, and `codex exec` prints no message about it.
- After each plugin update they must trust the hooks again.
- The plugin holds no agents, no LSP servers and no rules with a path scope.

Read the warnings of `pack`: they name the agents, LSP servers and rules with a
path scope that are left out, and each MCP server that Codex ignores or does not
fully use. A hook whose matcher map has no key `codex`, and the list of
third-party plugins, are left out without a warning. See
[Codex output](commands.md#codex-output-experimental).
