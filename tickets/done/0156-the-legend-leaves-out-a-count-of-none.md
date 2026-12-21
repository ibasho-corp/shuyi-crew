---
id: "0156"
title: "The map's legend leaves out a state no piece is in, and its landed count is checked against the course"
type: feature
milestone: "0.3.0"
model: opus-5.5 / gpt-6.1-sol
effort: low
status: done
blocked_by: []
nick_input: sign-off
completed: 2026-12-20
---

# 0156 — The legend leaves out a count of none

## Context

Nick, 2026-12-20, on a screenshot of the map's legend reading "5 at
work · 0 needs you · 20 waiting · 0 snag · 0 landed · 0 queued ·
talking":

> probably if none fall into these categories u can hide the category
> to save space and clutter

Why: `legendItems` in `studio/hooks/map.ts` draws one item per state
in `LEGEND`, whatever its count, and always the "talking" item (Nick's
earlier review asked that the legend keep its size as the map grows;
this one asks for less of it).

The same screenshot said "0 landed" on a course where several items had
landed that day (0119, 0121, 0042 and the fixes before them). The
legend counts the runs of the snapshot whose state is `landed`
(`countStates`), so either the snapshot (`shuyi-crew status --pane
--json`) no longer lists a run once it has landed, or lists only the
course's open items. That is in `crates/shuyi-crew/src/`, not in the
mod, and this ticket finds out which.

The Studio band above the prompt (the row of dots with "N of M
landed", `landedLine` in `studio/hooks/model.ts`, drawn by
`studio/hooks/register.tsx`) showed "0 of 24 landed" on 2026-12-20 while
ten items of the course had landed (`finish ... landed` in the journal
for 0124, 0125, 0126, 0119, 0121, 0042, 0129, 0048, 0120 and 0153), so
it reads the same wrong count as the legend. The cause: `Board::read` in
`crates/shuyi-crew/src/status.rs` counts only landings after the
journal's last `course` event (`window = number_of(&c.id)`), so every
item landed before a `course` re-set (which adds a ticket mid-run) drops
out of the count.

Nick, 2026-12-20, on the map of the course "Finish 0.3.0", where the
room "Smoother courses" (0130, 0137, 0152, 0158) was drawn with no desk
while the other rooms showed their waiting items:

> somehow we have empty categories still showing

The cause: the pane's snapshot lists a course item only when the last
plan written to the store (`pane/plan.json`) has a row for it, or a run
of it is open or landed; else `run_state` in
`crates/shuyi-crew-plan/src/pane.rs` gives `None` ("nothing") and the
item is left out of `runs` and of its group's counts. That plan is
written by whichever checkout ran `plan`, `status` or a step last, here
a worker's worktree without the conductor's uncommitted tickets, so it
had no row for 0122, 0127, 0130, 0131, 0132, 0134, 0135, 0136, 0137,
0138, 0152 or 0158. Every room lost those items; "Smoother courses"
lost all four, and `rooms` in `studio/hooks/map.ts` still draws a room
for each group of the snapshot, so it was drawn empty.

Nick, 2026-12-20, on a screenshot of the map showing the grey lines
("spokes") that join the centre "n/m landed" ring to each room:

> the lines connecting are of different widths... tbh, we probably don't really need these lines at all, I saw some visual artifacts (not gpu artifacts just defects) from them anyway so probably they are unnecessary, it's already apparent the middle section reports everything

The spokes are drawn in `mapSvg` in `studio/hooks/map.ts` (the `spokes`
lines, `<g stroke="#5F5E5A">`, their width a function of the room's
runs). The dashed "talking" line between two workers is a different
thing (`thread()` in the same file, a separate code path) and stays.

Written by 0153's worker: the conductor asked for it inside 0153 during
its run, and a Scope isn't widened mid-run.

**Ready on landing:** it depends on nothing in 0153.

## Nick input

**Sign-off:** the legend under the map on a running course: only the
states some piece is in, "talking" only while a talk line is drawn, and
a landed count that matches what landed in the course.

## Scope

**Touches:** `studio/hooks/map.ts`, `studio/tests/map.test.ts`, `studio/tests/pane.test.tsx`, `studio/hooks/register.tsx`, `studio/hooks/model.ts`, `crates/shuyi-crew/src/status.rs`, `crates/shuyi-crew-plan/src/pane.rs`

**In:**
- A legend item whose count is 0 is not drawn. "talking" is drawn only
  when the map draws a thread. With nothing to draw (no course in
  force), the legend's row is not drawn at all.
- The legend's alt texts and what the terminal says follow: no "0 …".
- The landed count: find why a course with landed items says "0
  landed" (the hub's "n/m landed" reads the same runs). If the snapshot
  drops a landed run of the course in force, fix it so the hub and the
  legend count what landed in this course; if that fix is larger than
  this ticket (a change of the snapshot's schema), write its ticket and
  say so in the notes.

- The band and the legend read one landed count, matching the journal:
  an item of the course in force that landed before or after a `course`
  re-set counts once, in the band, the hub and the legend.
- Every item of the course in force is on the board: one the last plan
  has no row for, with no run open and not landed, is listed waiting in
  its group, not left out. A room is drawn only while its group has a
  piece on the map; a group with nothing left in the course draws no
  empty room.

- The map draws no lines between the hub's ring and the rooms: remove
  the spokes' drawing code in `mapSvg` and any layout, constant, style
  or test that exists only for them (the `hubY` gap kept for a spoke's
  length, if nothing else uses it). The "talking" thread stays.

**Out (do not do):**
- The legend's look, order or words; the chips; the hub's ring.
- The gap between wrapped rows: 0155.
- Which checkout writes the pane's plan (`plan::write_pane`).

## Implementation steps

1. `legendItems`: filter the states by count, and add "talking" only
   when `snapshot.threads` has one the map draws.
2. The tests that count six legend items (`pane.test.tsx`, "the map
   takes the pane's width…") follow.
3. Read `status.rs`'s pane snapshot for which runs it lists once
   landed, against the journal of a course with landings.

## Acceptance criteria

- [x] On a board with pieces in three states and no thread, the legend
      has exactly three items, none for a count of 0 and none for
      "talking"; with a thread drawn, "talking" too (a test).
- [x] With no course in force the pane draws no legend row (a test).
- [x] A course in force with items landed in it shows that many in the
      hub and the legend (a test on the snapshot, or the ticket written
      for it named in the notes).
- [x] A course with items landed before and after a `course` re-set
      shows all of them landed in the band ("N of M landed"), the hub
      and the legend (a test on the snapshot).
- [x] A course whose last plan has no row for some of its items lists
      each of them waiting in its group's room and counts, and a group
      with no piece on the map draws no room (a test on the snapshot
      and one on `rooms`).
- [x] The rendered map has no spoke: no `<line>` joining the hub to a
      room at any width, and the talking thread is still drawn (a test).
- [x] The checks in `AGENTS.md` rule 9 pass, and the studio's own tests
      (`studio/tests/`).

## Tests required

- `studio/tests/map.test.ts`: `legendItems` on the sketch, on a board
  with no landed piece, with and without a thread, and on the empty
  board.
- `studio/tests/pane.test.tsx`: the legend's items as drawn.
- `crates/shuyi-crew/src/status.rs`: a course with items landed before
  and after a `course` re-set counts all of them landed, and the band's
  `landedLine` reads that count.
- `crates/shuyi-crew/`: the pane snapshot of a course with a landed
  item, if the count is fixed here.
- `crates/shuyi-crew-plan/src/pane.rs`: a course item with no plan row,
  no open run and not landed is a waiting run of its group; and
  `studio/tests/map.test.ts`: `rooms` leaves out a group with no piece.

- `studio/tests/map.test.ts`: `mapSvg`'s tree contains no spoke element
  (no hub-to-room `<line>`) at several widths, and still has the
  thread's path when a thread is on the board.

## Completion notes

- The legend draws only the states some piece is in, and "talking" only
  while a thread's two runs are both on the board; with nothing to
  draw, the pane draws no legend row.
- The landed count: `Board::read` counted only landings after the
  course's last `course` event, so a re-set (a ticket joining mid-run)
  dropped every earlier landing from the band, the hub and the legend.
  It now counts from the course's first `course` event since the last
  `course-ended` (`course_start` in `status.rs`). No schema change.
- An item of the course that nothing places (the last plan, written by
  another checkout, has no row for it) is now a waiting run of its
  group (`run_state` and `tally` in `pane.rs`), so it is on the map and
  in its group's counts.
- `rooms` draws no room for a group with no piece; each room keeps its
  group's index, so its colour still matches its chip. An empty board
  still draws its one room (0110).
- The spokes are gone from `mapSvg`. `HUB_GAP` stays: it keeps the
  ring clear of the rooms (0119), not a spoke's length.

Follow-ups: none
