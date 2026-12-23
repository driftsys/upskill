# Interoperability trials with metapowers

This note records what three other installers do with a repository in the
upskill source format, with no change to that repository. It is the first note
of the [ecosystem studies](README.md) that is based on runs and not on
documentation.

- **Date:** 2026-12-03.
- **Fixture:** `driftsys/metapowers` at commit `ee56536` on `main`.
- **Tools:** `npx skills` 1.10.0, `gh skill` of GitHub CLI 2.105.0 (preview),
  APM 0.39.4. The APM trials were repeated with APM 1.0.0 on 2026-12-21.
- **Method:** a research subagent ran each tool in an empty project folder, with
  a temporary home directory and with telemetry disabled. The statements about
  the hook script, the agent files, the plugin that APM resolved, the name
  conflict of `gh skill` and the files outside the project were checked a second
  time by hand in the trial folders and logs.
- **Limits:** the project folders were not git repositories. One plugin
  (`gardenpowers`) was installed through APM; the others were not tried. No
  installed content was loaded by a client, so the trials show which files
  arrive and not whether a client uses them.

## The fixture

The `skills/` folder holds 7 skills, 5 rules, 5 agents and 6 bundle manifests.
It holds no command and no hook item. No rule has a `scope` block.

Each of the 5 agents is in the folder of a skill, beside `SKILL.md`. One rule
folder holds a script, `wip-gate.sh`.

The repository also commits generated plugins:

- `plugins/` holds the `upskill` plugin for Claude Code and for Copilot CLI,
  with 7 skills that exist only there.
- `packed/` holds 5 plugins, each for Claude Code and for Copilot CLI.
- Each plugin has a generated skill named `init`. The repository has 8 `init`
  skills with 8 different contents.
- `.claude-plugin/marketplace.json` and `.github/plugin/marketplace.json` list
  the same 6 plugins.

The repository has 41 `SKILL.md` files in total, for 15 different skill names.

## Results

| Question                      | `npx skills`                                   | `gh skill`                                       | APM, repository as a dependency                          | APM, one plugin of the marketplace                        |
| ----------------------------- | ---------------------------------------------- | ------------------------------------------------ | -------------------------------------------------------- | --------------------------------------------------------- |
| Ref used by default           | `main`                                         | the latest tag, `v0.2.1`                         | `main`, with a warning that the dependency is not pinned | `main`                                                    |
| Skills found                  | 15 names from the 41 files                     | 6 at the tag; 14 names at `main`                 | the 7 of `skills/`                                       | the 2 of the plugin                                       |
| Duplicate names               | One file is kept per name. Nothing is printed. | The install at `main` is refused, exit 1.        | none, because only `skills/` is read                     | none                                                      |
| `SKILL.md` content            | identical to the source                        | frontmatter rewritten                            | identical to the source                                  | identical to the source                                   |
| Other files of a skill folder | copied, `AGENT.md` included                    | copied, `AGENT.md` included                      | copied, `AGENT.md` included; a `LICENSE` file is added   | a `LICENSE` file is added                                 |
| Rules                         | ignored, no message                            | ignored, no message                              | ignored, no message                                      | not in a plugin                                           |
| Agents                        | not installed as agents                        | not installed as agents                          | not installed as agents                                  | installed as an agent                                     |
| Hooks                         | ignored                                        | ignored                                          | ignored                                                  | dropped, no message                                       |
| Bundle manifests              | ignored, no message                            | ignored, no message                              | ignored, no message                                      | not applicable                                            |
| State in the project          | `skills-lock.json`                             | none; the origin is written into each `SKILL.md` | `apm.yml`, `apm.lock.yaml`, `apm_modules/`, `.gitignore` | the same                                                  |
| Files outside the project     | `~/.agents/.skill-lock.json`                   | none                                             | none seen                                                | `~/.apm/marketplaces.json`, locks and deployment receipts |

### `npx skills`

- `skills add driftsys/metapowers -a claude-code -s "*" -y` exits 0 and copies
  15 skills into `.claude/skills/`.
- When a name exists more than once, the copy in `skills/` is kept. The 7
  `upskill-*` skills come from `plugins/upskill-claude`.
- The `init` skill that is installed is the one of
  `packed/delegation-policies-claude`. The 7 other `init` skills are dropped.
  This skill tells the model to run `upskill add` for the rules of one bundle,
  so a consumer gets an instruction that belongs to one arbitrary bundle.
- The `AGENT.md` file of each agent arrives in the skill folder as an inert
  file. No client reads it there.

### `gh skill`

- Without a ref, `gh skill install` reads the latest tag. A skill that was added
  after the tag is absent. A repository without recent tags gives old content.
- The frontmatter of each installed `SKILL.md` is rewritten: the keys are
  sorted, and `metadata.github-repo`, `github-ref`, `github-path` and
  `github-tree-sha` are added. The `metadata.version` of one skill changed from
  `0.2.4` to `0.2.1`, the value at the tag. The key `schema: 1` is kept.
- With `--pin` to the commit of `main`, the install is refused: "cannot install
  skills with conflicting names; they would overwrite each other". The tool
  reads `skills/`, `plugins/` and `packed/`, and finds `init` 8 times and every
  other skill 2 to 5 times. The message proposes the form `namespace/skill-name`
  for one skill at a time. **If the next tag of metapowers has the same layout,
  the default install of all its skills with `gh skill` will be refused.**
- `gh skill publish --dry-run` gives no error. It gives 39 warnings, all of the
  form "recommended field missing: license".

### APM, repository as a dependency

- `apm install driftsys/metapowers --target claude` exits 0. APM classifies the
  repository as `marketplace_plugin` and installs the 7 skills of `skills/`.
- APM does not read `packed/` or `plugins/` in this mode. The `upskill-*` skills
  and the `init` skills are not installed.
- Rules, agents and bundles are not installed, and nothing is printed about
  them.

### APM, one plugin of the marketplace

- `apm marketplace add driftsys/metapowers`, then
  `apm install gardenpowers@metapowers --target claude`, exits 0.
- APM resolved the plugin to `packed/gardenpowers-copilot`, the Copilot CLI
  plugin, also for the target `claude`. Why APM used the Copilot manifest was
  not determined.
- The 2 skills and the agent arrived: `.claude/skills/init`,
  `.claude/skills/sdd-gardening` and `.claude/agents/sdd-gardener.md`.
- The session-start hook of the plugin, which runs `upskill update --notice`,
  was not installed. Nothing was printed about it.
- With `--target cursor`, the skills go to `.agents/skills/` and the agent goes
  to `.cursor/agents/sdd-gardener.md`. Cursor is a client that upskill does not
  support.

## Repeat with APM 1.0.0

The three APM installs were run again on 2026-12-21 with APM 1.0.0, against
metapowers at commit `83c21ee`. The results are the same:

- As a dependency, APM installs only the 7 skills of `skills/`, with no message
  about the rules, the agents and the bundles.
- From the marketplace, APM resolves `gardenpowers` to
  `packed/gardenpowers-copilot` for the targets `claude` and `cursor`. The 2
  skills and the agent arrive. The installed `init` skill is identical to the
  Copilot CLI variant and differs from the Claude Code variant.
- No hook file is written, and no line of the output names a hook. Both variants
  of the plugin hold a `hooks.json` file.

New behaviour seen in these runs:

- `--target` in an empty folder is written to `apm.yml` as `targets:`.
- `apm marketplace add` warns that the marketplace is not pinned to a ref.
- In a git repository, APM writes `.gitattributes` and marks the deployed files
  as generated.
- `apm list` shows the 3 installed items as `locked`, with their package and
  commit.
- `apm audit --ci`, with no policy file, runs 17 checks and exits 0.

## Findings

1. **The skills of a bundle repository are compatible as they are.** The three
   tools install the skills of `skills/` with no change to the repository. The
   key `schema: 1` and the files of other kinds in the same folder cause no
   error.
2. **Only skills travel.** No tool installs a rule or a bundle, and none says
   so. An agent travels only through APM and only from a generated plugin. A
   consumer who uses one of these tools gets a part of the mix and is not told.
3. **Committed plugin output breaks the generic installers.** The same skill
   then exists several times in one repository. `npx skills` keeps one copy and
   says nothing. `gh skill` refuses the whole install. The generated `init`
   skill is the worst case, because its content differs per plugin.
4. **APM already carries a packed plugin to other clients.** The marketplace
   that `upskill pack --catalog` writes is enough for APM to install the skills
   and the agents of a plugin for Cursor. A separate APM output format is not
   needed for these two kinds. Hooks are lost.
5. **`gh skill` follows tags.** A bundle repository needs a tag at each release
   to be current for `gh skill` users.
6. **The `license` field is expected.** The validation of `gh skill` asks for it
   in the frontmatter of each skill.

## Possible changes in upskill

These are proposals. The [synthesis](synthesis.md) places them with the others.

- Give the generated `init` skill a name that is unique per plugin, for example
  `<plugin>-init`. Claude Code and Copilot CLI give a plugin skill a namespace,
  so the short name is safe only inside those two clients.
- Decide where plugin output belongs: in the source repository, on a separate
  branch, or in a separate repository. The layout of metapowers puts `skills/`
  and `packed/` in one repository, which causes finding 3.
- Add a `lint` warning for a skill without `license`, or let `pack` and the
  generation copy the license of the bundle into each skill.
- Document for bundle authors that `npx skills`, `gh skill` and APM install the
  skills only, and that rules, agents and hooks need `upskill add` or a plugin.

## Not determined

- Whether a client loads the content that each tool installed.
- Why APM chose the Copilot CLI plugin for the target `claude`.
- Whether APM drops the hooks and the MCP configuration of every plugin, or only
  of the one tried. No plugin of the fixture has MCP configuration or commands.
- Whether the tools behave differently in a project that is a git repository.
- Whether `npx skills` chooses among duplicate names by a fixed order.
