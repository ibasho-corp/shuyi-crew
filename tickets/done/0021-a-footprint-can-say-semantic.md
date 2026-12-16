---
id: "0021"
title: "A project's footprint can say a resource conflicts semantically: footprint v1 accepts `{ \"Semantic\": <permille> }`, mapped to the planner's `Mode::Semantic`"
type: feature
milestone: First release
model: opus-5.5 / gpt-6.1-sol
effort: medium
status: done
blocked_by: []
nick_input: none
completed: 2026-12-15
---

# 0021 — A footprint can say "semantic"

## Context

Found by the coordination lens of the second unhobbling pass
(2026-12-13), after "Unhobbling agent harnesses" (claude.dev blog,
2026-12-08). Semantic conflicts (a clean merge whose result breaks the
checks) are the implicit cross-dependencies the user doubts a model
finds unaided.

`shuyi-crew-plan`'s `Mode::Semantic` is documented as "The text may
merge cleanly and the result still be wrong: scored with its rate, and
checked again when it lands". But `wave::mode()` maps only the three
footprint kinds (`Exclusive`, `Append`, `Ordinary`), so no project can
declare it, and the planner can't weigh such a pair. 3752's amendment
of the same day has a run re-run its checks when a shared-resource item
lands; this ticket lets the planner hold such pairs apart in the first
place.

## Nick input

None.

## Scope

**In:**
- Footprint v1 accepts `{ "Semantic": <permille> }` as a resource's
  kind, additively (a minor version); `wave::mode()` maps it to
  `Mode::Semantic` with that rate. The schema is regenerated and
  `docs/shuyi-crew-ron.md` documents the kind. The engine's profile is
  unaffected: it doesn't emit the kind.
- A resource two footprints give two kinds takes the stricter in either
  order (`wave::stricter`, and the docs' rule): `Exclusive`; else, when
  either is `Semantic`, `Semantic` at the higher of the two rates (an
  `Ordinary` rate counts, `Append` has none); else the higher
  `Ordinary` rate; else `Append`.
- A `conflicts` row for a pair stays the project's word on it, as it is
  for `Ordinary` today: the planner takes a given verdict over its own
  score (`wave::verdicts`, the planner's `verdict`). A `Semantic` rate
  scores a pair the answer has no row for; a project whose `conflicts`
  answers every pair puts the semantic risk in its rows. The docs say
  so.

**Out (do not do):**
- Checking a semantic pair together before either lands (3704's Out).

## Implementation steps

A suggested plan.

1. The kind in the footprint answer's type and schema.
2. `wave::mode()`.
3. The docs.

## Acceptance criteria

- [x] A fixture footprint with a `Semantic` resource of 300 permille,
      shared by two items that the fixture's `conflicts` gives no row,
      is planned with that rate (`plan --json` shows the pair scored),
      and an old footprint without the kind still reads.
- [x] The same pair with a `conflicts` row `together: true`, score 0, is
      planned by the row: run together, the rate not counted.
- [x] `Semantic(100)` beside `Semantic(800)`, `Append` beside
      `Semantic(300)`, and `Ordinary(500)` beside `Semantic(300)` take
      `Semantic(800)`, `Semantic(300)` and `Semantic(500)`, in either
      order.
- [x] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- Unit: `wave::mode()` for each kind; `stricter` for each pair of kinds
  in both orders; the schema round-trip.
- Integration: `plan --json` with and without a `conflicts` row for the
  semantic pair.

## Completion notes

`answers::Kind` has a `Semantic(u16)` variant, refused over 1000 like
`Ordinary`; `docs/schemas/footprint.v1.json` is regenerated and
`docs/shuyi-crew-ron.md` names it as version 1.1, an addition (the
schema's title stays `shuyi-crew/footprint/v1`). `wave::mode()` maps it
to `Mode::Semantic`, and `wave::stricter` now takes the rule of the
Scope in either order: `Exclusive`; else `Semantic` at the higher rate
when either is; else the higher `Ordinary` rate; else `Append`. A
`conflicts` row still decides its pair over the planner's score
(`wave::verdicts` is unchanged), and the docs say so.

Tests: `wave::tests::each_kind_maps_to_its_mode`,
`stricter_takes_the_same_mode_of_each_pair_in_either_order` (every pair
of kinds, both orders), `schemas::every_kind_round_trips_through_the_footprint_schema`
(with and without `Semantic`), and
`plan::a_semantic_pair_is_scored_with_its_rate_unless_a_row_says_otherwise`:
without a row the pair's 300‰ gives a `Soft` edge (the second item runs
speculative); with a row `together: true`, score 0, both run and no edge.

Follow-ups: none.
