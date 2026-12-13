---
id: "0012"
title: "A candidate arm measures a Shuyi Crew change before it lands: the conductor at a named commit against main's, on a small brief of Crew's own, with score and cost on the PR"
type: feature
milestone: "Engine: studio"
model: opus-5.5 / gpt-6.1-sol
effort: high
status: todo
blocked_by: ["3717"]
nick_input: setup
completed:
---

# 0012 — A candidate arm measures each Crew change

## Context

"Unhobbling agent harnesses" (claude.dev blog, 2026-12-08) says to
validate each cut to a prompt or a part with an eval that compares
score and cost before and after. Unhobbling Shuyi Crew is a series of
such cuts: 0011 loosens the ticket steps, 3706 turns a refusal into a
warning, 3708 changes when a worker is replaced, 3730 changes when a
session reads its inbox, and 3742's retro will propose removing lines
that made no difference.

3717 runs the long brief with three arms per harness, and its rows now
carry cost beside score. But it can't attribute a change to one Crew
edit: its arms vary the conductor, the skills and the packs together,
and nothing starts a round when Crew changes its own skills or rules.
3768 starts rounds on harness releases and monthly only. A long brief
is also too costly to run on every prompt change.

Amended on 2026-12-13, a second pass against the post's prompt-audit
and harness-audit docs:

- Whether a PR touches a skill or a rule follows from its file list, so
  a label its author must remember to add skips the eval with no signal
  when forgotten (prompt-audit: a sentence is not a guard). A path
  filter starts the round instead.
- A round runs PR-head code with a subscription credential in a public
  repository's CI. That is safe only for this repository's own
  branches, never for fork code, and storing the credential is account
  setup, which is Nick's (the floor).
- Effort is a per-model setting. The tickets' levels (mostly `high`)
  came over from the engine with no recorded sweep, and the Opus 5.5
  section of Anthropic's model-migration guide says Opus 5.5's API
  default is `medium`, to set effort explicitly, start at `medium` and
  test the neighbouring levels rather than carry an older model's
  setting over, and keep `xhigh` and `max` for measured gains. So the
  arm runs an effort sweep, and no value changes before it.

## Nick input

**Setup**, only if 3717 hasn't already stored what a CI round needs.
Rounds run on Nick's subscription (`docs/decisions.md`, 2026-11-28: no
token budget questions), never on his machine (3717). If the rounds run
in this repository's CI, Nick stores the subscription credential as a
GitHub Actions secret of `ibasho-corp/shuyi-crew` scoped to one
environment (`eval`), used by the candidate-arm job alone. The ticket
lists the exact steps once 3717 has settled where the runs execute.

## Scope

**In:**
- **A `candidate` arm** in 3717's arm config: the conductor and skills
  at a named Shuyi Crew commit, against the same at `main`'s commit, on
  the same brief, harness version and model, k >= 3 runs each. Its
  result is the score and cost deltas (3717's columns: tokens, time,
  tool calls, turns) with the spread.
- **A small brief of Crew's own**: a few tickets of a fixture
  repository, sized so one round of both commits fits well inside one
  scheduled CI job, with a grader that checks its acceptance lines.
  It is a fixture of this repository's, not the engine's.
- **Rounds start from the PR's files.** A workflow with a `paths:`
  filter (`.claude/skills/**`, `AGENTS.md`, `tickets/TEMPLATE.md`, the
  conduct brief, and the files of a part whose ledger entry has a
  `model_assumption`, 3768) starts a round of the candidate arm (the
  PR's head against `main`) on a PR from a branch of this repository.
  A `needs-eval` label starts one on any other same-repository PR, and
  a `no-eval` label opts a PR out. The round posts its deltas, the
  capped share included (3717's outcome column), as one comment on that
  PR. It is advice: no check fails a PR on it, and no merge waits for
  it.
- **Where the round runs, and its secret.** It defers to wherever 3717
  settled the runs. In this repository's CI it runs on `pull_request`
  only for PRs whose head is a branch of this repository, never on
  `pull_request_target` and never with fork code, and the credential is
  a secret of one environment that only the round's job uses. A fork PR
  starts nothing.
- **An effort sweep.** The arm can run one brief at `medium`, `high` and
  `xhigh` on Opus 5.5, k >= 3 each, scored on cost per completed task
  and the capped share. Its first sweep covers the workers' effort and
  the validator's and retro's fixed efforts (3708). The result is
  recorded as the effort's provenance in `tickets/README.md`; the
  template's default effort or a ticket's effort changes only on that
  result. The default model pair is 0011's, and the sweep doesn't
  measure it.
- **3768's rounds may reuse the arm**: an ablation of a part is a
  candidate commit with that part's `off_switch` set.

**Out (do not do):**
- A merge gate on cost or score: the deltas are information.
- Changing 3717's three arms or its long brief.
- Running any round on Nick's machine.

**Estimated size:** about 700 lines (code 300, the fixture brief and
grader 250, tests and docs 150).

## Implementation steps

A suggested plan.

1. The `candidate` arm in 3717's arm config.
2. The small brief and its grader.
3. The label's workflow and its PR comment.
4. One round on a real change (0011's, or the first open PR with the
   label), in the completion notes.

## Acceptance criteria

- [ ] A round of the candidate arm on two fixture commits reports the
      score and cost deltas, with k >= 3 and the spread.
- [ ] One round of both commits on the small brief fits in one
      scheduled CI job.
- [ ] A fixture same-repository PR touching `.claude/skills/**` starts a
      round with no label; one labelled `no-eval` starts none; a fixture
      fork PR starts none; no check fails on any of them.
- [ ] The workflow has no `pull_request_target` trigger, and the
      credential is read only by the round's job.
- [ ] One effort sweep (`medium`, `high`, `xhigh`, k >= 3) is recorded
      with cost per completed task and capped share, and its result is
      the effort's provenance in `tickets/README.md`.
- [ ] One recorded round on a real Crew change is in the completion
      notes, with its score and cost before and after.
- [ ] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- Unit: the candidate arm's config (two commits, one brief, one
  harness version); the deltas from a fixed results file.
- Integration: the workflow on fixture events: a same-repository PR
  touching a skill, one with `no-eval`, one with `needs-eval` and no
  matching path, and a fork PR.

## Completion notes
