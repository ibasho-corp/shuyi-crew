---
id: "0120"
title: "A ticket the user adds during a course joins it in one call, and its worker runs on the branch and pull request that already carry the ticket"
type: feature
milestone: "0.3.0"
model: opus-5.5 / gpt-6.1-sol
effort: high
status: todo
blocked_by: []
nick_input: none
completed:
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

- [ ] `course --add 0119 --group "The pane's polish=0119"` adds the item
      and keeps the title, the other groups and their lines (a test).
- [ ] With `--branch`, `step` starts the item on that branch, with no
      new branch from `main`, and the brief names the branch and its
      pull request (a test with a temp repository).
- [ ] An item whose ticket exists only on its branch is planned and
      started (a test).
- [ ] The conduct skill says how to add a ticket mid-course, with no
      line of the conductor's own in a launch.
- [ ] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- `course --add` keeping the course's words; `step` on a given branch;
  an item read from its branch.

## Progress

Paused 2026-12-19 at the conductor's request (workers' coordination is
fixed first). Work in progress, not yet compiled or tested:

- Done: the `course-added` journal event (`store.rs`, its schema entry
  and sample) with `items`, `groups`, `outside` and `branches`
  (`GivenBranch { item, branch, pr }`); `course::now` folds each one
  into the course in force (items, outside, groups merged as a `groups`
  change, the last branch per item) and `Now::branch_of`;
  `groups::in_force` and `groups::known` read it; the worker's brief
  (`conduct.rs`, `Place::given`) says a given branch and its pull
  request (push there, open none), with a unit test; `step` starts an
  item on its given branch (`step::worktree`, now a free function, with
  `given`: never from `main`, this clone's branch or `origin`'s
  tracked, and a hint when git refuses a branch checked out elsewhere).
- Left: `course --add <ids> [--group …] [--branch <item>=<branch>]
  [--pr <item>=<n>] [--harness …] --ack` and `course --branch …` alone
  (parse, `call`, `no_credential`, run: refuse with no course, make each
  given branch's worktree first, unfold the new ids, check groups,
  append `course-added`, step and answer); `course::listing` merging,
  for a course item with a given branch that the checkout's `graph`
  lacks, that item's entry from `graph` run in its worktree, and
  `plan::wave` reading `items` and `footprint` there for it (and
  leaving it out of `conflicts`); `main.rs` help and parse tests; the
  integration tests in `tests/course.rs` (add keeps title, groups and
  lines; step on a given branch, brief names it and its PR; an item only
  on its branch planned and started); `docs/course.md`,
  `docs/live-state.md`, the conduct skill and its `references/course.md`
  (how to add a ticket mid-course, no line of the conductor's own in a
  launch), `write-ticket` (a ticket the user wants worked now);
  CHANGELOG; rule 9 checks.
- Landing order: 0120 lands after 0042 (it also edits `step.rs` and the
  conduct skill): open the PR as a draft, `Waits on: <0042's PR>
  (builds-on)`, then merge `origin/main` and reconcile `step.rs` once
  0042 lands.

## Completion notes
