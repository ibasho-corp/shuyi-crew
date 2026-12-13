---
id: "0021"
title: "A project's footprint can say a resource conflicts semantically: footprint v1 accepts `{ \"Semantic\": <permille> }`, mapped to the planner's `Mode::Semantic`"
type: feature
milestone: First release
model: opus-5.5 / gpt-6.1-sol
effort: medium
status: todo
blocked_by: []
nick_input: none
completed:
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

**Out (do not do):**
- Checking a semantic pair together before either lands (3704's Out).

## Implementation steps

A suggested plan.

1. The kind in the footprint answer's type and schema.
2. `wave::mode()`.
3. The docs.

## Acceptance criteria

- [ ] A fixture footprint with a `Semantic` resource of 300 permille,
      shared by two items, is planned with that rate (`plan --json`
      shows the pair scored), and an old footprint without the kind
      still reads.
- [ ] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- Unit: `wave::mode()` for each kind; the schema round-trip.

## Completion notes
