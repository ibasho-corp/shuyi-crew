---
id: "0077"
title: "`status --json` validates against its schema whatever holds an item: status v1's held rows take every code the planner writes"
type: bug
milestone: "0.3.0"
model: opus-5.5 / gpt-6.1-sol
effort: medium
status: in-progress
blocked_by: []
nick_input: none
completed:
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

- [ ] `status --json` on a course whose items are held `human`,
      `hands-off`, `parked`, `no-footprint` and `off-course` validates
      against `status.v1.json`.
- [ ] A test fails when a code `code_word` gives is missing from the
      schema's enum.
- [ ] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- Integration: the fixture above, validated; the enum guard.

## Completion notes

*(Filled in by the session that completes the ticket: what was done,
the choices a reader wouldn't expect (an interface or a format that
differs from what Scope names, a split), notes for Nick, and always a `Follow-ups:` line naming the
tickets it leaves or saying `Follow-ups: none`. A `bug` adds a `Guard:`
line: what now fails if the problem comes back, or `Guard: none, <why>`.
A criterion that wasn't done stays unticked, `- [ ] ~~…~~ (not done:
moved to NNNN)` or `(not done: dropped, <why>)`.)*
