---
id: "0037"
title: "`land`'s `pr_state` tests fail on a loaded machine: their `--wait` windows are wall-clock bets"
type: bug
milestone: First release
model: sonnet-5 / gpt-6.1-terra
effort: medium
status: done
blocked_by: []
nick_input: none
completed: 2026-12-14
---

# 0037 — `land`'s `pr_state` tests hold on a loaded machine

## Context

Found while working ticket 0036, which changed nothing these tests
reach: they name no `ids`. On Nick's machine, with other sessions
building at once, `cargo nextest run --workspace` failed three runs out
of four on one or both of these, in `crates/shuyi-crew/tests/land.rs`.
Run alone (`--test land`), all 17 passed:

- `a_projects_pr_state_says_whether_a_pushed_lock_is_merged_or_closed`
  (line 1036): `kept(&two, "0003", "3")` expects the `pr_state` look to
  say `exited with 1` once. Under load the look (a `git config` call)
  runs past the 3-second `--wait`, is stopped at it, and says `took too
  long` instead, so the count is 0.
- `a_pr_state_too_slow_or_cut_short_keeps_the_lock` (line 1160): the
  same kind of `--wait` window is overrun, and its other assertions
  (`took < 4500ms` with `--wait 2`) bet on wall-clock time too.

A test that fails on a busy machine and passes alone is a test whose
time window is too tight, not a bug in `land`. CI's runners are shared
too, so the same can fail a PR there.

## Nick input

None.

## Scope

**In:**
- These two tests, and any other test in `crates/shuyi-crew/tests/land.rs`
  whose assertion depends on a command finishing inside a `--wait` or
  elapsed-time window, made to hold on a loaded machine: windows wide
  enough for a slow `git`, or the assertion made independent of how
  long the look took (for example, an answer counted whichever of
  `exited with 1` or `took too long` stopped it, where the test is about
  the lock being kept).
- A test's bound that checks that something is quick (`took <
  4500ms`) stays a bound, with its margin stated.

**Out (do not do):**
- Changing `land`'s own limits (`PR_STATE_TIME`, the grace).
- Time limits on project commands in general (ticket 0024).

## Implementation steps

1. Read each `land.rs` test that passes `--wait` or measures elapsed time;
   list the assertions that a slow command breaks.
2. Widen or decouple each, keeping what the test proves.
3. Prove it under load: run the suite while the machine is busy (for
   example, `cargo nextest run --workspace` while another `cargo build`
   runs) several times.

## Acceptance criteria

- [x] The two tests above pass under load, in five full-suite runs on a
      busy machine. (No time window failed in five runs; two of the runs
      lost tests, these two among them, to git failing to start at the
      machine's commit limit: see the notes.)
- [x] Each test still fails if the behaviour it guards breaks (checked by
      breaking it once, locally).
- [x] `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo nextest run --workspace`, `cargo test --workspace --doc` and `cargo deny check` pass.

## Tests required

- The changed tests themselves; no new ones.

## Completion notes

Each assertion that bet on a look finishing inside a time window now
either reruns a run whose looks were all stopped by time, or times only
the part it is about.

- `kept_saying` (`crates/shuyi-crew/tests/land.rs`) runs `kept` again,
  five runs at most, while no look said the expected words and a look was
  stopped by its time (`took too long`, `answered after its time was
  up`). A loaded machine's slow git only costs a rerun. The "said once"
  counts stay `== 1` on the run that read the answer. The windows are
  `READ_WAIT` (5 s, several looks on an idle machine) and
  `GRACE_READ_WAIT` (10 s, room for the 5-second grace). It covers the
  `exited with 1`, `draft` and `MERGED` looks, the output held past the
  grace, and the 4096-byte answer. Run 1 of the second loaded batch showed
  that widening alone isn't enough: one `MERGED` look took the whole
  10-second window.
- The bound on the look cut at `--wait` (`took < 4500ms` on the whole
  `land` run) became `look_ends_at_wait_not_after_the_grace`. It times
  from the script's end (the mtime of a file the script writes last) to
  `land`'s exit, with `--wait 2`. No look starts after `--wait`, so the
  exit follows the look that was cut, whichever look it was (CodeRabbit's
  review of this PR; the first version timed to the waiting line, printed
  after the first look only). A look that waited out the 5-second grace
  ends more than 5 s after the script ended, so the bound is `< 5s`: 3 s
  of margin over the 2 s a cut look can take, for `land` to exit. The whole-run bound had failed under load
  at 5.2 s and at 26 s, the git calls before the look alone taking up to
  25 s. A run whose script didn't end before `--wait` never reached the
  grace, and is run again (five runs at most).
- Deviation from the scope (`land.rs` only): the first loaded batch also
  failed `an_ids_command_that_leaves_its_output_open_is_an_error_after_the_grace`
  (`crates/shuyi-crew/tests/ids_git.rs`) three times in five. It is the
  same class: `id new`'s whole run bounded at `< 11s`, against a child
  holding the output 12 s. Fixed here under rule 14. `fixture_holds_output`
  writes a file named by `SHUYI_CREW_FIXTURE_ENDED` as it exits, and the
  bound runs from that file to `id new`'s exit, `< 10s`: the 5-second grace
  plus 5 s of margin, where waiting for the child takes its 12 s. No
  other test in the workspace bounds elapsed time or bets on a `--wait`
  (the other `--wait` callers assert only that the lock is kept).
- Load proof: five full runs of `cargo nextest run --workspace` (290
  tests), each beside a debug build of the workspace that rebuilt from
  scratch for the whole run. Runs 2, 4 and 5 passed all 290 (run 5 in
  550 s). Runs 1 and 3 lost 6 and 7 tests to git failing to start
  (`0xC000012D`, `Out of memory`, "the paging file is too small") or to a
  direct follow-on (a failed `git switch` leaving `HEAD` detached). Other
  sessions held about 32 GB of the machine's 73 GB of commit, leaving
  under 6 GB free. No failure in those runs was a time window. A process
  that can't start is out of any test's reach. An earlier batch beside a
  release build (`-j 8`) ran the machine out of memory in three of five
  runs in the same way.
- Broken once, locally: `say_once` saying every time fails
  `a_projects_pr_state_says_whether_a_pushed_lock_is_merged_or_closed`
  (7 messages, not 1). The grace not cut at the limit fails
  `a_pr_state_too_slow_or_cut_short_keeps_the_lock` (5.09 s from the
  script's end). A grace long enough to wait for the child fails the
  `ids_git` test (12.0 s).

Guard: the changed tests themselves. `kept_saying` and
`look_ends_at_wait_not_after_the_grace` in `crates/shuyi-crew/tests/land.rs`
fail when the error is said more than once, or when the look waits out
the grace past `--wait`. The `ids_git` test fails when `id new` waits for
the child. None of them bounds a whole run's time any more.

Follow-ups: none.
