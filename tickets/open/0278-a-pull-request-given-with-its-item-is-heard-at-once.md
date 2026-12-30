---
id: "0278"
title: "A pull request given to the course with its item is watched, and named when it isn't, before the item's worker starts"
type: bug
change: fix
milestone: "0.4.1"
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: todo
blocked_by: ["0257"]
nick_input: none
completed:
---

# 0278 — A pull request given with its item is heard at once

## Context

Found in 0257's review (#241). `shuyi-crew course --add <item> --branch
<item>=<branch> --pr <item>=<n>` (0120) puts an item on the course whose
pull request is open already. With no `--harness`, or no free slot, no
start is written yet. The watcher takes its pull requests from the starts
alone (`runs` in `hosted.rs`), so it doesn't hear that one until a later
`step` starts the item: a merge, a close or a failed check meanwhile wakes
nobody.

0257's lines and its `Stop` hook read the same list, so they don't name it
either. Naming it alone would be wrong: the line ends with the watcher's
command, and that watcher wouldn't hear it.

**Ready on landing:** a fix in what 0257 adds, small and on its own; it
waits for nothing else.

## Nick input

None.

## Scope

**Touches:** `crates/shuyi-crew/src/hosted.rs`, `crates/shuyi-crew/src/unwatched.rs`, `crates/shuyi-crew/tests/hosted.rs`, `docs/course.md`, `docs/status.md`, `changelog/0278.md`

**In:**
- The watcher hears the pull request of an item given with `--pr` that has
  no start yet, as it hears one with no item (0256), and says the same of
  its merge, its close, its conflict and its checks.
- Once the item starts, the run's own row takes its place: one listener,
  and nothing said twice.
- `step`, `status`, `status --pane` and the `Stop` hook count it as any
  other open pull request of the course.

**Out (do not do):**
- A branch given without a pull request: there is nothing to hear.

## Implementation steps

1. `runs` gives a row for each given branch with a number and no start.
2. `last_open` in `unwatched.rs` does too.

## Acceptance criteria

- [ ] An item added with `--branch` and `--pr` and no `--harness`: the
      running watcher has it `live`, and its merge ends the wait.
- [ ] With no watcher, `status`, `status --pane` and `step` name it, and
      the `Stop` hook holds the conductor's turn.
- [ ] After its start it is listed and listened for once.
- [ ] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- Each criterion, in `tests/hosted.rs`.

**Estimated size:** small.

## Completion notes

*(Filled in by the session that completes the ticket.)*
