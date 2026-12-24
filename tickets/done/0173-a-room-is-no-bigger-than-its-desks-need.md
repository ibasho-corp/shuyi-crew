---
id: "0173"
title: "The map draws a desk only for a live worker or a piece that needs the user, and a room is no wider or taller than its desks and name need: a piece that only waits is counted, not drawn"
type: bug
milestone: "0.3.1"
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: done
blocked_by: []
nick_input: sign-off
completed: 2026-12-24
---

# 0173 — Only desks that do something, in rooms no bigger than they need

## Context

Nick, 2026-12-20, on a screenshot of the Studio map (the version of PR
131, ticket 0156) for a course of 4 items in 3 groups: two rooms on the
top row ("Studio everywhere", 1 desk; "The conductor", 2 desks) and a
third room, "Release", with 1 desk, alone on the second row, drawn the
full width of the pane and much taller than its one desk needs:

> the Release box is much bigger than it needs to be

Why, in `studio/hooks/map.ts`: `band()` hands each room of a row its
share of the *whole* row's width (`bandRoom(list.length)`, by desk
weight), and only holds a room up to the width it asks (`roomWant`) when
it would otherwise be narrower. It never caps a room at what it needs, so
a room alone on a row takes all of `bandRoom(1)`, and the leftover of a
row whose rooms are few is spread over them. Its height follows
(`roomNeed` is the least `ROOM_HEIGHT` for its name row and a row of
desks, plus the emote room, and the row shares its tallest room's height,
`Band.h`), so a lone room at full width is also drawn as tall as the
tallest room of its row, or as `ROOM_HEIGHT` plus a name line, with its
one desk floating in it. 0153 gave a room its least desk size and
wrapping; this ticket makes the other half true: a room's size follows
its desks.

**Seen again.** Nick, 2026-12-21, on a new screenshot (course "Release
0.3.0", 8 items in 3 groups: "Landing", 3 desks, and "Starting work", 1
desk and 2 landed crates, on the top row; "Release", 2 desks, alone on
the second row at the full width, more than half of it empty):

> still getting some weirdness in the studio

Drawing that board with `placeMap` gives the screenshot's proportions
(rooms 208 and 118 units wide over one of 334, each 114 tall). Beside
the stretched room, the picture shows three more empty spaces. What
makes each:

- **Above the rooms** (about 100 px of the screenshot). `stack()`
  starts the top row at 38 units, "room above the top rooms for a
  thread's arc and its bubble". That is deliberate and needed while a
  thread is drawn: its bubble reaches 30 units over the rooms. But the
  space is kept when no thread is drawn, as here: a fault, and about
  four fifths of the gap. The rest is the pane's ordinary gap between
  two sections (`gap={1}`), which stays.
- **Right of the rooms** (about 36 px, against 2 at the left).
  `mapWidthFor` takes `RIGHT_MARGIN` (16 px) off the body for the
  pane's scrollbar (0119), and loses a little more by rounding to whole
  columns of 7.5 px. The margin is deliberate and stays. The fault is
  that only the map and the slider keep it: the header and the "Up
  next" bar run the body's full width, so the pane has two right edges
  and the map looks off-centre. Not confirmed: the exact split of the
  36 px, as the screenshot's scale isn't known (at 125% the sums fit).
- **Between a room's name and its desks.** Mostly deliberate: a row
  keeps 22 units over a worker's head for its emote (`ROW.emote`), and
  an empty desk is 12 units shorter than a person and stands on the same
  floor line (0089). The fault is the fixed floor: `roomNeed` never goes
  under `ROOM_HEIGHT` (114), while a row of full-size desks under a
  one-line name needs 108, and smaller desks need less still.

**The empty desks.** Nick, 2026-12-22, on 0186's sign-off, where a click
on an empty desk now says why nothing opens:

> works but why not just not display the empty desks at all

So most of what a room is sized for goes away. `atDesk` (`map.ts`) gives
a desk to every piece that isn't landed or queued, so a course with one
worker and five pieces held draws one person and five empty desks, each
of which can only say that it does nothing. The same pieces are already
counted twice in the pane: "5 waiting" in the legend, and in their
group's "Up next" chip, which counts `ready` and `waiting` (0156, 0186).
From here a desk is drawn only where a press does something. It is one
ticket with the rooms' sizes, since which desks are drawn decides both a
room's width and its height, in the same functions and tests.

Builds on 0153, 0119 (the map's inset and right margin), 0156, 0161 and
0186 (all done): 0186 made `at_work` mean a live worker, which the desk
rule reads, and wrote the line this ticket cuts down. It sits beside 0152 (groups out of balance, in the course's
report). 0130 (a paused run is drawn as waiting) gets no desk by this
rule, as no worker is at work on it. 0097, 0130, 0166 and 0179 also
change the Studio's files: no contract between them, but whichever lands
second rebases.

## Nick input

**Sign-off:** open the live Studio map in the desktop app on a course of
about 3 groups with at least one worker running, several pieces waiting
and, if there is one, a question for you; at the pane's narrowest and
widest. Check:
- every desk has a person at it, or is one that needs you, and a click
  on each does something;
- a group where everything only waits is a small room with its name and
  "3 waiting"; the number waiting is still under the map and in "Up
  next";
- as a worker starts or ends, no room disappears or changes places with
  another; a small room may grow for its first worker;
- a room is no wider than its desks and its name need, and a room alone
  on its row sits centred under the hub;
- with nobody talking, the rooms start just under the header;
- the header, the map, the "Up next" bar and the slider end at the same
  right edge;
- no desk is smaller than before.

The space left over a desk is for its mark. Comment on anything that
still looks bigger than it needs to be, and on whether you miss the
waiting desks.

## Scope

**Touches:** `studio/hooks/map.ts`, `studio/hooks/model.ts`, `studio/hooks/register.tsx`, `studio/types/index.d.ts`, `studio/tests/map.test.ts`, `studio/tests/pane.test.tsx`, `studio/tests/fixtures.ts`, `docs/studio-plugins.md`, `docs/status.md`, `changelog/0173.md`

**In:**
- **Which pieces have a desk.** A piece has a desk when a live worker is
  on it (`atWork`), in any state, or when it needs the user with no
  worker on it: `needs-you` (a question, a hold for the user) or `snag`
  (a failed check, a problem). Those two stay empty desks with their
  mark (0089). Every other `waiting` piece has none, whatever it waits
  for: held by the plan, never launched, idle, paused. Landed pieces
  stay crates and queued ones stay in the ring, as now. One function
  (`atDesk`) says it for the drawing, the sizes, the buttons and the
  terminal. A CLI before 0089 gives no `at_work` and still draws every
  piece as a person.
- **A live worker that waits keeps its desk**: one whose claim was
  refused, or this session's after a refused edit (0080). It is a person
  at a desk and opens on a click.
- **A room with no desk is compact, never gone.** Every group with a
  piece on the map keeps its room, in the conductor's order. With no
  desk it is its name and one line under it: its counts in the legend's
  words, zeros left out ("3 waiting", "3 waiting, 1 queued"), beside its
  crates and "+n landed". A group with only landed pieces has no such
  line, as its crates say it, nor has the empty board's one room (0110).
  Leaving the room out until a worker starts was rejected: rooms would
  come, go and trade rows with each worker, a thread would lose its end,
  and a group would vanish from the map while it has work left. Keeping
  a desk's height free in a compact room was rejected too: that is the
  empty box Nick reported.
- **A room with a desk says nothing of what waits.** Its title-bar badge
  stays workers at work and those that need the user (0161); the legend,
  the group's "Up next" chip and the room's hover have the rest. Which
  piece waits, and why, is on its ring segment's hover, as today.
- **What moves.** A room keeps its place in the order, and changes row
  only when the live desks no longer fit the row at their least size
  (`intoBands`, as now). A row's height changes when its first worker
  sits down or its last one leaves; that is accepted.
- **A press on an empty desk.** A snag's still drafts its question. A
  `needs-you` one's now drafts `What do you need from me on <its title,
  else its group>?` in the prompt box, in place of 0186's "nothing
  opens" line, so every press does something.
- **0186's line** stays for a worker at a desk that can't be opened: its
  session wasn't recorded, or the app no longer lists it or refused to
  open it. Its first reason ("no worker is at work on it right now") has
  no desk left to be pressed, so its words and code go.
- **The terminal.** Every piece keeps its dot in its state's colour,
  since the dots are the count of the whole course. Only the dot of a
  piece with a desk is a button; a waiting piece's is plain, as a queued
  or landed one's is. The band's dots don't change.
- **Width.** A room is at most as wide as it needs: the wider of its
  desks at full size (`DESK.w`) with its landed crates beside them, its
  name on one line with its badge, and, with no desk, its line of counts
  with its crates beside it; plus its padding, never under
  `ROOM_MIN`. The cap is on full-size desks, not on the least size
  `roomWant` asks, or desks would shrink. A room alone on a row, or on
  a row with space to spare, is not stretched. A room with many desks
  still gets the whole row and wraps (0153).
- **Height.** `roomNeed` follows the room's own name and rows of desks
  at its width, without the fixed `ROOM_HEIGHT` floor. The emote's space
  and a person's height stay reserved in every row of desks, empty desks
  included. A room with no desk is as tall as its name, its line of
  counts, its crates and its "+n landed" line need. Rooms of one row
  still share the tallest's height.
- **Rows.** `intoBands` keeps its spread of rooms over the rows. A row
  narrower than the map is centred, as the hub is, and threads still
  reach each room.
- **Above the rooms.** The space for a thread's arc and bubble is kept
  only while a thread that needs it is drawn; otherwise the top row
  starts at `INSET`. The workers' buttons follow, as they read the same
  layout. The map growing by that space when two workers start to talk
  is accepted.
- **Right edge.** The header and the "Up next" bar end where the map
  and the slider do, within a column. `RIGHT_MARGIN` stays, so nothing
  runs under the scrollbar.

**Out (do not do):**
- Changing 0153's minimum desk size or the wrapping rule.
- Removing the emote's space, `RIGHT_MARGIN` or the gap between the
  pane's sections.
- The legend (0156), the room's worker count (0161), what the course
  reports for groups (0152), or what "Up next" counts.
- The snapshot: `state`, `at_work` and the groups' counts stay as 0186
  leaves them. The CLI's code doesn't change.
- What a click on a live worker opens (0097), and pausing a run (0130).

## Implementation steps

1. `atDesk` first, as every size below follows from it; then the compact
   room's line in `roomNeed`, `roomWant` and `placeRoom`.
2. In `band()`, cap each room's width at its need, give what a capped
   room leaves to the rooms still under theirs, and leave the rest of
   the row empty. Keep the "held" pass for rooms that need more than
   their share. Centre the row in `bandBoxes`.
3. Drop the fixed floor from `roomNeed`, then check that `arrange`'s
   height pass (it settles in a few passes, the height only growing)
   still holds.
4. In `stack()`, take the top space from whether a thread is drawn;
   `mapAspect`, `placeMap` and `mapSvg` must agree on it.
5. In `model.ts` and `register.tsx`: the needs-you draft, `whyClosed`
   without its first reason, and the header's and the "Up next" bar's
   width.
6. The tests, next to 0153's, 0119's and 0186's; then the docs' words on
   empty desks (`docs/studio-plugins.md`, `docs/status.md`, the comments
   in `studio/`) and the changelog.

## Acceptance criteria

Boards, at 240, 576 and 606 px: **A**, 3 groups of 1, 2 and 1 live
workers (2026-12-20); **B**, of 3, 1 with 2 crates, and 2 live workers
(2026-12-21); **C**, one group with 1 live worker and 2 pieces held, one
with 3 held, one with a question and no worker, a failed check and no
worker, and 1 held.

- [x] On every fixture board, a piece has a desk exactly when a live
      worker is on it or its state is `needs-you` or `snag`; no other
      `waiting` piece is drawn at a desk or has a button.
- [x] On board C the legend says "6 waiting", and each group's "Up next"
      chip still counts its held pieces.
- [x] On board C the second room is drawn with its name and "3 waiting",
      no desk and no button. A row of only such rooms, with one-line
      names and no crates, is under 48 units tall.
- [x] A live worker whose claim was refused, and the `me` run after a
      refused edit, are people at desks and open on a press.
- [x] Giving board C's second group a live worker, and taking it away
      again, leaves the same rooms in the same order and rows.
- [x] Every press on a desk opens a worker, drafts a question (a snag's
      and a needs-you's empty desk) or, for a worker that can't be
      opened, shows 0186's line; no text says that no worker is at work,
      and none holds an id.
- [x] The terminal draws one dot per piece, and only a piece with a desk
      has a button.
- [x] No room is wider than its full-size desks and crates, its name and
      badge on one line, or its line of counts and crates, need with
      their padding (or `ROOM_MIN`).
- [x] No desk is drawn narrower than before this ticket, nor under
      `MIN_DESK`; a room of many desks still takes the row and wraps.
- [x] Each row is no taller than its tallest room's `roomNeed`, and a
      room with one row of full-size desks and a one-line name is under
      114 units. No emote covers a room's name.
- [x] The rooms are in two rows (one above the hub, one below) as
      before, the first with the first two rooms, and a row narrower
      than the map is centred on the hub.
- [x] With no thread drawn, the top row starts at `INSET`; with one
      from a top-row room, its arc and bubble lie wholly inside the map.
- [x] The header, the map, the "Up next" bar and the slider share one
      right edge, within a column, and it leaves `RIGHT_MARGIN` free.
- [x] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- In `studio/tests/map.test.ts`, over every board `fixtures.ts` exports
  and board C: who has a desk, as the guard against a desk that does
  nothing. 0186's guard (the count at work is the people drawn) stays.
- In the same file: the compact room's words, its height, and the rooms'
  order and rows with and without the second group's worker.
- In the same file, on the three boards at the three widths: the rooms'
  width, height, rows and centring, and the desks' size.
- In the same file: the top row's place with and without a thread, and
  the bubble inside the map.
- In `studio/tests/pane.test.tsx`: the header and the "Up next" bar take
  the map's width; a press on a needs-you's empty desk drafts its
  question; a waiting piece has no button on the desktop or the
  terminal. 0089's and 0186's tests that press or draw a waiting empty
  desk change to this rule.
- 0153's desk-size and wrapping tests, and 0119's right-margin test,
  still pass unchanged.

## Completion notes

Done as scoped. The sign-off is Nick's, on the live pane: a preview mod
(`/studio-preview`) shows the new map on the course of now and on four
sample boards.

Choices a reader wouldn't expect:

- A room whose desks wrap onto more rows keeps a least height: one row of
  full-size desks and a least row more for each further one. 0153's test
  asks that it be taller than a room of one row, which small desks alone
  would not give once the fixed floor is gone.
- A crowded row that leaves a room with no desk too little for its counts
  on one line wraps them, rather than clip them or move the room to
  another row, as a worker starting must not move rooms.
- "+n landed" is drawn a little higher, and a room's rows grow by up to 7
  units where that line would run over the desks, so no emote covers it.
  Its room over the crates is kept only while it is drawn.
- The empty board's one room is only its name, about 25 units tall.
- The chips under the "Up next" bar wrap at the same right edge as it.
- 0153's tests are unchanged, but the fixture they draw gives its waiting
  pieces a live worker, as one with none has no desk any more.

Every desk of every fixture board, at each width from 240 to 900 px, was
compared with the layout before this ticket: none is narrower.

The checks run here: the Studio tests, fmt and the ticket lint; the full
Rust suite, with clippy and cargo-deny, runs in the pull request's CI, as
no Rust changed.

Coordinated: 0188 only waits, not told
Coordinated: 0207 only waits, not told

Guard: the tests of `studio/tests/map.test.ts` and
`studio/tests/pane.test.tsx` marked (0173): over every fixture board, who
has a desk, and each room's width, height and row.

Follow-ups: none
