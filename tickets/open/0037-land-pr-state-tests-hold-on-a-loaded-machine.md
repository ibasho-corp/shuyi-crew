---
id: "0037"
title: "`land`'s `pr_state` tests fail on a loaded machine: their `--wait` windows are wall-clock bets"
type: bug
milestone: First release
model: sonnet-5 / gpt-6.1-terra
effort: medium
status: todo
blocked_by: []
nick_input: none
completed:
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

- [ ] The two tests above pass under load, in five full-suite runs on a
      busy machine.
- [ ] Each test still fails if the behaviour it guards breaks (checked by
      breaking it once, locally).
- [ ] `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo nextest run --workspace`, `cargo test --workspace --doc` and `cargo deny check` pass.

## Tests required

- The changed tests themselves; no new ones.

## Completion notes

*(Filled in by the session that completes the ticket.)*
