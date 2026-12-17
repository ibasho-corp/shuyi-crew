---
id: "0070"
title: "Keep tests' time windows from failing under load: the stalled-sweep and watcher tests"
type: bug
milestone: "0.3.0"
model: opus-5.5 / gpt-6.1-sol
effort: medium
status: in-progress
blocked_by: []
nick_input: none
completed:
---

# 0070 — Keep tests' time windows from failing under load: the stalled-sweep and watcher tests

## Context

While ticket 0069 ran the tests on a loaded Windows machine (the full
`cargo nextest run --workspace` took 384s), two tests it doesn't touch
failed, each passing when rerun alone:

- `a_sweep_whose_release_stalls_releases_nothing_and_closes_no_start`
  (`crates/shuyi-crew/tests/deadline.rs`, ticket 0059's) failed at its
  setup, before the stall: its project sets `network_git_secs: 2`, and
  that deadline also bounds the first `claim --staged`'s push to a
  *local*, answering `origin`, which took over 2s under load ("timed out
  after 2s: `git push ...`", panicked at `ok`). Twice: once in a loop of
  the deadline tests, once in the full suite.
- `the_watcher_ends_at_an_event_after_its_cursor_whoever_wrote_it`
  (`crates/shuyi-crew/tests/live.rs`) panicked "the watcher didn't end
  within 15s" once in the full suite. Not diagnosed: the watcher's
  `--every 1` passes may each take several seconds under load.
- `landings_of_an_item_whose_lander_lives_are_queued_and_one_run_after_it_lands`
  (`crates/shuyi-crew/tests/land.rs`) failed once in 0030's full suite on
  a machine with many worktrees building (6.6s), and passed in the full
  rerun. Not diagnosed.

The class: a test whose deadline or wait bounds work it does not mean
to time, which a loaded runner (CI's Windows ones) can exceed.

## Nick input

None.

## Scope

**Touches:** `crates/shuyi-crew/tests/deadline.rs`, `crates/shuyi-crew/tests/live.rs`, `crates/shuyi-crew/tests/land.rs`

**In:**
- The stalled-sweep test: a deadline that bounds only the stalled call,
  e.g. set the short `network_git_secs` only once `origin` stalls, or
  set up its claim with the default deadlines.
- The watcher test: diagnose (keep its stderr), then fix.
- Every other test whose short deadline or wait also covers setup work
  (rule 14), with a guard.

**Out (do not do):**
- Raising the test's deadline or adding retries without a cause found.

## Implementation steps

1. Fix the stalled-sweep test's setup.
2. Loop the watcher test under CPU load, keeping its stderr; diagnose and fix.
3. Find the rest of the class in `crates/*/tests`, fix them, and guard.

## Acceptance criteria

- [ ] The watcher test's cause is named in the completion notes.
- [ ] The fix makes the outcome independent of timing, and a guard fails if it comes back.
- [ ] `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo nextest run --workspace`, `cargo test --workspace --doc` and `cargo deny check` pass.

## Tests required

- Both tests, looped under load, pass every time.

## Completion notes

*(Filled in by the session that completes the ticket: what was done,
deviations, notes for Nick, and always a `Follow-ups:` line naming the
tickets it leaves or saying `Follow-ups: none`. A `bug` adds a `Guard:`
line: what now fails if the problem comes back, or `Guard: none, <why>`.
A criterion that wasn't done stays unticked, `- [ ] ~~…~~ (not done:
moved to NNNN)` or `(not done: dropped, <why>)`.)*
