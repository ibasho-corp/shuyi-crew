---
id: "0219"
title: "The test of a landing whose pre-push hook outlasts its limit no longer fails on a loaded machine: its short limit starts once the hook runs"
type: bug
milestone: "0.3.1"
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: done
blocked_by: []
nick_input: none
completed: 2026-12-24
---

# 0219 — A stopped hook's test waits for its hook

## Context

Seen while measuring 0187 (2026-12-24): with the whole of `cargo nextest
run` in 4 worktrees at once on Nick's machine (24 cores), two of the 4
failed at
`a_landing_whose_hook_outlasts_push_secs_stops_all_of_it_and_pushes_nothing`
(`crates/shuyi-crew/tests/land.rs`, 0198). Alone and with 2 worktrees it
passed. The panic is in the helper `beats_no_more`: `hook: The system
cannot find the file specified. (os error 2)`.

The test sets `push_secs: 10` and expects the hook to have written its
file `hook` by the time the push is stopped. On the loaded machine the 10
seconds appear to have passed before git had started the hook and the hook
had started its second process, so the file was never written (read from
the panic and the test's code; not reproduced alone). What the landing
does is right: it stopped the push in time.

0057 and 0070 fixed other tests of this kind, a real-time window that a
loaded machine outlasts; neither covers a hook's start, which 0198's tests
added later.

## Nick input

None.

## Scope

**Touches:** `crates/shuyi-crew/tests/land.rs`

**In:**
- The test holds however slowly the hook starts: for example, it runs
  again with a wider limit while the hook's files aren't there, as
  `land`'s `pr_state` tests widen their `--wait`.
- The same for every other test in the file that uses `hooked_clone` with
  a short limit.

**Out (do not do):**
- Changing `land` or the default of `push_secs`.
- Skipping the test, or a retry in nextest's profile.

## Implementation steps

1. Make it fail alone: a hook that sleeps longer than the limit before its
   first `beat`.
2. The fix, and the same hook as its guard.

## Acceptance criteria

- [x] With a hook that starts slower than the first limit, the test passes,
      and still fails if a process of the hook outlives the push.
- [x] Every test that uses `hooked_clone` with a short limit holds the
      same way.
- [x] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- The slow-starting hook above.

## Completion notes

The two tests with a short `push_secs` run their landing again on fresh
clones, with twice the limit (five runs at most), while the hook hasn't got
as far as the test needs: its files aren't there, or the push it held up
timed out. Every run, the short ones too, checks that no process of the
hook writes on, or starts to, after the push.

The third user of `hooked_clone` is unchanged: its short limit is
`network_git_secs`, which doesn't stop a push, and its `push_secs` is the
default 1200.

With `stop_marked` broken for a trial (git killed, the hook's processes
left), all three tests failed with "a process of the hook still runs".

Guard: `a_hook_slower_to_start_than_push_secs_is_given_a_wider_one`
(`crates/shuyi-crew/tests/land.rs`): a hook that sleeps 5 seconds first,
under a first limit of 3.

Follow-ups: none
