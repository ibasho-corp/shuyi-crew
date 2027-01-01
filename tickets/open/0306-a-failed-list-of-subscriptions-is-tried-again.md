---
id: "0306"
title: "A watcher whose list of subscriptions couldn't be read tries again by itself, not only at its next pass"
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

# 0306 — A failed list of subscriptions is tried again

## Context

`a_subscription_of_a_pull_request_just_ended_is_kept` in
`crates/shuyi-crew/tests/hosted.rs` failed once on 2026-12-31 while 0294 was
worked, on Windows, among 1,432 tests with another worker's builds running:
"never: the ended one's is deleted", after 300 s, the watcher still at work
with nothing printed. Alone it passed in 14 s. 0294 doesn't touch what it
tests.

The likely cause, read in the code and not reproduced: `Listen::tidy` (0276)
gives the list and GitHub's answer 10 s together (`TIDIES`). Where that isn't
enough it sets `Tidy::Due`, which `Listen::due` wakes nothing for. So a quiet
watcher looks again only at its next timed pass, 600 s later in the test. A
deletion that fails sets `Tidy::At`, which does wake it.

## Nick input

None.

## Scope

**Touches:** `crates/shuyi-crew/src/listen.rs`, `crates/shuyi-crew/tests/hosted.rs`

**In:**
- A tidy whose list or whose answer from GitHub failed is tried again after
  `retry()`, and the watcher wakes for it.

**Out (do not do):**
- A longer `TIDIES`, or a longer wait in the test as the fix.

## Implementation steps

1. Have the stand-in `gh` fail its first list, and see a quiet watcher never
   delete the ended one's subscription. If it does, the cause is another:
   find it first.
2. Fix it, and keep a watcher with nothing else to do from looking more often
   than `retry()` says.

## Acceptance criteria

- [ ] With the first list failing, a quiet watcher (`--every 600`) deletes the
      ended one's subscription by itself.
- [ ] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- A test in `tests/hosted.rs` whose first list of subscriptions fails.

**Guard (planned):** that test.

**Estimated size:** small.

## Completion notes

*(Filled in by the session that completes the ticket.)*
