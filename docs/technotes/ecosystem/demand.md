# Demand

This note records what users and teams ask for, as opposed to what tools offer.
It belongs to the [ecosystem studies](README.md).

- **Date:** 2026-12-21.
- **Evidence:** five research subagents read issue trackers, public registries,
  surveys, blogs and the repositories of upskill. Each section names its sources
  and its limits. Nothing was run.

## What practitioners say

**Limits:** the search did not reach Reddit threads or most comment pages of
Hacker News. The evidence is mostly blogs, surveys and vendor pages.

### How teams share content today

In order of the evidence found:

1. **A plugin marketplace in a git repository.** This is the approach with the
   most documented accounts.
   - AutoScout24, more than 170 engineers, 16 plugins, code owners and a linter
     in CI, for Claude Code and Codex
     ([post of 2026-05-07](https://tech.autoscout24.com/blog/posts/designing-a-coding-agent-skills-marketplace/)).
   - Thoughtworks states that copied instructions caused version drift, and that
     its teams moved to the Claude Code marketplace
     ([Technology Radar](https://www.thoughtworks.com/radar/tools/claude-code-plugin-marketplace)).
2. **Files committed in each repository**, with a symbolic link, an import of
   `AGENTS.md`, or a generator such as Rulesync. Several blog posts describe
   this.
3. **A central repository** with copies or submodules. A vendor describes this
   practice and its problems.
4. **A package manager** (`npx skills`, APM, sx). Adoption is visible only in
   launches and blog posts. No named team that uses APM at scale was found.
5. **A vendor registry or managed settings.** No account of a practitioner was
   found.

### What hurts

- **Drift between repositories and teams.** Several independent accounts.
  AutoScout24 also names duplicate skills, teams that do not find existing
  skills, and fixes that must be applied to every copy.
- **Drift between clients.** Many posts about synchronization tools.
- **Rules that the model ignores, and the size of the context.** Several blog
  posts and one issue of Claude Code.
- **The security of skills of third parties.** See the incidents below.
- **Too many tools.** In the Hacker News discussion of sx, one commenter wrote
  "One more package manager will fix it. One more!", and two others wrote that
  git with a small script is enough.

### Use of several clients

- Stack Overflow, April 2026, about 1,100 respondents: 69 % use one agent and 33
  % use several. Copilot 61 %, Claude Code 51 %, Codex 20 %, Cursor 20 %
  ([post](https://stackoverflow.blog/2026/05/27/agents-on-a-leash-agentic-ai-remains-mostly-monitored-at-work)).
- Pragmatic Engineer, early 2026, about 900 to 1,000 respondents: 70 % use 2 to
  4 AI tools. The question covers tools in general, not agents.
- No survey was found that asks whether teams want one source for all clients.
  The signal is the number of synchronization tools and posts.

### Who pays, and for what

- **Tessl:** free publishing and installing. The paid items are evaluations,
  policies, the audit log, single sign-on and self-hosting. The registry holds
  about 3,000 skills, by the vendor.
- **JFrog:** a skills registry where a scan gates the install, with roles and
  promotion between stages. No price and no customer were found.
- **Sleuth:** sx is open source; the hosted product adds targeting and usage
  tracking.
- No usage number of any of them could be verified.

### Incidents

- **ClawHub, the marketplace of OpenClaw**, disclosed on 2026-02-01: 341
  malicious skills at first, up to 1,184 in later counts. An audit by Snyk of
  about 4,000 skills found 76 confirmed malicious skills. Publishing needed only
  a GitHub account older than one week.
- No documented incident through a Claude Code plugin marketplace or through a
  rules file was found.

### Needs with independent evidence

1. Shared content that does not drift between repositories and teams.
2. Trust in, and review of, the skills of third parties.
3. Content that does not drift between clients. No survey supports this one.

Needs that only vendors state: discovery by task, usage analytics, evaluations
and promotion between stages. No practitioner who asks for these was found.

## Adoption numbers

**Source:** the GitHub interface, the npm and PyPI download interfaces and
crates.io, read on 2026-12-21. Five numbers were read a second time by hand: the
monthly downloads of `skills` and `rulesync`, and the file counts for the Agent
Plugins schema, the Claude Code marketplace file and `skills-lock.json`.

**Limits:** a download count includes CI and mirrors, so it is higher than the
number of users. A count of the GitHub code search is approximate. A file name
such as `apm.yml` or `sx.toml` can match a file of another tool.

### Tools

| Tool         | Stars  | Downloads per month                  | Releases in 90 days |
| ------------ | ------ | ------------------------------------ | ------------------- |
| `npx skills` | 44,528 | 20,118,146 (npm)                     | 14                  |
| Rulesync     | 1,752  | 1,725,641 (npm)                      | 78                  |
| Ruler        | 3,026  | 823,160 (npm)                        | 2                   |
| APM          | 4,634  | 463,086 (PyPI)                       | 22                  |
| Tessl CLI    | 71     | 21,955 and 14,319 (two npm packages) | not determined      |
| sx           | 319    | not determined                       | 1                   |
| upskill      | 0      | 144 in total on crates.io            | 13                  |

### Files in public repositories

| File                                        | Count     |
| ------------------------------------------- | --------- |
| `AGENTS.md`                                 | 1,443,840 |
| `CLAUDE.md`                                 | 1,144,832 |
| `SKILL.md` in `.agents/skills`              | 621,568   |
| `SKILL.md` in `.claude/skills`              | 564,224   |
| Files in `.claude/agents`                   | 339,456   |
| Files in `.cursor/rules`                    | 216,832   |
| `.github/copilot-instructions.md`           | 168,704   |
| Files in `.github/agents`                   | 168,192   |
| Files in `.claude/rules`                    | 123,392   |
| `SKILL.md` in `.github/skills`              | 115,712   |
| Files in `.github/instructions`             | 82,944    |
| `.claude-plugin/marketplace.json`           | 71,424    |
| `skills-lock.json` (`npx skills`)           | 60,544    |
| `.claude-plugin/plugin.json`                | 43,584    |
| `plugin.json` with the Agent Plugins schema | 25,760    |
| `.codex-plugin/plugin.json`                 | 8,336     |
| Files in `.rulesync`                        | 7,344     |
| `gemini-extension.json`                     | 6,576     |
| `.cursor-plugin/plugin.json`                | 4,856     |
| `apm.yml`                                   | 4,600     |
| `apm.lock.yaml`                             | 1,296     |
| `tessl.json`                                | 312       |
| `.upskill-lock.json`                        | 0         |

### Reading

- **Hand-written files are the large majority.** `AGENTS.md` and `CLAUDE.md`
  each exceed one million files.
- **`.agents/skills` holds more skill files than `.claude/skills`.** The shared
  location is in real use.
- **`npx skills` is the one managed tool at large scale.**
- **Plugin manifests are common.** The Claude Code marketplace file is in about
  71,000 repositories. The Agent Plugins schema is in about 26,000 `plugin.json`
  files, eight months after the first commit of its repository.
- **The files of the managed tools are 100 to 10,000 times less frequent** than
  hand-written files. `apm.yml` has 4,600 files and `AGENTS.md` has 1.4 million.
- **Rules folders are in use:** `.cursor/rules`, `.claude/rules` and
  `.github/instructions` hold between 80,000 and 220,000 files each.

## What users of the clients ask for

**Source:** the issue trackers of `anthropics/claude-code`,
`github/copilot-cli`, `openai/codex`, `anomalyco/opencode` and
`microsoft/vscode`, searched by keywords and sorted by reactions. The counts are
thumbs-up reactions, read from the GitHub interface on 2026-12-21. The counts of
five issues were read a second time by hand.

**Limits:** a keyword search can miss issues. The replies of maintainers were
read for about 30 issues.

| Theme                                 | Strongest issues                                                                                                                                                | State                                                             |
| ------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------- | ----------------------------------------------------------------- |
| One configuration for several clients | Claude Code #6235 "Support AGENTS.md", 5,197 reactions. Claude Code #31005 "`AGENTS.md` and `.agents/skills/`", 544. Codex #12115 nested `AGENTS.md`, 131.      | #6235 closed as completed on 2026-08-17. #31005 and #12115 open.  |
| Rules and agents in a plugin          | Claude Code #14200 "Add rules support to Plugins", 118 reactions, 41 comments, no reply of a maintainer on the issue. Codex #18308 "Add Agents to Plugins", 76. | Open.                                                             |
| Sharing in a team or an organization  | Claude Code #28729 "a repository as the source of organization skills", 104. Claude Code #48322 shared routines, 84. VS Code #291685 and #301181, 30 together.  | VS Code shipped an answer in December 2026. Claude Code open.     |
| Rule activation and scope             | Codex #34002 `.codex/rules/` with a path scope, 28. Claude Code #26489 parent folders, 51. VS Code #270160, 25.                                                 | Mostly open.                                                      |
| Versions, pins and updates            | Automatic update: Claude Code #10265, 65; Copilot CLI #1709, 30. Pin of a version: Claude Code #63986, 7. No lockfile issue above 5.                            | Automatic update shipped. Pins and lockfiles have little demand.  |
| Global scope and project scope        | Several issues below 20 reactions.                                                                                                                              | Scattered.                                                        |
| Security and trust                    | Issues about plugins, skills and hooks below 20 reactions.                                                                                                      | Users report trust prompts as friction, not as a missing control. |
| Authoring and tests                   | Claude Code #9716 "the assistant does not know its skills", 75. No request for evaluations.                                                                     | About discovery defects.                                          |

### Reading

- **The largest demand by far is one configuration for several clients.** The
  request for `AGENTS.md` in Claude Code has more reactions than all other
  issues of this table together.
- **A rule in a plugin is the strongest demand that no client answers.** The
  request is one year old and has no answer on the issue. Users publish
  workarounds, one of which is a hook plugin that loads the `rules/` folder of
  every plugin.
- **Users of the clients ask for automatic updates, and not for pins or
  lockfiles.** This differs from the users of the installer tools, who ask for a
  restore from a lockfile.
- **Demand for security controls and for evaluations is low** in these trackers.
- **The clients served some demands in the last six months:** automatic update
  of plugins in Claude Code and Copilot CLI, marketplaces of third parties in
  Codex, and sharing in an organization through plugin marketplaces in VS Code.

## What users of comparable tools ask for

**Source:** the issue trackers of `microsoft/apm`, `sleuth-io/sx`,
`dyoshikawa/rulesync`, `intellectronica/ruler`, `vercel-labs/skills`,
`agentskills/agentskills` and `agentplugins/agent-plugins-spec`. Issues written
by the maintainers of each tool are excluded. Reaction counts are exact. The
count per theme uses the 75 outside issues with the most reactions.

**Limits:** themes were assigned from titles. Discussions were not read. Most
reactions are in the tracker of `npx skills`, which weights the totals toward a
tool that installs skills only.

### Per tool

- **`npx skills`:** almost all issues come from outside, with about 490 authors
  in three months. The top requests are private repositories (82 reactions), a
  command that restores an install from the lockfile (58 and 50), and versions
  (32, open). A fetch of a credential that raised security alerts had 33
  reactions and was fixed.
- **Agent Skills specification:** the request with the most reactions of all
  trackers is a standard folder for skills (272 reactions, 100 comments, open
  and not resolved).
- **APM:** about 90 % of recent issues come from one maintainer. About 170
  outside authors in three months. The outside requests are more clients, the
  place where files are written, name collisions, and marking of generated
  files. The maintainer answers almost all and releases quickly.
- **Rulesync:** outside issues are mostly defects in what the generation writes
  or deletes: hand-written rule content lost in global mode, deleted MCP
  entries, stale files. Also declarative sources and a lockfile.
- **sx:** filters on the consumer side and a project manifest (four issues,
  open), more clients, and defects where an install overwrites or leaves old
  files.
- **Ruler:** selection of skills per agent, and a merge of global and local
  configuration.
- **Agent Plugins specification:** 19 issues, on remote MCP servers, a
  marketplace index, dependencies and MCP authentication.

### Themes, by evidence

| Theme                                           | Issues in the top 75 | Reactions                         |
| ----------------------------------------------- | -------------------- | --------------------------------- |
| Versions, lockfile, updates                     | 21                   | about 470                         |
| Global scope, project scope and install paths   | 18                   | 556, or 284 without the top issue |
| More clients                                    | 8                    | 120                               |
| Team use: private sources, monorepos, discovery | 6                    | 136                               |
| Governance and security                         | 2                    | 47                                |
| Plugins and marketplaces                        | 3                    | 25                                |
| Rules: place, hand-written content              | 3                    | 24                                |
| Defects that overwrite or delete files          | 0                    | many issues with few reactions    |
| MCP configuration and secrets                   | 0                    | about 17 issues                   |
| Import from existing files                      | 0                    | few                               |
| Authoring help: lint, scaffold, evaluations     | 0                    | two issues                        |

### Reading

- **Three demands appear in more than one tracker:** an install that can be
  reproduced (restore from a lockfile, pins, versions); a selection or a
  manifest on the consumer side; and correct install paths for the global scope
  and for each client.
- **The largest complaints** are installs and updates that write to a place the
  user did not expect, a missing restore from the lockfile, and tools that
  overwrite or delete files that the user wrote.
- **No tool answers** dependencies between skills, or a record that a machine
  can read of what the tool wrote and may delete. upskill has the second in its
  lockfile.
- **Little outside demand was found** for governance, for import, and for
  authoring help. These were three of the proposals of the
  [synthesis](synthesis.md).

## What the repositories of upskill show

**Source:** the GitHub interface for `driftsys/upskill` and
`driftsys/metapowers`, read on 2026-12-21. The stars, the forks, the count of
issues from outside authors and the share of debt issues were read a second time
by hand.

**Limit:** this data shows public activity only. It cannot show a private use,
for example in a company or on another git host. The project owner knows the
real users; this section does not.

### Use that the public data can show

- **No star, no fork and no watcher** on either repository.
- **No issue and no pull request from an outside author.** upskill has 376
  issues, all from the maintainer. metapowers has 37 issues, all from the
  maintainer. Two comments come from outside accounts, one on each repository.
- **No public repository outside the organization** holds an upskill lockfile, a
  bundle manifest, or a reference to the metapowers marketplace.
- **Downloads of release binaries** are between 10 and 40 per release for the
  last ten releases, with one release at about 150. Most are the Linux x86_64
  build, which CI runners use. The CI of metapowers downloads a pinned release.
  The share of downloads by people was not determined.
- **Clones:** 875 clones from 214 distinct sources in the two weeks from
  2026-12-07. Clones include CI and the worktrees of the maintainer. Page views
  in the same period: 18.

The public data shows no user other than the maintainer.

### Where the effort goes

- upskill has 33 releases: about one every one or two days in November and
  December 2026, after four months with one release.
- Of the 280 issues opened since 2026-09-21, 196 are debt (70 %), 14 are bugs,
  51 are tasks and 16 are stories (6 %).
- The areas with the most issues, by words in the title: `update` (50), bundles
  (35), plugins (32), `add` (25), `pack` (21).
- In a sample of the 40 latest debt and bug issues, about 31 came from a review
  of code or of a pull request. Between 3 and 9 came from a run of the tool.
  None names a report of a user.

### Roadmap items and outside demand

The Codex adapter, the hook kind, the command kind, the catalog and the project
manifest each come from the maintainer. No outside request for any of them was
found.

### Reading

- The roadmap follows the plan of the maintainer and the findings of reviews. It
  has not yet been tested against a second team.
- Three quarters of the recent issues are debt and bugs that reviews found,
  mostly in the direct deployment commands `update` and `add`. This is the part
  of the product whose weight the [client study](synthesis.md) proposes to
  reduce.

## Reading across the sources

1. **The demand with the most evidence is content that works in several clients
   from one source.** It leads the client trackers, it is the reason for the
   synchronization tools, and one team with a public account chose a design for
   two clients.
2. **Teams that share content at scale use a plugin marketplace in a git
   repository.** The clients built this, and two documented teams use it.
3. **A rule in a plugin is asked for and not served.**
4. **Reproducible installs and correct install paths are what the users of
   installer tools ask for.** upskill has the lockfile and the ownership check.
   It has no command that restores a project from the lockfile.
5. **Most teams write their files by hand.** Managed tools are a small part of
   public use, except the skills installer of Vercel.
6. **Little demand was found** for policy files, for scanners, for import, for
   evaluations and for authoring help. Vendors state these needs; users in the
   trackers do not.
7. **upskill has no visible outside user.** Its roadmap is not yet checked
   against a second team.
