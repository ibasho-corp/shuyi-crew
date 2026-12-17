---
id: "3736"
title: "Question trees as data in shuyi-crew-plan: the askable questions are computed, an item whose tree is open is held, and the conductor runs the question pass when a ticket enters a wave, a course is set or a brief arrives"
type: feature
milestone: "Engine: studio"
tier: 2
model: opus-5.5 / gpt-6.1-sol
effort: high
status: todo
blocked_by: ["3701", "3703", "3708", "3710", "3712", "3714", "3732", "engine#3735", "engine#3758"]
nick_input: none
completed:
---

# 3736 — Question trees as data

> Moved from Shuyi Engine on 2026-12-12 (engine ticket 3758). `shuyi work`
> reads `shuyi-crew`; `crates/work` reads `crates/shuyi-crew-plan`; an
> engine ticket is `engine#NNNN`. In the text below, a bare id that is
> neither a moved 37xx ticket nor one of this repository's is the
> engine's, and so is an `ADR-NNNN`.

## Context

`engine#3735` puts the question pass
(`docs/research/2925-skills-as-glue.md` §4) in the skills: a ticket's `## Open questions` section, settled in a
fixed order, with product questions only for Nick. There, a model still
judges which questions are ready and whether the tree is closed. The
source the pass comes from admits both go wrong. The studio holds its
state as data (ADR-0187 §1) and plans with a pure function (§2), so it
can compute both and hold the item until the tree is closed. Nick chose
this on 2026-12-03 (`docs/decisions.md`, *which of others' agent habits
the studio's loop takes*).

**Either order with 3751:** if 3751 is done, an item held `unready` by
an asked `Product` node is a waiting item as 3751 says, and its
`answered` event gains this ticket's question nodes; if not, nothing to
do (3751 does both).

## Nick input

None.

## Scope

**Touches:** `crates/shuyi-crew-plan/src/question.rs`, `crates/shuyi-crew-plan/src/lib.rs`, `crates/shuyi-crew-plan/src/plan.rs`, `crates/shuyi-crew-plan/src/model.rs`, `docs/schemas/plan.v1.json`, `crates/shuyi-crew/src/store.rs`, `crates/shuyi-crew/schemas/journal-event.v1.json`, `crates/shuyi-crew/src/wave.rs`, `crates/shuyi-crew/src/config.rs`, `crates/shuyi-crew/src/design.rs`, `.claude/skills/conduct/SKILL.md`, `docs/question-trees.md`, `docs/shuyi-crew-ron.md`

**In:**
- **In `shuyi-crew-plan`, pure:**
  - a `Question` node: `id`, `needs`, `kind` (`Fact`, `Technical`,
    `Product`, `Look`), a game's class (3712), the recommendation (3715's
    stored prediction where there is one), and once settled
    `Settled { by: Doc | Agent | User | Held, at: Ref }`;
  - `askable(&[Question]) -> Vec<QuestionId>`: the open nodes whose
    `needs` are all settled, ordered by how many open nodes each frees;
  - `closed(&[Question]) -> bool`: every node settled or held;
  - a `Product` node settled `by: Agent` is refused by the constructor.
- **The planner holds an item whose tree is not closed**, with the typed
  reason `unready`, beside 3701's other `why` codes.
- **Journal events** (3703): `asked`, `answered` and `checked`. A
  `checked` event carries a digest of the ticket, of the decisions
  and ADRs that govern its paths (the ADRs' `Governs:` lines, 3516,
  where they exist), and of every question file the game has when the check runs
  (`design/questions/Q-NNNN.ron`, by path and content), so an added
  file changes it too. The pass is not run again until the digest
  changes.
- **Loading the tree:**
  - an engine ticket's `## Open questions` section (`engine#3735`'s
    format), read through a command the engine's `shuyi-crew.ron` names
    (filed as a request in the engine when it has none; Shuyi Crew
    parses no engine file, its `AGENTS.md` rule 4);
  - a game's `design/questions/Q-NNNN.ron` (3710), which gains `needs:`,
    `kind:` and `carried_by:` (the acceptance line or test the answer
    reaches).
- **The conductor runs the pass, unasked** (the `conduct` skill, 3708;
  the engine's pack skills are the engine's, and this ticket changes
  none):
  - before `plan` picks a wave, on each candidate whose edges are met
    and which has no `checked` event at its digest, for every kind of
    question, so an item is never held `unready` by a pass that never
    ran;
  - when a course is set (3732): a cheap sweep over every course ticket
    looks only for product questions, so they reach the user while
    other work runs;
  - when a game's brief arrives or changes (3719), before items are
    written;
  - when a worker's report names a new question (3708).
- **Routing** takes only askable nodes (3712's `route`). A product node
  in hands-off mode is held, never assumed (3732), and the end report
  lists it with what it would free.
- **3714's validator** reads `carried_by:`, and names in its report a
  settled answer that reached no box or test.

**Out (do not do):**
- The ticket section and its lint, the cold read and the skills' words:
  `engine#3735`.
- A goal with no tickets becoming tickets: 3737.
- The eval's planted product question: 3716 plants it; this ticket's
  recorded run is graded on it there.

**Estimated size:** about 1,100 lines (code 450, tests 450, skills and
docs 200).

## Implementation steps

1. The `Question` type, `askable` and `closed`; golden tables.
2. The `unready` hold in `plan`; golden cases.
3. Load the engine section and a game's question files.
4. The three journal events and the digest.
5. The `conduct` skill's four moments; hands-off holds; the end report's
   list.
6. 3714's `carried_by` report.
7. A recorded run on one engine course, in the completion notes:
   questions per ticket, split by who settled them.

## Acceptance criteria

- [ ] `askable` never returns a node whose `needs` include an open node.
      The golden table includes a node whose two parents settle in
      different rounds.
- [ ] A tree with an open `Product` node is not closed, and `plan` holds
      its item with `unready`.
- [ ] A `Product` node settled by the agent can't be built.
- [ ] A ticket with a `checked` event at its current digest is not
      passed again; a change to a governing ADR passes it again.
- [ ] Hands-off: a course with one ticket hiding a product question
      holds that ticket, runs the rest, and the end report names the
      question.
- [ ] The recorded run's counts are in the completion notes.
- [ ] `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`,
      `cargo test --workspace` and `cargo deny check` pass.

*(On the move from the engine: its criteria for the engine's book, skill
pack and guides were dropped, as Shuyi Crew has none of them, and its
`run-gates` line became Shuyi Crew's checks.)*

## Tests required

- Unit and golden: `askable`, `closed`, the `unready` hold.
- Property: `askable` is unchanged by the order of its input, and every
  node it returns has its `needs` settled.
- Integration: the digest skip in a temporary repository.

## Completion notes
