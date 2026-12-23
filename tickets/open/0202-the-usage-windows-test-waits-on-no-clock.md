---
id: "0202"
title: "The usage window's test passes however slow the machine is"
type: bug
milestone: "0.3.1"
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: in-progress
blocked_by: []
nick_input: none
completed:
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

- [ ] With a pause of 90 s put between the test's two last commands, it
      passes.
- [ ] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- The test itself.

## Completion notes

*(Filled in by the session that completes the ticket: what was done,
the choices a reader wouldn't expect, notes for Nick, and always a
`Follow-ups:` line naming the tickets it leaves or saying `Follow-ups:
none`. A `bug` adds a `Guard:` line: what now fails if the problem comes
back, or `Guard: none, <why>`.)*
