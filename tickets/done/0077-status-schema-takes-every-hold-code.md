---
id: "0077"
title: "`status --json` validates against its schema whatever holds an item: status v1's held rows take every code the planner writes"
type: bug
milestone: "0.3.0"
model: opus-5.5 / gpt-6.1-sol
effort: medium
status: done
blocked_by: []
nick_input: none
completed: 2026-12-17
---

# 0077 — status v1's held rows take every hold code

## Context

Found while working 0045. `crates/shuyi-crew/schemas/status.v1.json`'s
`held` row (used by `next_wave.held` and `blocked`) lists nine codes:
`blocked`, `exclusive`, `lift`, `score`, `cap`, `question`,
`discovered`, `cycle`, `problem`. The planner writes six more
(`shuyi_crew_plan::code_word`): `no-footprint` (0018), and `human`,
`hands-off`, `parked`, `failed` and `off-course` (3732). So `status
--json` on a course with an item that needs the user prints a row the
schema refuses: on 0045's board fixture it holds 0002 with `human`.

The tests validate `status --json` only on fixtures with none of those
holds, so nothing caught it. The schema is the contract a client (Shuyi
Studio's mod, a script) checks the answer against.

## Nick input

None.

## Scope

**Touches:** `crates/shuyi-crew/schemas/status.v1.json`, `crates/shuyi-crew/tests/status.rs`

**In:**
- The `held` row's `code` takes every code the planner writes.
- A guard that fails when a code is added to the planner and not to the
  schema: a test that walks every `shuyi_crew_plan::plain::CODES` entry
  (0045's list of every code, which a compile-time match keeps whole)
  and checks the schema's enum holds its `code_word`, beside a
  `status --json` on a fixture holding an item with each code the
  program can produce there (at least `human`, `hands-off`, `parked`,
  `no-footprint`, `off-course`), validated against the schema.

**Out (do not do):**
- Any change to the codes or the planner.
- The plan v1 schema (`docs/schemas/plan.v1.json`), which is generated
  from its type and already checked.

## Implementation steps

1. Add the six codes to the enum.
2. The guard test over `CODES`, and the fixture test.

## Acceptance criteria

- [x] `status --json` on a course whose items are held `human`,
      `hands-off`, `parked`, `no-footprint` and `off-course` validates
      against `status.v1.json`.
- [x] A test fails when a code `code_word` gives is missing from the
      schema's enum.
- [x] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- Integration: the fixture above, validated; the enum guard.

## Completion notes

`status.v1.json`'s `held` row takes the six codes it lacked
(`no-footprint`, `human`, `hands-off`, `parked`, `failed`, `off-course`),
so it now lists all fifteen `code_word` gives. Two tests in
`crates/shuyi-crew/tests/status.rs`:

- `the_status_schema_takes_every_hold_code_the_planner_writes` compares
  the enum with `CODES` mapped through `code_word`, both ways: a code
  missing from the schema fails it, and so does one the planner no
  longer writes.
- `status_json_validates_with_every_hold_the_program_writes` builds a
  course whose items are held `human`, `parked`, `no-footprint`,
  `off-course` and `failed` (a `retry.bound` of 0 and one failed landing
  step), validates `status --json` against the schema, then switches to
  hands-off and validates again with the item held `hands-off`. Against
  the old schema it fails at the validation.

Also a `CHANGELOG.md` line under `## Unreleased`.

Follow-ups: none

Guard: `the_status_schema_takes_every_hold_code_the_planner_writes`
fails when a code the planner writes is missing from the schema, and
`status_json_validates_with_every_hold_the_program_writes` fails when
`status --json` with any of the six holds stops validating.
