---
id: "0305"
title: "The test of a hung list and a failed check gives its event before the wake's quiet time ends, on a loaded computer too"
type: bug
change: fix
milestone: "0.4.2"
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: todo
blocked_by: []
nick_input: none
completed:
---

# 0305 — The hung-list test does not race the wake

## Context

`a_list_that_hangs_hides_nothing_that_comes_meanwhile` in
`crates/shuyi-crew/tests/hosted.rs` failed twice on 2026-12-31 while 0264
was worked, on Windows, with another worker's builds running: once among
232 tests, once alone. Its list of what changed was empty (`[]`). On the
same computer without that load it passed 6 of 6 on `main` and 6 of 6 on
0264's branch.

The likely cause, not proven: a wake ends once 3 s passed with nothing new
(`QUIET` in `live.rs`). The test waits until the merge is journaled, then
writes two files and sends the second event. Where that takes over 3 s, the
watcher has ended without it.

Its sibling `a_list_that_hangs_holds_up_no_merge` failed once on
2027-01-01 while 0281 was worked, among 1,661 tests with another worker's
builds running: once the list hung, the watcher took over the 55 s the
test allows to end ("it waited"). Alone it passed, in 26 s with its setup. That limit counts the
computer's load beside the call's own 60 s it is there to tell apart.

## Nick input

None.

## Scope

**Touches:** `crates/shuyi-crew/tests/hosted.rs`

**In:**
- Find why the list was empty, then make the test hold whatever the
  computer's load, without a longer wait as the fix.
- The other tests of `hosted.rs` that send an event inside that same quiet
  time.
- The tests of `hosted.rs` that tell a hung call by 55 s of the clock
  (`it waited`): they tell it whatever the load.

**Out (do not do):**
- A change of the watcher's times.

## Implementation steps

1. Hold the test back between the two events, and see it fail the same way.
2. Have the second event sent before the quiet time can start or end.

## Acceptance criteria

- [ ] With the test held back 5 s where it raced, it passes (written down in
      the completion notes).
- [ ] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- The test itself.

**Guard (planned):** the test, which no longer hangs on time.

**Estimated size:** small.

## Completion notes

*(Filled in by the session that completes the ticket.)*
