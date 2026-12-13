---
id: "3717"
title: "The long-horizon eval runs real agents on a schedule, a plain harness against the same harness with Shuyi's conductor, and its brief joins the blind benchmark's table"
type: infra
milestone: "Engine: studio"
tier: 2
model: opus-5.5 / gpt-6.1-sol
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

The arms run on Nick's subscription, not on `engine#2525`'s API key and
its budget (ADR-0187 §7). `engine#2525` stays a blocker for its adapter
and grader code. Where the runs execute is this ticket's to settle
against each vendor's terms on the day.

## Nick input

None. Nick's answer of 2026-11-28 ("No token budget questions: the evals
run on Nick's subscription", `docs/decisions.md`, *the north star*)
settles the spend. How often a round runs is a technical choice.

## Scope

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
- **An outcome per row:** `finished`, `failed` or `capped`, and a capped
  row names the cap that stopped it: 3708's backstop, 3732's retry
  bound, a spend cap, or the CI job's time limit. A CI-job timeout
  marks the run `capped`, never `failed`. The page shows each arm's
  capped share beside its score and its cost per completed task.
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
- [ ] `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`,
      `cargo test --workspace` and `cargo deny check` pass.

*(On the move from the engine: its criteria for the engine's book, skill
pack and guides were dropped, as Shuyi Crew has none of them, and its
`run-gates` line became Shuyi Crew's checks.)*

## Tests required

- Unit: the arm config, the packs-off arm's included (its workers get
  the reading list, not a pack); the page rows from a fixed results file,
  the cost columns, the spread and the outcome column included.

## Completion notes
