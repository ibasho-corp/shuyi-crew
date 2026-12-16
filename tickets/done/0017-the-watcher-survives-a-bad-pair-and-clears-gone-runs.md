---
id: "0017"
title: "The watcher keeps watching: a pair it can't merge is a note, not the end of the loop, and a run the sweep lets go of has its conflicts cleared"
type: bug
milestone: First release
model: opus-5.5 / gpt-6.1-sol
effort: medium
status: done
blocked_by: []
nick_input: none
completed: 2026-12-15
---

# 0017 — The watcher survives a bad pair and clears gone runs

## Context

Found by the harness-audit doc of "Unhobbling agent harnesses"
(claude.dev blog, 2026-12-08), second pass of 2026-12-13: H4, a failure
that looks like success, and stale state with no note.

- `watch::pass` calls `conflicts(root, &a, &b)?`. When a branch is
  deleted between `runs()` and the merge, `conflicts` falls back to its
  raw name, `git merge-tree` fails, and the `?` ends the pass; the `?`
  in `live.rs`'s watch loop then ends the watcher with exit 1. A
  long-running watcher stops on one bad pair, and the conductor sees no
  new `conflict` events, which looks like "no conflicts" while nobody
  is watching.
- The sweep closes a gone run's starts with `outcome-unknown` "so the
  history never ends on an open start", but leaves its `conflict`
  pairs. `last_states` keeps a pair in conflict until a `cleared`
  event, and a gone branch is never merged again. A conductor that
  pauses on conflicts (3708) keeps the surviving run paused with
  nothing saying why.

## Nick input

None.

## Scope

**In:**
- A pair whose merge fails becomes a note naming the pair and git's
  reason, and the pass goes on. `watch` exits non-zero only on store
  errors.
- When the sweep lets go of a run, it writes `cleared` for each pair
  naming that branch whose last state is a conflict, with an optional
  `why: "branch gone"` (journal schema minor version).
- **Either order with 3705:** if 3705 is done, `status` shows the age of
  the watcher's last pass, so a dead watcher is visible; if not, 3705
  adds it.

**Out (do not do):**
- The watcher's base and mechanical paths: 0019.

## Implementation steps

A suggested plan.

1. The per-pair note in `watch::pass`.
2. `cleared` from the sweep.

## Acceptance criteria

- [x] A pass with one pair whose branch was deleted after `runs()` notes
      that pair and still reports the other pairs; `watch` keeps
      running.
- [x] `conflict(a, b)`, then `b` deleted and swept: the pair's last state
      is `cleared`, with `why`.
- [x] Every error path of `watch::pass` other than the store's is a
      note: a test per path. (Guard for the class.)
- [x] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- Unit: `last_states` after a sweep's `cleared`.
- Integration: a pass with a branch deleted mid-pass.

## Completion notes

`watch::pass` now merges its pairs in `watch::merge`, where a pair whose
merge fails is a warning naming the pair and git's reason, its state
kept, and the other pairs are still merged; only the store's errors end
a pass, and so the watcher. The ticket's diagnosis was half right: `git
merge-tree` exits 1, its "they conflict", for a side it can't read too,
so a branch deleted mid-pass didn't end the watcher but journaled a
`conflict` on no path, a failure that looked like success. `conflicts`
now resolves each side to a commit first (`rev-parse --verify`) and
refuses an exit 1 whose output starts with no tree.

The pass's other error paths: the base probe was already a note; the
sweep's liveness probe already kept a run with a note (0013); the
sweep's `release` read of `origin` (`git remote get-url`) ended the pass
on a git error and is now a warning, the pushed refs still deleted.
`claim`'s own read of `origin` still fails with its reason, as 0013
asks.

`watch::clear` writes `cleared` with the new optional `why` for each
pair still in conflict that names a gone side: the sweep calls it with
its own reason ("branch `b` is gone", "worktree … is gone"), and, for
the rest of the class, each pass calls it for a branch that held a run
(a start or a claim) and is no longer live, because it finished or was
released: why "`b` is no longer a live run". A clean merge's `cleared`
has no `why`. The field is optional and the event's `v` stays 1 (the
journal has no separate minor number: an optional field is the minor
change). `context` shows the why.

3705 is done, so `status` shows the watcher's age: each pass writes its
end time to `watch.pass` in the store, and the clock beside the answer
(outside the digest) says `the watcher's last pass was 3m ago`, or `no
watcher has passed here`; in `--json`, `clock.watch` (schema updated,
the budget's reserve counts its widest line).

Guard: `watch::tests::a_pair_whose_branch_is_gone_is_a_note_and_the_others_are_still_merged`,
`watch::tests::a_pair_on_a_ref_git_cant_read_is_a_note_and_the_others_are_still_merged`,
`live::a_pass_with_a_pair_git_cant_merge_notes_it_and_reports_the_others`,
`live::a_git_that_cant_read_the_remote_doesnt_stop_the_watcher` (Unix),
`watch::tests::a_conflict_of_a_gone_side_is_cleared_once_with_its_why`,
`live::a_conflict_with_a_swept_branch_is_cleared_with_why`,
`live::a_conflict_with_a_finished_run_is_cleared_with_why`,
`status::tests::the_clock_says_how_long_since_the_watchers_last_pass`.

Follow-ups: none.
