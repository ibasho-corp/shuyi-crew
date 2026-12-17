---
id: "0074"
title: "A recorded course on one engine milestone, attended then hands-off, once the engine's commands answer `graph` v1"
type: feature
milestone: "0.3.0"
model: opus-5.5 / gpt-6.1-sol
effort: high
status: blocked
blocked_by: ["3732"]
nick_input: none
completed:
---

# 0074 — A recorded course on an engine milestone

**Blocked** (2026-12-17): until the engine's `shuyi-crew.ron` names a
`graph` command, which no engine ticket covers yet. 0079 replaces this
line with a blocker in `blocked_by`.

## Context

Split from 3732 (its step 6 and its criterion on the recorded run's
notes). 3732 built the course, the user's attention, the retry bound,
the sign-off and the stop hook (`docs/course.md`), and tested them on
fixture projects. A course unfolds a goal through the project's `graph`
command (`docs/shuyi-crew-ron.md`, *The graph JSON*), which the engine's
`shuyi-crew.ron` doesn't name yet: its `cargo xtask tickets ready --all
--json` lists every open ticket with what it waits for, but neither its
milestone nor its `nick_input`, and Shuyi Crew parses no ticket file
(`AGENTS.md` rule 4). So no course can run on the engine until the
engine answers `graph` v1, which is the engine's own ticket to write
and work (its `AGENTS.md`, *Sibling repositories*).

This ticket is ready once the engine's `shuyi-crew.ron` names a `graph`
command; the engine ticket that adds it is named here when it exists.

## Nick input

None.

## Scope

**Touches:** `docs/profiles/shuyi-engine.ron`, `tickets/open/0074-a-recorded-course-on-an-engine-milestone.md`

**In:**
- A recorded run: a course on one engine milestone, conducted from one
  chat, first attended, then hands-off (`shuyi-crew mode hands-off`),
  with the stop hook registered where the harness has one.
- Its notes, in this ticket's completion notes: the items landed, the
  questions asked (and, hands-off, the items held and listed instead),
  the conflicts, the retries and any item held `failed`, and the
  wall-clock time; the end report (`shuyi-crew course --report`) as it
  was given.
- What the run found wrong in 3732's design, each a ticket of its own.
- `docs/profiles/shuyi-engine.ron` naming the engine's `graph` command.

**Out (do not do):**
- The engine's `graph` command itself: the engine's ticket.
- The retry bound's validation round: 3717 (or 0012's candidate arm),
  once one can run.

## Implementation steps

1. Check the engine's `shuyi-crew.ron` names `graph`, and its answer
   reads as `graph` v1 (`shuyi-crew course <milestone>` refuses one that
   doesn't).
2. Pick a small milestone with a blocker outside it and at least one
   ticket that needs Nick, so both the unfolding and the holds show.
3. Run it attended, then hands-off; keep the journal's range.
4. Write the notes; file what it found.

## Acceptance criteria

- [ ] The recorded run's notes give the items landed, the questions
      asked, the conflicts and the wall-clock time.
- [ ] Hands-off, no question was asked, every item that needs the user
      was held with code `hands-off`, and the end report listed each
      with what it frees.
- [ ] `docs/profiles/shuyi-engine.ron` names the engine's `graph`
      command.
- [ ] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- None new: the run is the evidence; 3732's tests cover the code.

## Completion notes
