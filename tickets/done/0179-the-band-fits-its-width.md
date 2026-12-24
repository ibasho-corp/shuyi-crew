---
id: "0179"
title: "The band above the prompt never runs past its width: one dot per piece only while they fit, otherwise a count per state"
type: bug
milestone: "0.3.1"
model: opus-5.6 / gpt-6.1-sol
effort: low
status: done
blocked_by: []
nick_input: sign-off
completed: 2026-12-23
---

# 0179 — The band fits its width

## Context

Nick, 2026-12-20, installed Shuyi Studio as a plugin
(`claude plugin install shuyi-studio@shuyi-crew`) and opened a desktop
session in Shuyi Engine's repository, which has 500+ ready tickets. The
band Studio draws above the prompt was one row of 100+ amber dots running
off the right edge of the window, and nothing else in view:

> "this is the ui/ux in engine"

Why, in `studio/hooks/register.tsx` (the `ui.render` hook for
`AbovePrompt`): the band draws `now.runs.map(...)`, one `●` `Text` per
piece in its state's colour (`COLOR`, `studio/hooks/model.ts`; amber is
`waiting`), in a `Box flexDirection="row"`, then `landedLine(now)` ("N of
M landed") and the needs-you pill. Nothing measures the row: it neither
wraps nor stops, so a course of more pieces than the band has columns
pushes the dots, the count and the pill past the edge. The terminal
pane's dot row (the `Pane` render, `now.runs.map(...)` before
`landedLine`) is built the same way and overflows the same way.

What the engine held: its journal (`<git common dir>/shuyi-crew/`) has a
course in force, goal "Engine: 3D", 109 items, set at `E39` from the
worktree of the engine session on `t4063-tickets-graph-for-crew`. So the
band was right to draw a course (0110: it draws only the course's
pieces); the 109 dots are that course's pieces, most waiting. The
`shuyi-crew` installed on Nick's machine was 0.2.0 then. A course of a hundred
items is normal in a repository of this size, so the band must draw one.

With no course in force, the band already draws nothing (0110, Nick's
decision of 2026-12-19, and its test "with no course in force the band
draws nothing on any surface"). That stays: this ticket only adds the
no-course case to the width tests, so it can't regress.

The fix is a polish fix for 0.3.1. Builds on 0045 (the snapshot), 0110
(the course only) and 0156 (the legend leaves out a count of none, the
same rule for the counts here); sits beside 0161 (a room's worker count,
on the map, PR 135) and 0173 (a room's size, on the map), which touch
`map.ts`, not the band.

## Nick input

**Sign-off:** in the engine repository with its "Engine: 3D" course (109
items) in force, look at the band above the prompt with the window
narrow and wide: it fits on its one line, shows how many pieces are in
each state and "N of M landed", and the needs-you pill when one needs
you. Then in a repository with a course of 5 items: one dot per piece,
as before. Comment on whether the counts read well, or whether you'd
rather see something else in their place.

## Scope

**Touches:** `studio/hooks/register.tsx`, `studio/hooks/model.ts`, `studio/tests/pane.test.tsx`, `studio/tests/fixtures.ts`, `docs/studio-plugins.md`

**In:**
- One pure function in `model.ts` decides the band's row from the
  snapshot and the band's width in columns: one `●` per piece, as today,
  when the dots, "N of M landed" and the pill fit; otherwise one `●` per
  state that has pieces, in the legend's order (`LEGEND`), each with its
  count and word ("● 3 at work ● 104 waiting ● 2 landed"), a state with
  none left out (0156's rule); and if even that doesn't fit, the counts
  are dropped, longest first or all at once (implementer's choice, said
  in the notes), down to "N of M landed" and the pill. The row is never
  wider than the band and never wraps.
- The band's width: the columns the `AbovePrompt` render's event gives
  (`e.viewport`), with a safe default when it gives none (the
  implementer reads what the desktop, terminal and VS Code surfaces pass
  and says which field is used). Desktop widths in the tests map to
  columns at the pane's 7.5 px a column (`mapWidthFor`'s ratio): 240 px
  is 32 columns, 900 px is 120.
- The terminal pane's dot row uses the same function, so it fits the
  pane's width (`bodyColumns`) the same way; its dots stay pressable
  where they are drawn one per piece.
- No course in force: the band still draws nothing (0110); the tests
  below cover it at both widths.
- `docs/studio-plugins.md`, *Where it shows*: the band's one line says
  dots while they fit, counts per state otherwise.

**Out (do not do):**
- The map, its rooms and their counts (0161, 0173), and the legend.
- What the CLI's snapshot holds, or which pieces a course has (0110 and
  `shuyi-crew course`): this is drawing only.
- A band for no course (0110 decided it draws nothing; reopening that is
  Nick's).
- The band's notes rows (install, update, auto-update), which are text
  the harness wraps.

## Implementation steps

1. Add the row function to `model.ts` (pure: snapshot and width in,
   a list of segments out), with the width each segment takes, the pill
   and "N of M landed" kept last to drop.
2. Use it in the `AbovePrompt` render and in the terminal pane's dot
   row; read the width from the event.
3. Add fixtures of 5, 60 and 600 pieces in mixed states to
   `studio/tests/fixtures.ts`, and the tests below.
4. Update the doc's line.

## Acceptance criteria

- [x] At 240 px (32 columns) and 900 px (120 columns), with courses of
      5, 60 and 600 pieces, the band's drawn row is no wider than the
      band: the sum of its texts' widths (a `●` one column) is at most
      the width, and it is one row.
- [x] 5 pieces at both widths, and 60 at 900 px: one `●` per piece,
      "N of M landed", and the pill when a piece needs you.
- [x] 600 pieces at both widths, and 60 at 240 px: no dot per piece; a
      `●` with a count per state that has pieces where they fit, and
      always "N of M landed" and the pill when a piece needs you, unless
      the width can't hold even those (then the pill first).
- [x] No course in force: the band draws nothing at both widths, on
      every surface.
- [x] The terminal pane's dot row follows the same rule at 40 and 120
      `bodyColumns` with 600 pieces.
- [x] No drawn string leaks an id, a branch or a path (the existing
      `leaks` check).
- [x] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- In `studio/tests/pane.test.tsx`: the band at 240 and 900 px for 5, 60
  and 600 pieces and for no course, on the terminal, desktop and VS Code
  surfaces, checking the width, the one row and which form is drawn.
- The terminal pane's dot row at 40 and 120 columns with 600 pieces.
- A unit test of the row function at widths 0, 10, 32 and 120.
- The existing band tests ("a dot per piece…", "with no course in force
  the band draws nothing…") pass unchanged.

## Completion notes

The band and the terminal pane's row of dots now draw what one pure
function, `bandRow` in `model.ts`, gives for the snapshot and a width in
columns: the first of these that fits: a dot per piece; a dot and a count
per state that has pieces, landed left out; "N of M landed" alone; each
with the pill.

Choices a reader wouldn't expect:

- **The pill has a short form**, its hand and number ("✋ 1"). At 32
  columns, 5 dots, "1 of 5 landed" and "✋ 1 needs you" take 34, so the
  criterion for 5 pieces at 240 px can't be met with the long one. The
  short form comes before dropping the counts, and the pill goes only
  when even the short one doesn't fit beside "N of M landed". Its button
  keeps the whole label.
- **The counts go all at once**, not longest first: the longest is mostly
  the biggest, and what would be left reads as the whole course.
- **No count for landed**, though Scope's example has one: "N of M
  landed", which every form keeps, already says it.
- **The width is `props.bodyColumns`**, not `viewport.columns`: Claude
  Code's types say it is the columns the band is laid out in, on every
  surface, less the five it keeps for its own mark, beside a docked pane
  too. The viewport's, less those five, only caps it, and 32 columns
  (240 px) stand in where neither is given.
- **Below "N of M landed"** the row is empty: nothing is cut in half.

Sign-off: Nick, 2026-12-23, "lgtm", on a preview pane that drew this
row function before and after: 27 pieces, 109 pieces, and 109 at 32
columns. He didn't see the band itself in a real window: what the desktop
app passes as its width was read from Claude Code's types.

Guard: `studio/tests/pane.test.tsx`, "the row of pieces at 0, 10, 32 and
120 columns, and never wider than any width (0179)", which tries every
width from 0 to 140 for the band and the pane, and the drawn rows at 240
and 900 px on each surface.

The changelog entry is in `changelog/0179.md`, not `CHANGELOG.md`: 0206
collects these files at the release.

Coordinated: told 0135, 0139, 0150, 0176, 0190, 0198 and 0199 before the
first edit; 0190 and 0199 also edit `register.tsx` and `CHANGELOG.md`,
0199 `pane.test.tsx`, and 0139 `CHANGELOG.md`, each in other places, with
no order agreed.

Follow-ups: none
