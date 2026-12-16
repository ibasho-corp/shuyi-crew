---
id: "0057"
title: "`land`'s `pr_state` tests still fail on a loaded machine: 0037's reruns bet on the same window five times"
type: bug
milestone: First release
model: sonnet-5 / gpt-6.1-terra
effort: medium
status: done
blocked_by: []
nick_input: none
completed: 2026-12-15
---

# 0057 — `land`'s `pr_state` tests hold on a loaded machine, for good

## Context

Ticket 0037 fixed this, and its fix didn't hold (AGENTS.md rule 14). On
2026-12-15, while ticket 0021 was worked (PR 38, which doesn't touch
`land`), `cargo nextest run --workspace` on Nick's 24-core machine failed
two tests in `crates/shuyi-crew/tests/land.rs`:

- `a_pr_state_too_slow_or_cut_short_keeps_the_lock` failed twice, once in
  the full suite and once with only the two `pr_state` tests running, and
  passed alone once. It panicked in `look_ends_at_wait_not_after_the_grace`:
  "in five runs, no look's script ended before `--wait`".
- `a_projects_pr_state_says_whether_a_pushed_lock_is_merged_or_closed`
  failed in the full run and passed alone.

0037's fix reruns a run whose looks were all stopped by time, five runs
at most, each with the same `--wait`. On a loaded machine the git calls
before a look (the land ref read, `main` fetched) take longer than that
window every time, so five reruns lose five times:

- `look_ends_at_wait_not_after_the_grace` needs a look's script to end
  inside a 2-second `--wait`, after those git calls. The window can't be
  widened there: the bound it checks (the look ends at `--wait`, not
  5 seconds after the script) needs `--wait` to end soon after the script.
- `kept_saying` needs a look to read the answer inside `READ_WAIT`
  (5 s) or `GRACE_READ_WAIT` (10 s), rerunning with the same window.

## Nick input

None.

## Scope

**In:**
- Every test in `crates/shuyi-crew/tests/land.rs` that bets on a
  `pr_state` look finishing inside a `--wait`, made to hold however slow
  the machine's git is, without weakening what it checks:
  - `kept_saying` widens its `--wait` on each rerun (doubling), so a run
    whose looks were all cut by time is run again with room for a slower
    look, rather than with the same window.
  - The grace cut at a look's limit (what `look_ends_at_wait_not_after_the_grace`
    checks) is checked where its timing can be controlled: a unit test of
    `capture` in `crates/shuyi-crew/src/land.rs`, which sets the limit
    itself and lets the command end a known time before it. The
    integration test keeps its other checks; `--wait` reaching the look's
    limit stays checked by the `took too long` case.
- A guard: a case whose `pr_state` answer is slower than the first
  `--wait` `kept_saying` gives, which fails if the reruns go back to one
  fixed window.

**Out (do not do):**
- Changing `land`'s own limits (`PR_STATE_TIME`, `OUTPUT_GRACE`) or its
  output.
- Tests outside `land.rs`'s `pr_state` looks (0037 already covered the
  `ids_git` grace bound).

## Implementation steps

1. Move the grace-cut timing into a unit test of `capture`: a command
   (by git's `sh`, as the integration tests run theirs) that leaves its
   output held and ends only when the test says so, 2 seconds before the
   limit. The look returns at the limit, not 5 seconds after the command
   ended: bounded below by the limit and above by the limit plus 3 s,
   which a grace not cut at the limit can never meet.
2. Drop `look_ends_at_wait_not_after_the_grace` from the integration test.
3. Make `kept_saying` double its `--wait` on each rerun.
4. Add the slow-answer case as the guard.
5. Prove it under load: full `cargo nextest run --workspace` runs while
   the machine is busy (another workspace build), several times.

## Acceptance criteria

- [x] The grace cut at a look's limit is checked by a unit test whose
      bound doesn't depend on how long git or the program's start take.
- [x] `kept_saying` reruns with a wider `--wait` each time.
- [x] A test fails if `kept_saying` goes back to one window (checked
      once, locally), and the unit test fails if the grace isn't cut at
      the limit (checked once, locally).
- [x] The full `cargo nextest run --workspace` passes repeatedly on a
      loaded machine.
- [x] `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo nextest run --workspace`, `cargo test --workspace --doc` and `cargo deny check` pass.

## Tests required

- The unit test of `capture`'s grace cut at its limit.
- The slow-answer case in `a_pr_state_too_slow_or_cut_short_keeps_the_lock`.

## Completion notes

0037's reruns ran the same window again, so a machine whose git was
slower than the window lost every rerun. Each bet now either widens until
it is won, or is checked where the test sets the clock.

- `a_bounded_looks_grace_ends_at_its_limit` (unit test of `capture`,
  `crates/shuyi-crew/src/land.rs`) replaces the integration test's
  `look_ends_at_wait_not_after_the_grace`. Its command (by git's `sh`)
  leaves its output held 20 s and ends only when a `go` file appears,
  written 2 s before the 10-second limit the test passes. The look must
  return no earlier than the limit and less than 3 s after it; a grace
  not cut at the limit returns 5 s after the command, 3 s at least after
  the limit. No git call and no program start lies between the clock and
  the bound. A command that didn't end by the limit (never in the grace)
  is run again, five runs at most. That `--wait` reaches a look's limit
  stays checked end to end by the `took too long` case in
  `a_pr_state_too_slow_or_cut_short_keeps_the_lock`.
- `kept_saying` (`crates/shuyi-crew/tests/land.rs`) doubles its `--wait`
  on each rerun (5, 10, 20, 40, 80 s from `READ_WAIT`; from 10 s for
  `GRACE_READ_WAIT`). Its "said once" counts are unchanged.
- Load proof: 8 full `cargo nextest run --workspace` runs (427 tests),
  all passed: 4 beside a debug build of the workspace rebuilding from
  scratch in a loop (73 to 90 s each), then 4 beside the same build and
  48 busy loops on the 24-core machine (89 to 152 s each). The original
  failure was not reproduced at `main` under the same load (not tried).
- Broken once, locally: a grace not cut at the limit fails the unit test
  (3.04 s past the limit); `kept_saying` with one fixed window fails the
  new slow-answer case (no look said the draft answer in five runs).

Guard: `a_bounded_looks_grace_ends_at_its_limit` fails when a look's
grace isn't cut at its limit, whatever the machine's load; the
slow-answer case in `a_pr_state_too_slow_or_cut_short_keeps_the_lock`
(a `pr_state` taking 6 s against a first `--wait` of 5) fails if
`kept_saying` goes back to rerunning one fixed window, as 0037's did.

Follow-ups: none.
