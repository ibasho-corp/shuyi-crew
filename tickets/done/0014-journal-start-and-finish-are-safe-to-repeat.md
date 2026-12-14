---
id: "0014"
title: "`journal start` is safe to repeat and `journal finish` refuses what closes nothing, so a resumed worker takes no second slot and a conductor's finish ends the run it names"
type: bug
milestone: First release
model: opus-5.5 / gpt-6.1-sol
effort: medium
status: done
blocked_by: []
nick_input: none
completed: 2026-12-14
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

- [x] `journal start` twice on one branch and item gives one event and
      the same id, and `plan`'s cap is unchanged.
- [x] `journal start` for a second item on a branch with an open start
      is refused, naming the start.
- [x] A `finish` from another branch without `--branch` is refused; with
      it, it closes the start, and a later sweep of the deleted branch
      writes no `outcome-unknown`.
- [ ] ~~With 0029 done, the refused `start` and `finish` exit with its
      refusal code.~~ (not done: moved to 0029, which isn't done; the
      refusals exit 1 until it gives them its code)
- [x] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- Unit: start twice; start for another item; finish with and without
  `--branch`; the cap from a fixture journal.

## Completion notes

The journal's start and finish now go through two checked writers in
`crates/shuyi-crew/src/store.rs`, both under the journal's lock:

- **`Locked::start`:** a branch with an open start of the same item
  appends nothing and returns that start. `journal start` prints its id
  and says "already started" on stderr. An open start of another item
  is refused, naming that start; the last line says to finish it or
  use a branch of its own.
- **`Locked::finish`:** it closes the open start of the item on this
  branch, on `--branch <b>`, or `--start E<n>`, and refuses when there
  is none. The error names the item's open starts, each with the flag
  that closes it, or says the item has none.

A `finish` event now records the start it closes, in a new optional
field `start` (in the schema, `journal-event.v1.json`). `open_starts`
closes a start by that id, so a finish written from another worktree
closes the right run. A finish without `start`, as older journals hold,
still closes its own branch's start of the item.

From review, three more rules:

- **Old journals:** a journal written before this change may hold one
  run as several starts of one item on one branch. A finish closes them
  all, as the old finish did.
- **Another worktree:** a start of the same item from another worktree
  is refused, not reused, so the sweep never closes a moved worker's
  run as gone.
- **Delayed finishes:** the docs say a conductor finishing a run it saw
  earlier passes `--start`, since `--branch` closes whichever run is
  open on that branch now.
- **A late outcome:** `--start E<n>` may name a start the sweep already
  closed as `outcome-unknown`, to record how it really ended: once a
  run, whichever of its starts it names, and not after an older finish
  that names no start and closed no run (each run of its item that had
  no outcome then takes it as its own, whether it was written before or
  after the sweep). A finish whose run already has its outcome (a retry)
  is refused naming the finish that gave it. The journal is replayed once
  into runs (`Replay` in `store.rs`), which the open starts and the late
  outcome both read, and a repeated start syncs the journal before it
  prints the id.

`Locked::append` refuses a `start` or `finish`, so a later writer (the
conductor of 3708) can't skip the checks. `docs/live-state.md` and the
help describe the new rules and flags.

Deviation: 0029 isn't done, so the refusals exit 1, the error code, as
the ticket's *Either order* clause allows. The criterion is moved to
0029, which already says so.

Note: this machine ran short of memory during the checks (other
sessions held 72 of 73 GB committed). rustc crashed, git calls failed
and an incremental cache broke, so the checks ran one compile job at a
time with `RUST_MIN_STACK` and `CARGO_INCREMENTAL=0`. Every failure
before that was "out of memory" or "paging file too small"; all pass
on rerun.

Guard: `a_start_or_finish_is_never_appended_unchecked`,
`a_start_twice_on_one_branch_and_item_is_one_event` and
`a_finish_closes_the_start_it_names_or_is_refused`,
`a_finish_closes_every_start_a_journal_from_before_0014_holds_for_its_run`
and `a_start_of_its_item_from_another_worktree_is_refused` and
`a_start_closed_as_outcome_unknown_takes_its_outcome_late_by_its_id` and
`a_swept_run_takes_one_late_outcome_whatever_its_starts_and_a_later_run_its_own`
`a_later_run_started_first_doesnt_let_an_earlier_run_take_two_late_outcomes`,
`a_finish_through_a_partly_swept_runs_start_ends_all_of_it` and
`another_branchs_finish_naming_no_start_leaves_a_swept_run_its_late_outcome`,
`a_conductors_old_finish_gives_its_runs_their_outcome_before_or_between_sweeps`
and `a_finish_again_says_its_run_has_its_outcome` in
`crates/shuyi-crew/src/store.rs`;
`a_finish_from_another_branch_needs_its_flag_and_then_no_sweep_calls_it_lost`
in `crates/shuyi-crew/tests/live.rs`; and the repeated start in
`a_live_runs_exclusive_claim_holds_an_item_and_its_own_item_isnt_run_again`
(`crates/shuyi-crew/tests/plan.rs`), whose plan keeps its cap.

Follow-ups: none.
