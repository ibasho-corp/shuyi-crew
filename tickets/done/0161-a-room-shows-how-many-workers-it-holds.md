---
id: "0161"
title: "A room's title bar shows how many workers are at work in it, and how many need you, as numbers"
type: feature
milestone: "0.3.0"
model: opus-5.5 / gpt-6.1-sol
effort: low
status: done
blocked_by: []
nick_input: sign-off
completed: 2026-12-20
---

# 0161 — A room shows how many workers it holds

## Context

Nick, 2026-12-20, on a screenshot of the map (rooms are the course's
groups, each with a desk per worker):

> also might be worth it to show the number of agents working in each
> category not just visually but just the number somehow, somewhere, bc
> some categories can have like 7+ agents and its hard to see all the
> agents or count them quickly if u can just quickly scan the clusters it
> would be good

Why: `placeRoom` and `room` in `studio/hooks/map.ts` draw a room's icon
and name in its title bar and one desk per worker, and the counts exist
only in the room's hover (`roomWords`, built on `countStates`). A room
with seven or more desks has to be counted by eye.

Design (decided here): a small badge at the right end of the title bar,
drawn in the room's own title row, never over the name:

- a pill with the number of workers **at work** in the room
  (`state === 'working'`), in the working colour (`COLOR.working`);
- when a worker **needs you**, a second pill beside it with that number,
  in the needs-you colour. Waiting, snag and landed are not badged: the
  desks, the "+n landed" line and the hover already carry them, and a
  third pill would not fit the narrowest room;
- a pill whose count is 0 is not drawn, and a room with neither draws no
  badge;
- the badge's width is taken off `nameWidth(w)` (a room's name wraps
  inside what is left), so the name wraps earlier and is never covered or
  cut by the badge. Digits only, one font size, two digits at most
  ("9+" past 99).
- the hover (`roomWords`) and the map's alt text keep every count.

Neighbour, not a blocker: 0156 (the legend, empty rooms, spokes) edits
the same file (`mapSvg`, `rooms`, `legendItems`), not `room`'s title bar
or `nameWidth`. They merge in either order apart from a textual overlap.

## Nick input

**Sign-off:** the map on a course with a room of seven or more workers:
the number of workers at work, and of those that need you, readable at a
glance in each room's title bar, at the narrowest width too. Comment on
the look (size, colours, position) if it is not quick to scan.

## Scope

**Touches:** `studio/hooks/map.ts`, `studio/tests/map.test.ts`, `studio/tests/pane.test.tsx`

**In:**
- The badge above, drawn in `room` from a count `placeRoom` computes
  (carried on `PlacedRoom`), and `nameWidth`/`nameLines` reading the
  room's badge width so the name never runs under it.
- Its `<title>` says what it counts ("3 at work", "1 needs you").

**Out (do not do):**
- The legend, the hub, the chips, the landed crates, the desks' look.
- Counts for waiting, snag or queued pieces.
- A change to the snapshot, `model.ts` or `register.tsx`.

## Implementation steps

1. `placeRoom`: count the room's `working` and `needs-you` runs; add the
   badge's width to the title row's reserved right margin before
   `nameLines` wraps the name (`headHeight` follows the wrapped lines).
2. `room`: draw the pills at the right end of the first name line.
3. Tests at the narrowest and the widest widths.

## Acceptance criteria

- [x] A room with 7 working workers draws a pill reading 7 in the working
      colour; with none at work, no such pill (a test).
- [x] A room with a worker that needs you draws a second pill with its
      count in the needs-you colour; with none, no second pill (a test).
- [x] A room with neither count draws no badge (a test).
- [x] At 240 px and at 606 px of map width, the badge's box lies inside
      the room, overlaps none of the name's lines, and the name's lines
      still fit `nameWidth` (a test at each width).
- [x] The badge's number is capped at "9+" past 99 and never widens past
      two pills of three characters (a test).
- [x] The room's hover and the map's alt text still list every state's
      count (a test).
- [x] The checks in `AGENTS.md` rule 9 pass, and the studio's own tests
      (`studio/tests/`).

## Tests required

- `studio/tests/map.test.ts`: `placeMap` and `mapSvg` on a room with 7
  working and 2 needs-you workers, with one count only, and with none,
  at map widths 240 and 606.
- `studio/tests/pane.test.tsx`: the badge as drawn in the pane at the
  narrowest width.

## Completion notes

`placeRoom` counts the room's working and needs-you runs into pills
(`PlacedRoom.badge`), right-aligned in the title row; `nameWidth(w,
badge)` takes the badge's width off the name, and `roomNeed`/`roomWant`
read it too, so a name wraps earlier and never runs under a pill. Each
pill has its `<title>` ("7 at work", "2 need you").

Not what a reader might expect: the ticket's cap read "9+" past 99; it
is drawn "99+", the three characters its own acceptance line allows
("9+" for 100 would read as a smaller number).

After Nick's look at the preview: a band now gives each room the width
its name needs on two lines, then on one, where the row has it, before
sharing the rest by desks; so a badge never leaves a long name one word
to a line beside empty space.

Follow-ups: none
