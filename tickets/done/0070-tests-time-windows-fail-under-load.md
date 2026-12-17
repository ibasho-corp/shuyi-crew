---
id: "0070"
title: "Keep tests' time windows from failing under load: the stalled-sweep and watcher tests"
type: bug
milestone: "0.3.0"
model: opus-5.5 / gpt-6.1-sol
effort: medium
status: done
blocked_by: []
nick_input: none
completed: 2026-12-17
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

- [x] The watcher test's cause is named in the completion notes.
- [x] The fix makes the outcome independent of timing, and a guard fails if it comes back.
- [x] `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo nextest run --workspace`, `cargo test --workspace --doc` and `cargo deny check` pass.

## Tests required

- Both tests, looped under load, pass every time.

## Completion notes

Each test the class names, and the rest of it found in `crates/*/tests`:

- **The stalled-sweep test** sets up its claim under the default deadlines
  and sets `network_git_secs: 2` (a committed `shuyi-crew.ron` change,
  `set_deadlines`) only once `origin` stalls. Its setup `origin` is now a
  `slow_origin` whose `pre-receive` hook sleeps 3s, so a 2s deadline set
  before the setup fails it on an idle machine too (checked: reverting the
  fix fails it with the ticket's `timed out after 2s: git push`).
- **The watcher test.** Cause: each of its three 15-second windows covered
  the watcher's process start plus up to two whole passes, each pass some
  34 git process starts (counted with `GIT_TRACE`: 14 `rev-parse`, 12
  `show-ref`, the `merge-tree`s) under the store's lock, while the test's
  own `watch --once` waits for that lock. Idle, a pass takes 0.6s; on the
  loaded machine (other sessions' builds, 153 `cargo` processes, and 24
  busy-loop processes of this ticket's) one pass held the lock for 146s. Nothing was wrong in the watcher: looped
  under load with its stderr kept (now in `watcher.log`, printed on a
  failure), a failed run had empty stderr, no note and no error, a pass
  not yet done. The windows are now the hang guard (`HANG_SECS`, 120s)
  the other tests use, and the test reads only what the watcher printed.
- **`land.rs`'s `queued()`** checked "it never waits" with a 10-second
  clock that also covered the `charter` call it makes for the read id and
  the `land`'s git calls. It now reads it from what `land` says: a `land`
  that waits says `waiting for the land lock`, and its refusal names
  `its --wait`; without `--wait`, neither may be said.
  Of the `land.rs` failures, the one whose message was kept,
  `a_lander_in_another_clone…` under load, failed at this check (`33.2s`);
  the ticket's `landings_of_an_item…` calls `queued()` twice and has no
  other window shorter than a hang, so this is its likely cause, not a
  seen one.
- **`deadline.rs`'s other windows:** one `HANG_SECS` for every wait on a
  `shuyi-crew` (the 30s and 60s ones were short hang guards); the
  stall-lock test waits for the claim to let go of the lock (`lock_let_go`)
  instead of giving its release 1s of `lock_wait_secs`, and drops its
  `elapsed() < 10s`, which the 1s lock wait already proves; the footprint
  test's `command_secs` also bounds the `echo 0001` items command before
  the footprint, and there is no per-command deadline, so it is 15s, not
  1s (the one deadline raised, with the cause).
- `ids_git.rs`'s deliberate timing check (ticket 0037's, timed from the
  fixture's exit) carries a `// timed:` line for the guard: a file beyond
  the ticket's `Touches:`, a comment only.

Looped under load: the eight tests named above (with
`a_second_landing_of_a_running_item…`, the other `queued()` user that
waits) passed 6 runs of 6 on the shared machine and 5 of 5 with 12
busy-loop processes added on its 24 cores. With 24 to 32 busy-loop
processes added and other sessions' builds running, some runs exceeded
even the 120s hang guards (a local `claim` ran past 120s, a watcher pass
held the lock 146s), each failing at the guard that names what hung: far
past CI's load, with no window shorter than a hang left to tighten.

Guard: `every_short_window_in_a_test_says_what_it_times` (in
`deadline.rs`) fails when a test in `crates/*/tests` or `xtask/tests`
bounds anything but a sleep by a literal `Duration` under a minute without
a `// timed: <what>` line; and the stalled-sweep test's 3-second `origin`
fails it whenever its short deadline covers its setup again.

Coordinated: 0044 (both touch `crates/shuyi-crew/tests/land.rs`: this ticket only `queued()`, 0044 appends a section at the file's end; whoever lands second rebases)

Follow-ups: none
