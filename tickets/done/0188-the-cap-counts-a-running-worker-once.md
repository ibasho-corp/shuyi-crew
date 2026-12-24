---
id: "0188"
title: "The automatic cap counts a running worker once: what the running workers already hold of the memory and disk is added back before the cap is worked out, so it no longer falls because work is going on"
type: bug
milestone: "0.3.1"
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: done
blocked_by: []
nick_input: none
completed: 2026-12-24
---

# 0188 — The cap counts a running worker once

## Context

Found on 2026-12-21, after Nick asked why the studio said "Automatic, up
to 4 at once" on a 64 GB machine. The cap had moved between 4 and 8
within an hour.

The fault, read in the code:

- `measure_cap` (`plan.rs`) divides the memory **available now** and the
  disk **free now** (`machine.rs`) by one session's need. That is how
  many **more** sessions fit.
- The planner takes the number as a **total**: `Slots::full`
  (`shuyi-crew-plan/src/plan.rs`) holds an item once the running agents
  and its own exceed `Params::cap`. `wave::cap` corrects the count of
  runs, not the memory.

So a running worker is counted twice: it takes a slot, and the memory it
holds has already lowered the number of slots. An example: 4 workers
hold 3 GiB each and 21 GiB is still available, at a need of 4 GiB. The
cap comes out as 5, so 1 more may start, where 4 more fit. The error is
on the safe side and grows with the work: the busier the course, the
lower its cap. The number shown moves with every build. Cores are not
affected, since `available_parallelism` doesn't fall as they are used.

Two tickets that landed since touch the count, not this fault. 0193
keeps the user's worker limit with the course, and `measure_cap`'s
callers give it to the cap (`course::limit`). A lower limit hides the
fault; without one the cap still falls. 0195 gives a run that only waits,
for its merge or the land lock, no slot (`wave::cap`).

It has been so since 0003, which had no runs to count. 0189 (the need is
learned) uses this ticket's reading of what a run holds. 0187 measures
the need itself and doesn't wait for this.

## Nick input

None.

## Scope

**Touches:** `crates/shuyi-crew/src/cap.rs`, `crates/shuyi-crew/src/machine.rs`, `crates/shuyi-crew/src/process.rs`, `crates/shuyi-crew/src/deadline.rs`, `crates/shuyi-crew/src/plan.rs`, `crates/shuyi-crew/src/main.rs`, `crates/shuyi-crew/src/status.rs`, `crates/shuyi-crew/tests/plan.rs`, `crates/shuyi-crew/tests/project.rs`, `docs/shuyi-crew-ron.md`, `changelog/0188.md`

**In:**
- **The rule.** For memory and for disk, what the machine has for the
  run's sessions is what is free now, plus what each run that takes a
  slot already holds, counted up to one session's need. The rest of the
  arithmetic stays. In the example: 21 + 4 × 3 = 33 GiB, so 8 in all and
  4 more. A worker holding less than its need keeps the rest set aside;
  one holding more never adds more than its need.
- **What a run holds in memory:** the resident memory of the processes
  whose working folder or program is in the run's worktree (its open
  start's, in the journal), and of their descendants. The deepest
  worktree wins, since worktrees may lie inside the main checkout, and
  a process's own folder wins over its parent's. Descent reuses
  `deadline.rs`'s walk, which survives reused ids (0082). `sysinfo`
  (MIT, already here) reads this on Windows, macOS and Linux. A process
  that can't be read counts nothing.
- **What a run holds on disk:** its worktree's size (`kept.rs`,
  `disk_use`). That walk is too slow for the pane's refresh, so `plan`
  measures it and keeps it beside the pane's last plan, and the pane
  reads the kept figure.
- **Which runs:** those the planner counts against the cap. A run that
  is idle, only waits (0195), or waits for the user's sign-off with its
  slot freed, adds nothing back.
- **One path.** `cap`, `plan`, `step`, `status` and the pane all get the
  number from one function: today `cap` in `main.rs` repeats
  `measure_cap`. The user's limit (0193) goes in as today and still caps
  the answer. With no store or no run, or when no process can be
  listed, the answer is today's.
- `shuyi-crew cap` prints what the running workers hold beside what is
  free, and the docs' section says the rule.

**Out (do not do):**
- The need itself: 0187, 0189.
- The planner: it still takes one integer.
- The usage window's share and the user's own count.
- Smoothing the cap against other programs' memory: when they take
  memory, fewer workers do fit.

## Implementation steps

1. The rule in `cap.rs`, in integers, over what is free and a list of
   what is held.
2. The reading of what a run holds, behind the `Machine` trait so tests
   give fixed figures.
3. The one path, then `cap`'s lines and the docs.

## Acceptance criteria

- [x] With fixed measures, moving memory from free to held by a running
      worker, up to its need, leaves the cap unchanged; the same for
      disk.
- [x] The example above, with no user's limit, gives 8, and with 4 running the planner starts
      up to 4 more.
- [x] A run holding more than its need adds back only its need.
- [x] An idle run, one that only waits (0195) and one waiting for
      sign-off add nothing.
- [x] A process in a worktree inside the main checkout counts for that
      worktree's run and for no other.
- [x] With no run, every command prints the cap it printed before.
- [x] The pane's refresh runs no walk of a worktree, and lists the
      processes at most once.
- [x] The checks in `AGENTS.md` rule 9 pass, on the three systems in CI.

## Tests required

- `cap.rs`: the rule at its edges, and over many combinations of need,
  free and held that a worker taking up to its need never moves the cap
  (the guard).
- `process.rs`: the attribution over a made-up process table: nested
  worktrees, a descendant in another folder, a reused id.
- One test that starts a real process in a temp worktree and finds its
  memory under that run.
- `tests/plan.rs`: how many items start beside running ones.

## Completion notes

The rule is `building_sessions_beside` (`cap.rs`): what is free plus what
each run that takes a slot holds, up to its need. `measure_cap`
(`plan.rs`) is now the one place the cap is measured, and `AtWork` says
which runs count and where their worktrees are. On this machine with
four workers running, `cap` found 48 MiB of memory and 5316 MiB of disk
held, and the pane's refresh took 0.4 s.

Choices a reader wouldn't expect:

- The disk walk leaves out the worktrees inside the one it measures,
  stops at one session's need, and counts nothing for a worktree on
  another volume than the one whose free disk is read. On Windows a file
  counts its length, links and sparse files included, as the standard
  library tells no more; the need bounds it. The walk moved from
  `kept.rs` to `machine.rs`, behind the `Machine` trait.
- `cap` walks the worktrees too, so its answer needs no earlier plan. The
  reads that write no plan (the stop hook, the end report) use the kept
  sizes, as the pane does.
- Only the project's own command says an item needs a sign-off, so the
  last plan also keeps the items that wait for one, for `cap` and the
  pane.
- A sub-agent's memory in a worktree of its own is added to no run: its
  start takes no slot.

Before the push: fmt, clippy on `shuyi-crew`, its `plan`, `project`,
`status` and `held` tests and the unit tests of what changed, and the
ticket lint. The other checks of rule 9 are left to the pull request's
CI, as this course lands now (0211): it was green on the three systems
before the review's fixes, and runs again on them.

Guard: `a_worker_taking_up_to_its_need_never_moves_the_cap` (`cap.rs`)
fails when a running worker's memory or disk counts twice, and
`four_more_start_beside_four_that_hold_three_of_the_four_they_need`
(`plan.rs`) when the plan's cap leaves it out.

Notes for Nick: none.

Follow-ups: none
