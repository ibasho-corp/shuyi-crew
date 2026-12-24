---
id: "0199"
title: "The studio pane's goal and its worker limit keep apart: the goal has a line of its own and wraps, the limit sits on the caption's line above it"
type: bug
milestone: "0.3.1"
model: opus-5.6 / gpt-6.1-sol
effort: low
status: done
blocked_by: []
nick_input: sign-off
completed: 2026-12-23
---

# 0199 — The goal and the worker limit keep apart

## Context

Nick, 2026-12-23, on a screenshot of the Studio pane's header in a chat
conducting a course on Shuyi Engine, just after Studio was updated to
0.3.0:

> looks unprofessional when I see the engine has the goal text so close
> to the # agents text

The screenshot: at the left a dim "Today's goal" over the bold goal "The
first release, and a quick sound check"; right after the goal, almost
touching it, a dim "Automatic, up to 8 at once", at a height between the
two lines.

**Read in `studio/hooks/register.tsx`** (the `Pane` render's `head`): the
header is one row with `justifyContent="space-between"`, holding a column
(the caption and the goal) and the limit's text. Three things are
missing:

- **No gap.** `space-between` only shares out room that is left over.
  Once the goal and the limit fill the row there is none, and no
  `columnGap` keeps them apart.
- **No alignment.** The row sets no `alignItems`, so the limit, one line
  beside two, lines up with neither.
- **No rule for a long goal.** Neither text sets `wrap`, and nothing says
  which gives way.

The same `head` is drawn on the terminal, the desktop and VS Code.

**Decided:** the two are no longer side by side. The dim caption "Today's
goal" and the dim limit share the first line, the limit at its right
end; the goal has the whole width of the line below and **wraps**, never
shortened, since it is the user's own words and the pane's title. So no
goal, however long, can meet the limit. In a pane too narrow for the
caption and the limit with their gap, the limit goes to a line of its
own under the caption. Only adding a gap to today's row was rejected: a
long goal would be squeezed into a narrow column beside the limit.

The limit's text can be long too: when the usage sets it, `capLine`
(`model.ts`) gives the reason's own words. It wraps as well.

**Overlaps, none a blocker** (whichever lands second merges `main`):

- 0173 gives the header the map's width, so its right edge meets the
  map's. This ticket sets what is inside the header, not its width.
- 0197 adds a line under the goal when the reading is old. It goes under
  the goal's last line.
- 0179 (the band, and the terminal pane's row of dots) and 0191 (the
  band's look for Crew) change other parts of the same files.

Builds on 0046 (the pane) and 0119 (the pane fits its width).

## Nick input

**Sign-off:** open the Studio pane in the desktop app on a course with a
goal of about eight words or more, and drag the pane from its widest to
its narrowest. "Today's goal" and "Automatic, up to 8 at once" are on
one line with a clear space between them, the goal is under them on its
own, and when it is too long it continues on a second line. The two
never touch. Comment if you'd rather have the limit somewhere else.

## Scope

**Touches:** `studio/hooks/register.tsx`, `studio/tests/pane.test.tsx`, `CHANGELOG.md`

**In:**
- The header is a column: a caption row, then the goal.
- The caption row holds "Today's goal" and the limit, at its two ends,
  with a column gap of at least 2 cells, and wraps when they don't fit
  side by side.
- The goal is a line of its own, a child of the column and not of the
  row, and wraps in full.
- With no goal, the limit is drawn alone; with no limit, the caption and
  the goal; with neither, no empty line.
- The same on the terminal, the desktop and VS Code.
- A changelog line.

**Out (do not do):**
- The words of the caption, the goal or the limit, and their colours.
- The header's width and right edge: 0173.
- The line on an old reading: 0197.
- The band above the prompt: 0179 and 0191.

## Implementation steps

1. The test below first; it fails on today's header.
2. The new `head`, with keys on the header, the caption row and the goal
   so that the test finds them.
3. Look at it in the desktop app at a narrow and a wide pane, with a
   short and a long goal. The test's drawn tree has no positions, so
   only this shows the real spacing.

## Acceptance criteria

- [x] With a goal of 120 characters or more, at 30, 60 and 120
      `bodyColumns`, on the terminal, the desktop and VS Code: the goal
      and the limit are never children of the same row, the goal's text
      is drawn whole and set to wrap.
- [x] The caption row has a column gap of at least 2 and wraps, on each
      of those surfaces and widths.
- [x] A limit whose text is the usage's own long reason wraps, and is
      still apart from the goal.
- [x] No goal: the limit alone and no caption. No limit: the caption and
      the goal. Neither: nothing is drawn for the header.
- [x] Guard: the test fails if the goal and the limit go back into one
      row, or if the caption row loses its gap.
- [x] In the desktop app, at the pane's narrowest and widest, a long goal
      and the limit don't touch (looked at, and said in the completion
      notes).
- [x] The checks in `AGENTS.md` rule 9 pass, and `claude plugin test
      studio`.

## Tests required

- `studio/tests/pane.test.tsx`: a long goal in a narrow pane, with the
  widths and surfaces above, read from the drawn tree as 0155's test of
  the chips' gap does. It is the guard (`AGENTS.md` rule 14).
- In the same file: the long usage reason, and the cases with no goal,
  no limit and neither.
- The existing tests of the goal's and the limit's words pass unchanged.

## Progress

Done, and signed off by Nick (2026-12-23). Left: the merge of its pull
request.

## Completion notes

The pane's header is a column: a caption row ("Today's goal" and the
worker limit, at its two ends, 2 cells apart at least, wrapping when they
don't fit side by side), then the goal on a line of its own, which wraps.
With neither a goal nor a limit there is no header at all.

A limit with no goal is drawn at the row's left end, not at its right as
before: it is alone on its line.

The guard is one test per surface and limit rather than one for all:
eighteen drawings in one test ran past the test runner's 5 seconds.

**Looked at in the desktop app** by Nick, 2026-12-23, his sign-off: "the
goal preview looks better". He saw a preview pane with the new header's
own layout (a short goal, a long one, and a limit in the usage's long
words), not a course's pane; the session that built it took no
screenshot of its own.

**The checks**, on a machine other runs had at 100%: the whole test run
passed but for two landing tests, and the plugin's tests but for one
older pane test that ran past its 5 seconds. The two passed when run
again by themselves, and the plugin's tests all passed in an earlier run
of the same code. This change touches no Rust.

Guard: `studio/tests/pane.test.tsx`, "a long goal wraps on a line of its
own, never beside the worker limit" (six tests, 0199); the header's test
and this one's first form both failed on the old header.

Coordinated: told 0135 (`af72c25f0a7de74e6`), 0150 (`a4662461c48d64d8e`), 0176 (`a95f4eb98874fa68e`), 0179 (`a1548f2d58de897f9`), 0190 (`acdd9de9f3d5c2a38`) and 0198 (`aacdfc7588af152bb`) before the first edit
Coordinated: 0176, 0179, 0190, 0198 and 0139 (`a3c2765405329e634`) share a file with this one but no piece of it, so no order was agreed

**Outside the Scope, at the conductor's word:** the older test "the pane
draws the goal, the map, up next and the level on desktop and VS Code"
ran past the plugin runner's 5 seconds in CI's `studio` job on other
pull requests (#166 and #167). It is now one test per surface, with the
same assertions, and so is this ticket's test of the header without a
goal or a limit. The longest of them took 2.8 s before and 1.5 s after,
and no limit was raised. Nothing yet fails when a test grows slow again.

Its changelog line is in `changelog/0199.md`, which 0206 collects at the
release, so that pull requests open side by side never clash on
`CHANGELOG.md`.

Follow-ups: none.
