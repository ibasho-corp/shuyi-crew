---
id: "0224"
title: "The test of a listener's exit and the verdicts changes a verdict only after the watcher's first look, so no wake is left for the next watcher and CI never hangs on it, and a test that waits on a watcher says what it saw"
type: bug
change: feature
milestone: "0.4.0"
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: done
blocked_by: []
nick_input: none
completed: 2026-12-25
---

# 0224 — The listener verdict test never hangs

## Context

**It holds 0.4.0, so it says `change: feature`** (`tickets/README.md`,
*Releases*: what a minor can't ship without is part of its feature):
0.4.0's landings can't rely on a CI that hangs.

`a_listeners_exit_reads_the_verdicts_at_once_and_time_does_the_rest`
(`crates/shuyi-crew/tests/hosted.rs`, from 0134) failed on `main` on test
(ubuntu-latest), CI run 51711410081, attempt 1, commit 5bd921d5: it
panicked at `hosted.rs:126` with `never: one listener` after 300 s. That
merge changed only the marketplace's pointer and a ticket, and the other
1322 tests passed, so the fault is intermittent and older.

**What the evidence supports: a race in the test, not a fault of the
watcher.**

1. The watcher's first pass starts its listener (`hosted.pass`) and only
   then reads the verdict for the first time (`watching.pass`, in `watch`,
   `live.rs`).
2. The test waits only for the listener, then says `ready` and wakes it.
   When `ready` lands before that first read, the first look itself finds
   it, prints `0001: ready` and ends the watcher, which stops its
   listener. The test's first half passes.
3. The listener looks for its wake file every 0.1 s, so it can be stopped
   before it took it: `wake.t0001-x` stays.
4. The second watcher's listener writes its line, takes the old wake at
   once and exits. The watcher rightly starts another. The count goes from
   `heard + 1` to `heard + 2` and stays there.
5. The test looks every 50 ms for exactly `heard + 1`. If it misses that
   moment it waits its 300 s.

Replayed on Windows on 2026-12-24 with a temporary test that said `ready`
before the first watcher started and left a wake file: the first watcher
ended with `0001: ready`, and the second one's count went to `heard + 1`,
then, 0.3 s later, to `heard + 2`, where it stayed, the watcher still at
work. The unchanged test passed 6 of 6 runs there.

**What isn't shown:** the CI log has neither the count nor the watchers'
output, so this is the likely cause, not a proven one. That the two starts
fall within 50 ms on CI's Linux is inferred. A second watcher that ended
early, or never listened, would print the same words; nothing found in the
code does that here. A second way to an extra line is possible too:
`deadline::stop` kills the processes of one snapshot, so a `wait.sh` that
git starts just after it outlives its watcher and writes its line late.
Step 1 tells them apart.

0218 is the open ticket on 0134's code: two double failures in a landing,
neither of them this. Both change `tests/hosted.rs`, in different tests;
either can land first.

## Nick input

None.

## Scope

**Touches:** `crates/shuyi-crew/tests/hosted.rs`,
`crates/shuyi-crew/src/deadline.rs`, `changelog/0224.md`

**In:**
- The test changes a verdict, and wakes a listener, only once the first
  watcher's first look is over (its first `pull-requests` event is in the
  journal), and starts the second watcher with no wake file left.
- **The class (`AGENTS.md` rule 14):** every wait in `hosted.rs` for an
  exact listener count fails at once, not after 300 s, when the count has
  passed it or the watcher has ended, and says the count and the watcher's
  output. Each other test there that wakes a listener or sets a verdict
  right after the listener started is checked for the same race.
- What the test asserts stays: the verdict is read at the listener's exit
  with no timed pass, a change no listener tells of is heard on time, and
  there is one listener a pull request.

**Out (do not do):**
- A longer or shorter `HANG`, a retry, or a looser count that hides an
  extra listener.
- The watcher, unless step 1 shows a fault in it. Then the fix is here if
  small, with `live.rs` or `hosted.rs` of `src/` and a changelog entry
  added to Touches, else a ticket of its own that holds 0.4.0 too.

## Implementation steps

A suggested plan; the first step comes first, as it decides the rest.

1. Make the waits say what they saw, then run the old test many times
   under load on Linux until it fails, and read why.
2. Order the test by the journal's first look.
3. Go through the file's other waits.

## Acceptance criteria

- [x] With the first verdict read delayed or hurried (the test's own
      stand-in command can wait on a file), the test passes either way.
- [x] A wait for a listener count that is already passed, or whose watcher
      ended, fails within a few seconds and names the count and the
      watcher's output (a test of the helper).
- [x] The test passes 200 runs in a row under load on Linux; the command
      and the result are noted below.
- [x] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- The test itself, and one for the helper that waits: the `Guard:`.

**Estimated size:** about 80 lines.

## Completion notes

**Step 1 found a fault in the program too.** The old test, with waits
that say what they saw, ran under load on Linux (Ubuntu in WSL, 24 cores,
64 copies at a time beside 48 busy loops): 3 of its first 375 runs failed,
each with one listener line too many and none with a wake left. The
journal of each shows the first look written before `ready` was said, so
it was the ticket's second way: `deadline::stop` read the process table
once, and the listener's `wait.sh` that git started just after that look
outlived the watcher and wrote its line late. A test of `stop` alone shows
it at once: 12 processes outlived the stop. The race of the ticket's
points 1 to 4 is real as well, and either gives CI's hang.

**Done:**
- On Linux `deadline::stop` holds each process it finds (`SIGSTOP`), so it
  starts nothing more and still names its children's parent, and looks
  until two looks find no other; then it kills them all. Windows has no
  such hold: there each is killed as it is found, and an ended parent's id
  still finds its children. On macOS the hold ended the caller by `SIGHUP`
  in CI, so there each is killed as it is found too, and one started just
  as its parent is killed is still missed (0237). Every caller gets it: a call past its deadline, a
  project command, a listener. It is here and not in `live.rs` or
  `hosted.rs`, as the Scope guessed, because the fault is in `stop`.
- The test changes a verdict only after the look before it was read, runs
  with the first look late and not, and has the second listener up before
  its watcher ends.
- `Course::until_listeners` waits for an exact count and fails at once,
  with the count and the watchers' output, when it is passed or a watcher
  ended. Every listener wait of the file uses it.
- The file's other tests that wake a listener don't have the race: they
  name no `land.pr_ready`, and the state is read before the listener
  starts, so nothing said after it can be found without its wake.

Guard: `deadline.rs`'s `what_a_child_starts_while_it_is_stopped_is_stopped_too`
(Linux; fails on the old `stop`), and `tests/hosted.rs`'s
`a_wait_for_listeners_that_cant_come_fails_at_once_and_says_what_it_saw`.

**The runs under load** on Linux, copies side by side beside 48 busy
loops, each copy in its own mount namespace (`unshare -rm`, a folder of
its own bound over `target/tmp`): `hosted-<hash> <test> --exact
--test-threads=1`.
- The new test: 200 of 200 (32 at a time, 255 s).
- The helper's test: 200 of 200 (32 at a time, 479 s).
- The old test with the new `stop`: 600 of 600 (64 at a time, 817 s),
  against 3 failures in 375 with the old one.

After those runs only the helper's test changed: its bound is a tenth of
`HANG`, not 5 s (0070), and its last watcher ends by itself.

Follow-ups: 0235 (the slow hook test races the stop of its push on a loaded machine);
0237 (the same miss of `stop`, still open on macOS)
