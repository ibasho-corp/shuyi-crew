---
id: "0280"
title: "A change to a test file runs the guards that read every test file, so CI isn't the first to say what they refuse"
type: bug
milestone: "0.4.2"
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: todo
blocked_by: []
nick_input: none
completed:
---

# 0280 — A changed test file runs the guards that read it

## Context

`cargo xtask test-touched` (0231) picks the tests a change touches. The
guards in `crates/shuyi-crew/tests/deadline.rs` read every test file of the
workspace (`every_short_window_in_a_test_says_what_it_times`, 0070), but a
change to another test file doesn't pick them. So 0258's pull request (#243)
passed 1,065 tests here and failed that guard on CI, a round of CI later.

**Ready on landing:** it waits on nothing.

## Nick input

`None.`

## Scope

**Touches:** `xtask/src/touched.rs`, `xtask/tests/touched.rs`

**In:**
- A change to a `crates/*/tests/*.rs` or `xtask/tests/*.rs` file also runs
  the tests that read all of them, `tests/deadline.rs` first.
- A guard: a test file that reads the workspace's test files and isn't
  picked for a change to one fails a test.

**Out (do not do):**
- Running the whole suite for a changed test file.

## Implementation steps

1. Find each test that reads other tests' or sources' text.
2. Add them to the choice, and the guard.

## Acceptance criteria

- [ ] With only `crates/shuyi-crew/tests/hosted.rs` changed, `test-touched`
      runs `tests/deadline.rs` (a test).
- [ ] A new reader of the test files that isn't picked fails a test.
- [ ] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- The ones above.

**Estimated size:** small.

## Completion notes

*(Filled in by the session that completes the ticket.)*
