# Evaluations

This note records how other tools measure whether a skill changes the behaviour
of an agent. It draws on the notes for [Tessl](tessl.md) and [sx](sx.md). See
the [evidence snapshot](README.md#evidence-snapshot) for the limits.

## Tessl

Tessl has two kinds of evaluation.

### Review

- A score from 0 to 100 for one skill, computed on the Tessl server.
- Three parts: validation against the Agent Skills specification
  (deterministic), the description (judged by an LLM), and the content (judged
  by an LLM).
- Commands: `tessl review run`, `view`, `list`, `retry` and `fix`. `--threshold`
  and `--json` make the review usable in CI.
- `tessl review fix` runs a loop that improves the skill.
- A custom rubric is possible with a reviewer plugin, on a paid plan.

### Scenario evaluation

- A scenario is a folder `evals/scenario-N/` with up to three files:
  - `task.md`: the task. It is the only file that the agent sees.
  - `criteria.json`: a weighted checklist. The categories are INTENT, DESIGN,
    MUST_NOT, MINIMALITY, REUSE, INTEGRATION and EDGE_CASE.
  - `scenario.json`: optional fixtures and setup.
- `tessl scenario generate` creates scenarios on the server from a skill, or
  from commits and pull requests of a repository, with the context files
  removed.
- `tessl eval run ./plugin` runs each scenario with the plugin and without it. A
  judge scores both runs. The output has the score per check, the averages and
  the difference.
- `-n` repeats a run. `--variant-json` compares models, agents or two versions
  of a skill.
- `--skip-forced-context-activation` measures whether the agent loads the skill
  without a prompt to do so.
- Runs execute in the Tessl cloud. A self-hosted option on Kubernetes needs the
  Enterprise plan.
- Runs cost credits. The Free plan has 1,000 credits per month.

### Policy on evaluation

A publish policy can require a minimum review score. Each skill of a plugin must
meet it. An average is not accepted.

## sx

- Benchmarks compare a task with the skill and without it. Results are stored in
  `.sx/benchmarks` in the vault.
- Quality scores are from 0 to 100 and are stored in `.sx/quality`.
- Both are run by extensions of the desktop application. No CLI command for them
  was found.

## Other tools

APM, Rulesync, Ruler and the skill installers have no evaluation.

## State of upskill

- The skill `upskill-evaluating-prompts` describes a test cycle for rules,
  skills and subagents: a failing test first, then the content, then refinement.
- `just smoke` lists test cells, and `just smoke --run` makes paid model calls.
- upskill has no command that evaluates a skill for an author.

## Options for upskill

- **A local evaluation command.** It would run a task with the item and without
  it through the client that the user already has, and report the difference. No
  cloud service and no credits would be needed. This space is open: Tessl
  requires its cloud, and sx requires its desktop application.
- **A deterministic check first.** `lint` can already validate against the
  format specification. A check against the Agent Skills specification would
  give the deterministic part of a review at no model cost.
- **A scenario format.** The three-file scenario of Tessl is a candidate to read
  or to write, so that a team can move scenarios between tools.
- **An activation test.** A test that the agent loads a skill without a prompt
  would address the most common failure of a skill, which is that it does not
  activate.
- **A threshold at release.** `pack` could refuse a bundle when an evaluation is
  below a threshold. This depends on the first option.

Evaluation is the part of the upskill vision that concerns the maintenance of
skills. It is also the evidence for the claim that a mix of kinds augments an
agent better than one kind alone.

These are options, not decisions. The [synthesis](synthesis.md) lists them with
the other ideas.
