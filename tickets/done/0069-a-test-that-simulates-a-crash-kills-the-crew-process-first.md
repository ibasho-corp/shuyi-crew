---
id: "0069"
title: "A test that simulates a crash kills the shuyi-crew process first, then what it started"
type: bug
milestone: First release
model: opus-5.5 / gpt-6.1-sol
effort: low
status: done
blocked_by: []
nick_input: none
completed: 2026-12-16
---

# 0069 — A test that simulates a crash kills the shuyi-crew process first, then what it started

## Context

Ticket 0059's test
`a_claim_killed_between_its_steps_is_let_go_of_once_its_process_is_gone`
(`crates/shuyi-crew/tests/deadline.rs`) failed on `test (windows-latest)`
on an unrelated PR (#53, ticket 0062; run 49723425824, job 153172206441)
at `assert!(claims.contains("op: Claim"), "still pending: ...")`. The
claims file it printed held the claim as `shared: Some((..., pushed:
false))`, with no `pending`.

Cause: the test stops its `shuyi-crew claim`, stalled in a `git push`
to an `origin` that never answers, with `shuyi_crew::deadline::stop`.
`stop` kills the deepest processes first and the child last, which is
right for a timeout: nothing is left to start another process. But here
the `git push` dies first; the still-running claim reads that as a push
that failed (not one that timed out, as `network_git_secs` is 120), so
it records the claim as "claimed in this clone only" (`claim.rs`,
`pushed: false`), clears `pending`, and only then is killed. Whether it
gets there before its own kill is a race; on a slow runner it does. The
test meant a process killed between its steps, which never finishes
anything.

## Nick input

None.

## Scope

**In:**
- A test helper, `crash`, that kills the `shuyi-crew` process first and
  then every process it started, as a crash would leave them; the
  killed-claim test uses it.
- Every test that kills a `shuyi-crew` process to simulate a crash
  (today only that one; the other `.kill()` calls in `tests/` stop a
  process that hung, before a panic).
- A guard that fails when a test simulates a crash with
  `deadline::stop` again.

**Out (do not do):**
- `deadline::stop`'s order: deepest first stays right for a timeout.

## Implementation steps

1. Add `crash` to `tests/deadline.rs`: snapshot the process tree, kill
   the root, then kill its descendants (deepest first, again until none
   is left), and reap the root.
2. Use it in the killed-claim test in place of `deadline::stop`.
3. Add a test that reads `crates/shuyi-crew/tests/*.rs` and fails on a
   call to `deadline::stop` there, naming `crash`.

## Acceptance criteria

- [x] The killed-claim test kills the claim process before its `git push`, so the claim can't finish its step.
- [x] No test under `crates/shuyi-crew/tests/` calls `deadline::stop`, and a test fails if one does.
- [x] `deadline::stop` is unchanged.
- [x] `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo nextest run --workspace`, `cargo test --workspace --doc` and `cargo deny check` pass.

## Tests required

- The killed-claim test, run repeatedly, passes.
- The guard test.

## Completion notes

Diagnosis checked against `claim.rs`: a push that fails without timing
out becomes the warning "claimed in this clone only", `pushed: false`,
and `pending` is then cleared under the lock, which is the claims file
the CI run printed.

`crash` (in `tests/deadline.rs`) snapshots the claim's process tree with
`sysinfo`, kills and reaps the `shuyi-crew` process, then kills what it
started, deepest first, re-reading the tree until nothing in it is left.
Once the root is dead it can't write the claims file, so the order is no
longer a race. The killed-claim test uses it; `deadline::stop` is
unchanged. The other `.kill()` calls in `crates/*/tests` (`ended_within`
in `deadline.rs`, `ended` in `live.rs`) stop a process that hung, just
before a panic; they simulate no crash and stay as they are.

The deadline tests ran eight times in a row locally (Windows): the
killed-claim test passed every time, and in two full runs. Under load,
two tests this ticket doesn't touch failed (the stalled-sweep test's
setup push past its 2s deadline, and `live.rs`'s watcher test past its
15s): ticket 0070.

Guard: `no_test_simulates_a_crash_with_deadline_stop` fails when any
`crates/*/tests/*.rs` calls `deadline::stop`, naming `crash`.

Follow-ups: 0070 (two tests' time windows fail under load)
