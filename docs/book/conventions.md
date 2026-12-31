# Upskill conventions

The [portable format](format-spec.md) is intentionally tool-agnostic: it defines
what any conforming consumer must accept, but leaves many choices open (which
path holds items, where bundles live, etc.). This page records the specific
conventions the **upskill project itself** follows when authoring and consuming
registries, so that:

- `upskill new <kind> <name>` drops items directly where they belong.
- Examples in this book, in fixtures, and in the `driftsys/skills` source
  registry all match what you see on disk.
- Readers cloning a registry know exactly where to look without scanning
  frontmatter.

These conventions are **non-normative**: a registry that deviates is still
conforming, and the upskill CLI MUST accept it. They exist to keep
upskill-aligned registries legible to each other and to give new authors a
default that just works.

## Conventional layout

The root folder of an upskill source registry is **`skills/`**. Items and bundle
files sit together under it, flat:

```text
<source-registry-root>/
└── skills/
    ├── platform-baseline.bundle.yaml     # bundles
    ├── android.bundle.yaml
    ├── license-awareness/               # rule item
    │   └── RULE.md
    ├── code-review/                     # skill item
    │   └── SKILL.md
    ├── security-reviewer/               # agent item
    │   └── AGENT.md
    ├── team-reminder/                   # hook item
    │   └── HOOK.md
    └── api-handler/                     # co-located rule + skill
        ├── RULE.md
        └── SKILL.md
```

Why this shape:

- **Single discovery root.** Anyone cloning the registry sees SSOT content in
  one place; no frontmatter scan needed to find items.
- **Flat bundle placement.** Bundles sit next to the items they reference, so
  `requires:` and `items:` lists are visually adjacent to their targets.
- **Matches `upskill new`.** Running `upskill new <kind> <name>` from inside
  `skills/` produces `skills/<name>/<KIND>.md` with no follow-up moves.
- **Holds all four kinds.** Despite the directory name, `skills/` carries rules,
  agents, and hooks as well. Kind is determined by the entrypoint filename
  ([format-spec §2.1](format-spec.md#21-item-directory-structure)), not by the
  parent directory.

Keep the registry root outside every client directory (such as `.claude/` or
`~/.claude`): upskill does not support a source that is rooted in a client
directory or contains one.

### When bundles outgrow the flat layout

Once a registry holds enough bundles that `*.bundle.yaml` files start to drown
out the item directories in a single `ls`, move the bundles into a sibling
`bundles/` subdirectory:

```text
<source-registry-root>/
└── skills/
    ├── bundles/
    │   ├── platform-baseline.bundle.yaml
    │   ├── android.bundle.yaml
    │   └── rust-embedded.bundle.yaml
    ├── license-awareness/
    │   └── RULE.md
    ├── code-review/
    │   └── SKILL.md
    └── security-reviewer/
        └── AGENT.md
```

This trades visual adjacency between a bundle and the items it lists for a clean
separation between manifests and content. Rough heuristic: stick with the flat
layout until scanning `skills/` for an item becomes harder than scanning it for
a bundle.

`upskill` discovers bundles by scanning for the `.bundle.yaml` suffix
([format-spec §2.2](format-spec.md#22-bundle-files)) and is indifferent to which
of these two sub-layouts the registry uses.

## Item naming

The name of a skill or an agent does not repeat the name of its bundle
([AD-0051](https://github.com/driftsys/upskill/blob/main/docs/adr/0051-commands-are-skills.md)).
`upskill pack` names the plugin after the bundle, and Claude Code and Copilot
CLI show a plugin skill as `/<plugin>:<name>`. The skill `writing-rules` of the
bundle `upskill` is therefore called as `/upskill:writing-rules`.

- **State the action**, as in `writing-rules` or `reviewing-a-pull-request`.
  Avoid a single general noun such as `rules`.
- **Use a family prefix only for a group inside a bundle**, as in
  `tech-diagramming-d2` and `tech-diagramming-plantuml`. It names the subject,
  not the bundle.
- **Keep the bundle name short and stable**, because the user types it in each
  call.
- **Name rules and hooks freely.** No user calls them by name.

This is a recommendation; `lint` does not check it.

`upskill add` writes an item under its own name, without a plugin prefix. Two
sources can therefore supply the same `(kind, name)`. `add` refuses to replace
an item of another source unless `--force` is given; install one of the two
under another name with `--as <alias>`. See the `writing-bundles` skill for the
same rules.

## Scaffolding under the convention

```bash
mkdir -p skills && cd skills
upskill new skill code-review     # → skills/code-review/SKILL.md
upskill new rule license-checks   # → skills/license-checks/RULE.md
upskill new agent security-review # → skills/security-review/AGENT.md
```

Bundles are plain `*.bundle.yaml` files you create alongside the items — there
is no scaffolder for them; copy the
[format-spec §3.7](format-spec.md#37-bundle-schema) example as a starting point.

## What these conventions do not change

- **Portable format conformance.** `<item-root>` and `<bundle-root>` are
  MAY-level in the format spec. A registry that uses `content/` or `skills-src/`
  instead of `skills/` is still conforming.
- **Generation output.** Consumer-side paths (`.claude/skills/<name>/...`,
  `.github/skills/...`, `.agents/skills/...`) are unrelated to source-side
  layout. They are specified in
  [format-spec §7](format-spec.md#7-generation-client-specific-output).
- **The `.agents/` reservation.** Source registries SHOULD NOT use `.agents/` as
  their item root, to prevent confusion with the consumer-side opencode
  canonical-store path ([format-spec §7.3](format-spec.md#73-opencode)). This
  applies whether the registry follows the upskill conventional layout or any
  other.
- **The project manifest.** A repository that consumes content can list its
  `clients`, `registries` and recommended bundles and plugins in a root
  `upskill.toml`. This is unrelated to the source-side layout. See
  [`update --notice`](commands.md) and [`doctor`](commands.md) for what reads
  it.
