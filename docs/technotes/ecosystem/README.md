# Ecosystem studies

These notes study other tools that manage content for AI coding agents. The
purpose is to find design ideas that upskill can take, and to check the
direction of upskill against the alternatives.

The notes are informative. They record what the other tools document. They do
not record decisions. A decision belongs in an [ADR](../../adr/README.md).

## Evidence snapshot

- **Dates of reading:** 2026-12-02 and 2026-12-03. The APM notes were updated
  for v1.0.0 on 2026-12-21.
- **Method:** reading of each tool's public documentation, and for APM, sx and
  the rule tools, parts of the source code. Research subagents did most of the
  reading and reported with a label on each fact: documented, confirmed in
  source, or inferred.
- **Limit:** no tool was installed or run, except in the
  [interoperability trials](interop-trials.md) and the
  [hook trial](hook-rule-trial.md). A statement about another tool in the other
  notes is a statement about its documentation on the reading date.
- **Limit:** these tools release often. APM, sx, Rulesync and Tessl each
  published a release in the week of the reading.

## Notes per tool

- [APM](apm.md): Microsoft Agent Package Manager, a dependency manager with a
  lockfile and an organization policy.
- [sx](sx.md): Sleuth's package manager with vaults and scopes by repository,
  path, team and user.
- [Tessl](tessl.md): a commercial registry with evaluations of skills.
- [Rule sync tools](rule-sync-tools.md): Rulesync, Ruler and agent-rules-sync.
- [Skill installers and registries](skill-installers.md): `npx skills`,
  `gh skill`, the plugin marketplaces of the clients, and the security
  registries.
- [upskill](upskill.md): the upskill code, audited on the same criteria as the
  other tools.
- [Interoperability trials](interop-trials.md): runs of `npx skills`, `gh skill`
  and APM on the metapowers repository.
- [Trial of a rule delivered by a session-start hook](hook-rule-trial.md): runs
  of Claude Code and Copilot CLI with a rule in a plugin hook.

## Notes per client and on standards

Read on 2026-12-21, to see where the clients are going.

- [Claude Code](client-claude-code.md)
- [GitHub Copilot](client-copilot.md)
- [Codex](client-codex.md), with the output of a possible upskill adapter.
- [opencode](client-opencode.md)
- [Clients that upskill does not support](client-others.md): Cursor, Gemini CLI,
  Antigravity, Windsurf, Kiro and Cline.
- [Shared standards](standards.md): Agent Plugins, Agent Skills, `AGENTS.md`,
  MCP and OpenAPM.

## Notes per theme

- [Trial of the techniques to deliver a rule](rule-delivery-trial.md): runs on
  Claude Code, Copilot CLI and Codex for subagents, long sessions, size, path
  scope and hook trust.
- [Techniques to deliver a rule from a plugin](rule-delivery-techniques.md): the
  mechanisms per client, and a proposed trial.
- [Demand](demand.md): what users ask for, adoption numbers, and what the
  repositories of upskill show.

- [Rule delivery](rule-delivery.md): how each tool delivers rules, and what no
  tool solves.
- [Plugin import and export](plugin-import-export.md): how APM reads a Claude
  Code plugin, and which release formats upskill could write.
- [Governance](governance.md): policy, approval of executables, scanning and
  audit.
- [Evaluations](evals.md): how Tessl and sx measure the effect of a skill.

## Synthesis

- [Ideas to take](synthesis.md): the ideas from all notes, the tool each one
  comes from, and the change each one would make in upskill.
