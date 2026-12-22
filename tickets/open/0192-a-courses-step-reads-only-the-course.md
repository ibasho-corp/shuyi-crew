---
id: "0192"
title: "While a course is in force, planning reads the footprints and conflicts of the course and of what is running only, so a step on a project of 500 ready tickets takes about a minute, not eight"
type: bug
milestone: "0.3.0"
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: in-progress
blocked_by: []
nick_input: none
completed:
---

# 0192 — A course's step reads only the course

## Context

Found by 0143's second run on Shuyi Engine (2026-12-21 to 22), a course
of six named tickets, then seven. Nick, as that run's conductor reports
it: "we already know the tickets we want so why are we planning 500
tickets", and "tbh this feels like a 0.3.0 blocker".

What each call cost there, from the record and the journal:

- `course` 7 min 1 s, `course --add` 9 min 31 s, `step` 8 min 12 s. From
  the `course` event (E214) to the first start (E215): 387 s.
- The step a `watch --until-event` runs before it wakes the conductor:
  about 10 to 12 minutes, three times (from each pass's last event to
  the step's file). So every wake came that late.

It is paid again each time a slot frees, and the slot stands empty.

**Where it goes** (`plan::wave`, `plan.rs`), measured on the engine on
2026-12-22 with its workers running:

| Part | Calls | Each | In all |
|---|---|---|---|
| `footprint`, one process per ready item, one after another | 521 | about 0.6 s for the program, 0.9 to 1.6 s through cargo | 5 min or more |
| `conflicts`, once for all of them | 1 | 13 s for 100 ids, 28 s for 200 | about 75 s for 521 (projected) |
| `items` | 1 | 4.2 s | 4 s |
| `graph` | 2 a step, 3 with `course` | 4.5 s | 9 to 14 s |

Those account for the time seen; the planner's own scoring was not
timed apart.

**Nearly all of it is thrown away.** The last plan written there holds
514 of its 519 rows `off-course`. The planner holds an item off the
course before it looks at any footprint or verdict (`plan` in
`shuyi-crew-plan/src/plan.rs`: such an item never reaches `consider`),
unless the course has `--fill`. So leaving those footprints unread
changes no item that runs.

With the fix a step there reads about 10 footprints (10 s) and one small
`conflicts` (2 s): about 30 s in all, estimated, with `items`, `graph`,
the fetch and the look at merged pull requests. Each new worktree adds
to that (5 and 26 s between starts there, E215 to E217).

## Nick input

None.

## Scope

**Touches:** `crates/shuyi-crew/src/plan.rs`, `crates/shuyi-crew/tests/plan.rs`, `crates/shuyi-crew/tests/course.rs`, `docs/course.md`, `docs/shuyi-crew-ron.md`, `CHANGELOG.md`

**In:**
- With a course in force and no `--fill`, `plan::wave` runs `footprint`
  only for the ready items that are on the course or that a live run
  works, and gives `conflicts` those ids alone. Every caller gets it:
  `course`, `course --add`, `step`, the watcher's step, `status`,
  `plan`.
- A live run's item keeps its footprint, on the course or off it: the
  course's items are scored against it, as today. A run that starts
  while the project's commands run is seen by the second read of the
  store; its footprint is read then.
- A ready item off the course is still listed, held `off-course`, with
  its title: the plan, `status` and the pane keep their rows. One whose
  `footprint` would fail now reads `off-course` in place of
  `no-footprint`, and its warnings and empty-footprint note are gone.
- The docs say which items' footprints are read, and when.

**Out (do not do):**
- `--fill`, and a plan with no course: they read every ready item as
  today.
- Keeping answers between calls, a project command that answers many
  footprints at once, or running the commands side by side.
- The second `graph` call of a step.
- The planner's rules, and what the project's commands answer.

## Implementation steps

1. Read the live runs and the course before the footprints, and choose
   the ids to read; keep the second read of the store after the
   commands.
2. Give the graph the other ready items with no footprint, so the
   planner holds them `off-course`.
3. The tests, then one measured `step`.

## Acceptance criteria

- [ ] With a course of 3 items, `step` runs `footprint` the same number
      of times, and gives `conflicts` the same ids, with 10 ready items
      off the course and with 200 (a test that counts the calls: the
      guard).
- [ ] The same holds for `course`, `course --add`, `status` and `plan`.
- [ ] For the same project, what is planned to run, to run as
      speculative and to be held on the course, with every why, is what
      reading every footprint gives, a live run off the course included.
- [ ] With `--fill`, and with no course, the plan is today's.
- [ ] On Shuyi Engine, or a clone of it, a `step` that starts at most
      one worker answers within 60 s; the notes give the measured time.
      While a course runs on the engine, measure on a clone.
- [ ] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- The counting test, over a fixture project whose commands log each
  call. It counts calls, never seconds, so a slow machine can't fail it.
- A comparison over several made-up graphs: the plan with every
  footprint against the plan with the course's and the live runs' only.
- An off-course item whose `footprint` fails: held `off-course`, no
  warning.

## Completion notes

*(Filled in by the session that completes the ticket.)*
