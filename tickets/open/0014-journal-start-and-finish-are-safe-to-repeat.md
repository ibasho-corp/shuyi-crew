---
id: "0014"
title: "`journal start` is safe to repeat and `journal finish` refuses what closes nothing, so a resumed worker takes no second slot and a conductor's finish ends the run it names"
type: bug
milestone: First release
model: opus-5.5 / gpt-6.1-sol
effort: medium
status: todo
blocked_by: []
nick_input: none
completed:
---

# 0014 — `journal start` and `finish` are safe to repeat

## Context

Found by the harness-audit doc of "Unhobbling agent harnesses"
(claude.dev blog, 2026-12-08), second pass of 2026-12-13: H4, a start
that isn't safe to repeat, and a failure that looks like success.

`journal start <item>` (`live.rs`) appends a new `Start` every time,
with no check of the open starts. `plan`'s live runs make one run per
open start, and `wave::cap` counts `started.len() - items.len()` as
extra runs of one item and takes each off the cap. 3708 replaces
workers mid-ticket and starts each with `/work-ticket NNNN`, so a
successor re-runs the start: from then on `plan` silently takes a slot
off the cap, with no reason printed, until the item ends (one `finish`
closes both starts, `store.rs`). A start for another item on a branch
that already has one is accepted too, which breaks one item, one
branch.

`open_starts` closes a start only when a `Finish` has the start's
branch and item. `journal finish` appends whatever it is given and
prints the new id. A finish written from another branch (the
conductor's worktree after a landing, a script on `main`) or with a
mistyped item exits 0 and closes nothing: the item keeps its slot, and
when its branch is deleted after landing the sweep journals
`outcome-unknown` "branch gone" for an item that landed, so 3742's and
3717's graders read a landed item as lost.

## Nick input

None.

## Scope

**In:**
- `journal start <item>` on a branch with an open start for the same
  item appends nothing, prints that start's id with "already started"
  and exits 0. On a branch with an open start for another item it is
  refused, naming that start and item. 3708's conductor-written start
  goes through the same check.
- `journal finish <item> <outcome>` is refused when no open start for
  `<item>` exists on this branch; the error names the item's open
  starts, their branches, and the flag that applies.
- `--branch <b>` (or `--start E<n>`) lets a conductor finish a
  worker's start from its own worktree. The help line says which start
  a finish closes.
- **Either order with 0029:** if 0029 is done, the refused `start` and
  `finish` exit with its refusal code, not the error code, and their
  last line names the recovery; if not, 0029 gives them that code.

**Out (do not do):**
- The `capped` outcome and the conductor's starts: 3708.

## Implementation steps

A suggested plan.

1. The open-start check in `live.rs`, under the journal's lock.
2. `finish`'s refusal and `--branch`.
3. The help text.

## Acceptance criteria

- [ ] `journal start` twice on one branch and item gives one event and
      the same id, and `plan`'s cap is unchanged.
- [ ] `journal start` for a second item on a branch with an open start
      is refused, naming the start.
- [ ] A `finish` from another branch without `--branch` is refused; with
      it, it closes the start, and a later sweep of the deleted branch
      writes no `outcome-unknown`.
- [ ] With 0029 done, the refused `start` and `finish` exit with its
      refusal code.
- [ ] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- Unit: start twice; start for another item; finish with and without
  `--branch`; the cap from a fixture journal.

## Completion notes
