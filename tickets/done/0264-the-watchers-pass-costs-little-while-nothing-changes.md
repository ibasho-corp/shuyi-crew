---
id: "0264"
title: "The watcher's pass over a big course takes seconds: every pair is merged by one git, and a pair whose two commits didn't move isn't merged again, by this watcher or the next"
type: bug
change: fix
milestone: "0.4.1"
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: done
blocked_by: ["0255"]
nick_input: none
completed: 2026-12-31
---

# 0264 — The watcher's pass costs little while nothing changes

## Context

**High priority, the first of the two** (0291 is the other). With about 50
open runs the pass takes 13 minutes and nothing is heard meanwhile: Nick's
Shuyi Engine chat reported it on 2026-12-31, on 0.4.0. This alone brings
the pass well under the 180 s after which a watcher counts as stopped.

**The cause.** `merge` in `watch.rs` goes through the pairs one after the
other, and `conflicts` starts five git processes for each: `commit_of`
twice, each a `git show-ref --exists` (`git::has_branch`) and a `git
rev-parse --verify`, then one `git merge-tree`. With *n* runs there are
*n*(*n*+1)/2 pairs, the base's included. Nothing is kept: the next pass
asks it all again, and so does the next watcher, which each wake starts.

**Measured on Shuyi Engine on 2026-12-31** (Windows, git 2.55, the computer
busy with other work), by its store and journal, reading only:

- 55 live runs, so 1,540 pairs and about 7,700 git processes. The first
  pass ended 792 s after the watcher began: about ten processes a second.
- Its runs were 53 branches with an open start and two with a claim alone.
- `git merge-tree --write-tree --stdin`, one process given all 1,431 pairs
  of the 53 and the base, answered in 22.9 s.

**Measured on this repository on 2026-12-28** (a debug build, two runs, two
open pull requests, every process counted): a pass every 60 s is 1.65 s of
CPU and 48 processes a minute, 2.7% of one core; without it 0.03%. 0255's
budget is under 1% with ten pull requests. 31 of the 48 are this pass.

**Not by skipping pairs that share no file**, as the report asks. 417 of
those 1,378 pairs of runs share a path by their own commits, but the others
can conflict too: the 53 runs had 9 different forks, and a branch with a
newer one brings the base's changes since; and a folder renamed on one side
conflicts with a file added in it on the other. One process makes that, and
running a few at a time, unneeded.

**Ready on landing:** it changes only how a pass asks, and no ticket has to
come before it.

## Nick input

None.

## Scope

**Touches:** `crates/shuyi-crew/src/watch.rs`, `crates/shuyi-crew/src/watch/*.rs`, `crates/shuyi-crew/src/claim.rs`, `crates/shuyi-crew/src/git.rs`, `crates/shuyi-crew/src/store.rs`, `crates/shuyi-crew/tests/watch.rs`, `docs/live-state.md`, `changelog/0264.md`

**In:**
- Every branch's commit, the base's and those of other clones' runs are
  read in one `git for-each-ref` a pass. The sweep's look for a gone branch
  (`gone` in `claim.rs`) and `marks` use it too.
- All pairs left to merge go to one `git merge-tree --stdin`. Where it ends
  early, the pairs it didn't answer are merged one by one, so a pair git
  can't merge is still one note and stops no other (0017).
- The answer of each pair of commits is kept in a file of the store, read
  by the next pass and the next watcher. A pass drops what it didn't use. A
  file that can't be read, or is of another version, counts as none.
- What a pass finds stays the same: the same `conflict` and `cleared`, with
  the same marks, for the same branches.

**Out (do not do):**
- A longer time between passes, or a pair left out by a guess.
- What the watcher does while a pass runs (0291).
- The listeners (0255), and the time a project's own commands take.

## Implementation steps

1. Count a pass's processes with `tests/trace/`, before and after.
2. The one read of the refs, then the one merge, then the kept answers. A
   conflict's marks hang on the base and the `resources` command too, so
   they are not kept with it.
3. Look at the reads for each worktree (`overlap::changes`, about six
   processes a run) and join those that can be.
4. Measure again as above, and write the numbers down.

## Acceptance criteria

- [x] A first pass over 50 runs starts one `merge-tree`, and git processes
      that grow with the runs, not the pairs: at most a fixed number a run
      and a fixed number more (a test that counts).
- [x] A second pass with nothing changed merges no pair, and neither does
      the first pass of a new watcher (a test that counts).
- [x] A commit that moved has its pairs merged at the next pass, and no
      other (a test).
- [x] A pair git can't merge is a note, and the others are answered (a
      test).
- [x] The completion notes have the CPU of an idle watcher with two and with
      ten runs, against 1% of one core, and the time of a first pass with 50.
- [x] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- Those named, in `tests/watch.rs`. The time limit the report asks for is a
  limit on the git processes, counted by `tests/trace/`: a time would fail
  on a loaded computer and pass on a fast one with the bug back. The 50
  worktrees are made with `--no-checkout`.

**Guard (planned):** the count with 50 runs fails once a pass starts a
process for each pair again; the count of a new watcher's pass fails once
the answers are no longer kept.

**Estimated size:** medium.

## Completion notes

A pass reads every branch with one `git for-each-ref`, merges what is left
with one `git merge-tree --stdin`, and reads each worktree with one `git
status`. How two commits merge, what a run's commits change and what they
delete are kept in `merges.json` in the store, by the commits' ids.

**Measured on 2026-12-31**, Windows, a debug build, two other workers
building:

- 50 runs, by the test's fixture: a first pass 11 to 15 s, and
  a new watcher's pass with nothing changed 4 to 5 s. The first starts one
  `merge-tree` and at most 212 git processes, the second none and at most
  62; it was about five for each of 1,275 pairs.
- An idle watcher, a pass every 60 s over five minutes, every process
  counted by a Windows job, no pull requests: with two runs 0.38% of one
  core and 7 processes a minute, with ten 1.18% and 23. So ten are still
  over 1%: half of what grows is the project's `resources` command, run
  once a run each pass, which this ticket leaves out and 0293 takes.
- `merge-tree --stdin` against one call a pair, on 231 pairs of this
  clone's branches, 75 of them in conflict: the same answers, in 2.9 s
  against 15.9 s.

Not checked on Shuyi Engine's own course. Its 1,431 pairs took one git
22.9 s (Context), and the rest grows with the runs.

What a reader wouldn't expect:

- Where git ends early, the pair it stopped on is merged on its own and the
  ones after it go to another `--stdin` git, not each to one of its own.
- A project's merge driver has git's standard input, so one that reads it
  takes pairs from git. Fewer answers than pairs has the last one checked
  on its own, and none is used unless it is the same.
- A branch the one read doesn't list is asked for on its own before it
  counts as gone: git leaves out a ref it can't read, and a run is never let
  go of for that.
- The kept answers count as none when the root's `.gitattributes` or
  `info/attributes` changes. A change of `merge.*` in git's configuration
  isn't seen (`docs/live-state.md`).
- The sweep before a claim reads its branches in one git too.

Guard: `a_pass_over_fifty_runs_starts_git_by_the_run_and_never_by_the_pair`
in `tests/watch.rs` counts the git processes of a first pass over 50 runs
and of a new watcher's.

Follow-ups: 0293 (a pass asks the `resources` command once), 0305 (a test of
`hosted.rs` that failed on a loaded computer)
