---
id: "0235"
title: "The test of a hook slower to start than `push_secs` no longer depends on how fast a loaded machine stops the push"
type: bug
change: fix
milestone: "0.4.1"
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: todo
blocked_by: []
nick_input: none
completed:
---

# 0235 — The slow hook test does not race the stop

## Context

`a_hook_slower_to_start_than_push_secs_is_given_a_wider_one`
(`crates/shuyi-crew/tests/land.rs`, the guard of 0219) failed once on
Windows on 2026-12-25, in a full local run at below-normal priority
beside other work, and passed alone right after. It panicked at
`land.rs:1869`, `assert!(limit > 3)`, with the limit 3.

Its hook sleeps 5 seconds and then writes, under a first limit of 3. The
test takes it as given that the push is stopped before the hook wakes, so
that the first run never gets far enough. That leaves 2 seconds to read
the process table and stop everything. On a loaded machine the stop
likely took longer, the hook wrote, and 3 was enough. Nothing outlived the
push: the helper's own checks passed. So it is the test's assumption, not
`land`. That the stop was slow is inferred: the output has no times.

0219 fixed the opposite case, a hook too slow for its limit. 0224, which
found this, changes `deadline::stop`, not the stop of a hooked push on
Windows.

## Nick input

None.

## Scope

**Touches:** `crates/shuyi-crew/tests/land.rs`

**In:**
- The first run's hook can't get going before its push is stopped,
  however slow the stop: it waits on something the test controls, or far
  longer than any stop takes, on the first run alone.
- The test still shows that a run whose hook didn't get far enough is
  tried again with a wider limit, for both helpers.
- The other uses of a short limit in the file are checked for the same
  assumption.

**Out (do not do):**
- Dropping the `limit > 3` assertion, or a retry of the test.
- `land` and `deadline.rs`.

## Implementation steps

1. Give the hook a first run that waits without writing, told apart from
   the next by a file the test leaves, or by the clone's name, which holds
   the limit.
2. Slow the stop for a trial (a sleep before it) and see the test pass.

## Acceptance criteria

- [ ] With the stop of the push delayed by 10 seconds for a trial, the
      test passes, and the unchanged one fails.
- [ ] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- The test itself.

**Estimated size:** about 20 lines.

## Completion notes

*(Filled in by the session that completes the ticket: what was done,
the choices a reader wouldn't expect (an interface or a format that
differs from what Scope names, a split), notes for Nick, and always a `Follow-ups:` line naming the
tickets it leaves, each already written and each item starting with its
id, or saying `Follow-ups: none`. A `bug` adds a `Guard:`
line: what now fails if the problem comes back, or `Guard: none, <why>`.
A criterion that wasn't done stays unticked, `- [ ] ~~…~~ (not done:
moved to NNNN)` or `(not done: dropped, <why>)`.)*
