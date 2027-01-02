---
id: "0314"
title: "Studio's map tests stay far under the test runner's 5 seconds, on a slow CI machine too"
type: bug
change: fix
milestone: "0.4.2"
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: todo
blocked_by: []
nick_input: none
completed:
---

# 0314 — Studio's map tests stay under their time

## Context

The `studio` check failed twice on one test of `studio/tests/map.test.ts`, with
nothing of Studio changed:

- `main` at `a25a2318` on 2026-12-31 (run 53056648591), after 5,104 ms;
- #272 at `7ad96ab3`, which changes only tickets, on 2027-01-02 (run
  53232910239, job 164850024879), after 5,173 ms.

    (fail) every room, its border included, lies inside the map at each pane width (0119's guard) [5173.58ms]
      Error: timed out after 5000 ms

`claude plugin test` gives each test 5 s. Claude Code is pinned in `ci.yml`
(2.1.345), and the runs that passed used the same one, so nothing CI installs
changed. The same test took 1.8, 1.8, 2.6 and 2.9 s in four runs that passed
between those two; in the two that failed the whole suite took 63 and 67 s in
place of 41 to 48. So the machine was slower, and the test has no room for it.

It lays out (`placeMap`) each of its boards at four widths. It isn't alone: in
the run of #272 these came next, all of them over many boards or widths:

| Test | Time |
|---|---|
| a talking worker's lines are drawn along their ways, at 606 px | 4,517 ms |
| a full room wraps its desks onto more rows | 3,694 ms |
| the count at work is the people drawn at work | 3,494 ms |
| a talking worker's lines are drawn along their ways, at 240 px | 3,187 ms |
| one layout draws the workers and places their hit areas | 3,095 ms |

Whether `placeMap` itself is slower than it need be isn't known. Studio calls
it to draw the pane, so a faster one helps there too.

**Ready on landing:** nothing has to come before it.

## Nick input

None.

## Scope

**Touches:** `studio/hooks/map.ts`, `studio/tests/map.test.ts`, `studio/tests/fixtures.ts`, `changelog/0314.md`

**In:**
- Measure where the time of these tests goes: the layout, the drawing or the
  test's own checks.
- Where the layout does work twice, it does it once, with the same map drawn.
- A test that is still over 1 s on a CI machine is split by board or width, or
  lays each board out once for all its checks. Every board and width stays
  checked.

**Out (do not do):**
- A longer time limit as the fix, or fewer boards or widths.
- Any change to how the map looks.

**Estimated size:** small.

## Implementation steps

1. Time `placeMap` and `mapSvg` on the largest board, alone.
2. The layout, then the tests that are still slow.

## Acceptance criteria

- [ ] In the pull request's own CI run no test of `studio/tests/` takes over
      1.5 s; the completion notes have the slowest five, before and after.
- [ ] Every board and width checked before is checked still.
- [ ] The map drawn of each fixture board is the same as before, byte for byte.
- [ ] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- The ones there, and one that bounds the work of a layout by a count, not by
  the clock.

**Guard (planned):** that count: it fails once the layout does the work again
that made these tests slow.

## Completion notes

*(Filled in by the session that completes the ticket.)*
