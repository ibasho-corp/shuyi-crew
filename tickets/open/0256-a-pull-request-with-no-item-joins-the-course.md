---
id: "0256"
title: "`shuyi-crew pr --add <number>` registers a pull request that has no item, such as one that only adds tickets, and the course's watcher hears it like any other until it merges, closes or is dropped"
type: feature
change: feature
milestone: "0.4.0"
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: in-progress
blocked_by: ["0255"]
nick_input: none
completed:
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

**Touches:** `crates/shuyi-crew/src/ready.rs`, `crates/shuyi-crew/src/hosted.rs`, `crates/shuyi-crew/src/course.rs`, `crates/shuyi-crew/src/store.rs`, `crates/shuyi-crew/src/main.rs`, `crates/shuyi-crew/schemas/journal-event.v1.json`, `crates/shuyi-crew/tests/ready.rs`, `crates/shuyi-crew/tests/hosted.rs`, `docs/live-state.md`, `docs/course.md`, `changelog/0256.md`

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

- [ ] With a course in force and no item for it, a pull request added with
      `pr --add` wakes the watcher when it merges, when it closes and when
      a check fails (a test each), also when it is added while the watcher
      runs.
- [ ] One that merged before the watcher started is told at its start.
- [ ] After its merge, close or drop it is in no line and has no listener.
- [ ] Each refusal in Scope names its reason, and the two calls that write
      nothing exit 0 (tests).
- [ ] `pr #<number>` answers fresh, and never `ready` for a merged one.
- [ ] Its merge writes no `finish` and starts no step for it.
- [ ] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- The ones above, in `tests/ready.rs` and `tests/hosted.rs`.

**Estimated size:** small, about 250 lines of code.

## Completion notes

*(Filled in by the session that completes the ticket.)*
