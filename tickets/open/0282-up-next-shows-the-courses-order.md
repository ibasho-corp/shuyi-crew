---
id: "0282"
title: "The studio pane's \"Up next\" shows the course's order: what is marked next first, then every group in the order it gets a worker, the ones not started yet included"
type: feature
milestone: "0.5.0"
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: in-progress
blocked_by: ["0281"]
nick_input: sign-off
completed:
---

# 0282 — "Up next" shows the course's order

## Context

Nick, 2026-12-31, asked that a course hold an order of priority, and that
the studio pane show it, "including later groups that haven't started".
0281 makes the order, keeps it in the journal and gives it to the pane in
`status --pane`. This ticket draws it.

**What the pane does today** (`studio/hooks/map.ts`, `register.tsx`): "Up
next" has a bar with one segment per group with work to come, and under it a
chip per such group, "Shadows · 3 next · after your answer", both in the
order `groups` comes in. A group that hasn't started has its chip already,
once it is on the course.

Two things are missing:

- Nothing shows that a ticket or a group is marked next.
- A room's colour and icon come from the group's place in `groups`
  (`roomStyle(index)`), and so does the rooms' order on the map. A new order
  in the middle of a course would recolour every room and move the workers.
  0281 sends `named`, a place that never changes, for this.

**Ready on landing:** it waits only for 0281, whose snapshot it draws.

## Nick input

**Sign-off:** look at "Up next" in the pane, on a course of at least three
groups with one ticket marked next. Is it clear what gets the next free
worker, and what comes after? Comment on the words and on where the marked
ticket stands.

## Scope

**Touches:** `studio/hooks/map.ts`, `studio/hooks/model.ts`, `studio/hooks/register.tsx`, `studio/tests/fixtures.ts`, `studio/tests/map.test.ts`, `studio/tests/pane.test.tsx`, `docs/studio-plugins.md`, `changelog/0282.md`

**In:**

- **"Up next" reads in the order workers are given**, left to right, the bar
  and its chips alike: what is marked next, then the groups in the course's
  order, then "Other". No new section and no new heading.
- **A ticket marked next has a chip of its own, first**, in its group's
  colour and icon: its title, cut to fit, then "· first". This is the one
  title "Up next" draws, since the group's name wouldn't say which ticket
  the user asked for. Its group still counts it.
- **A group marked next** has its usual chip, moved to the front, with
  "· first": "Shadows · 3 next · first".
- **"first", not "next"**, on the chip: "3 next" already counts what is to
  come.
- **A group that hasn't started** has its chip in its place, as today.
- **Once a marked ticket has started or landed**, its chip goes.
- **A new order moves only "Up next".** Each room keeps its colour, its icon
  and its place on the map, by `named`, and its chip and segment keep that
  colour.
- The words for a reader that can't see the drawing say the same order.
- `docs/studio-plugins.md`: the "Up next" row of its table, its "never
  ticket titles" included.

**Out (do not do):**

- Changing the order from the pane, by a press or a drag.
- The step's line on why a later ticket started: the conductor says it.
- The band above the prompt, and the map itself.
- An item id, a branch or a hold code on a chip.

## Implementation steps

A suggested plan.

1. `named` and `next` in the model and the fixtures, then the rooms' styles
   and order by `named`.
2. The chips and the bar in the order in force, and the marked ones.
3. A preview for the sign-off, with a ticket marked next.

## Acceptance criteria

- [ ] The bar and the chips stand in the course's order, a group with
      nothing started included, and follow a new order at the next refresh.
- [ ] A ticket marked next has the first chip, with its title and "· first";
      a marked group's chip comes first with "· first"; with several marks
      they stand in the snapshot's order. The chip is gone once the ticket
      has started.
- [ ] After a reorder every room has the colour, the icon and the place it
      had, and each chip the colour of its room.
- [ ] A long title is cut, and the chips still wrap at the map's right edge.
- [ ] With no mark and no reorder the pane draws what it drew before.
- [ ] No chip shows an item id, a branch, a path or a hold code.
- [ ] Nick's sign-off on the pane.
- [ ] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- `map.test.ts`: the chips' and the bar's order, a marked ticket, a marked
  group, a title cut, and the rooms unchanged by a reorder.
- `pane.test.tsx`: the pane drawn with a mark and a group not started, and
  the test that no string it draws is an id, with the new chip in it.

## Completion notes

*(Filled in by the session that completes the ticket: what was done,
the choices a reader wouldn't expect (an interface or a format that
differs from what Scope names, a split), notes for Nick, and always a `Follow-ups:` line naming the
tickets it leaves, each already written and each item starting with its
id, or saying `Follow-ups: none`. A `bug` adds a `Guard:`
line: what now fails if the problem comes back, or `Guard: none, <why>`.
A criterion that wasn't done stays unticked, `- [ ] ~~…~~ (not done:
moved to NNNN)` or `(not done: dropped, <why>)`.)*
