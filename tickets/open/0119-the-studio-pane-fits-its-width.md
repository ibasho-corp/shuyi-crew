---
id: "0119"
title: "The studio pane fits its width: no room cut off at the right, a room's long name wraps, a gap under the Up next bar, and no dashed ring on the default level"
type: bug
milestone: "0.3.0"
model: opus-5.5 / gpt-6.1-sol
effort: medium
status: todo
blocked_by: []
nick_input: sign-off
completed:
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

- [ ] At three pane widths, every room's box lies inside the map's
      width (a test).
- [ ] A room named with 40 characters is drawn whole inside its room
      (a test).
- [ ] The Up next bar and its chips have a gap between them.
- [ ] No dashed ring is drawn on the default level (the test that wanted
      one now refuses it).
- [ ] Nick signs off on the screenshots.
- [ ] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- `map.test.ts`: the rooms inside the width at three widths; a long
  name's lines inside its room; no `stroke-dasharray` on the knob.
- `pane.test.tsx`: the gap between the Up next bar and the chips.

## Completion notes
