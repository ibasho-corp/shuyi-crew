---
id: "0127"
title: "A watcher pass holds the store's lock only to read the journal and write its events, never through its fetch and merges, so course, journal sessions and step don't time out behind it"
type: bug
milestone: "0.3.0"
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: done
blocked_by: []
nick_input: none
completed: 2026-12-22
---

# 0127 — A watcher pass holds the store's lock only to write

## Context

In the course "Finish 0.3.0" (2026-12-19), the conductor's `shuyi-crew
watch --until-event --after E820 --fetch` held the store's lock for its
whole pass, observed over 10 minutes. Meanwhile `course`, `journal
sessions` and `step` each waited `deadlines.lock_wait_secs` (120 s) and
gave up naming the holder (`store.rs`, ticket 0024).

`watch::pass` (`watch.rs`) reads the runs and their worktrees outside
the lock since 0126, but then takes `store.lock()` again and keeps it
through `clear`, `merge` and the overlaps' write. `merge` runs one `git
merge-tree --write-tree` per pair, plus the reads that mark a path
mechanical. 0121 (done) cut which pairs count and what is printed, not
how long the lock is held.

**What 0143's second run on Shuyi Engine showed (2026-12-21 to 22).**
The `conduct` skill's loop runs on `watch --until-event`, while that
conductor's brief forbade `watch` because of this ticket. It ran it
three times all the same, and no worker reported a blocked store. The
journal fits that: the longest pass wrote its events over 31 s (E221 to
E252), under the 120 s a waiter allows, and each watcher ended after its
first pass. A watcher that finds nothing repeats the pass every 60 s,
and more live branches make each pass longer. The 10 to 12 minutes each
of those watchers took to wake the conductor were its step's planning,
which doesn't hold the store's lock: 0192.

**Decided: this fix, not a change of the skill.** Stepping by hand on
each worker's end and each merge would leave conflicts, overlaps,
refused claims and blocking problems unseen until the next step. The
skill's loop stays as it is, and the advice not to run `watch` ends when
this lands.

## Nick input

None.

## Scope

**Touches:** `crates/shuyi-crew/src/watch.rs`, `crates/shuyi-crew/src/watch/overlap.rs`, `crates/shuyi-crew/tests/watch.rs`, `docs/live-state.md`, `CHANGELOG.md`

**In:**
- A pass reads the journal and the runs under the lock, lets go, runs
  the fetch and the merges without it, then takes the lock again to
  write: before each event it re-reads the pair's last state and writes
  nothing when another writer already wrote that state, so a pair still
  has one event per state with two watchers at once.
- The same for `clear`'s reads of gone branches, and for the overlaps'
  write: a run that ended while the merges ran gets no new event.
- `docs/live-state.md` says when a pass holds the lock.

**Out (do not do):**
- Which pairs are merged or wake anyone: 0121.
- Changing `lock_wait_secs`.
- The `conduct` skill's loop, and the time the watcher's step takes:
  0192.

## Implementation steps

1. Split `pass` into a read under the lock, the merges without it, and
   a write under it with the state re-checked.
2. Tests for the lock's window and for two passes at once.

## Acceptance criteria

- [x] While a pass's merges run (a test makes one slow), another
      command takes the store's lock well within `lock_wait_secs` (a
      test: the guard).
- [x] Two passes over the same pairs at once journal each pair state
      once (a test).
- [x] A run that ends during the merges gets no conflict or overlap
      after its end (a test).
- [x] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- As in the criteria, with temp repositories.

## Completion notes

`watch::pass` reads the runs under the store's lock and lets go, reads
the worktrees and merges every pair without it, then takes it again,
reads the runs and each pair's last state anew, and writes. `merge` no
longer takes the lock at all; `watch::journal` writes what it found. The
fetch was already outside the lock (`live.rs`).

Choices a reader wouldn't expect:
- A pair another writer journaled since the pass read the runs is left
  as it is even when this pass found another state, as an overlap's was
  (0126): its reading may be the older one. The next pass merges it
  again. For the same reason, such a pair isn't cleared on this pass's
  fetch saying the other clone's run is gone.
- A run started during the merges on the branch of one that ended is
  left to the next pass too: the readings are the ended run's.
- The slow merge of the tests is a git merge driver that waits for a
  file, so they wait on states, not on times.

CodeRabbit's review of the pull request found that a run that ended but
kept a claim still counted as the one the pass had read, and that a
local branch named `origin/…` was taken for another clone's: both fixed
here.

Coordinated: told 0143 (`local_a58cc640-0a6c-41c1-8a21-53b28cbcf34b`) and 0192 (`af7208e4a20b5a633`) before the first edit
Coordinated: 0192 (`CHANGELOG.md` only, one bullet each: no shared piece, no order)
Coordinated: 0196 (`CHANGELOG.md` only, one bullet each: no shared piece; 0196 merges `main` after this lands)

Guard: `the_store_lock_is_free_while_a_pass_merges`,
`two_passes_at_once_journal_each_pair_state_once`,
`a_pass_leaves_a_pair_journaled_since_it_read_to_the_newer_reading`,
`a_run_that_ends_during_the_merges_gets_no_event_after_its_end`,
`a_run_that_ends_during_the_merges_and_keeps_a_claim_gets_no_event_either`
and
`a_run_started_on_the_branch_during_the_merges_waits_for_the_next_pass`
in `crates/shuyi-crew/tests/watch.rs`.

Follow-ups: none
