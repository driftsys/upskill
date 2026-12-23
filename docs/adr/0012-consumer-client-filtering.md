# Consumer-side client filtering — per-invocation flags and config

**Status**: Accepted (2026-07-01); amended by
[AD-0048](0048-project-manifest.md): the project `clients` and `registries`
settings moved from `.upskill/config.yaml` to `upskill.toml`, and the global
ones to `config.toml`

## Context

[ADR-0003](0003-generation-pipeline.md) established the generation contract: one
SSOT item renders to per-client output for **every** client. The only knob that
narrows the target set is the **author-side** `audience:` field in item
frontmatter
([format-spec §5](https://github.com/driftsys/upskill/blob/main/docs/topics/0001-content-format.md)).
A **consumer** has no say: every `upskill add` writes `.claude/**`,
`.github/**`, and `.agents/**` for every item, plus — since
[ADR-0010](0010-mcp-config-write.md) — MCP config for all four MCP targets.

A consumer who only uses Claude Code still gets `.github/**` and `.agents/**`
trees they neither want nor track. The default (emit for all clients) is correct
and stays; what is missing is an opt-in **consumer-side** restriction (issue
#238).

### The two target spaces

[ADR-0010](0010-mcp-config-write.md) deliberately split two enumerations that
this ADR must both honour:

- **`generate::Client`** (3): `claude`, `copilot`, `opencode` — the
  rules/skills/agents generation trees (`.claude/**`, `.github/**`,
  `.agents/**`).
- **`mcp::McpTarget`** (4): `claude`, `copilot`, **`vscode`**, `opencode` — MCP
  config-write targets. VS Code shares Copilot's `.github/**` generation output
  and forks **only** on MCP, so it is an MCP target but not a generation
  `Client`.

A consumer thinks in terms of _the client they use_, not these two internal
spaces. The selection surface must therefore be the **union** — the four clients
`claude`, `copilot`, `vscode`, `opencode` — and map each onto the generation and
MCP spaces internally.

## Decision

### Four boolean per-client flags on `add` and `update`

```text
upskill add <source> --claude --copilot --vscode --opencode
```

- No flag → **all clients** (default unchanged, regression-guarded).
- Any flag present → the selection is the **allowlist** of exactly the named
  clients.

There is no subtractive `--exclude-client` form: "Claude + Copilot only" is
`--claude --copilot`, and the boolean allowlist expresses every case a consumer
needs. `--exclude <NAME>` (item-name exclusion) is unrelated and unchanged.

### Selection maps onto both target spaces

A selected client `c` contributes to:

| flag         | generation client | MCP target |
| ------------ | ----------------- | ---------- |
| `--claude`   | `claude`          | `claude`   |
| `--copilot`  | `copilot`         | `copilot`  |
| `--vscode`   | `copilot`         | `vscode`   |
| `--opencode` | `opencode`        | `opencode` |

`--vscode` maps to the **Copilot generation client** because VS Code reads the
shared `.github/**` rules/skills/agents tree; a VS-Code-only consumer must still
get those rules. It maps to the **VsCode MCP target** for its own MCP config.
Thus:

- **`--vscode` alone** writes `.github/**` (rules/skills/agents) **and** VS Code
  MCP config — a working VS Code setup.
- **`--copilot --vscode`** writes `.github/**` **once** (the generation clients
  dedupe to `{copilot}` via a set) and forks MCP into two writes: Copilot CLI
  MCP **and** VS Code MCP. This set-dedup on the generation side is an
  invariant, covered by a dedicated test.

### Effective generation set = author `audience:` ∩ consumer selection

The generation loop already filters each client by the item's `audience:`.
Consumer selection is a second, independent filter: an item is written for
generation client `g` iff `audience_targets(g)` **and** `selection_targets(g)`.
An item whose `audience:` excludes every selected client is **warn-skipped**,
not errored — consistent with the plugin/MCP warn-skip ethos
([ADR-0008](0008-plugin-install-shellout.md),
[ADR-0010](0010-mcp-config-write.md)). The MCP fan-out iterates the selected MCP
targets instead of `McpTarget::ALL`.

### Persistent selection in config, with precedence

The existing user config ([config.rs](../../src/config.rs);
`~/.config/upskill/config.yaml` global, `.upskill/config.yaml` project; since
[AD-0048](0048-project-manifest.md), `config.toml` and the project
`upskill.toml`) gains a `clients` list:

```toml
clients = ["claude", "opencode"]
```

Before AD-0048 the list was YAML: `clients: [claude, opencode]`.

Precedence, highest first:

1. **per-invocation flags** on `add` / `update`
2. **project** config `clients:`
3. **global** config `clients:`
4. **built-in default** — all clients

A per-invocation flag replaces the config selection for that run only;
`add --claude` never mutates config (no hidden persistence). Persisting a
selection means editing the config file. Config lives in `config.rs`, **not**
the lockfile — the lockfile is install _state_, not user _preference_.

**`update` preserves the recorded selection.** A bare `update` (no flag, no
config → the default `all`) would otherwise re-resolve to all clients and
silently un-narrow a `--claude` install — re-emitting `.github/**` /
`.agents/**` and overwriting the lockfile `clients` record. Instead, when no
explicit selection is supplied, `update` reconstructs each source's selection
from the union of its entries' recorded `clients`, so a narrowed install stays
narrow, and generates each recorded item for its own recorded `clients` only
(#655). An explicit flag/config selection still overrides. (Recorded `clients`
are generation clients, so the reconstruction maps a `--vscode`-only install
onto Copilot on the MCP axis — MCP config is additive and never auto-removed, so
this widens rather than loses.)

### `doctor` respects what was actually written; `remove` already does

`doctor` reports "missing output" by checking each item's output path for every
generation client. With a selection, an unselected client's output was never
written, so an unfiltered `doctor` would report false drift. Fix: the lockfile
records the **effective generation clients** per item (`LockedItem.clients`),
and `doctor` iterates that recorded set. An empty `clients` list means "all" —
so pre-existing lockfiles (written before this feature, for all clients) remain
correct with no migration. This also fixes the latent case of an
`audience:`-restricted item showing false `doctor` drift.

`remove` uses the item's ownership records to identify the files to delete, so
removing an item installed under a narrow selection uses its recorded paths.

## Alternatives considered

- **`--client <c>` / `--exclude-client <c>` value-parser flags** (the original
  issue sketch). Rejected in favour of boolean flags: `--claude` reads better,
  needs no value parser, and retroactively **validates** the `--claude --vscode`
  examples already shown in [ADR-0008](0008-plugin-install-shellout.md) and
  [recipes.md](../recipes.md) — those become real instead of being deleted. The
  subtractive `--exclude-client` form is dropped as redundant.
- **`--vscode` as MCP-only** (no `.github/**`). Rejected: VS Code has no rules
  of its own; an MCP-only `--vscode` would leave a VS Code consumer without any
  rules/skills/agents.
- **Reading the config selection at `doctor` time** instead of recording it per
  item. Rejected: the selection can change between install and `doctor` (config
  edited, or a different scope), so `doctor` would validate against the wrong
  set. Recording what was actually written is robust.
- **Selection in the lockfile** rather than config. Rejected: the lockfile is
  per-install _state_; a persistent _preference_ belongs in config, which
  already has global+project layering.

## Consequences

- `add`/`update` gain four flags; `config.rs` gains a `clients:` key and a
  precedence resolver; `LockedItem` gains a `clients` field.
- A new selection type maps the four consumer clients onto the generation and
  MCP spaces; it is the single place the `--vscode → copilot generation` mapping
  lives.
- Docs that showed `--claude` / `--vscode` as aspirational
  ([ADR-0008](0008-plugin-install-shellout.md), [recipes.md](../recipes.md)) are
  reconciled to describe the shipped flags.

## Amendment: fixed default target set (2026-10-11)

The earlier “all clients” default means the four consumer surfaces available
when this decision was accepted: Claude CLI, Copilot CLI, Copilot VS Code Local,
and OpenCode CLI. It is a fixed selection, not a rule that newly added adapters
automatically join. Codex CLI will require explicit selection when its
instruction lifecycle is implemented. An empty effective merged `clients:` list
retains the fixed default; an empty project list can still inherit a nonempty
global selection. An explicit list remains an override.

The warn-skip behavior described above applies when a restrictive consumer
selection leaves an item with no selected generation client. The existing
pipeline does not emit that warning for an empty audience under the implicit
default selection. A later diagnostic change must state and test its own
behavior separately.

## Native reader declaration boundary (2026-10-25)

The existing flags, fixed defaults, recorded generation clients and VS Code
ancillary write remain current behavior. The native-first rule planner must
record intended readers per item; selecting Copilot CLI does not consent to
IDE/cloud/review consumption, and selecting Claude alone does not make a visible
Copilot compatibility reader disappear. Reject unsafe requested profiles before
effects in the future planner rather than changing user/team discovery settings.
This is a required delivery contract, not implemented new selection semantics or
a schema-1 declared-reader field. VS Code's profile and ancillary-write
disposition remain deferred
([AD-0040](0040-separate-customization-delivery-from-discovery.md),
[reader policy](../topics/0009-customization-delivery.md#reader-and-activation-policy),
[amendment inventory](../topics/0009-customization-delivery.md#amendment-inventory)).
