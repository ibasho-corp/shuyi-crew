---
id: "0119"
title: "The studio pane fits its width: no room cut off at the right, a room's long name wraps, a gap under the Up next bar, and no dashed ring on the default level"
type: bug
milestone: "0.3.0"
model: opus-5.5 / gpt-6.1-sol
effort: medium
status: done
blocked_by: []
nick_input: sign-off
completed: 2026-12-20
---

# 0119 — The studio pane fits its width

## Context

Nick's review of the studio pane in the desktop app, on 2026-12-19,
with the course "Finish 0.3.0" running (four groups, two workers), found
four faults in the pane 0109 and 0110 drew and 0099's slider:

1. **The right-hand rooms are cut off.** The map's two right-hand rooms
   (the purple and the green ones) run past the pane's right edge: their
   right border and part of their floor aren't drawn. The map is laid
   out wider than the pane it's drawn in.
2. **A room's long name is cut off.** "Conductor and its recorded run"
   and "Studio in Codex and Grok Build" are clipped at their room's
   right edge. A name wraps onto a second line, or scales down to fit,
   and is never clipped.
3. **Up next has no gap.** The "Up next" bar and the row of chips under
   it touch. They need a couple of px between them.
4. **No dashed ring on the default level.** "How much I ask you" draws a
   dashed ring around the knob when no level is set (0099's `levelInForce`
   default, `map.ts`'s slider). Nick doesn't want it. The knob on
   Director, with "default" under it, says it already.

Added 2026-12-20, a fifth, low priority, from Nick's screenshot of the
pane, where the rooms' bottom border touches the top of the "2/3
landed" progress ring: "I want some couple px buffer b/w the worker
section and the 2/3 landed circle rn they share a border it looks bad
should have some buffer in b/w its low prio".

5. **The rooms and the progress ring touch.** The bottom border of the
   rooms and the top of the landed-count ring share a line. They need
   a few px between them.

## Nick input

**Sign-off:** a screenshot of the pane at its usual width and at a
narrow one, with four groups whose names are as long as the ones above.

## Scope

**Touches:** `studio/hooks/map.ts`, `studio/hooks/register.tsx`, `studio/tests/map.test.ts`, `studio/tests/pane.test.tsx`

**In:**
- The map's layout takes the width the pane gives it, and every room,
  its border included, lies inside it at each width the tests draw.
- A room's name wraps (or scales) inside its room; no name is clipped.
- A few px between the Up next bar and its chips.
- The default level's knob without the dashed ring; "default" under it
  stays.
- A few px between the rooms and the progress ring (the "n/m landed"
  circle), so the two never share a border, at each width the tests
  draw.

**Out (do not do):**
- Any other change to the map's look, the rooms' colours or the slider.
- Whether a waiting item's empty desk opens anything on a click: a
  separate question for Nick.

## Implementation steps

1. Find where the map's width comes from and why it exceeds the pane's
   (a fixed width, a margin counted twice, a scrollbar's width).
2. Lay the room's name out with a wrap at the room's width, the room
   growing to two lines where it must.
3. The gap and the ring are one line each.

## Acceptance criteria

- [x] At three pane widths, every room's box lies inside the map's
      width (a test).
- [x] A room named with 40 characters is drawn whole inside its room
      (a test).
- [x] The Up next bar and its chips have a gap between them.
- [x] No dashed ring is drawn on the default level (the test that wanted
      one now refuses it).
- [x] The rooms' bottom border and the progress ring have a gap
      between them at three pane widths (a test).
- [ ] Nick signs off on the screenshots: his merge of the PR is the
      sign-off (the PR's body says what to look at).
- [x] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- `map.test.ts`: the rooms inside the width at three widths; a long
  name's lines inside its room; no `stroke-dasharray` on the knob.
- `pane.test.tsx`: the gap between the Up next bar and the chips.
- `map.test.ts`: the progress ring's top lies below the rooms' bottom
  border by a few px, at three widths.

## Progress

Done but for Nick's sign-off, which is his merge of the PR: he looks
at the pane in the desktop app at its usual width and at a narrow one.

## Completion notes

- **The width.** The map was drawn `floor(bodyColumns × 7.5)` px wide,
  the whole body, while the desktop draws the pane's scrollbar inside
  that body once the pane is taller than its seat; and each room's box
  ran to the map's very edge, its border centred on it, so half the
  border fell outside the drawing anyway. Now `mapWidthFor`
  (`map.ts`) gives the map, and the slider under it, the body's width
  less `RIGHT_MARGIN` (16 px), and the rooms are laid 1 unit in from
  each edge. `MAP_MIN` (240 px) applies only when the pane says nothing
  of its width, so a narrow pane no longer gets a map wider than itself.
  The tests that recomputed the old width now call `mapWidthFor`.
- **Names wrap** at spaces into lines as wide as the room leaves after
  its icon (a word too long for a line is broken, never clipped),
  measured with the chips' character widths and 15% to spare. Every
  room in a row grows by a line for each extra line of the row's
  longest name, so the floors stay level; the desks stay on the floor,
  and a worker's hit area starts under its room's last line.
- **The gap** is the layout's, not the drawing's: the bar and the chips
  sit in one column with `rowGap` 0.2 cells (about 4 px on the
  desktop). A spacing step (`xs`) is no gap at all down on the terminal
  and in VS Code, so a number it is.
- **The hub's gap** (the fifth fault): the hub's disc (`HUB_R`, 37
  units) now stands `HUB_GAP` (5 units) clear of the rows above and
  below it, where it touched them; about 8 px at 83 columns, 3 px at
  30.
- **The ring**: the dashed ring around the default level's knob is gone;
  "default" under it stays.

Guard: `map.test.ts`'s "every room, its border included, lies inside
the map at each pane width" fails a room past the map's edge at 30, 60,
83 or 120 columns on every fixture; "a room's long name wraps" fails a
name line wider than its room; the slider test refuses
`stroke-dasharray`; "the progress ring stands a few px clear" fails a
gap under 2.5 px between the hub and any room at 30 to 120 columns;
`pane.test.tsx`'s Up next test fails without the
gap.

Follow-ups: none
