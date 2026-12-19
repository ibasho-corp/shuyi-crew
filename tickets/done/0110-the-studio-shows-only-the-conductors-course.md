---
id: "0110"
title: "The studio shows only the conductor's course: with no course in force the pane shows no one at work, and the rest of its UI"
type: feature
milestone: "0.3.0"
model: opus-5.5 / gpt-6.1-sol
effort: medium
status: done
blocked_by: []
nick_input: none
completed: 2026-12-19
---

# 0110 — The studio shows only the conductor's course

## Context

On 2026-12-19 Nick loaded the studio mod to try conducting, in a
repository where no course was in force. The band said "2 of 45 landed"
and the pane "30 at work, 7 waiting, 6 queued, 2 landed". The 30 "at
work" are every run the journal has opened since it began (2 days, 103
events), most of them merged on GitHub long ago (0099 and 0101 to 0108
among them), never journaled as landed. Nick:

> "I want only the tickets landed for the current conductor session
> ... this is useless as shown"

> "it should be blank if theres no session..... this is overwhelming as
> I just loaded it to try conducting"

> "nothing as in no agents at work rest of UI should show"

Today `status --pane` ([`docs/status.md`](../docs/status.md), *The last
plan written*) scopes the board to the course when one is in force, and
otherwise to the last plan's items, every open run, and the landings of
the plan's stretch. Without a course, that fallback is what overwhelmed
him. A run merged outside `land` staying open is 3752's (a landed event
the clone writes when it first sees the merge); this ticket doesn't
need it, as a course's board holds only the course's items.

**Decision (Nick's words above):** the studio is the conductor's view.
With no course in force, no piece is on the board: no worker at work,
waiting, queued or landed, every count 0. The rest of the pane's UI
draws as always (the map's room with no one in it, up next, the cap,
the level slider), ready for a course to start. The band, which only
counts pieces, draws nothing until a course has one.

## Nick input

None: the decision is above, in his words.

## Scope

**Touches:** `crates/shuyi-crew/src/status.rs`, `crates/shuyi-crew/schemas/status-pane.v1.json`, `docs/status.md`, `docs/studio-plugins.md`, `studio/hooks/register.tsx`, `studio/hooks/model.ts`, `studio/tests/pane.test.tsx`, `studio/tests/fixtures.ts`

**In:**
- `status --pane --json` with no course in force answers an empty board:
  no runs and no groups (an empty board the mod draws). With a
  course in force it answers as today: the course's items only, its
  landings counted from the course's event.
- The band draws nothing while the board has no piece (`next(e)`); with
  a course it counts only the course's items ("N of M landed").
- The pane without a course draws its whole UI with an empty board: the
  map with no worker, every count 0, up next empty, the cap and the
  level slider as today; with a course, as today.
- `docs/status.md` and `docs/studio-plugins.md` say so; the schema
  stays `v1` if the shape is unchanged, else moves as its rules say.

**Out (do not do):**
- Journaling a landing for a run merged outside `land` (3752).
- The knob that blanks the desktop pane (0109).
- `status` without `--pane`, and the plan's own window: only the pane's
  board changes.

## Implementation steps

1. In `status.rs`'s `pane`, without a course in force, answer no runs
   and no groups; keep `cap`, `level` and the other fields as today.
2. In the mod, draw the band only when the board has a piece, and make
   sure every part of the pane draws with an empty board (the map, the
   legend, up next, the slider) rather than the "Reading the studio…"
   line or a blank.
3. Update the fixtures and the docs.

## Acceptance criteria

- [x] In a repository with a `shuyi-crew.ron`, a journal holding open
      runs and no course, the band draws nothing and the pane draws its
      whole UI with no worker and every count 0.
- [x] With a course in force, the band's "N of M" and the pane's counts
      are the course's items only, whatever else the journal holds.
- [x] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- A `status --pane` test: open runs and no course give no runs and no
  groups; a course gives its items only.
- Pane tests on each surface: no course draws no band, and the pane's
  map, up next and slider with no worker; a course draws as today.

## Completion notes

`status --pane --json` builds its board from the course alone: with a
course in force its items, and no open run or landing outside it; with
none, no runs and, as no group is in force without one, no groups. The
other fields (`cap`, `level`, `plan_age`) answer as before, and the
schema's shape is unchanged, so it stays `v1`. The plan's landed window
is still written and kept by `plan` and `status`; the pane no longer
reads it.

In the mod, `hasPieces` gates the band, which draws nothing on an empty
board (a stale plugin's warning still shows), and the map draws its one
room, empty, when the board has none, so the pane draws whole: the map
at "0/0", the legend, up next, the cap and the slider. Tests: a `status
--pane` test (open and landed runs without a course give an empty board;
a course gives its items only, an open run outside it left out), the
pane and band tests on each surface with the new `NO_COURSE` fixture,
and the earlier pane tests that read a board without a course now
journal one.

Follow-ups: none.
