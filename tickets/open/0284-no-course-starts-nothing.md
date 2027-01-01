---
id: "0284"
title: "With no course in force, a step starts no ticket by itself: ending a course no longer sets off every ready ticket of the repository"
type: bug
milestone: "0.4.2"
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: todo
blocked_by: []
nick_input: none
completed:
---

# 0284 — With no course, a step starts nothing

## Context

Found at the end of the 0.4.0 course, 2026-12-31. `shuyi-crew course --end`
(E6062) was followed 46 seconds later by `shuyi-crew step --harness
claude-code`, meant to finish the last bookkeeping. It made the worktrees and
branches of 0052, 0074, 0237 and 0239 and journaled their starts (E6063 to
E6066). Nobody had asked for any of them. They were closed again as
`abandoned` (E6067 to E6070) before a worker was launched.

**Why.** Without a course, `plan` offers every ready ticket, as
`docs/course.md` says (*A course*), and `step::step` starts all the plan
admits. Only `course::harness` stands between: it refuses a `step` with no
course and no `--harness`, and giving `--harness` was enough. The watcher's
own step does the same: `live.rs` gives it the watcher's harness exactly when
no course is in force, so a watcher that outlives its course would start them
too.

A listing of everything ready is useful; a start is not, as it takes the
ticket for every other session. The conduct skill always sets a course first,
so nothing in it needs a step that starts tickets without one.

## Nick input

None.

## Scope

**Touches:** `crates/shuyi-crew/src/step.rs`, `crates/shuyi-crew/src/live.rs`, `crates/shuyi-crew/tests/course.rs`, `crates/shuyi-crew/tests/live.rs`, `docs/course.md`, `studio/skills/conduct/SKILL.md`, `changelog/0284.md`

**In:**
- **`step` with no course in force makes no new start**, whoever runs it: the
  user, the conductor or the watcher. One line of its answer's `notes` says
  so, with the way to start work: `shuyi-crew course <ids>`. That is the
  explicit word; no flag is added.
- **The rest of the step stays:** landings finished, worktrees removed, pull
  requests read, and the runs already open: `resume` and `unlaunched` are
  given as today, course or none.
- `plan` still lists every ready ticket with no course.
- The help, `docs/course.md` and the conduct skill say it.
- Tests that call `step` with no course to get a start set one first.

**Out (do not do):**
- What the pane shows once a course is finished: 0245.
- Ending a course by itself.
- `course --fill`, which the user asks for by name.

## Implementation steps

A suggested plan.

1. In `step::step`, read whether a course is in force before the admitted
   items are started; keep those with an open run.
2. The watcher's step takes the same path, so it needs a test, not a rule of
   its own.
3. The tests, the help and the docs.

## Acceptance criteria

- [ ] `course --end`, then `step --harness claude-code`, with ready tickets:
      no `start` event, no new worktree or branch, and the note.
- [ ] The same for the step a watcher runs after its course ended.
- [ ] With no course, a run to resume and one never launched are still in the
      answer, and a landed run's worktree still goes.
- [ ] With a course in force, `step` starts what it did before.
- [ ] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- `crates/shuyi-crew/tests/course.rs`: the step after `--end`, and the open
  runs.
- `crates/shuyi-crew/tests/live.rs`: the watcher's step.

## Completion notes

*(Filled in by the session that completes the ticket: what was done,
the choices a reader wouldn't expect (an interface or a format that
differs from what Scope names, a split), notes for Nick, and always a `Follow-ups:` line naming the
tickets it leaves, each already written and each item starting with its
id, or saying `Follow-ups: none`. A `bug` adds a `Guard:`
line: what now fails if the problem comes back, or `Guard: none, <why>`.
A criterion that wasn't done stays unticked, `- [ ] ~~…~~ (not done:
moved to NNNN)` or `(not done: dropped, <why>)`.)*
