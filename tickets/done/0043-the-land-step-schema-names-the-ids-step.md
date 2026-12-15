---
id: "0043"
title: "The journal schema's land-step names the ids step that land writes"
type: bug
milestone: First release
model: sonnet-5 / gpt-6.1-terra
effort: low
status: done
blocked_by: []
nick_input: none
completed: 2026-12-15
---

# 0043 — The land-step schema names the `ids` step

## Context

`crates/shuyi-crew/schemas/journal-event.v1.json` lists a `land-step`'s
`step` as one of `rebase`, `renumber`, `regenerate`, `bless`, `checks`,
`push` and `merge`. `land` also writes `step: "ids"`, the guard of
reserved ids (tickets 0034 and 0036, `Lander::step_event("ids", ...)` in
`crates/shuyi-crew/src/land.rs`). A journal line that `land` wrote is
then invalid against the schema, so a client that checks the journal
against it refuses a real landing. Found while ticket 3708 added `ms` to
the same kind. The schema test (`the_schema_file_matches_the_events`)
checks each kind's field names, not the values a field takes.

## Nick input

None.

## Scope

**In:**
- Add `ids` to the `land-step` `step` enum and to its description.
- A guard for the whole class: a test that every step name `land`
  writes is in the schema's enum, read from one list in the code that
  `land` itself uses.

**Out (do not do):**
- Any other change to `land`.

## Implementation steps

1. One list of the step names `land` journals, used by `land.rs`.
2. The schema's enum from that list, checked by a test.

## Acceptance criteria

- [x] A `land-step` with `step: "ids"` validates against the schema.
- [x] A new step name in `land` without its schema entry fails a test.
- [x] `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo nextest run --workspace`, `cargo test --workspace --doc` and `cargo deny check` pass.

## Tests required

- Unit: every step name `land` journals is in the schema's enum.

## Completion notes

`land.rs` journals its steps through one type, `Journaled` (rebase,
renumber, regenerate, bless, ids, checks, push, merge): `step_event`
takes it, not a string, so a step can't be journaled under a name the
type doesn't have. The schema's `land-step` `step` enum and its
description now name `ids`.
`the_schema_names_every_step_land_journals` (`land.rs`) checks that the
schema's enum is exactly `Journaled::ALL`'s names and that each project
`Command` maps to the step of its own name. A test-only `place` (an
exhaustive match) makes a new variant name its place in `ALL`. Checked
by hand: with `ids` taken out of the schema, the test fails.

Guard: `land::tests::the_schema_names_every_step_land_journals`.
Follow-ups: none.
