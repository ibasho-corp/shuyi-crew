---
id: "0120"
title: "A ticket the user adds during a course joins it in one call, and its worker runs on the branch and pull request that already carry the ticket"
type: feature
milestone: "0.3.0"
model: opus-5.5 / gpt-6.1-sol
effort: high
status: done
blocked_by: []
nick_input: none
completed: 2026-12-20
---

# 0120 — A ticket added mid-course joins it

## Context

Nick, 2026-12-19, during the course "Finish 0.3.0": he reviewed the
studio pane, the conductor filed his fixes as 0119 and opened its
ticket-only pull request (#120), and he asked to add 0119 to the course
and work it in #120. He asked that any friction in adding a feature
during a course be fixed too. Three frictions came up:

1. **No add.** `course` sets a course whole: to add 0119 the conductor
   restated the goal's six ids, the title and every group
   (`course 0042 … 0119 --title … --group … --group …`). A slip drops an
   item or renames a group.
2. **The ticket has to be on `main`.** The project's commands read items
   in the conductor's checkout, where the new ticket is, but `step`
   makes each worktree and branch from the `main` it lands on, where it
   isn't. The worker would start without its own ticket file.
3. **A second pull request.** `step` made `t0119-…` from `main` and
   journaled its start, though #120's branch already held the ticket.
   The conductor fast-forwarded the worker's branch onto #120's commit
   by hand and wrote a line of its own into the launch (push to #120's
   branch, open no new PR), which the conduct skill says never to do.

0055 is the same need for a worker's follow-ups, which join once their
parent lands. This ticket is the user's own addition, at any time, and
is independent of 0055: whichever lands second reuses the other's add.

## Nick input

None.

## Scope

**Touches:** `crates/shuyi-crew/src/course.rs`, `crates/shuyi-crew/src/step.rs`, `crates/shuyi-crew/src/wave.rs`, `crates/shuyi-crew/src/main.rs`, `studio/skills/conduct/SKILL.md`, `studio/skills/conduct/references/course.md`, `docs/course.md`, `.claude/skills/write-ticket/SKILL.md`

**In:**
- `shuyi-crew course --add <ids> [--group <name>=<ids>] --ack R<n>`:
  adds items to the running course, unfolding their blockers as `course`
  does, keeping its title, groups and lines; a new group may be named.
- `--branch <item>=<branch>` (on `--add`, or its own call): the item
  already has a branch, and maybe its pull request. `step` makes the
  worktree on that branch instead of a new one from `main`, journals the
  start there, and the worker's brief names the branch and its pull
  request, so the worker pushes there and opens none.
- An item whose ticket is only on that branch, not on `main` yet, is
  planned: the step reads it from the branch.
- The conduct skill's line on adding a ticket during a course, and
  `write-ticket`'s on a ticket the user asks to have worked now.

**Out (do not do):**
- A worker's follow-ups joining the course: 0055.
- Changing how a course is first set.

## Implementation steps

1. `--add` first: the course record gains items; the end report and
   the pane count them.
2. Then `--branch`: the step's worktree and the brief.

## Acceptance criteria

- [x] `course --add 0119 --group "The pane's polish=0119"` adds the item
      and keeps the title, the other groups and their lines (a test).
- [x] With `--branch`, `step` starts the item on that branch, with no
      new branch from `main`, and the brief names the branch and its
      pull request (a test with a temp repository).
- [x] An item whose ticket exists only on its branch is planned and
      started (a test).
- [x] The conduct skill says how to add a ticket mid-course, with no
      line of the conductor's own in a launch.
- [x] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- `course --add` keeping the course's words; `step` on a given branch;
  an item read from its branch.

## Completion notes

`course --add` writes a journal kind of its own, `course-added`
(`items`, and `groups`, `outside`, `branches` each left out when empty),
additive in the schema, rather than a new `course` event: a new `course`
would start the groups and their lines anew and change the course's id.
`course::now` folds each one into the course in force (items, `outside`,
the last branch per item), so `plan`, `status`, the pane's counts and
the end report read the added items with no change of their own;
`groups::in_force` reads its groups as a `groups` event's.

Not expected:

- **`--group` on `--add` joins, it doesn't replace.** `groups --group`
  replaces a group whole; on an addition that would drop the group's
  items at a slip, the very thing this ticket removes. The call puts its
  ids beside the ones the group holds and records the group whole, so
  the event reads as a `groups` event does.
- **`--pr <item>=<n>`** names the pull request; Scope has only
  `--branch`. The number is given, never looked up through the host:
  Shuyi Crew asks the host nothing here.
- **The given branch's worktree is made by `course --add`**, not first
  by `step`: an item only its branch carries is read by running the
  project's `graph`, `items` and `footprint` in that worktree (rule 4:
  no ticket file is parsed), and it is left out of the checkout's
  `conflicts` call, held apart on its footprint alone. `step::worktree`
  became a free function for it; a given branch is this clone's or
  `origin`'s tracked, never made from `main`.
- `wave.rs` needed no change; `plan.rs`, `groups.rs`, `conduct.rs` (the
  brief's line), `store.rs` and the schema did, with `docs/live-state.md`.
- No pause: the Progress note's draft PR behind 0042 was dropped when
  0042 and this run agreed their split by message (0042 owns `agents`
  on the start, this ticket `course-added`, `GivenBranch` and the moved
  `worktree()`); the conductor's rule for this course is first finished
  lands first.

Frictions of the course that this ticket's subject raised and it doesn't
cover: 0149 (this repository's `ticket start` and `claim` on a ticket
only its branch carries), 0150 (this repository's context pack shows no
ticket), 0151 (an exclusive claim refused every commit of this branch
for hours, a WIP commit included). A merge of `main` claiming every path
`main` changed is 0145; removing a landed ticket's stale copy
is 0134; a re-set course starting fresh items ahead of paused runs is
0130.

Coordinated: told 0042 (`a321f459d7a54468f`, then `af1664050172d43c4`), 0048 (`a0847be7f6d1c9481`, then `a44ed488ff6ffc8f8`), 0119 (`a9db088016537b004`) and 0121 (`aa47ea55c0a253918`) before the first edit
Coordinated: 0042 and 0120 both change `store.rs`, the journal's schema and `step.rs`: 0042 owns `agents` on the start and its line in `Starter::start`, 0120 the `course-added` kind, `GivenBranch` and `step::worktree()`; 0042 lands first, 0120 merges `origin/main` after it
Coordinated: 0121 and 0120 both add to `docs/live-state.md` and `CHANGELOG.md`, and 0121 reads `course::now().items`, which covers an added item: 0121 lands first
Coordinated: 0048 and 0120 each add lines to `crates/shuyi-crew/src/main.rs`: no shared piece, a merge for whichever merges `main` later

Follow-ups: 0149 (`ticket start` works a ticket only its branch carries), 0150 (this repository's context pack holds the ticket), 0151 (an exclusive claim holds a landing, not a commit).
