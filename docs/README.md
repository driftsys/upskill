# Documentation map

Start with the [user guide](book/SUMMARY.md) to use upskill, or the
[concern reference](topics/README.md) to understand its contracts and
architecture.

| Location                                             | Purpose and authority                                                   |
| ---------------------------------------------------- | ----------------------------------------------------------------------- |
| [Book](book/SUMMARY.md)                              | Published user guidance and concern reading sequence.                   |
| [Topics](topics/README.md)                           | Canonical contracts and implemented architecture, organized by concern. |
| [Tool specification](specification/specification.md) | CLI behavior and compatibility links to concern contracts.              |
| [ADRs](adr/README.md)                                | Decisions and rationale; only Accepted decisions are binding.           |
| [Technotes](technotes/README.md)                     | Informative research and validation evidence.                           |
| [WIP](wip/README.md)                                 | Designs and plans of planned or active work.                            |
| [Archive](archive/README.md)                         | Completed or superseded working documents and provenance.               |

Requirements and architecture share a concern document but remain separate
sections. The portable content format retains its Draft status.

The book publishes canonical sources through includes and reference chapters.
Research, working documents and archive assets remain outside publication.
Previous design and specification paths retain compatibility entrypoints;
published chapter URLs and historical specification anchors remain available.

See [Contributing](../CONTRIBUTING.md#documentation-lifecycle) for maintenance
and verification. Current planning remains in the [Upskill roadmap](roadmap.md),
with the released MVP and plugin distribution for Claude Code and Copilot CLI,
then the remaining plugin work, the Agent Plugins output with the Codex adapter,
and additional customization management afterward. Planned scope remains
separate from implemented contracts.

The [compatibility inventory](compatibility.json) preserves historical section
anchors and schema file hashes from the consolidation baseline. Documentation
checks enforce it alongside rendered links and schema manifests. The raw
evidence of 28 obsolete trials, and its hashes, were removed from `main` on
2026-11-13; that evidence is on the branch `archive/lifecycle-2026-11`.
