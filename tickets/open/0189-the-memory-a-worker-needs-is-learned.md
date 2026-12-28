---
id: "0189"
title: "Shuyi Crew learns how much memory a project's worker needs on this machine from the landings it runs, uses it in place of the 4 GiB guess once it has seen enough, and says which number it uses and why"
type: feature
milestone: "0.4.0"
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: in-progress
blocked_by: ["0187", "0188"]
nick_input: none
completed:
---

# 0189 — The memory a worker needs is learned

## Context

Nick, 2026-12-21, on the 4 GB Crew sets aside for each worker:

> can we run a small eval at some point to figure out the exact memory
> pressure for this repo (one time) and then expose it later as an
> autotune for where crew is installed on other repos' envs?

0187 is the one-time measurement here. This is the autotune: in any
project, with nothing for the user to run or set.

It waits for 0188, whose reading of what a run holds (the processes in
its worktree and their descendants) is what it samples, and for 0187,
whose record settles the margin below and is what its answer is checked
against. The learned need is worked out in `shuyi-crew`; the planner
gets one integer, as today (`AGENTS.md` rule 7).

## Nick input

None.

## Scope

**Touches:** `crates/shuyi-crew/src/need.rs`, `crates/shuyi-crew/src/need_cmd.rs`, `crates/shuyi-crew/src/live.rs`, `crates/shuyi-crew/src/lib.rs`, `crates/shuyi-crew/src/cap.rs`, `crates/shuyi-crew/src/config.rs`, `crates/shuyi-crew/src/run.rs`, `crates/shuyi-crew/src/deadline.rs`, `crates/shuyi-crew/src/land.rs`, `crates/shuyi-crew/src/watch.rs`, `crates/shuyi-crew/src/plan.rs`, `crates/shuyi-crew/src/main.rs`, `crates/shuyi-crew/src/status.rs`, `crates/shuyi-crew-plan/src/status.rs`, `crates/shuyi-crew/schemas/status.v1.json`, `crates/shuyi-crew/schemas/status-pane.v1.json`, `crates/shuyi-crew/tests/need.rs`, `studio/hooks/model.ts`, `studio/types/index.d.ts`, `studio/tests/map.test.ts`, `docs/shuyi-crew-ron.md`, `docs/live-state.md`, `docs/status.md`, `changelog/0189.md`

**In:**
- **What it observes.** While `land` or `shuyi-crew checks` runs the
  project's checks, Crew samples once a second what that worktree's
  processes hold, and keeps the peak. A `watch` pass adds a sample for
  each live run, which can only raise that run's peak: it is too rare to
  stand alone. It runs nothing of its own and reads no project file
  (rule 4).
- **What counts.** One peak a run, and only from a run whose checks all
  ran and passed: one that failed early shows too little.
- **The number.** From 5 counted runs on: the highest peak of the last
  20, plus the margin, rounded up to 256 MiB. The margin starts at a
  quarter; 0187's record may change it, once, with the reason in the
  completion notes. All in integers. A learned need never takes the cap
  to 0 where the default would let one session build.
- **Which number wins:** `session.memory_mib` in `shuyi-crew.ron`,
  always; else the learned one; else the 4 GiB default. Setting only
  `cores` or `disk_mib` doesn't count as setting the memory, so
  `config.rs` keeps which fields the file really has.
- **Where it is kept:** `<git common dir>/shuyi-crew/session-need.json`,
  Crew's own state for this clone on this machine (rule 5), never a
  tracked file and never pushed. It holds the peaks, the machine's
  system, cores and total memory, and no host or user name. On another
  machine (any of the three differs), or when it can't be read, it
  starts over. Deleting it resets the learning.
- **The user sees it.** `shuyi-crew cap` prints the memory need in use,
  whose it is (the file's, learned from how many runs, or the default
  with how many of the 5 are in) and, when the file's is in use, what
  was learned beside it. `status` and the pane's snapshot carry the need
  and its source. The studio's line adds it in plain words when memory
  binds: "Automatic, up to 6 at once: a worker here uses about 3 GB".
  The user's own limit (0193) still caps the answer, and its line, "Up
  to 3 at once, as you asked", stays as it is.
- **It fails open.** A sample that can't be taken or written is dropped
  without a word on the check's result, its output or its time limit.

**Out (do not do):**
- Learning cores or disk.
- A command that runs builds to measure, or any setting to switch the
  learning on.
- Sharing figures between machines, clones or projects.
- Changing the default, or removing this repository's own value (0187).

## Implementation steps

1. `need.rs`: the store file and the arithmetic, pure over a list of
   peaks.
2. The sampler, on its own thread beside the wait for a check, and the
   sample in `watch`, outside the store's lock.
3. Which number wins, in the one function 0188 leaves for the cap.
4. `cap`, `status`, the pane and the docs.

## Acceptance criteria

- [ ] In a project with no `session`, after 5 landings whose checks
      passed, the cap uses the learned need; after 4 it uses the
      default.
- [ ] A `session.memory_mib` set by hand is used whatever was learned; a
      `session` that sets only `cores` lets the learned memory through.
- [ ] A run whose checks failed adds no peak.
- [ ] A state file from another machine, a damaged one and a missing one
      each give the default and no error.
- [ ] `shuyi-crew cap`, `status` and the pane each say the need and its
      source.
- [ ] Checks give the same result, output and exit code with the sampler
      failing.
- [ ] Here, the learned number after 5 landings is within a quarter of
      0187's; if not, the completion notes say why and which is right.
- [ ] No new dependency; the checks in `AGENTS.md` rule 9 pass, on the
      three systems in CI.

## Tests required

- `need.rs`: the arithmetic at 4, 5 and over 20 peaks, the rounding, an
  outlier that ages out, a changed machine.
- `config.rs`: each `session` field set alone.
- `tests/need.rs`: a project whose check holds a known amount of memory
  for a few seconds, landed 5 times, on each system in CI; a failing
  check; a state folder that can't be written.
- `map.test.ts`: the studio's line for each source.

## Completion notes

*(Filled in by the session that completes the ticket.)*
