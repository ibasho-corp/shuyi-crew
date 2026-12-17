---
id: "0082"
title: "Stopping a command never walks a cycle of reused process ids: `deadline::stop` takes only real children, each once, and CI ends a hung test"
type: bug
milestone: "0.3.0"
model: opus-5.5 / gpt-6.1-sol
effort: medium
status: done
blocked_by: []
nick_input: none
completed: 2026-12-17
---

# 0082 — Stopping a command never walks a cycle of reused process ids

## Context

Ticket 0057 made `land`'s `pr_state` tests hold under load, and its fix
didn't hold (AGENTS.md rule 14), though not for 0057's reason: this time
`land` itself never ended. On CI's `test (windows-latest)` leg of PR 79
(ticket 0025, which doesn't touch `land`; run 50124463120, job
154554999328, head e430495),
`a_pr_state_too_slow_or_cut_short_keeps_the_lock`
(`crates/shuyi-crew/tests/land.rs`) ran for 11412 s. Its
`land 0003 --every 1 --wait 10` run aborted (exit 0xC0000409) with
`memory allocation of 34359738368 bytes failed`, after saying
`` `land.pr_state` ... printed `draft` `` and `waiting for the land lock,
for at most 10s`. The same test passed in 57.9 s on an earlier run of
that branch (run 50111390368). Ticket 0037 fixed this test's flakiness
before 0057.

Read from the code, not guessed:

- After the first look (`sleep 6; echo draft`, 6 of the 10 s), the next
  look's limit is the rest of `--wait`, so `capture`'s `wait_until`
  stops the command at it: `deadline::stop`. Nothing it printed is kept
  past 4096 bytes (`BOUNDED_OUTPUT`) and its standard error isn't kept at
  all, so no output buffer of a look can reach 32 GiB.
- `deadline::stop` gathers the processes to kill by walking parent ids
  from the child: `tree.extend(every process whose parent is tree[i])`
  while `i < tree.len()`, with no record of what it took. On Windows a
  process's parent id is the id its parent had when it started; once that
  parent exits the id is reused. A process whose recorded parent's id now
  belongs to one of the child's descendants is taken as a descendant, and
  when the reuse closes a loop back to the child (the ids of the
  process's own ancestors reused below it, which a CI runner spawning for
  hours makes likely), the walk never ends: each lap appends the loop
  again. 34359738368 bytes is exactly a `Vec` of 8-byte `Pid`s doubling
  from 2^31 to 2^32 entries. The walk also kills a process it took by a
  reused id: one that isn't the child's at all.
- The walk is the crate's only one over parent ids (`land`'s, a network
  git's and every project command's stop all go through it), so the
  class is that walk: whatever the process table says, it ends, and it
  takes only the child's real descendants.

Nothing on CI ended the hung test: `.config/nextest.toml`'s `ci` profile
has `slow-timeout = { period = "60s" }` and no `terminate-after`, and the
`test` job has no `timeout-minutes`. Ticket 0068 edits `ci.yml`, so the
bound goes in the nextest profile.

## Nick input

None.

## Scope

**Touches:** `crates/shuyi-crew/src/deadline.rs`, `.config/nextest.toml`, `xtask/tests/ci_profile.rs`

**In:**
- `deadline::stop`'s walk made a pure function of a snapshot of the
  process table (id, parent id, start time), which:
  - takes each process at most once, so it ends on any table, a loop of
    parent ids included;
  - takes a process as a child only if it started no earlier than its
    parent (a parent id reused by a later process is not its parent);
  - never takes this process (the one stopping).
- A unit test of it on synthetic tables: a loop of reused ids through the
  child, a process whose parent id was reused by a later process, and an
  ordinary tree; the loop case bounded by a thread and a timeout, so it
  fails rather than hangs without the fix.
- A guard that no other source walks sysinfo parent ids
  (`.parent()` of a process) outside that function.
- `terminate-after` in `.config/nextest.toml`'s `ci` profile, above the
  slowest honest test, and an xtask test that the profile keeps one and
  that it is in that range.

**Out (do not do):**
- `.github/workflows/ci.yml` (ticket 0068 edits it).
- `land`'s limits (`PR_STATE_TIME`, `OUTPUT_GRACE`, `BOUNDED_OUTPUT`) or
  its output.
- A memory bound on `deadline::collect`'s readers: they are bounded in
  time by their deadline, and none was the cause here.

## Implementation steps

1. Split the walk out of `stop` into a function of a slice of
   `(pid, parent, start)`, with a visited set and the start-time rule.
2. Unit tests on synthetic tables; check once, locally, that the loop
   case fails with the old walk.
3. The source guard for `.parent()`.
4. `terminate-after` in the `ci` profile, and its xtask test.
5. Run `a_pr_state_too_slow_or_cut_short_keeps_the_lock` repeatedly
   beside a busy build, watching `shuyi-crew`'s memory.

## Acceptance criteria

- [x] `deadline::stop`'s walk ends on a process table with a loop of
      parent ids, and takes only processes that started no earlier than
      their parent, each once, never this process.
- [x] Its unit test fails (by timeout, not by hanging) with the old walk
      (checked once, locally).
- [x] No source but `deadline.rs`'s walk reads a process's parent id.
- [x] CI's nextest `ci` profile ends a test past a bound above the
      slowest honest test, and a test fails if the bound goes.
- [x] The test passes repeatedly on a loaded Windows machine.
- [x] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- The unit tests of the walk (loop, reused parent id, ordinary tree).
- The source guard.
- The xtask test of the `ci` profile's `terminate-after`.

## Completion notes

The walk `deadline::stop` used to find what to kill had no record of what
it had taken, so a loop of parent ids in the process table made it append
the loop forever. It is now `descendants`, a pure function of a snapshot
(id, recorded parent id, start time) that takes each process once, takes
a child only if it started no earlier than its parent, and never takes
the stopping process; `stop` reads the table and kills what it returns,
deepest first, as before.

- The cause was read from the code and the abort, not reproduced: a loop
  of reused ids can't be made on demand (none was in this machine's
  831-process table when checked). The evidence: the abort came after
  the second look's `waiting` line, where that look is stopped at
  `--wait`'s end (`capture`'s `wait_until`, then `stop`); a look keeps at
  most 4096 bytes and no standard error, so no output buffer could reach
  32 GiB; and 34359738368 bytes is a `Vec` of 8-byte ids doubling past
  2^31 entries.
- `only_the_walk_reads_the_process_table` keeps every reading of the
  process table (`.processes()`, `ProcessesToUpdate::All`) in
  `deadline.rs`; `process.rs` reads one id's start time, and walks
  nothing.
- `.config/nextest.toml`'s `ci` profile ends a test after 15 periods of
  60 s (15 minutes), above the most an honest test can take (`land`'s
  `pr_state` test with every rerun widening its `--wait`, about 10
  minutes of waits; about 60 s in practice). `xtask/tests/ci_profile.rs`
  fails if the bound goes or leaves 11 to 30 minutes. `ci.yml` is
  untouched (0068 edits it).
- Broken once, locally: with the old walk, the unit test fails at its
  10-second timeout ("the walk of 10's processes didn't end"), and
  without `terminate-after` the xtask test fails.
- Load proof: `a_pr_state_too_slow_or_cut_short_keeps_the_lock` passed
  10 runs out of 10 (53 to 64 s each) beside a workspace build looping
  from scratch, the `shuyi-crew` processes' largest working set 14 MiB;
  then the full `cargo nextest run --workspace` passed (786 tests).
- The id 0083 was reserved by a second `next-id` run by mistake, and let
  go of.

Coordinated: told 0068 (PR 84), 0025 (PR 79) and 0046 of the files; no
overlap answered.

Guard: `the_walk_ends_on_a_loop_of_reused_ids_and_takes_only_real_children`
fails (by timeout, not a hang) when the walk can loop or takes a process
whose parent id was reused, `only_the_walk_reads_the_process_table`
fails when another source walks the process table, and
`ci_ends_a_test_past_a_bound_above_the_slowest_honest_one` fails if CI's
nextest profile stops ending a hung test. 0057's fix didn't hold: that
test hung in `land`'s stop, not in its timing.

Follow-ups: none.
