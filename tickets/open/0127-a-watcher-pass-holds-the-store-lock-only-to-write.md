---
id: "0127"
title: "A watcher pass holds the store's lock only to read the journal and write its events, never through its fetch and merges, so course, journal sessions and step don't time out behind it"
type: bug
milestone: "0.3.0"
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: in-progress
blocked_by: []
nick_input: none
completed:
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

- [ ] While a pass's merges run (a test makes one slow), another
      command takes the store's lock well within `lock_wait_secs` (a
      test: the guard).
- [ ] Two passes over the same pairs at once journal each pair state
      once (a test).
- [ ] A run that ends during the merges gets no conflict or overlap
      after its end (a test).
- [ ] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- As in the criteria, with temp repositories.

## Completion notes
