---
id: "0187"
title: "One bounded measurement on Nick's machine records what a worker of this repository really takes in memory, phase by phase, alone and beside others, and shuyi-crew.ron's session need is set from it"
type: research
change: fix
milestone: "0.3.1"
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: done
blocked_by: []
nick_input: none
completed: 2026-12-24
---

# 0187 — A worker's real memory is measured once

## Context

Nick, 2026-12-21, on the studio's "Automatic, up to 4 at once" and the
4 GB Crew sets aside for each worker:

> can we run a small eval at some point to figure out the exact memory
> pressure for this repo (one time) and then expose it later as an
> autotune for where crew is installed on other repos' envs?

This is the first half, the one-time measurement; 0189 is the autotune
and takes its margin and its check from the record made here.

The 4 GiB is `SessionNeed::DEFAULT` (`cap.rs`, 0003), a guess nobody
measured. A project can already set its own, `session: Some((memory_mib:
…))` in `shuyi-crew.ron` (0007), and this repository sets none. Its
`checks` lines carry no `{jobs}`, so each worker's build may use every
core, and several at once is not one worker's figure times a count.

0188 (the cap counts a running worker twice) is apart from this: it
changes what the need is divided into, not the need.

## Nick input

None. The run needs a quiet machine; the script checks for that itself
and hands back when it isn't (below).

## Scope

**Touches:** `docs/research/0187-worker-memory.md`, `docs/research/0187-worker-memory.ps1`, `shuyi-crew.ron`, `docs/shuyi-crew-ron.md`

**In:**
- **A script**, PowerShell 7, kept beside its record: a one-time tool,
  so no subcommand and no dependency. Once a second it lists the
  processes and sums, for each worktree it built in, the processes it
  started there and their descendants (cargo, rustc, the linker, the
  test binaries): resident memory and private bytes. It also reads the
  machine's available memory and its commit charge, since on Windows a
  build can fail on the commit limit with memory still free.
- **The phases**, in a worktree of its own with its own `target/`: a
  cold build of every target, clippy, nextest, each alone. Then the
  three in order in 2 worktrees at once, then in 4. No count above 4.
- **The harness's share**, by reading only: the harness's process tree
  with no sub-agent open and with some, divided by their number. This
  may be read during an ordinary course, since it starts nothing.
- **The bounds:**
  - It starts only if no build runs in another worktree of this clone,
    and at least 24 GiB is available. It looks again before each phase.
  - If another build appears during a phase, that phase's figures are
    dropped and the phase is run again once.
  - It stops when available memory falls under 8 GiB, or after 90
    minutes in all, ending only the processes it started.
  - The step to 4 worktrees is skipped if the figures for 2 say it would
    cross that floor.
  - It removes its worktrees at the end, however it ends.
- **The record**, `docs/research/0187-worker-memory.md`: the date, the
  commit, the machine (cores, memory, Windows and Rust versions), the
  method, a table of each phase's peak at each count, the harness's
  share, what was skipped or stopped, and the need drawn from it.
- **The need:** the highest per-worktree resident peak over all phases
  and counts, plus the harness's share, plus a quarter, rounded up to
  256 MiB. If private bytes peak above resident memory by more than
  that quarter, they are used in its place, and the record says so.
- `shuyi-crew.ron` sets `session.memory_mib` to it, with a comment
  naming the record, and `docs/shuyi-crew-ron.md` links the record from
  *A run's cap and `session`*.

**Out (do not do):**
- Changing `SessionNeed::DEFAULT`: one repository says nothing of
  another's.
- Learning the need: 0189. How the cap counts running workers: 0188.
- The need in cores and disk, macOS and Linux.
- Any run in CI, or a second run on a schedule.

## Implementation steps

1. The script, tried on one short phase with the floor set above the
   memory now available, to see it stop and clean up.
2. The run. It is this ticket's only use of the machine: if the machine
   isn't quiet, hand back unfinished saying so, rather than waiting or
   measuring anyway. The conductor starts it when no other worker builds.
3. The record, the profile's field and the docs' link.

## Acceptance criteria

- [x] The record has a peak for each phase alone and for 2 worktrees at
      once, and for 4 or the reason it was skipped.
- [x] It says how each figure was read, well enough to repeat it, and
      shows the need's sum from the table.
- [x] A trial with the floor set above the memory available stops the
      script, leaves none of its processes and none of its worktrees,
      and touches no other process; the record says it was tried.
- [x] `shuyi-crew cap` here prints the measured need as
      `shuyi-crew.ron`'s.
- [x] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- None beyond the trial above: the script runs once and ships in
  nothing.

## Completion notes

Measured on 2026-12-24 on Nick's machine: the record is
[`docs/research/0187-worker-memory.md`](../../docs/research/0187-worker-memory.md).
`shuyi-crew.ron` sets `session.memory_mib: 6144`: a cold build's resident
peak (4307 MiB) and the harness's share (325), plus a quarter, is 5888, and
6144 is the next step, at which the cap's workers also fit under the commit
limit.

What a reader wouldn't expect:

- **The Scope's rule for the need was changed**, by the course's conductor.
  The rule took private bytes (9344 MiB) and gave 12288, but `cap` divides
  free physical memory by the need, a different limit from the one committed
  memory meets: it would have allowed 2 workers where 4 builds at once ran in
  12.3 GiB of 36. The need now comes from the resident peak, raised to the
  smallest step at which the cap's highest count, at 9344 MiB each, stays
  inside the free commit in every reading. 0220 has the cap read the commit
  limit itself.
- **nextest in 4 worktrees has no figure.** The script failed in it once
  (its own bug, fixed), then dropped it twice because Nick's game was
  building. The need is a build's, so it doesn't hang on it.
- **What counts as another build:** any of this clone, or more than 4
  compilers of another project at once. The ticket named only builds in this
  clone's worktrees; Nick's game compiled almost without a break, so a
  stricter rule would have measured nothing.
- The script uses Windows job objects to know its processes and to end only
  them, and stops on the room under the commit limit too, at the same floor.

Follow-ups: 0219 (a test that failed with 4 worktrees at once), 0220 (the
cap weighs committed memory against the commit limit).
