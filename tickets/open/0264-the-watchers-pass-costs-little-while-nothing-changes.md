---
id: "0264"
title: "The watcher's timed pass costs next to nothing while no branch, worktree or pull request changed"
type: feature
change: fix
milestone: "0.4.1"
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: in-progress
blocked_by: ["0255"]
nick_input: none
completed:
---

# 0264 — The watcher's pass costs little while nothing changes

## Context

0255 set a budget for the course's watcher: under 1% of one core over ten
minutes, idle, with ten pull requests. Its listeners keep to it. The pass
the watcher makes every 60 s does not, and is older than 0255.

Measured on Nick's computer on 2026-12-28, a debug build, two runs and two
open pull requests, every process the watcher started counted (a Windows
job's own accounting):

- with a pass every 60 s: 1.65 s of CPU and 48 processes a minute, 2.7% of
  one core;
- with none (`--every 600`): 0.02 s and no process a minute, 0.03%.

31 of the 48 are the branches' pass (`watch::pass`): for each live branch
its state, its changes and its worktree's status, then a `merge-tree` for
each pair, whether or not a tip moved. So it grows with the square of the
runs. The rest are the pull requests' and the verdicts' timed reads.

**Ready on landing:** it changes only what the pass repeats, and no ticket
has to come before it.

## Nick input

None.

## Scope

**Touches:** `crates/shuyi-crew/src/watch.rs`, `crates/shuyi-crew/src/live.rs`, `crates/shuyi-crew/src/hosted.rs`, `crates/shuyi-crew/src/git.rs`, `crates/shuyi-crew/tests/watch.rs`, `docs/live-state.md`, `changelog/0264.md`

**In:**
- A pair whose two tips are those of the last pass isn't merged again: its
  last answer stands, kept in the watcher's memory.
- The branches' tips and the base's are read in one call, not some for each
  branch.
- Whatever else the measurement shows to be repeated for nothing.

**Out (do not do):**
- A longer time between passes, or a change in what a pass finds.
- The listeners (0255).

## Implementation steps

1. Count the processes of a pass by a test's stand-in or `GIT_TRACE`.
2. Keep each pair's answer by its two tips.
3. Measure again as above, and write the numbers down.

## Acceptance criteria

- [ ] A second pass with nothing changed merges no pair (a test that counts).
- [ ] A tip that moved has its pairs merged at the next pass, and no other
      (a test).
- [ ] The completion notes have the CPU of an idle watcher with two and with
      ten runs, against 1% of one core.
- [ ] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- The two named, in `tests/watch.rs`.

**Estimated size:** small.

## Completion notes

*(Filled in by the session that completes the ticket.)*
