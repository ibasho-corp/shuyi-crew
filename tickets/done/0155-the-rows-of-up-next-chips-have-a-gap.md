---
id: "0155"
title: "The "Up next" chips keep a small gap between their rows when they wrap"
type: feature
milestone: "0.3.0"
model: opus-5.5 / gpt-6.1-sol
effort: low
status: done
blocked_by: []
nick_input: sign-off
completed: 2026-12-20
---

# 0155 — The rows of "Up next" chips have a gap

## Context

Nick, 2026-12-20, on a screenshot of the Studio pane's "Up next" where
the groups' chips wrap onto two rows that nearly touch:

> the chips in 2 rows are too close together, there should be a small
> pixel buffer b/w each row

Why: in `studio/hooks/register.tsx` the chips' Box wraps with
`columnGap={1}` and `rowGap={0}`, so two rows of 18 px chips share an
edge. 0119 gave the bar and the chips a gap between them (`NEXT_GAP`,
a fifth of a row, 4 px on the desktop), not the chips' own rows.

Written by 0153's worker: the conductor asked for it inside 0153 during
its run, and a Scope isn't widened mid-run.

**Ready on landing:** it depends on nothing in 0153.

## Nick input

**Sign-off:** the pane narrow enough that the chips wrap: the rows have
a small gap, about the gap between two chips side by side.

## Scope

**Touches:** `studio/hooks/register.tsx`, `studio/hooks/map.ts`, `studio/tests/pane.test.tsx`

**In:**
- When the "Up next" chips wrap, a small gap between their rows, about
  as large as the gap between two chips in a row, on the desktop and in
  VS Code. One exported constant holds it, as `NEXT_GAP` does (a gap in
  cells down: the smallest step name is no cells at all on the terminal
  and VS Code, 0119).
- The same for the legend's items under the map if they share the
  problem (they wrap with `rowGap={0}` too): one look, one gap.

**Out (do not do):**
- The chips' size, words or colours; the bar; the gap between the bar
  and the chips (0119).
- Which legend items are drawn: 0156.

## Implementation steps

1. The chips' Box takes a `rowGap` from a new constant beside
   `NEXT_GAP`.
2. The legend's Box the same, if its rows touch.

## Acceptance criteria

- [x] The chips' Box wraps with a row gap greater than 0 and no larger
      than a chip's height, from one exported constant (a test on the
      drawn tree, as 0119's test of `NEXT_GAP`).
- [x] A guard: the test fails with the row gap at 0.
- [x] The checks in `AGENTS.md` rule 9 pass, and the studio's own tests
      (`studio/tests/`).

## Tests required

- `studio/tests/pane.test.tsx`: the chips' row gap on the desktop and in
  VS Code, beside "the Up next bar and its chips have a gap between
  them (0119)".

## Completion notes

A new exported `CHIP_ROW_GAP` (0.2 cells down, 4 px on the desktop, as
`NEXT_GAP`) beside `NEXT_GAP` in `studio/hooks/map.ts` gives both the
"Up next" chips' Box and the legend's Box their row gap; the legend's
rows touched the same way, so one look, one gap. Both Boxes now carry a
key (`chips`, `legend`) so the test finds them in the drawn tree.

The test (`pane.test.tsx`, beside 0119's) checks on the desktop and in
VS Code that both Boxes wrap with `rowGap` equal to the constant, and
that it is above 0 and below a chip's 18 px; with the gap at 0 it fails.

Nick: the sign-off is the pane narrow enough that the chips wrap.

Follow-ups: none
