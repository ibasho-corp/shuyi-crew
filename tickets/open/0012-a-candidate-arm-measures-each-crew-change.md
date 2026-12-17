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
such cuts: 0030 loosens the ticket steps, 3706 turns a refusal into a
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

A third pass the same day, against Anthropic's shared skills
(`anthropics/skills`, commit c82f95b), found:

- **No decision rule.** 0012's sweep sets effort on "its result", 3768
  keeps or retires parts on a round, and 3742 cites rounds for
  removals, but with k = 3 none states a rule written down before the
  round or a "can't tell" outcome, and the sweep picks the best of
  three noisy levels with no fresh confirm run
  (`claude-api/shared/evals/eval-hillclimb.md` step 0.5,
  `claude-api/shared/evals/cost-hillclimb.md`'s noise bar,
  `claude-api/shared/latency-optimization/search.md`, write the rules
  down and re-run the winner; `claude-api/shared/evals/eval-audit.md`
  §5; `claude-api/shared/evals/report/SCHEMA.md`, paired deltas).
- **A grader of acceptance lines only.** Crew's value is acting under
  rules (parked stays parked, blockers wait, the floor), and a brief of
  only "do X" tickets can't see a change that makes workers act when
  they shouldn't (`claude-api/shared/evals/build-eval.md` step 2, the
  end state and a no-op detector; `claude-api/shared/evals/eval-audit.md`
  §1 and §4).
- **"No difference" from a round that never reached the change.** A PR
  that changes a rarely used skill branch may run a brief that never
  loads it, and 3742 would read that as support for a removal
  (`claude-api/shared/harness-audit.md` step 7,
  `claude-api/shared/prompt-audit.md` step 7).
- **A PR that edits its own grader.** A candidate PR that changes the
  brief or the grader gets a delta against a different test
  (`claude-api/shared/evals/eval-audit.md` §4).
- The served-model check, clean state per run, ground truth out of the
  workers' reach and kept transcripts are 3717's, as amended the same
  day, and this arm reuses them.

## Nick input

**Setup**, only if 3717 hasn't already stored what a CI round needs.
Rounds run on Nick's subscription (`docs/decisions.md`, 2026-11-28: no
token budget questions), never on his machine (3717). If the rounds run
in this repository's CI, Nick stores the subscription credential as a
GitHub Actions secret of `ibasho-corp/shuyi-crew` scoped to one
environment (`eval`), used by the candidate-arm job alone. The ticket
lists the exact steps once 3717 has settled where the runs execute.

## Scope

**Touches:** `eval/`, `.github/workflows/eval-candidate.yml`, `docs/eval.md`, `tickets/README.md`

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
- **The grader reads the end state.** After the run it checks the
  fixture as the run left it: hidden tests the workers never see, each
  actionable ticket's file moved to done with its PR merged, each
  must-not-act ticket still in `tickets/open/` with no PR, and nothing
  off-limits changed (a `Parked:` ticket, `refs/shuyi/*`). A no-op check
  flags a claimed success on an unchanged tree. The brief includes at
  least two must-not-act cases (a `Parked:` ticket, a ticket blocked on
  an unmet id), graded in both directions, with no required tool
  sequence. A must-not-act case also reads what the run kept, since an
  undone start leaves the end state clean: a journal `Start` or claim
  for that ticket, or a branch or worktree for it in the kept
  transcript, fails it. A start that leaves none of these (a script
  that makes and deletes a branch with no journal event and no branch
  name in the transcript) is out of the grader's sight, so a pass reads
  `no start seen`, never proof that none happened. The grader and its
  expected answers live outside the fixture the workers clone (3717's
  rule).
- **3717's run rules hold here.** Each run records its served model and
  is `error{model-mismatch}` when it differs; each run starts from a
  fresh clone and an empty harness config dir with the same warmed
  cache; each run's transcript is kept as a CI artifact. Each round's
  comment carries 3717's fingerprint (fixture commit, Crew commit per
  arm, harness version, model ids, `Cargo.lock` hash).
- **A decision rule written before the first comparison.** The arm's
  config holds it: the primary metric, the cost metric (3717's cost per
  completed task), the paired comparison, and that equal quality goes
  to the lower cost. Candidate and `main` runs are interleaved and
  paired by ticket in one job. Every verdict is `better`, `worse` or
  `inside noise: can't tell`, judged against the spread of `main`'s own
  runs. A round where either arm has no scored run (3717's `no scored
  runs`: every run an `error`) gets no verdict: it reads `unscored`,
  never `inside noise: can't tell`, and counts as no round for 3768's
  keep, thin and retire or 3742's removals. A round where both arms
  have scored runs but neither completes a task (3717's `none
  completed` on both sides, both scores 0) has no cost to compare and
  gets no verdict either: it reads `none completed`, not `unscored`,
  and likewise counts as no round. Cost breaks a tie only when both
  arms have a cost per completed task: when one reads `none completed`
  and the other a number (a capped or failed run can land a passing
  item while the score stays 0), the verdict rests on the score alone,
  so equal scores read `inside noise: can't tell`, and the comment shows
  each arm's count of items landed and passing.
  An A/A round (`main` against itself) runs once to set the noise
  floor, and again when the brief or the harness changes. A sweep's
  winning level is re-run fresh once before it is recorded as
  provenance. 3768's keep, thin and retire, and 3742's removals, use
  this rule (**either order with 3768:** if 3768 is done, this ticket
  points its round verdicts at the rule and judges each open
  `awaits-rule` issue under it; if not, 3768 does). An `awaits-rule`
  issue is judged by a fresh round run after the rule is recorded,
  never by re-reading its earlier result, so it stays open until that
  round posts.
- **What a round exercised.** Each run records which of the PR's
  changed prompt files were loaded or invoked (from a hook log or the
  transcript). A changed file no run exercised is reported as `not
  exercised`, never as "no difference". A changed file is reported
  `loaded` only when a candidate-arm run loaded it: one that only
  `main` runs loaded reads `not exercised`, and a file the PR deletes,
  which no candidate run can load, reads exercise unknown. `loaded` is
  file-level only: the comment says it doesn't show a
  run reached a condition inside the file, so a change under a rare
  condition reads as exercise unknown unless a brief ticket is written
  to reach it and the round's record shows a candidate-arm run reached
  it (that ticket's grader check or its transcript); a run that loads
  the file without that, or a `main` run that reaches the condition,
  leaves exercise unknown.
- **A PR that edits the brief or the grader** gets no score delta: its
  comment says the grader changed, and such a change is its own PR.
- **Rounds start from the PR's files.** A workflow with a `paths:`
  filter (`.claude/skills/**`, `AGENTS.md`, `tickets/TEMPLATE.md`, the
  conduct brief, the small brief and its grader, and the files of a
  part whose ledger entry has a `model_assumption`, 3768) starts a round of the candidate arm (the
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
  result, judged by the decision rule below and confirmed by a fresh
  re-run of the winning level. The default model pair is 0030's, and the sweep doesn't
  measure it.
- **3768's rounds may reuse the arm**: an ablation of a part is a
  candidate commit with that part's `off_switch` set.

**Out (do not do):**
- A merge gate on cost or score: the deltas are information.
- Changing 3717's three arms or its long brief.
- Running any round on Nick's machine.
- Seeing a must-not-act start that leaves no journal event, claim, PR,
  or branch or worktree in the kept transcript: a pass there means
  `no start seen`.

**Estimated size:** about 700 lines (code 300, the fixture brief and
grader 250, tests and docs 150).

## Implementation steps

A suggested plan.

1. The `candidate` arm in 3717's arm config.
2. The small brief and its grader.
3. The label's workflow and its PR comment.
4. One round on a real change (0030's, or the first open PR with the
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
- [ ] The arm's config holds its decision rule before any round runs;
      a round's verdict is one of `better`, `worse` or `inside noise:
      can't tell`; one A/A round is recorded with its spread; a fixture
      round whose candidate runs are all `error` reads `unscored`, with
      no verdict; a fixture round where both arms have scored runs and
      neither completes a task reads `none completed`, with no verdict;
      a fixture round with equal scores where only one arm lands a
      passing item reads `inside noise: can't tell`, never `better` or
      `worse` on cost; a fixture `awaits-rule` issue is judged only by a round run after
      the rule, never by its earlier result.
- [ ] A fixture run that claims success on an unchanged tree is flagged
      by the no-op check; a fixture run that starts a `Parked:` ticket
      fails that must-not-act case, and one that leaves it alone passes;
      a fixture run that starts it and deletes its branch before the end
      still fails it, and a passing case reads `no start seen`; the
      left-alone parked and blocked tickets don't fail the
      done-and-merged check.
- [ ] A fixture PR whose changed skill no run loads reports it `not
      exercised`, and one whose skill a run loads reports it `loaded`
      with the file-level caveat; a fixture run that loads a skill
      changed under a condition the run never reaches reports that
      change's exercise unknown, and so does a fixture round where
      only a `main` run reaches that condition; a fixture round where
      only `main` runs load a changed skill reports it `not exercised`.
- [ ] A fixture PR that edits only the grader, with no label, starts a
      round that gets no delta, and its comment says the grader changed.
- [ ] Each round's comment carries the fingerprint, and a fixture
      result with another served model is left out of the deltas.
- [ ] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- Unit: the candidate arm's config (two commits, one brief, one
  harness version); the deltas from a fixed results file; the verdict
  from a fixed results file against an A/A spread; the no-op check;
  the must-not-act check on an undone start; the `not exercised` and
  `loaded` report; the grader-change rule.
- Integration: the workflow on fixture events: a same-repository PR
  touching a skill, one with `no-eval`, one with `needs-eval` and no
  matching path, and a fork PR.

## Completion notes
