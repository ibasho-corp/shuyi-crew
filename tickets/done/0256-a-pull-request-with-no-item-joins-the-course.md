---
id: "0256"
title: "`shuyi-crew pr --add <number>` registers a pull request that has no item, such as one that only adds tickets, and the course's watcher hears it like any other until it merges, closes or is dropped"
type: feature
change: feature
milestone: "0.4.0"
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: done
blocked_by: ["0255"]
nick_input: none
completed: 2026-12-30
---

# 0256 — A pull request with no item joins the course

## Context

From Nick's request of 2026-12-28 (whole in 0254; "I want it in 0.4.0."):

> Pull requests with no course item (ones that only add tickets: 1168,
> 1173, 1174) are not watched at all.

> 3. Every pull request of the course: each item's […], plus any the
>    conductor registers with a new command, for pull requests with no item.

A course knows its pull requests by its items' starts. One that only adds
tickets has no start, so no reader of Crew's ever looks at it. `course
--pr <item>=<n>` is something else: it names an item's own pull request.

**Side by side** with 0257 and 0261, once 0255 has landed: 0257 reads the
watcher's record, which has a registered pull request as any other, so
neither waits for the other.

## Nick input

None.

## Scope

**Touches:** `crates/shuyi-crew/src/ready.rs`, `crates/shuyi-crew/src/hosted.rs`, `crates/shuyi-crew/src/course.rs`, `crates/shuyi-crew/src/store.rs`, `crates/shuyi-crew/src/main.rs`, `crates/shuyi-crew/schemas/journal-event.v1.json`, `crates/shuyi-crew/tests/ready.rs`, `crates/shuyi-crew/tests/hosted.rs`, `crates/shuyi-crew/src/github.rs`, `crates/shuyi-crew/src/live.rs`, `crates/shuyi-crew/src/merged.rs`, `crates/shuyi-crew/src/watch.rs`, `crates/shuyi-crew/tests/on_github/mod.rs`, `studio/skills/conduct/references/journal-events.md`, `docs/live-state.md`, `docs/course.md`, `changelog/0256.md`

**In:**
- **`shuyi-crew pr --add <number>`** (a pull request's URL works too)
  journals a new event, `pull-request-added`, with the number and its
  title as the host gives it. It is refused, naming why, with no course in
  force, for a number the host doesn't know, for one of another
  repository, and for one that isn't open. Adding one twice, or an item's
  own, writes nothing and says so, exit 0.
- **`shuyi-crew pr --drop <number>`** ends it: `pull-request-dropped`.
- **It belongs to the course in force.** `course --end` ends it; a course
  set anew keeps those still open.
- **It is heard as any other**: the same listener, wakes, verdict and
  record as an item's (0255), its line starting with `#<number>` and its
  title where an item's id would be. A watcher that already runs takes it
  up within 5 s. A merge or a close ends its registration, and the wake
  says it. There is no `finish`, claim, worktree or step for it.
- **`shuyi-crew pr <number>`** gives its line, as `pr <item>` does: a
  number that is also an item's id is the item, and `#<number>` is always
  the pull request.
- **On another host** `--add` is refused with why: the overrides take a
  branch, not a number.

**Out (do not do):**
- Finding such pull requests by itself: Crew can't tell the course's from
  another chat's of Nick's, and the main chat deals only with its own
  runs (0214).
- The conduct skill: 0259 says when to register one.

## Implementation steps

1. The two events, and the set read from them for the course in force.
2. The set joins 0255's; the lines and the wake.
3. The commands and their refusals; the documents.

## Acceptance criteria

- [x] With a course in force and no item for it, a pull request added with
      `pr --add` wakes the watcher when it merges, when it closes and when
      a check fails (a test each), also when it is added while the watcher
      runs.
- [x] One that merged before the watcher started is told at its start.
- [x] After its merge, close or drop it is in no line and has no listener.
- [x] Each refusal in Scope names its reason, and the two calls that write
      nothing exit 0 (tests).
- [x] `pr #<number>` answers fresh, and never `ready` for a merged one.
- [x] Its merge writes no `finish` and starts no step for it.
- [x] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- The ones above, in `tests/ready.rs` and `tests/hosted.rs`.

**Estimated size:** small, about 250 lines of code.

## Progress

PR #236 is open and was green at cbef0a4e. CodeRabbit's one review of it
left 8 findings, and all 8 are real. None is answered or resolved yet.

Done, committed and not pushed:

- `ready.rs:307`: an open pull request of a fork reads `waiting`, and
  takes nothing from a branch of its name here.
- `ready.rs:414`: a number the project lists as an item is never taken for
  a pull request's (`is_item`).
- `hosted.rs:190`, and the same filter in `ready.rs`: an added pull request
  is hidden only where an item's run has that same number, once GitHub was
  read. `item_of` compares numbers too.
- `hosted.rs:596`: a change of one dropped meanwhile isn't journaled.
- `ready.rs:242`: `--drop` refuses a URL of another repository.
- `store.rs:2354`: the watcher starts at the last whole line (`journal_end`).
- `journal-events.md:67` and `:68`: both rows say what to tell the user.
- `step.rs`: a line of a pull request with no item isn't among those it
  answers for again. This file isn't in the run's claims.

Clippy passes. The tests are written and never run: one in `store.rs`, one
in `tests/hosted.rs` (and a line in an older one), two in `tests/ready.rs`.

Next:

1. `cargo xtask crew`, then the four tests, then `cargo xtask test-touched`
   and the other checks. Look hardest at the shared-branch test.
2. Read the `step.rs` change again, and claim the file or take it out. Bring
   `docs/live-state.md` and the completion notes in line with the above.
3. Merge `origin/main` if it moved, then push once, through `land`.
4. Answer each of the 8 threads once and resolve it. No second review.
5. Once green, `land` again until it says merged.

## Completion notes

`pr --add`, `pr --drop` and `pr "#<n>"` are in `ready.rs`; the set is
`course::added`, read from the two events; `hosted.rs` and `ready.rs` take
each of the set beside the items' runs, found by its number in the one `gh`
call that reads the branches. Tried on GitHub from a scratch clone, on #234:
added, heard `live`, its line `ready`, dropped.

What a reader wouldn't expect:

- `--add` is refused too for a fork's pull request, whose branch `origin`
  doesn't have, and on `github.com` where `land.pr_state` is named: that
  command takes a branch. This repository names it until 0261 lands.
- `pull-request-dropped` says all three ends: `ended` is `merged` or
  `closed`, which wakes, or left out for `--drop`, which doesn't.
- `pull-request-changed` has `#<n>` as its `item`, a new `title`, and the
  `pull-request-added` event as its `start`: a build that knows the kind
  from 0255 still reads it.
- A wake that is only about such pull requests runs no `step`.
- A watcher learns of one added by looking, every 2 s, at whether the
  journal grew, and reads only what is new.
- Without `gh` one isn't heard: git alone knows no pull request by its number.
- The conduct skill's table of events has a row for the new kind, as each kind
  that wakes has; when to register one stays 0259's.

Follow-ups: none
