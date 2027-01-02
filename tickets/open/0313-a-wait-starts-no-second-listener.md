---
id: "0313"
title: "A wait for one's own merge starts no second listener while the watcher hears the pull request, and its test says who started one"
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

# 0313 — A wait starts no second listener

## Context

`a_chat_waits_for_its_merge_and_the_conductors_next_look_lands_it` in
`crates/shuyi-crew/tests/hosted.rs` failed on 2027-01-02 on `ubuntu-latest`
(run 53231045139, attempt 1), the one failure of 1,802 tests, on #272, which
changes only a ticket. `main` has the same code, so it is a flaky test, or a
rare bug of the program that it caught:

    assertion `left == right` failed: a second listener   left: 2   right: 1

The test has a course of chats with its watcher live and one `land.pr_wait` at
work, hands the run back, starts `shuyi-crew pr 0001 --wait`, and after 3 s
counts the starts of `land.pr_wait` (`on.<branch>`, one line a start). There
were two. It ended 3.5 s after it began, 3 s of that the test's own wait, so
this was no slow computer.

**Who started the second one isn't known:** the count doesn't say. By the code,
either can:

- **The wait.** `until_ended` in `hosted.rs` asks `unwatched::hears` once, and
  one "no" starts a listener of its own. Any moment in which the watcher's
  record can't be read, or doesn't say `live`, is enough.
- **The watcher.** `listen` starts one again whenever the one before has ended
  or was let go (`listen_to` keeps only branches last read as open).

The first would break what 0258 promises, and costs a second `gh` and maybe a
subscription where Shuyi Crew listens itself. The second costs one more start.

**Apart from 0305**, whose tests of the same file race the clock, and from 0277,
which has `watch-own` use this same wait: neither a blocker. 0277 rests on the
wait starting none.

**Ready on landing:** nothing has to come before it.

## Nick input

None.

## Scope

**Touches:** `crates/shuyi-crew/src/hosted.rs`, `crates/shuyi-crew/src/unwatched.rs`, `crates/shuyi-crew/tests/hosted.rs`, `changelog/0313.md`

**In:**
- Find which of the two started it, by having the stand-in listener write the
  process that started it, and by holding back each step that could race.
- If the wait did: one "no" of a watcher that runs isn't enough to listen; the
  wait looks again first, and still listens itself within seconds when no
  watcher hears the pull request.
- If the watcher did: why its listener ended or was let go, and the fix there.
- The test fails with who started each listener. Any other test of `hosted.rs`
  that counts listeners beside a wait says it too.

**Out (do not do):**
- Counting two as right, or a longer wait as the fix.
- The listeners of `watch-own` (0277).

**Estimated size:** small.

## Implementation steps

1. Have the count name who started each, then see it fail by holding back the
   watcher's write of its record, and its look after the hand-back.
2. The fix where the cause is.

## Acceptance criteria

- [ ] The completion notes say which one started it, and how that was made to
      happen on purpose.
- [ ] A test holds that moment open, and there is one listener (it failed
      before the fix).
- [ ] With no watcher, or one killed meanwhile, the wait still listens itself
      and ends at the merge (the tests there are).
- [ ] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- The one that holds the moment open, and the one that failed.

**Guard (planned):** the test that holds the moment open.

## Completion notes

*(Filled in by the session that completes the ticket.)*
