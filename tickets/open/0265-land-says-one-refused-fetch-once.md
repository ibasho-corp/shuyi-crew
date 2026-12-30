---
id: "0265"
title: "`land` and the watcher say one refused fetch once, whichever way git words it, so 0252's test no longer fails now and then"
type: bug
change: feature
milestone: "0.4.0"
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: in-progress
blocked_by: []
nick_input: none
completed:
---

# 0265 — One refused fetch is said once

## Context

**It follows 0252 and holds 0.4.0, so it says `change: feature`**
(`tickets/README.md`, *Releases*): it repairs a part of `land`'s own
merging that isn't released yet, and its test turns other pull requests
red.

`a_merge_that_doesnt_show_the_recorded_push_keeps_the_lock_and_says_what_to_do`
(`crates/shuyi-crew/tests/land.rs`, 0252) fails now and then on Windows, at
the assertion that `land` says "can't be read" once (`left: 2`):

- on `main` at d57a60e6, CI run 52687211841;
- on pull request 230 at 0a3469ba, CI run 52691871340, first attempt.

Both logs show one `land`, waiting for the lock, that fetched the same
missing commit at two looks. git refused both, in two wordings:

- `fatal: remote error: upload-pack: not our ref 1111…`
- `fatal: git upload-pack: not our ref 1111…`

`land` says each thing once while it waits, but tells two messages apart by
their whole text (`say_once`), git's own words included. So the test is
right, and the program is wrong: a person waiting reads the same thing
twice.

The course's watcher folds what it says the same way (`Hosted::say`), and is
given the same message by `free_landed`, and its own of a fetch of `main`
that failed.

## Nick input

`None.`

## Scope

**Touches:** `crates/shuyi-crew/src/note.rs`, `crates/shuyi-crew/src/main.rs`, `crates/shuyi-crew/src/land.rs`, `crates/shuyi-crew/src/land/merge.rs`, `crates/shuyi-crew/src/hosted.rs`, `crates/shuyi-crew/src/step.rs`, `crates/shuyi-crew/tests/land.rs`, `tickets/open/0225-the-0-4-0-release.md`

**In:**
- What `land` says while it waits, and what the watcher says, is told apart
  by what it is about and never by git's words for why a fetch or a read of
  `origin` failed.
- The first message still gives git's reason in full.

**Out (do not do):**
- Reading or rewriting git's messages: a list of its wordings goes stale.
- A looser assertion in 0252's test.
- What a project's `land.pr_state` or GitHub answered wrongly: two different
  failures of it are still two messages.

## Implementation steps

1. One type for a message and what it is about, and one for what was said.
2. Both folding places use it.
3. A test that makes git word one refusal in two ways.

## Acceptance criteria

- [ ] A `land` whose looks have one fetch refused in two wordings says it
      once, git's first reason in it.
- [ ] The watcher says such a refusal once too.
- [ ] Two different commits that can't be read are still two messages.
- [ ] 0252's test is unchanged.
- [ ] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- `tests/land.rs`: a real git that words the refusal in two ways in one
  `land`, on every system; it fails on the code before.
- A unit test of the watcher's folding.

## Completion notes

*(Filled in by the session that completes the ticket.)*
