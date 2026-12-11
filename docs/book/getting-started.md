# Getting started

## Set up the upskill plugin

The `upskill` plugin is the first setup path for Claude Code and Copilot CLI.
The `driftsys/metapowers` marketplace publishes it. Install it for each client
that you use:

```bash
claude plugin marketplace add driftsys/metapowers
claude plugin install upskill@metapowers

copilot plugin marketplace add driftsys/metapowers
copilot plugin install upskill@metapowers
```

The plugin gives you the upskill skills and a session-start hook. When the
`upskill` CLI is missing, the hook prints the command that installs it, at most
once a day. When the CLI is present, the hook runs `upskill update --notice`, so
you see updates of installed content and of the CLI release. In a project whose
`upskill.toml` recommends bundles or plugins, it also prints the command for
each one that you lack (see [`update --notice`](commands.md#update---notice)).
Install the `upskill` plugin once, as above: the manifest then keeps the other
recommendations visible.

For opencode, or when you want no plugin, install the CLI (next section) and run
`upskill add driftsys/upskill --global --opencode`.

If you installed the upskill skills with `upskill add driftsys/upskill`, the
plugin now provides them, so each skill would exist twice, and the old install
keeps the old names (`upskill-cli` is now `upskill-managing-content`, and the
bundle `prompt-engineering` is now `upskill`). Run `upskill remove` on those
skills before your next `upskill update`, and add `--global` for a global
install:

```bash
upskill remove --global upskill-cli upskill-prompt-design upskill-prompt-distilling upskill-writing-rules upskill-writing-subagents upskill-evaluating-prompts upskill-writing-bundles
```

List the installed names with `upskill list`. Remove the old upskill skills
before the next `upskill update`. `update` no longer stops for a lockfile that
records the bundle `prompt-engineering`: it drops the bundle record and removes
the bundle's items. A lockfile written by an earlier upskill does not record
which items you added by name (the `direct` field), so `update` removes every
item of that bundle, also an item that you added by name. To keep such an item,
run `upskill add <source> <item>` again. For an install by item name, `update`
removes the old `upskill-cli` and keeps the other six old skills beside the
plugin's copies. If you already ran `update`, run `upskill list` and give
`upskill remove` only the old names that it still lists: `remove` fails for a
name that is not in the lockfile.

## Install

**Linux / macOS:**

```bash
curl -fsSL https://raw.githubusercontent.com/driftsys/upskill/main/install.sh | sh
```

`UPSKILL_VERSION` pins a release tag (default: latest) and `UPSKILL_INSTALL_DIR`
overrides the install location (default `$HOME/.local/bin`).

**Windows (native — PowerShell):**

```powershell
irm https://raw.githubusercontent.com/driftsys/upskill/main/install.ps1 | iex
```

The script installs the release binary for x64 or ARM64 Windows in
`%USERPROFILE%\.local\bin` after it verifies the checksum, and prints the
command that adds that directory to your user `PATH` when it is not there yet.
The binary needs no Visual C++ runtime. `UPSKILL_VERSION` pins a release tag,
`UPSKILL_INSTALL_DIR` overrides the install location, and `UPSKILL_BASE_URL`
downloads the release files from another URL, such as an internal mirror. `HOME`
and `USERPROFILE` are both recognised as the global install root, so the
standard Windows `USERPROFILE` variable works without any extra setup.

**Windows (WSL):** use the Linux install command above inside your WSL terminal.

**Cross-platform alternative:**

```bash
cargo install upskill
```

Or download a pre-built binary directly from the [releases page][releases].

`upskill` is a single static binary with no runtime dependencies.

## Install your first source (consumer)

Inside a project where you want AI clients to pick up rules / skills / agents:

```bash
# Install everything from a source repo
upskill add driftsys/skills

# Or install a curated bundle (by name — resolves the .bundle.yaml automatically)
upskill add driftsys/bundles platform-baseline

# Pin to a tag, branch, or commit
upskill add driftsys/skills@v1.2.0
```

Generated files land in `.claude/`, `.github/`, and `.agents/`. The
`.upskill-lock.json` file in your repo records what was installed and at which
ref — **commit it** so other developers and CI regenerate the same content.

Verify state any time:

```bash
upskill list      # what's installed
upskill doctor    # any drift between lockfile and on-disk output?
upskill update    # re-fetch sources and regenerate
```

## Configuring registries

To search content from corporate or custom registries, add them to your config:

```toml
# ~/.config/upskill/config.toml
[[registries]]
name = "corp"
source = "https://gitlab.com/mycompany/ai-skills"

[[registries]]
name = "team"
source = "myorg/team-skills"
```

A project can list its own registries, and `clients`, in `upskill.toml` at the
project root.

Then `upskill search` will include results from all configured registries. You
can also search a specific registry:

```bash
upskill search auth --registry corp
```

## Scaffold your first item (author)

Inside a source-registry repo (where SSOT items live), the recommended layout
puts all items and bundles under a top-level `skills/` directory (see
[Conventions](conventions.md)):

```bash
mkdir -p skills && cd skills
upskill new skill code-review
```

This writes `skills/code-review/SKILL.md` with the minimum frontmatter the
format spec requires. Item directories can sit directly below the registry root
or one category level below it. Open the file, replace the `TODO` description
and body, then run the checks below.

```bash
upskill lint --strict   # validate against the format spec
upskill fmt             # format frontmatter and the Markdown body
```

You can also scaffold rules (`upskill new rule <name>`) and agents
(`upskill new agent <name>`). Bundles are plain `*.bundle.yaml` files that sit
alongside the items they reference, also under `skills/`.

## Man pages

`upskill` ships a man-page generator. Run it from the source tree:

```bash
just man             # or: cargo run --example mangen --release
```

That writes one `.1` per command into `target/man/`:

```text
target/man/upskill.1
target/man/upskill-add.1
target/man/upskill-doctor.1
…
```

Install system-wide:

```bash
sudo cp target/man/*.1 /usr/local/share/man/man1/
man upskill          # or: man upskill-add
```

## Where to next

- **[Commands](commands.md)** — every verb explained, with flags.
- **[Recipes](recipes.md)** — CI, private repos, pinning, cleanup.
- **[Portable format](format-spec.md)** — the on-disk SSOT contract the lint
  validates against.

[releases]: https://github.com/driftsys/upskill/releases
