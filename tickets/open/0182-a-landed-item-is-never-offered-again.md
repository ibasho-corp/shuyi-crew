---
id: "0182"
title: "A landed item is never offered again: `step` and `plan` drop an item whose last finish is `landed`, and the end report counts it landed, never ready to run"
type: bug
milestone: "0.3.0"
model: opus-5.5 / gpt-6.1-sol
effort: medium
status: in-progress
blocked_by: []
nick_input: none
completed:
---

# 0182 — A landed item is never offered again

## Context

In the recorded run on Shuyi Engine (0143, 2026-12-20 to 21; record
`D:\shuyi-engine\.worktrees\crew-0143-record.md`, *0.3.0 blockers*):

- after E173, and again after E178 (with 4050 too), `step` tried to
  start 3612 again, landed at E148 with its ticket in `tickets/done/`
  on the engine's `main`, and listed it in `not_started`. Only the
  stale model list (0180) stopped a second worker on finished work;
- at the end, `course --report` said "Landed 6 of 6 items ... open: 6
  are ready to run": it told the user the six landed items were ready
  to run again.

One root: the project's `items` command reads the conductor's
checkout, which can be behind `main` (the engine's was), so it still
lists a landed item, and `step`, `plan` and the end report trust it
over the journal's `finish landed`. The end report's "ready to run"
is `plan.run` plus `plan.speculative` (`endreport.rs`, `outcome`), so
it counts whatever `plan` would start.

Nick, 2026-12-21, of the six problem groups the run found: "All six
block". This is the fifth; it blocks 0.3.0 (0073). It is a fix (0164's
`fix` kind), made a 0.3.0 blocker by Nick's word.

**Why a ticket of its own, not an amendment of 0134.** 0134 named the
first half ("a landed item is never started again") as one bullet of
a ticket of about 1,300 lines: a listener on the host's event stream,
a usage hook, the landed branch, and more. Adding the end report there
would hold 0.3.0 on all of it. This is the small guard alone; 0134's
bullet and its criterion move here, and 0134 waits on this.

The class (`AGENTS.md` rule 14): every reader that offers or counts an
item as work from the project's `items`: `step`, `plan`, `status`'s
`next` line and the end report. The fix is one filter where the items
are read, so each of them gets it, and the guard asserts all four.

## Nick input

None.

## Scope

**Touches:** `crates/shuyi-crew/src/plan.rs`, `crates/shuyi-crew/src/course.rs`, `crates/shuyi-crew/src/step.rs`, `crates/shuyi-crew/src/endreport.rs`, `crates/shuyi-crew/tests/course.rs`, `crates/shuyi-crew/tests/conduct.rs`, `CHANGELOG.md`

**In:**
- **One filter at the source.** Where `plan` reads the project's items,
  an item whose last finish in the journal is `landed`, with no start
  after it, is dropped, with one note naming it ("landed at E<n>; the
  items command still lists it"), whatever the command prints. `step`,
  `status` and the end report read the plan, so none offers it.
- **The end report counts it landed.** `course --report` counts each
  course item once: landed, waiting on the user, set aside, waiting on
  other work, or ready to run; a landed item is never ready to run, and
  "Landed 6 of 6" says "nothing is left open".
- **A deliberate re-run stays possible**: a hand `journal start` of a
  landed item opens it again, and it is planned as any started item.

**Out (do not do):**
- Cleaning the stale ticket copy, the landed branch or worktree, and
  hearing the merge: 0134.
- Closing another session's merged run: 0183.

## Implementation steps

1. The guard's test, failing on today's `main`: the record's course in
   small.
2. The filter where the items are read, with the note.
3. The end report's counts.

## Acceptance criteria

- [ ] A course of two items on a temp project whose fake `items` keeps
      listing both after one has `finish landed`: `step` neither
      launches nor lists the landed one in `not_started`, `plan` doesn't
      plan it, `status`'s `next` line doesn't name it, and each says
      once that it is landed (`tests/conduct.rs`). On today's `main`
      `step` offers it. This is the regression test named on the
      completion notes' `Guard:` line.
- [ ] With both landed and still listed, `course --report` says
      "Landed 2 of 2" and "nothing is left open", and never "ready to
      run" (`tests/course.rs`).
- [ ] A landed item given a new `journal start` by hand is planned
      again (a test).
- [ ] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- `tests/conduct.rs`: the landed item, still listed, offered by none of
  `step`, `plan` and `status`.
- `tests/course.rs`: the end report over landed items still listed; the
  hand re-run.

**Estimated size:** small, about 150 lines, most of them tests.

## Completion notes

*(Filled in by the session that completes the ticket: what was done,
the choices a reader wouldn't expect (an interface or a format that
differs from what Scope names, a split), notes for Nick, and always a `Follow-ups:` line naming the
tickets it leaves, each item starting with its id or a placeholder
(`engine#?<slug>`), or saying `Follow-ups: none`. A `bug` adds a `Guard:`
line: what now fails if the problem comes back, or `Guard: none, <why>`.
A criterion that wasn't done stays unticked, `- [ ] ~~…~~ (not done:
moved to NNNN)` or `(not done: dropped, <why>)`.)*
