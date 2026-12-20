---
id: "0121"
title: "The watcher wakes the conductor only for conflicts that touch its course's runs, and a first pass over branches long merged journals no flood"
type: bug
milestone: "0.3.0"
model: opus-5.5 / gpt-6.1-sol
effort: medium
status: todo
blocked_by: []
nick_input: none
completed:
---

# 0121 — The watcher wakes only for the course

## Context

During the course "Finish 0.3.0" (2026-12-19), the conductor's
`shuyi-crew watch --until-event --after E134 --harness claude-code
--fetch` exited after one pass with 672 `conflict` events (E135 to
E806), 264 KB of output for the conductor to read. Nearly all were
between branches outside the course: another session's branch
(`claude/studio-as-mod-0d8806`) against old `t00NN-…` branches of
tickets long done, which `--fetch` takes in as other clones' runs
(`others.rs`, ticket 0020) because a claim ref or a branch is still on
origin. None needed the conductor. A conflict is one event per pair
state (`watch.rs`), so the first pass after a long gap journals every
pair at once.

It cost the conductor a wake turn and most of a context window, in the
middle of adding a ticket to the course (0120).

## Nick input

None.

## Scope

**Touches:** `crates/shuyi-crew/src/watch.rs`, `crates/shuyi-crew/src/others.rs`, `crates/shuyi-crew/src/claim.rs`, `docs/live-state.md`, `studio/skills/conduct/references/journal-events.md`

**In:**
- `watch --until-event` ends on a `conflict` or `cleared` only where
  one side is a run of the course (or, with no course, a run of this
  clone); others are still journaled, and wake nobody.
- An origin branch whose pull request is merged or closed, or whose
  item's ticket is in `tickets/done/` on `main`, is no live run: it is
  merged with nothing.
- The watcher's output to the conductor stays short: past a bound, a
  count per kind and the step's line.

**Out (do not do):**
- Deleting anyone's branches or claim refs.

## Implementation steps

1. Find which of the 672 pairs' sides are live by `others.rs`'s rule
   and why the old branches count.
2. Filter the wake, then bound the output.

## Acceptance criteria

- [ ] A conflict between two branches outside the course is journaled
      and doesn't end `--until-event` (a test).
- [ ] A branch whose pull request is merged isn't a live run under
      `--fetch` (a test).
- [ ] The output past its bound is counts, not lines (a test).
- [ ] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- As in the criteria, with temp repositories.

## Progress

- Paused by the conductor (coordination fix first). Done, uncommitted
  checks: `watch::after` counts a `conflict`/`cleared` only where a side
  is a run of the course (no course: of this clone), so the stop hook too;
  `watch::wake_lines` prints counts past 40 events; `others::discover`
  reads `gh pr list --state closed` and drops a branch whose PR is
  merged/closed at origin's tip with none open (`Remote::ended`, `gone`).
  Unit tests in watch.rs and others.rs; docs, journal-events row,
  CHANGELOG.
- Left: run the rule 9 checks (clippy was clean); the "ticket in
  `tickets/done/` on main" rule is not implemented: Crew reads no ticket
  (rule 4) and the graph lists open items only, so a missing id isn't
  known done; the merged-PR rule covers the incident. Then claim/push,
  notes, `ticket done`, report. Land order: after 0042 (also edits
  live.rs): PR as a draft, `Waits on: <0042's PR> (builds-on)`, merge
  main and reconcile live.rs once 0042 lands.

## Completion notes
