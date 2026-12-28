---
id: "0130"
title: "A run can be paused and resumed: the journal records the pause, the snapshot, the map and the band draw a paused run as waiting, step starts no successor for it, and the conduct skill pauses and resumes a course"
type: feature
milestone: "0.4.0"
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: done
blocked_by: []
nick_input: none
completed: 2026-12-26
---

# 0130 — A run can be paused

## Context

During the course "Finish 0.3.0" (2026-12-19), Nick paused all five
workers so that the sev0 blocker the coordination eval found (0124,
0125 and 0126, which he calls the sev0 blocker) could land first. Each
worker committed its work locally and ended its turn with its journal
`start` left open. The studio map kept drawing all five as "at work":
the map reads only the journal (through `status --pane --json`), and an
open start with no end of its session journaled counts as at work (so
it does since 0186 too). The conductor then journaled `finish
<item> ended-unfinished` for each as a stand-in.

That stand-in is wrong: `ended-unfinished` ends the session and means
the run's successor resumes in its worktree (`store.rs`, `Finish`'s
docs, ticket 3708), so the next `step` would start a successor the
user didn't ask for. Nick: a paused worker is waiting, to him.

**Ready on landing:** it was written during the course and held, as
Nick ordered, only until the three coordination fixes (0124, 0125 and
0126) landed, which they have. Its pause is what the course used while
those landed, and its resume line hands the resumed workers the fixed
behaviour those three tickets describe.

## Nick input

None.

## Scope

**Touches:** `crates/shuyi-crew/src/store.rs`, `crates/shuyi-crew/src/status.rs`, `crates/shuyi-crew/src/step.rs`, `crates/shuyi-crew/src/main.rs`, `docs/live-state.md`, `docs/status.md`, `studio/hooks/map.ts`, `studio/hooks/model.ts`, `studio/hooks/register.tsx`, `studio/tests/`, `studio/skills/conduct/SKILL.md`, `studio/skills/conduct/references/journal-events.md`

**In:**
- **A `paused` record**, a journal event of its own (not
  `ended-unfinished`, for the reason above): `shuyi-crew journal pause
  <item> [--why <text>] --ack R<n>` and `journal resume <item> --ack
  R<n>`, each naming the open start; both safe to repeat (as 0014's
  start and finish). The start stays open; the schema gains the kinds
  additively.
- **Drawn as waiting.** `status --pane --json` gives a paused run the
  state `waiting` with a reason saying it is paused (and the why); the
  map and the band count and draw it as waiting, never "at work". A
  resumed run is working again.
- **No successor.** `step` starts no worker for a paused run, and
  `course`'s end report doesn't count it as finished.
- **The conduct skill**: how to pause a course (each worker commits
  locally and ends its turn; the conductor journals `pause` for each)
  and resume it (`resume`, then the worker's session is sent on), and
  the journal-event row for `paused`.

**Out (do not do):**
- Stopping a worker's process or session: the harness's, by the user.
- What a resumed worker must do differently after 0124–0126: theirs.

## Implementation steps

1. The two events and commands in `store.rs` and `main.rs`.
2. The snapshot's state, `step`'s skip; then the map, the band and the
   skill.

## Acceptance criteria

- [x] After `journal pause 0001`, `status --pane --json` shows the run
      `waiting`, paused, with its start still open; after `journal
      resume 0001`, `working` (a test with a temp repository).
- [x] `step` starts no successor for a paused run (a test).
- [x] The map and the band draw a paused run as waiting, never "at
      work" (a plugin test).
- [x] The conduct skill says how to pause and resume a course, with no
      `ended-unfinished` stand-in.
- [x] The checks in `AGENTS.md` rule 9 pass, and `claude plugin test
      studio`.

## Tests required

- As in the criteria.

## Completion notes

Two journal kinds, `paused` and `resumed`, and `shuyi-crew journal pause
<item> [--why <text>]` and `journal resume <item>`, both quoting `--ack`.
Each is called from any worktree, the conductor's included, and names the
item's one open run (of two, the one on the caller's branch).

Choices a reader wouldn't expect:
- **A paused run keeps its worker slot**, unlike a run that only waits:
  else pausing five workers would have the next step start five others,
  and resuming them would pass the user's limit.
- **Nothing but `resume` ends a pause**, not even a handle recorded again
  or an `ended-unfinished`. Resumed, a run whose session ended meanwhile
  is offered by the next step as before.
- **A paused worker sits at its desk**, amber, and a click opens it, a
  chat of its own (0097) or a sub-agent: the mod already drew a live
  worker that waits so, so `studio/hooks/` needed no change, only tests.
  It counts as waiting, not running. Its `reason` is `paused: <why>`,
  the one word the CLI adds of its own.
- **Beyond Scope's list, for a pause to hold:** `announce` leaves a paused
  run out (a message would set it going), it takes no turn at the land
  lock, the end report counts it as paused, and `step`'s notes name it, so
  a conductor knows it after a compaction.
- The `conflict` row's pause goes through the same calls.

Not seen live: a conductor pausing and resuming a real worker, in a chat
of its own or as a sub-agent; the tests cover the journal, the step and
the drawing.

Follow-ups: none
