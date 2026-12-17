---
id: "3742"
title: "The loop learns in its idle time: a retro on a sample of finished runs proposes tickets, a mistake seen twice is proposed as a check, and idle slots run hot-spot sweeps and deeper property runs"
type: feature
milestone: "Engine: studio"
tier: 2
model: opus-5.5 / gpt-6.1-sol
effort: high
status: todo
blocked_by: ["3708", "3732", "0003", "engine#3758"]
nick_input: none
completed:
---

# 3742 — The loop learns in its idle time

> Moved from Shuyi Engine on 2026-12-12 (engine ticket 3758). `shuyi work`
> reads `shuyi-crew`; `crates/work` reads `crates/shuyi-crew-plan`; an
> engine ticket is `engine#NNNN`. In the text below, a bare id that is
> neither a moved 37xx ticket nor one of this repository's is the
> engine's, and so is an `ADR-NNNN`.

## Context

The `retro` skill runs only when Nick asks for one, over about a hundred
merged PRs with about twenty reviewers. Between retros, a correction
Nick makes is often saved in one harness's private memory, where no
other session or harness sees it. The memory index today holds several
near-duplicate entries saying the same thing about local gates.
`AGENTS.md` rule 14 says a sentence is not a guard.

Ticket 2925's report (`docs/research/2925-skills-as-glue.md`, rows 50,
69, 70 and 73) found the same habits in several collections, all MIT:

- Matt Pocock's retro and chief-of-staff skills;
- gstack's learn and retro skills;
- Lauren Tan's reflect and correct skills;
- Everything Claude Code's session evaluation.

In our own words:

- look back over a sample of finished runs, failed runs first, and
  propose, never apply;
- move a mistake made twice to the strongest guard that works: the
  design, a type, a lint whose message names the right thing, a test,
  and prose only for judgement;
- use idle time to look for code worth deepening, and record why a
  candidate is refused.

Nick chose it on 2026-12-03 (`docs/decisions.md`, *which of others'
agent habits the studio's loop takes*). He also said self-checks on
every ticket waste tokens, so this ticket samples runs and uses idle
slots, and never adds work to every ticket.

Amended on 2026-12-13 after "Unhobbling agent harnesses" (claude.dev
blog, 2026-12-08): rules written for an earlier model's mistakes
over-constrain a newer one, and Claude Code cut most of its system
prompt with no loss. A retro that can only add lines ratchets the
prompts up. The retro already asks "what instruction made no
difference", so that answer now has a path: a ticket that removes or
shortens the line. And a repeated mistake becomes prose only when no
check can express it, as rule 14 and the habit above already say.
A third pass the same day, against Anthropic's shared skills
(`anthropics/skills`, commit c82f95b), found three more:

- **The retro grades the worker's own account.** It reads the ticket,
  diff, report and CI, but not the transcript, the record of what was
  called, where repeated failing calls and workarounds show
  (`claude-api/shared/evals/eval-audit.md` §2, full trajectories;
  `claude-api/shared/harness-audit.md` step 1). Claude Code deletes
  local transcripts after its cleanup period, so a run sampled later
  may have none.
- **Plumbing read as a defect.** "Failed runs first" takes in a run
  that ended on an API error or a usage limit; 3708's closed outcome
  set now names those (`errored`, `capped`) apart from a failure
  (`claude-api/shared/evals/build-eval.md` step 3).
- **"No difference" from a round that never reached the line.** A round
  whose brief never loaded the changed file reports no difference, and
  a removal would cite it (`claude-api/shared/harness-audit.md` step 7,
  `claude-api/shared/prompt-audit.md` step 7). 0012 now records which
  changed files a round exercised, and its decision rule says when a
  round can't tell.

## Nick input

None. He picks which proposed tickets get written, as in every retro.

## Scope

**Touches:** `crates/shuyi-crew/src/retro.rs`, `crates/shuyi-crew/src/config.rs`, `crates/shuyi-crew/src/store.rs`, `crates/shuyi-crew/schemas/journal-event.v1.json`, `.claude/skills/conduct/SKILL.md`, `.claude/skills/conduct/references/retro.md`, `docs/shuyi-crew-ron.md`, `crates/shuyi-crew/tests/retro.rs`

**In:**
- **A sampled retro item.** About one in five finished runs is
  sampled, from 3708's run records, failed or reworked runs first;
  runs that ended `errored` or `capped` (3708) are counted apart and
  are not read as failed. The
  conductor queues a `retro` item for it only when a slot is idle. The
  item reads the run's ticket, diff, report, CI and transcripts, and
  asks:
  - what pointer was missing;
  - what check would have caught the mistake;
  - what instruction made no difference;
  - which tool cost the most.

  Its output is proposed tickets, filed only after the user picks them
  (as the `retro` skill does), or an explicit "nothing this time".
  Findings are stated as counts over the sampled runs ("3 of 5 runs
  retried the same failing command").
- **Transcripts kept for a sampled run.** When a run is sampled, the
  transcripts of its sessions (the paths or ids in 3708's `usage`
  events) are copied under `<git common dir>/shuyi-crew/runs/<start
  id>/`: local, never pushed, under a size cap in `shuyi-crew.ron`;
  a copy cut at the cap says so. A transcript already gone is named as
  missing in the retro.
- **A mistake seen twice.** When a sampled retro finds a correction that
  an earlier retro, `decisions.md` or a memory note already holds, it
  proposes the strongest guard that fits: a check, a lint, a test or a
  type. A line in `AGENTS.md` or a skill is proposed only for a
  judgement call that none of those can express, and the line says when
  it applies and why (rule 14: a sentence is not a guard). A correction
  held in one harness's memory is proposed for the shared files.
- **An instruction that made no difference.** When two sampled retros
  flag the same instruction (a line of a skill, `AGENTS.md`,
  `tickets/TEMPLATE.md` or the conduct brief) as making no difference,
  the retro proposes a ticket that removes or shortens it. Where an eval
  arm can compare score and cost before and after (3717, or 0012's
  candidate arm), the proposed ticket names that round, and only a
  round that exercised the line's file (0012's `not exercised`) and
  whose verdict on the removal under 0012's decision rule is `better`
  (equal quality at lower cost counts, by that rule). A `worse` verdict
  from a round that exercised the file is evidence against the removal
  and is named as such; one from a round that didn't, `inside
  noise: can't tell` and an `unscored` round (0012) support nothing
  either way. A line that applies
  only under a condition cites a round as evidence, for or against,
  only when the round shows a candidate-arm run reached that condition
  (0012; a `main` run reaching it doesn't count);
  otherwise its exercise is stated as unknown. The
  repository's rules that are boundaries or Nick's decisions (`AGENTS.md`
  rules 1 to 9 and the rules from Shuyi Engine) are never proposed for
  removal; their wording may be. Nick still picks what is filed.
- **Idle-slot items**, at most one per idle window, only where off-course
  work is allowed: no course is set, or the course runs with `--fill`
  (3732), and a slot is free with nothing ready:
  - a hot-spot sweep: the most-changed files of the last month (git
    history), each judged by whether deleting its module would remove
    complexity or just move it, filed as one proposed ticket of ranked
    candidates, and a refused candidate recorded with its reason;
  - a deeper property run: the touched crates' property tests with
    `PROPTEST_CASES` raised tenfold. A new failure is filed as a bug
    ticket whose guard is the shrunk case.
- **The deeper run always sets `SHUYI_SEARCH_SCALE=10`**; this ticket
  owns setting it, and `engine#3738` owns reading it, in the engine.
  A test of Shuyi Crew's own shows the deeper run sets it. **Either
  order with `engine#3738`:** if `engine#3738` is done, the engine's
  invariant checks in the deeper run search ten times further, which
  the recorded run shows. If not, nothing to do (the engine reads the
  variable when `engine#3738` lands).
- **Each habit names its measure** (3716, 3717): the run records count
  the retro items, the tickets they proposed and the ones picked, and
  the total size in bytes of the prompt and skills the workers read, so
  a later eval can say whether the sampling earns its cost and whether
  the prompts grow.
- The `conduct` skill (Shuyi Crew's own), with the retro item's brief.
  The engine's `retro` skill is the engine's, and this ticket doesn't
  change it.

**Out (do not do):**
- Pruning a harness's private memory: it is per machine, and the
  user-level `consolidate-memory` skill does it.
- A watcher or a daemon (ADR-0187 §8): everything here runs as a queued
  item on the conductor's own tick.
- A review of every ticket: Nick's call of 2026-12-03.

**Estimated size:** about 800 lines (code 300, tests 300, skills and
docs 200).

## Implementation steps

1. The sampling rule over run records; the `retro` item kind; its
   brief.
2. The "seen twice" lookup against earlier retros, decisions.md and
   memory notes.
3. The two idle-slot item kinds, one per idle window, under 0003's cap.
4. The counts in the run records.
5. The `conduct` skill.
6. A recorded run: a course with idle slots, in the completion notes.

## Acceptance criteria

- [ ] With five finished runs, one of them failed, the failed run is
      the one sampled.
- [ ] With five finished runs, one `errored` and one failed, the
      failed run is sampled first and the `errored` one is counted
      apart.
- [ ] A sampled run's transcripts are copied under its `runs/<start
      id>/` folder, nothing under it is pushed, and a copy past the cap
      says it was cut.
- [ ] A proposed removal ticket names no round that reports the line's
      file as `not exercised`, and cites as support only a `better`
      verdict: a fixture round that exercised the file with a `worse`
      verdict is named as evidence against, and one `inside noise:
      can't tell`, or a `worse` from a `not exercised` round, as no
      evidence.
- [ ] No retro or sweep item is queued while any item is ready.
- [ ] A retro item ends in proposed tickets or "nothing this time", and
      files none on its own.
- [ ] A planted correction seen twice yields a proposed check, not a
      prose line, when a check can express it.
- [ ] A planted instruction flagged "made no difference" by two
      sampled retros yields a proposed removal ticket that names a
      before/after round (score and cost); an `AGENTS.md` boundary rule
      flagged the same way yields none.
- [ ] The run records carry the size of the prompt and skills read.
- [ ] A deeper property run that finds a planted failure files a bug
      ticket naming the shrunk case.
- [ ] `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`,
      `cargo test --workspace` and `cargo deny check` pass.

*(On the move from the engine: its criteria for the engine's book, skill
pack and guides were dropped, as Shuyi Crew has none of them, and its
`run-gates` line became Shuyi Crew's checks.)*

## Tests required

- Unit: the sampling order, `errored` and `capped` apart; the
  idle-slot rule; the removal ticket's round check.
- Integration: a sampled run's transcript copy and its cap.
- Integration: in a temporary repository, a planted failing property
  found by the deeper run.

## Completion notes
