---
id: "3717"
title: "The long-horizon eval runs real agents on a schedule, a plain harness against the same harness with Shuyi's conductor, and its brief joins the blind benchmark's table"
type: infra
milestone: "Engine: studio"
tier: 2
model: opus-5.6 / gpt-6.1-sol
effort: high
status: todo
blocked_by: ["engine#3716", "3708", "3706", "engine#2525", "engine#3433", "engine#3758"]
nick_input: none
completed:
---

# 3717 — The long-horizon eval, run

> Moved from Shuyi Engine on 2026-12-12 (engine ticket 3758). `shuyi work`
> reads `shuyi-crew`; `crates/work` reads `crates/shuyi-crew-plan`; an
> engine ticket is `engine#NNNN`. In the text below, a bare id that is
> neither a moved 37xx ticket nor one of this repository's is the
> engine's, and so is an `ADR-NNNN`.

## Context

Nick's answers of 2026-11-28 (`docs/decisions.md`, *the north star*),
as amended on 2026-12-02 (*the studio's layers serve the engine too,
and sessions talk while they work*), shape this ticket, and where its
text below says otherwise they win:

- **The studio is for games first, and its layers serve the engine
  too** (amended 2026-12-02). It is for every game made with Shuyi, and
  Nick tries it first on Visions of Shuyi's work; where a game's need and
  the engine's pull apart, the game's wins. The decision lists which
  layers serve the engine's own tickets.
- **Harnesses first, at tier 2.** It rides on the agent tools people
  already use (Claude Code, Codex, Cursor), through skills, MCP, and
  plugins and mods that change the harness's own UI and behaviour
  (3721). A Shuyi app of our own, Shuyi Studio (a working name), is the
  tier 3 north star (3718).
- **Four control levels:** `engineer`, `designer`, `director` (approves
  the vision at milestones, not each feel choice) and `one-shot`.
- **The floor**, at every level: money, accounts, publishing, licenses,
  and anything that leaves the machine (an upload, a push, a message).
- **Rule 1 holds per worker:** each worker works one ticket or item, one
  branch, one PR; one chat may conduct several at once, up to the
  user's agent count.
- **No token budget to ask about:** the runs use Nick's subscription.

The north star's targets (the engine's `docs/ROADMAP.md`) read three
tables: this one, 3432's and `engine#3433`'s. `engine#2525` runs a real
agent in the engine's CI within Nick's budget; `engine#3433` adds
follow-up prompts to 3432's blind benchmark. This ticket adds
`engine#3716`'s brief to both, with two arms per harness: the
plain harness, and the same harness with Shuyi's conductor and skills.
The difference between the arms is the only evidence that the studio
helps.

**A third arm, added 2026-12-11:** the same harness with Shuyi's
conductor, whose workers start from the engine's full reading list
(3513's files, about 66k tokens by 2923's recount) instead of 3706's
context pack (24,576 bytes). The two conductor arms share the harness,
its prompt and tools, the conductor and the skills, and differ only in
what each worker reads before it starts, so this pair measures that one
thing: whether a large reading list given up front costs points and
spend on our own work, as 3706 assumes.

It does not test Microsoft's Freehand finding ("Freehand: The Bitter
Lesson Comes to Agent Harnesses", arXiv 2612.02442, 2026-12-01) that a
harness's own prompt and tools cost frontier models 2.5 to 3.8 points
and 53 to 68% more spend: no arm here varies the harness's prompt or
tools alone, and the plain-against-conductor pair changes the
conductor, the skills and the packs together. The finding is only why
the question is worth asking. An arm that varies the prompt and tools
alone is 3766's to propose, with Freehand itself as the candidate.

**Either order with 3766:** if 3766 is done, also run the arms its PR
added to this ticket's scope (Gas Town, Freehand, as Nick picked); if
not, nothing to do (3766 adds the arms Nick picks to this scope, or
files a ticket for each if this one is done first).

**Either order with 3768:** if 3768 is done, take every open
`harness-change` issue labelled `awaits-eval` in Shuyi Crew's
repository: this ticket's first round runs on the harness versions they
name, with, for each issue whose part can be switched off in Crew's
config, one more arm, the conductor with that part off on that version,
as 3768 defines it; its result goes on each issue, which closes with
*keep*, *thin* or *retire* as 3768 says; if not, nothing to do (3768
starts later rounds itself from its issues).

**Cost beside score, amended 2026-12-13** after "Unhobbling agent
harnesses" (claude.dev blog, 2026-12-08): every cut to a prompt or a
part is validated by comparing score and cost before and after. A
results page that reports only scores can't show a cut that saves a
third of the tokens at the same score, or one that saves tokens and
loses points. "No token budget questions" settles who pays, not whether
cost is measured. So each row carries its cost, and k and the spread
are fixed. Running a round per Crew commit (a candidate arm against
`main`) is 0012's. A second pass the same day, against the post's
harness-audit doc ("record capped runs as capped"): the cuts these
rounds validate (3708's backstop, 3732's retry bound, 3719's spend cap)
are caps themselves, and 0012's brief must fit one CI job, so a run
stopped by a limit has to be told apart from one that failed, or a cut
that saves tokens by capping more runs reads as a gain.
A third pass the same day, against Anthropic's shared skills
(`anthropics/skills`, commit c82f95b), found the rest of that class and
four more:

- **Plumbing scored as a bad ticket.** An API error after retries, a
  harness crash, a grader crash or a served-model mismatch can only be
  written `failed` (`claude-api/shared/evals/build-eval.md` step 3's
  errors file and step 4's induced API error;
  `claude-api/shared/evals/eval-hillclimb.md` step 0.5, a harness error
  against a grader verdict; `claude-api/shared/evals/report/SCHEMA.md`).
- **"Cost per completed task" is undefined.** It doesn't say what the
  cost counts or what "completed" means, so a setting that caps or
  retries more can look cheaper (`claude-api/shared/cost-optimization.md`,
  `claude-api/shared/evals/cost-hillclimb.md`'s adoption gates).
- **The served model is assumed.** On a subscription the harness can
  serve another model (a fallback, a switch under usage pressure), and
  a substituted run reads as a score or cost delta
  (`claude-api/shared/evals/build-eval.md`, assert the served model;
  `claude-api/shared/evals/cost-hillclimb.md`, serving identity).
- **Runs share state.** Runs on one runner share the harness's config
  dir (user memory, plugins), the fixture's git common dir and a warm
  build cache, so an arm can win on leftovers
  (`claude-api/shared/evals/eval-audit.md` §2,
  `claude-api/shared/evals/eval-hillclimb.md`, pin the environment).
- **Ground truth in reach.** Nothing says where the grader and its
  expected answers sit relative to the workers
  (`claude-api/shared/evals/eval-audit.md` §4). And a surprising score
  can't be traced without a re-run, as no run keeps its transcript
  (`claude-api/shared/evals/report/SCHEMA.md`: every number leads to
  evidence).

The arms run on Nick's subscription, not on `engine#2525`'s API key and
its budget (ADR-0187 §7). `engine#2525` stays a blocker for its adapter
and grader code. Where the runs execute is this ticket's to settle
against each vendor's terms on the day.

## Nick input

None. Nick's answer of 2026-11-28 ("No token budget questions: the evals
run on Nick's subscription", `docs/decisions.md`, *the north star*)
settles the spend. How often a round runs is a technical choice.

## Scope

**Touches:** `eval/`, `xtask/src/eval.rs`, `.github/workflows/eval.yml`, `docs/eval.md`

**In:**
- The long brief as a run of `engine#2525`'s code, through the engine's
  own commands, each arm, k runs. The arms
  are three per harness: the plain harness; the harness with Shuyi's
  conductor and skills, its workers on 3706's context packs; and the
  same with the packs off, each worker reading 3513's full list.
- It runs in Shuyi Crew's scheduled CI, or locally on a machine other than Nick's (*Out*), on the brief and
  grader of `engine#3716`; the engine's CI never runs it.
- Its rows on a results page in Shuyi Crew's `docs/`, in 3432's
  columns, with `engine#3433`'s `follow_ups` and `minutes_to_design`,
  plus `engine#3716`'s scores. Each row also carries, where 3432's
  columns don't already: input, output and cache tokens, wall-clock
  time, tool calls and turns, per arm. Each arm runs k >= 3 times, and
  the page shows the median and the range.
- **An outcome per row:** `finished`, `failed`, `capped` or
  `error{class}`, and a capped row names the cap that stopped it: 3708's
  backstop, 3732's retry bound, a spend cap, or the CI job's time
  limit. A CI-job timeout marks the run `capped`, never `failed`.
  `error`'s classes are 3708's `errored` classes (`api`, `usage-limit`,
  `harness-crash`, `model-mismatch`, `tool`) plus `grader` for a grader
  crash, which is never a score of 0. Error rows are kept apart from
  scored rows, and each arm shows its error count beside its case
  count. The score is the share of scored runs (`finished`, `failed`
  and `capped`) that are `finished` and passed by the grader, so a
  failing or capped run lowers it; only `error` runs leave the
  denominator. The page shows each arm's capped and error shares beside its score and
  its cost per completed task.
- **Cost per completed task, defined.** The numerator is the tokens
  (input, output and cache, each summed) of every session an item
  spawned: successors, sub-agents, retries, and capped and errored
  attempts; the session count is shown beside it, never as the cost.
  The denominator is items landed and passing the
  grader. With none landed and passing, it reads `none completed` (the
  numerator still shown), never a number; with every run an `error`,
  the score reads `no scored runs`, never 0, and a comparison against
  that arm has no verdict (0012's `unscored`). It is shown beside the score and the capped and error shares,
  never folded into one number with them. The conductor's and the
  retro's shared sessions are a line of their own, not split per item.
- **The served model is read, not assumed.** Each run records the
  served model or models from the harness's result and the harness
  version. A run whose served model differs from the arm's target
  beyond alias resolution is `error{model-mismatch}`, left out of the
  deltas. Each round's record names the Crew commit, the harness
  version and the model ids.
- **Each run starts clean.** Each run gets a fresh clone of the fixture
  at a pinned commit and its own empty harness config dir, with only
  the Studio mod and the skills under test installed. Both arms get the
  same pre-warmed build cache. Each round records a fingerprint: the
  fixture commit, the Crew commit per arm, the harness version, the
  model and the `Cargo.lock` hash.
- **Ground truth out of reach.** The grader and its expected answers are
  not in the repository the workers run in, and are loaded only after
  the runs end; a round fails if the workers' clone holds a grader
  file.
- **Each run's transcript is kept** as a CI artifact of the round (or
  beside the local results), linked from its row.
- The setup step timed from a clean runner to the first playable build.

**Out (do not do):**
- Running it on Nick's machine.
- Editing the engine: an arm `engine#2525`'s adapter can't run as it
  ships, rows on 3432's page in the engine, and the north star targets
  in its `docs/ROADMAP.md` naming their columns are the engine's half
  (step 5).

**Estimated size:** about 900 lines (code 450, tests 300, docs 150), the third arm included.

## Implementation steps

1. Settle where the runs execute on Nick's subscription, against each
   vendor's terms, and how often a round runs.
2. The arms' config in Shuyi Crew, each run through `engine#2525`'s
   adapter as the engine ships it.
3. The page's rows.
4. One round; results in the PR.
5. File the engine's half as a request in the engine (Shuyi Engine's `AGENTS.md`,
   *Sibling repositories*) when this ticket needs it: an arm the
   adapter can't run as it ships, the rows on 3432's page, and each
   north star target in the engine's `docs/ROADMAP.md` naming the
   column it is read from.

## Acceptance criteria

- [ ] One round of all three arms completes and is on the page, the
      packs-off arm in a column of its own beside the conductor's.
- [ ] Each arm's rows carry tokens (input, output, cache), wall-clock
      time, tool calls and turns, over k >= 3 runs with the median and
      range shown.
- [ ] Each row has an outcome, a capped row names its cap, and each arm
      shows its capped share; a fixture run killed by the job's time
      limit is `capped`.
- [ ] An induced API error in a fixture run is an `error{api}` row, not
      `failed`, and a grader crash is `error{grader}`, not a score of 0;
      each arm shows its error count beside its case count.
- [ ] Cost per completed task is computed from a fixture results file
      with a retry and a capped run, both counted in the numerator and
      neither in the denominator; the numerator is summed tokens, and the
      session count is a column of its own.
- [ ] From a fixture results file of one passed and nine failed runs,
      the arm's score is 1 of 10, and an `error` run beside them leaves
      it unchanged; a fixture with no passing item shows cost per
      completed task as `none completed`, and one with every run an
      `error` shows the score as `no scored runs`.
- [ ] A fixture result whose served model differs from the arm's target
      is `error{model-mismatch}` and left out of the deltas.
- [ ] A second run in one job sees no memory file, journal event or
      worktree left by the first, and the round's record carries its
      fingerprint.
- [ ] A round whose workers' clone holds a grader file fails.
- [ ] Each row links its run's transcript.
- [ ] `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`,
      `cargo test --workspace` and `cargo deny check` pass.

*(On the move from the engine: its criteria for the engine's book, skill
pack and guides were dropped, as Shuyi Crew has none of them, and its
`run-gates` line became Shuyi Crew's checks.)*

## Tests required

- Unit: the arm config, the packs-off arm's included (its workers get
  the reading list, not a pack); the page rows from a fixed results file,
  the cost columns, the spread and the outcome column included; the
  `error` classes; cost per completed task; the model-mismatch check;
  the grader-file check.
- Integration: two runs in one job, the second checked for the first's
  leftovers.

## Completion notes
