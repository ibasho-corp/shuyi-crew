---
id: "0309"
title: "A test bounded by bytes that prints a path holds whatever the checkout's path length and the computer's cores"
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

# 0309 — A byte-bounded test holds for any path length

## Context

`past_the_bound_course_step_and_sessions_print_counts_and_where_the_whole_is`
in `crates/shuyi-crew/tests/wake.rs` (ticket 0122) failed on every run in the
worktree `D:\crew\.claude\worktrees\t0292-pointer` (385 of 386 passed) and
passes in CI on all three systems. It panics at its first count check:
`course --prose` printed the course's seven lines whole, without "lines more,
too many to print here".

**The cause.** The test sets one fixed bound, `SMALL` (600 bytes), and expects
the course's lines not to fit. `bounded` in `course.rs` gives them what the
step's prose leaves, and that prose names the rows file by its absolute path.
So the room left shrinks as the path grows. With six launches the course's
lines and the step's counts are 524 bytes and the fixture's path: a **short**
path fits all in 600, and nothing is cut.

**Proven**, on 2027-01-01 on Nick's machine (Windows, 24 logical cores), at
`35b2f78c`. "Path" is the fixture repository's, which is the target folder's
and `/tmp/wake/bound`:

- The test alone fails in `t0292-pointer` (path of 61 bytes) and in a new
  worktree, `tickets-long-path` (65 bytes), each time at the same check.
- The same test, from the same sources with a longer `CARGO_TARGET_DIR` (path
  of 124 bytes), passes.
- The test's `course` call, replayed in scratch repositories with six launches:
  up to 76 bytes the whole is printed (600 bytes at 76) and the test's check
  would fail; at seven lengths from 77 to 199 it is cut as the test expects; at 209 the
  course's counts don't fit either and `TOO_LONG` stands in their place, so
  the check would fail again.
- The number of launches matters too. In the replay with a path of 70 bytes,
  four, three and two launches (more `cores` a session) are cut as expected, as each
  held item's line is longer ("held (cap): cap: 4 of 4 running") than "runs
  now".

**Inferred, not proven:**

- CI passes because its computers have fewer cores, so fewer than six items
  start. Its Windows checkout, `D:\a\shuyi-crew\shuyi-crew`, is short enough to
  fail with six.
- On a computer that starts all six, every worktree whose own path is 54 bytes
  or shorter fails, so most of those under `D:/crew/.claude/worktrees/`.

**The product is right; only the test is wrong.** What is printed stayed within
the bound in every replay, and no path was cut short. The real bound is 1536
bytes, and `TOO_LONG` is the answer meant for a path too long for it.

## Nick input

None.

## Scope

**Touches:** `crates/shuyi-crew/tests/wake.rs`

**In:**
- The failing test, for a short and a long path, and for one launch to six.
- Its whole class: every test that holds output with a path in it to a fixed
  number of bytes, whether it sets the bound or checks the length. Read in the
  code, not seen failing:
  - `past_the_bound_a_course_of_chats_is_sent_to_no_sub_agent` (`SMALL` and
    150): it only checks that words are absent, so where nothing is cut it
    passes without testing what it names;
  - `a_recorded_wake_turn_is_prose_under_two_kilobytes` (2048 in all): its
    output names the rows file, the brief and the report by absolute path, so
    a long enough path would fail it.
- A search of the other tests under `crates/*/tests/` and `crates/*/src/` for
  the same, such as the length checks in `status.rs`, `context.rs`, `hook.rs`
  and `hosted.rs`. The completion notes list each one and why it is safe or
  how it was fixed. A unit test on a path written in the test, such as those
  of `step.rs`, is safe.

**Out (do not do):**
- A change of the product's bounds or its words.
- Another fixed number in place of 600: it only moves the lengths that fail.
- Requiring a checkout at a certain path.

## Implementation steps

1. Reproduce it from one checkout: run the fixture in folders of several path
   lengths, as the replay above did.
2. Take the bound from what the command prints, as the same test already does
   for `journal sessions` (a bound one byte short of the lines), or count the
   bytes without the fixture's path. One helper in `wake.rs` for all of them.
3. Fix the number of launches where the lengths hang on it, or make the check
   hold for each.
4. Go through the rest of the class.

## Acceptance criteria

- [ ] The failing test passes in a fixture with a path of about 50, 76, 77, 124
      and 210 bytes, on a computer that starts all six items and with fewer
      started.
- [ ] Each test of the class that bounds output past which something is cut
      checks that it was cut.
- [ ] The completion notes list every test of the class that was looked at.
- [ ] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- The tests of the class themselves, run at a short and a long fixture path in
  one `cargo nextest run`, so CI sees both whatever its checkout's path.

**Guard (planned):** those runs at both lengths, which fail when a bound hangs
on the path again.

**Estimated size:** small.

## Completion notes

*(Filled in by the session that completes the ticket.)*
