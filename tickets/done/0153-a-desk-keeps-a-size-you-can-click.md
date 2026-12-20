---
id: "0153"
title: "A desk on the studio map keeps a size you can click: a full room wraps its desks onto more rows, and a landed mark is never bigger than a worker"
type: feature
milestone: "0.3.0"
model: opus-5.5 / gpt-6.1-sol
effort: medium
status: done
blocked_by: []
nick_input: sign-off
completed: 2026-12-20
---

# 0153 — A desk keeps a size you can click

## Context

Nick, 2026-12-20, on a screenshot of the Studio pane during a course of
24 items, with eight rooms, five of them holding one or two desks and
one, "Smoother courses", holding eleven desks drawn so small they are
hard to click:

> when deciding on categories I hope it first looks at the chosen ones
> and decides if it can fit in there or otherwise mold the category to
> fit the current ones in there + itself / bc rn we have so many 1
> worker categories / and the one with 7 workers the workers themselves
> have become so small it's hard to even click them we need to improve
> the experience somehow

And the same day, on a screenshot of a room with four small desks and
one landed crate (the box with a green check) drawn about twice as tall
as a desk:

> the done checkmarks should not be bigger than the workers, we want
> the workers to be clickable, done checkmark is a nice feature but
> should not be more prominent than the workers

Why it happens, in `studio/hooks/map.ts`: a room is one row of desks at
a fixed height (`ROOM_HEIGHT`), `placeRoom` divides the room's width by
its desk count (`ww = min(68, room / desk.length)`) with no lower
bound, and it takes the landed crates' width (up to 20 units each, 25
tall, four of them) off the room before the desks get any. `row` shares
the map's width among a row's rooms by weight, so a room of eleven
beside rooms of one still gets desks a few units wide. The layout is in
the map's own 336 units and doesn't know the pane's width, so it can't
hold a size in pixels either.

The grouping that made the rooms so uneven is 0152. This ticket holds
whatever the groups are: 0152 reports a crowded group, it doesn't
forbid one. It builds on 0086 (one layout places the drawing and the
hit areas), 0089 (empty desks) and 0119 (the map fits the pane's
width).

## Nick input

**Sign-off:** a screenshot of the pane at its usual width and at a
narrow one, on a course with a room of eleven desks beside rooms of
one, and a room with landed items.

## Scope

**Touches:** `studio/hooks/map.ts`, `studio/hooks/register.tsx`, `studio/tests/map.test.ts`, `studio/tests/pane.test.tsx`, `studio/tests/fixtures.ts`

**In:**
- **A smallest desk.** A desk's hit area, the button the pane lays over
  it, is at least 32 by 32 CSS pixels at every pane width from the
  narrowest the map is drawn at (`MAP_MIN`, 240 px) up. One exported
  constant holds the 32. The layout takes the width the map is drawn at
  (as `mapWidthFor` gives it) so it can hold a size in pixels; drawing
  and buttons still read one layout (0086's guard stays).
- **A full room wraps.** When a room's desks don't fit one row at that
  size, they go onto more rows and the room grows taller; the map grows
  with it (`mapAspect`). Desks are never shrunk under the minimum and
  never overlap. Each row of a room keeps the room's name clear of the
  emotes, as today.
- **Widths follow the desks.** A row's rooms share its width by desk
  count as today, but no room is narrower than its own desks at the
  minimum need (one desk and its name at least); when a row's rooms
  can't all have that, rooms move to a further row of rooms rather
  than squeeze. A room with many desks may take a row of its own.
- **The hit target is the whole desk.** The hit area is the desk's
  whole slot, person or empty desk, emote included, and slots tile the
  room's row with no dead strip between two desks. No hit area covers
  another's.
- **Landed marks give way.** A landed crate is never wider nor taller
  than the smallest worker body in its room (than a worker at the
  minimum size, in a room with none), and takes no width a desk needs:
  desks are placed first at the minimum or more, and the crates get
  what is left, shrinking, then stacking, then folding into the `+n`
  count. A crate is never a press target and never under a desk's hit
  area.
- The hover cards, threads and emotes follow the new places (they read
  the same layout).

**Out (do not do):**
- Which item is in which group, or any report on it: 0152.
- A new look for workers, desks, crates, rooms' colours, the hub or the
  slider; a scroll bar inside a room; hiding desks behind a count.
- The terminal's dots and VS Code's pane beyond what follows from the
  shared layout.
- What a press does (0081, 0086, 0089, 0097).

## Implementation steps

1. Give the layout the drawn width (`placeMap`, `hitMap`, `hitButtons`,
   `mapSvg`, `mapAspect` and their callers in `register.tsx`): the
   minimum in map units is `32 * WIDTH / mapWidth`. First, because
   every later step needs it.
2. `placeRoom`: desks first, in rows of as many as fit at the minimum
   or more; the room's height from its rows; then the crates in the
   space left.
3. `row` and `layout`: each room's least width, and as many rows of
   rooms above and below the hub as that takes.
4. The SVG stays under `SVG_LIMIT` at the largest board (the existing
   test), now taller.

## Acceptance criteria

- [x] With 1, 7, 11 and 24 desks in one room, alone and beside three
      rooms of one desk, at map widths of 240, 420 and 606 CSS pixels
      (narrow, middle, the usual 83 columns): every desk's button is at
      least 32 by 32 CSS pixels, lies inside its room and the map, and
      overlaps no other's (a test on the layout function and on
      `hitButtons`).
- [x] In those boards a room whose desks don't fit one row has more
      rows and is taller than a room of one desk, and the map's height
      (`mapAspect`) holds every room (a test).
- [x] Every room, its border included, still lies inside the map at
      each width, and a long name is still drawn whole (0119's tests,
      extended to these boards).
- [x] A desk's hit area contains its body and its emote, and two
      neighbouring desks in a row share an edge (a test).
- [x] A room with 4 desks and 1 landed, and a room with 2 desks and 6
      landed, at each of the three widths: no crate is wider or taller
      than the smallest worker body in the room, every desk keeps the
      minimum, no crate overlaps a desk's hit area, and the crates
      drawn plus `more` equal the landed count (a test).
- [x] The eleven-desk room of the screenshot (a fixture: eight rooms of
      11, 4, 2, 2, 2, 1, 1, 1 desks) passes the same checks at the
      three widths.
- [x] The map at the largest board stays under one Svg's limit.
- [x] The checks in `AGENTS.md` rule 9 pass, and the studio's own tests
      (`studio/tests/`).

## Tests required

- `studio/tests/map.test.ts`: the layout with 1, 7, 11 and 24 desks at
  the three widths; the two landed rooms; the screenshot's fixture; the
  hit area holding body and emote; a guard test that fails when a desk
  is placed under the minimum (as 0086's and 0119's guard tests do).
- `studio/tests/pane.test.tsx`: the pane's buttons over the
  eleven-desk room at the usual and the narrow width are each at least
  the minimum.

## Completion notes

Done as scoped, in `studio/hooks/map.ts`: the layout takes the width
the map is drawn at (`placeMap`, `hitMap`, `mapSvg` and `mapAspect`
each take it; `hitButtons` already did), `MIN_DESK` holds the 32, a
room sets its desks out in rows (`setDesks`), rooms go into as many
rows of rooms as hold them (`intoBands`), and crates take what the desks
leave at the room's right.

Choices a reader wouldn't expect:

- **A desk's slot is a little over 32 px**, by 2 px and a percent of the
  map: a button's Box spans whole percent of the map rounded down
  (0086), so the slot must be that much larger for the button itself to
  be 32. The map's height depends on the rows and the least row height
  on the map's height, so `arrange` settles the two in a few passes.
- **A room asks for its desks on one row** at the least width, and its
  name's longest word on one line. Rows of rooms are filled in the
  conductor's order with what fits; two rows at least for two rooms, one
  above the hub and one below, so a board that fitted before looks as it
  did. With three rows or more, the first half (rounded up) is above the
  hub.
- **A crate is at most 0.7 of the smallest worker body's height** in its
  room, not just "never bigger", and at most four are drawn, as before:
  Nick asked that a landed mark be less prominent than a worker. Desks
  give up width for one crate column only, and never under the least;
  with no room for a crate 6 units wide, every landed piece is in the
  `+n landed` count.
- **A wrapped room's floor** starts behind its first row of desks and
  runs to the room's foot, so every row stands on floor. Each row of
  desks after the first adds a least row to the room's least height, so
  a room that wraps is always taller than one that doesn't.
- **Under `MAP_MIN`** (a pane narrower than 240 px of map) the layout
  keeps `MAP_MIN`'s sizes in map units: nothing is promised there.
- The buttons are painted by row of rooms, room, row of desks, desk,
  farthest first: with rows inside a room, the old order by the hit
  area's foot let one Box cover a button painted before it.
- `docs/studio-plugins.md` and `CHANGELOG.md` are not in Touches and
  were left as they are: the docs name `placeMap` and `hitMap` without
  their arguments, and the change is the mod's alone.

Not done here, asked of this ticket by the conductor mid-run and written
as tickets instead (a conductor's message can't widen a Scope): a gap
between the rows of "Up next" chips (0155), and a legend that leaves
out a count of none, with the check of its "0 landed" (0156).

For Nick's sign-off, in the pane, on a course with a full room:

- Every worker and empty desk in a full room is big enough to click,
  at the pane's usual width and with the pane dragged narrow.
- A full room puts its desks on a second (third…) row and grows taller,
  rather than shrinking them; it may take a row of rooms to itself.
- A landed crate is clearly smaller than the workers beside it, and sits
  at the room's right, never over a desk.
- Hovering and clicking anywhere on a desk's slot, its emote included,
  opens that worker; no gap between two neighbours.

Follow-ups: 0155 (a gap between the rows of "Up next" chips), 0156 (the legend leaves out a count of none; its "0 landed" checked).
