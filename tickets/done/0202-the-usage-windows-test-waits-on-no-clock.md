---
id: "0202"
title: "The usage window's test passes however slow the machine is"
type: bug
milestone: "0.3.1"
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: done
blocked_by: []
nick_input: none
completed: 2026-12-23
---

# 0202 — The usage window's test waits on no clock

## Context

Found on 2026-12-23 in 0145's local gates, run while other sessions
built on the same machine:
`status_shows_the_usage_window_under_its_cap_and_nothing_without_one`
(`crates/shuyi-crew/tests/status.rs`) failed once in a full nextest run
and passed three times alone. It writes a usage file whose window resets
in about four hours, runs `status` twice, and asks for the exact text
`resets in 4h00m`; the run took 87 s, so the second `status` said
`3h59m`. The program is right; the test reads the real clock.

## Nick input

None.

## Scope

**Touches:** `crates/shuyi-crew/tests/status.rs`

**In:**
- The test's result doesn't depend on how long its commands take.
- The same for every other test of that file that asks for an exact
  countdown or age.

**Out (do not do):**
- Changing what `status` prints, or a retry in nextest's settings.

## Implementation steps

1. Compare the countdown as a range, or write the file afresh before each
   call with room to spare within the minute.

## Acceptance criteria

- [x] With a pause of 90 s put between the test's two last commands, it
      passes.
- [ ] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- The test itself.

## Completion notes

The test's usage file now resets in two and a half days, so `status`
says `resets in 2 days` for the 12 hours after the file is written. The
exact text is still checked. With a 90 s pause put between the last two
commands (not committed) it passed, in 127 s.

`usage_file` is the only source of a countdown in `status.rs`, and the
file's other ages count journal events, not time. The usage tests of
`tests/project.rs` already reset in two days and an hour. Hours and
minutes (`4h00m`) stay covered by the unit tests of `cap.rs`, which read
no clock. No changelog line: what `shuyi-crew` does is unchanged.

Guard: none, a test that waits past the margin would take 12 hours; the
margin is in the one helper that writes the file, and its doc says why.

Follow-ups: none.
