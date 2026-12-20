---
id: "0155"
title: "The "Up next" chips keep a small gap between their rows when they wrap"
type: feature
milestone: "0.3.0"
model: opus-5.5 / gpt-6.1-sol
effort: low
status: todo
blocked_by: []
nick_input: sign-off
completed:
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

- [ ] The chips' Box wraps with a row gap greater than 0 and no larger
      than a chip's height, from one exported constant (a test on the
      drawn tree, as 0119's test of `NEXT_GAP`).
- [ ] A guard: the test fails with the row gap at 0.
- [ ] The checks in `AGENTS.md` rule 9 pass, and the studio's own tests
      (`studio/tests/`).

## Tests required

- `studio/tests/pane.test.tsx`: the chips' row gap on the desktop and in
  VS Code, beside "the Up next bar and its chips have a gap between
  them (0119)".

## Completion notes

*(Filled in by the session that completes the ticket: what was done,
the choices a reader wouldn't expect (an interface or a format that
differs from what Scope names, a split), notes for Nick, and always a `Follow-ups:` line naming the
tickets it leaves, each item starting with its id or a placeholder
(`engine#?<slug>`), or saying `Follow-ups: none`. A `bug` adds a `Guard:`
line: what now fails if the problem comes back, or `Guard: none, <why>`.
A criterion that wasn't done stays unticked, `- [ ] ~~…~~ (not done:
moved to NNNN)` or `(not done: dropped, <why>)`.)*
