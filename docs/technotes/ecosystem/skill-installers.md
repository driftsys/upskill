# Skill installers and registries

This note covers the tools that install skills only, the plugin marketplaces of
the clients, and the registries and scanners that concern security.

**Evidence:** web search results of 2026-12-03 and the comparison page of APM.
These tools were not read in depth, and none was run. Star counts and feature
lists are approximate. See the [evidence snapshot](README.md#evidence-snapshot).

## Skill installers

| Tool         | Owner                                                 | What it does                                                                                                                                                                                                                           | Limits                                                                |
| ------------ | ----------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | --------------------------------------------------------------------- |
| `npx skills` | Vercel                                                | Copies skills in the Agent Skills format into the folders of more than 40 agents. Commands: `add`, `find`, `list`, `update`, `remove`, `init`. The directory <https://skills.sh> lists public skills.                                  | Skills only. No lockfile for a team. Telemetry is on unless disabled. |
| `gh skill`   | GitHub CLI 2.90 or later, in preview since April 2026 | `install` with `--pin` to a tag or a commit. `publish` validates the skills of a repository against the Agent Skills specification and creates a GitHub release. Agents: Copilot, Claude Code, Cursor, Codex, Gemini CLI, Antigravity. | Skills only. Preview status.                                          |
| skpm         | community                                             | A fork of the Vercel tool with dependency resolution.                                                                                                                                                                                  | Small.                                                                |
| Skop         | community, Rust                                       | A skill manager with a Claude plugin marketplace.                                                                                                                                                                                      | Small.                                                                |
| jup          | community, Python                                     | Installs `SKILL.md` files.                                                                                                                                                                                                             | Small.                                                                |

upskill already works with skills.sh for search. See
[ADR-0005](../../adr/0005-skills-sh-ecosystem-interop.md).

## Plugin marketplaces of the clients

Claude Code, Copilot CLI and Codex each install plugins from a marketplace. A
marketplace is a git repository with a manifest that lists plugins.

- **Strengths:** versions, updates, namespacing of commands and skills, and
  activation per user or per project are handled by the client. Claude Code also
  resolves plugin dependencies.
- **Limits:** each client has its own format and its own settings. A plugin
  cannot carry rules that are always active. No client records which exact files
  a machine received.

## Registries and scanners for security

| Tool                        | What it does                                                                                                                                       |
| --------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------- |
| JFrog Agent Skills Registry | A governed registry for an enterprise. Its scanner combines signatures and an LLM that looks for prompt injection and unauthorized code execution. |
| Google Cloud Agent Registry | Scans skills and enforces the scan through Organization Policy.                                                                                    |
| Chainguard Agent Skills     | A curated set of hardened skills.                                                                                                                  |
| Snyk agent-scan             | Scans agent configurations, MCP servers and installed skills on a machine. Snyk also gives the security scores in the Tessl registry.              |
| NVIDIA SkillSpector         | An open-source scanner, released in May 2026. APM can require it by policy.                                                                        |

## Standards and research

- **Agent Skills specification:** <https://agentskills.io>. The format of
  `SKILL.md` that the installers share.
- **AGENTS.md:** <https://agents.md>. The shared root instruction file.
- **OWASP Agentic Skills Top 10:**
  <https://owasp.org/www-project-agentic-skills-top-10/>. The first three risks
  are malicious skills, supply chain compromise and overprivileged skills. MCP
  servers have a separate list.
- **Cloud Security Alliance, June 2026:** a research note states that no single
  scanner reliably finds every class of attack. It reports that Trail of Bits
  bypassed every scanner that it tested.
- **OWASP guidance:** scanning alone is not enough. A curated internal
  marketplace, version pinning and control of publishers remain necessary.

## What this means for upskill

- Installing one skill on one machine is a solved problem with three large
  vendors. upskill does not need to compete there.
- A skill that upskill produces must meet the Agent Skills specification, so
  that every installer can read it.
- The curated internal marketplace that OWASP recommends is what
  `upskill pack --catalog` produces.
- A scanner is an external tool to call, not a feature to build. The research
  shows that a scanner is one control among several.
