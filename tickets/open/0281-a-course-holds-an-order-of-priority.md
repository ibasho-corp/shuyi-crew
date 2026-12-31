---
id: "0281"
title: "A course holds an order of priority: a free worker goes to the first group with a ticket that can start, a ticket or a group can be marked next, and the step says why when a later one starts instead"
type: feature
milestone: "0.5.0"
model: opus-5.6 / gpt-6.1-sol
effort: high
status: in-progress
blocked_by: []
nick_input: none
completed:
---

# 0281 — A course holds an order of priority

## Context

Nick, 2026-12-31, from a Shuyi Engine course with Studio 0.3.1: "let a
course hold an order of priority, so what I want first gets the next free
worker." He had given that course an order of four groups, and later asked
for three tickets "as soon as possible". The conductor had no way to tell
Crew either. It kept the later groups off the course, in its own notes, and
added each by hand when the one before ran dry. So the user couldn't see
those tickets in the pane, and the order hung on notes surviving a
compaction.

**What `main` does today.**

- `plan` (`crates/shuyi-crew-plan/src/plan.rs`) sorts the open items by: on
  the course or off it, `rank`, critical-path length, id. It doesn't know
  the groups. `rank` comes only from a game's own items (`game.rs`).
- It takes them in two passes, the clean ones first, then the speculative
  ones. So a speculative item of the first group would lose its slot to a
  clean one of a later group.
- Groups have an order already, the one they were first named in
  (`Grouping` in `pane.rs`), and `status --pane` lists them in it. Nothing
  plans by it and nothing changes it.
- The only advice for "this one first" is to pause the other runs
  (`studio/skills/conduct/references/pause.md`), which stops work.
- A worker's chat that takes its next item itself (`step::one`, 0238) goes
  by the same plan, so it follows the order too.

It builds on 0045 (the groups), 0120 (`course --add`), 0193 (a course keeps
what the user said) and 0238. 0282 draws the order in the studio pane. 0268
(items off the course) changes the same files, and either may land first.

`effort` is high: the change is in the planner every course runs on.

## Nick input

None.

## Scope

**Touches:** `crates/shuyi-crew-plan/src/order.rs`, `crates/shuyi-crew-plan/src/lib.rs`, `crates/shuyi-crew-plan/src/plan.rs`, `crates/shuyi-crew-plan/src/model.rs`, `crates/shuyi-crew-plan/src/pane.rs`, `crates/shuyi-crew-plan/src/status.rs`, `crates/shuyi-crew-plan/tests/golden/plans.ron`, `crates/shuyi-crew-plan/tests/golden.rs`, `crates/shuyi-crew-plan/tests/properties.rs`, `crates/shuyi-crew/src/course.rs`, `crates/shuyi-crew/src/course/order.rs`, `crates/shuyi-crew/src/mcp.rs`, `crates/shuyi-crew/src/watch.rs`, `crates/shuyi-crew/src/watch/question/tests.rs`, `crates/shuyi-crew/src/groups.rs`, `crates/shuyi-crew/src/store.rs`, `crates/shuyi-crew/src/plan.rs`, `crates/shuyi-crew/src/wave.rs`, `crates/shuyi-crew/src/step.rs`, `crates/shuyi-crew/src/next.rs`, `crates/shuyi-crew/src/status.rs`, `crates/shuyi-crew/schemas/journal-event.v1.json`, `crates/shuyi-crew/schemas/status.v1.json`, `crates/shuyi-crew/schemas/status-pane.v1.json`, `crates/shuyi-crew/schemas/step.v1.json`, `docs/schemas/plan.v1.json`, `crates/shuyi-crew/tests/course.rs`, `crates/shuyi-crew/tests/next.rs`, `crates/shuyi-crew/tests/conduct.rs`, `docs/course.md`, `docs/status.md`, `docs/live-state.md`, `studio/skills/conduct/SKILL.md`, `studio/skills/conduct/references/course.md`, `studio/skills/conduct/references/off-thread.md`, `studio/skills/conduct/references/pause.md`, `studio/skills/conduct/references/journal-events.md`, `changelog/0281.md`

**In:**

*The commands*

- **`shuyi-crew course --order "<group>" [--order "<group>"]... [--harness
  <h>] --ack R<n>`** puts the named groups first, in the order given. The
  groups it doesn't name follow, in the order they had.
- **`shuyi-crew course --next <id or group>... [--harness <h>] --ack R<n>`**,
  the flag repeated for each, marks a ticket or a whole group to go ahead
  of everything else. `--not-next <id or group>` takes the mark off.
- **Both go with `--add` too**, so a ticket wanted at once is added and
  marked in one call: `course --add <id> --group "<name>=<id>" --next <id>
  --harness <h>`. All of it is written under one lock, before the step that
  `--harness` runs, so that step can't give the slot to something else.
- **When a course is set**, its groups' order is the order of its
  `--group` flags. No new flag there.
- **The answer** lists the groups in their new order, then each marked
  ticket or group with what the plan does with it now (starts, runs
  already, or held, with its why).
- **Refused, writing nothing:** no course in force; a group that isn't in
  force, naming those that are; an item off the course, naming `course
  --add <id> --next <id>`. A ticket that runs or has landed needs no mark:
  the answer says so, and that is no error.

*How a slot is given*

- **The order:** what is marked next, then each group in order, then the
  course's items in no group, then with `--fill` what is off the course.
  Inside each of these, rank, critical path and id as today.
- **A slot goes to the first group with an item that can start.** Where
  none can (it waits for something, overlaps with running work, or needs
  more workers than are free), the next group gets the slot, so none sits
  empty.
- **An item that can start only as speculative can start.** The two passes,
  clean then speculative, run inside each group, before the next group is
  looked at.
- **Several marks:** the last call's go first, and those of one call in the
  order given.
- **What a marked item waits for moves up with it:** every open blocker on
  the course, through all levels, goes just ahead of it, whatever its
  group. The same holds for each item of a marked group. A blocker that
  isn't on the course is named, with `course --add <id>`; one the project
  doesn't list is named as another project's. The answer of `--next` and
  `status` both say it.
- **A plain group order moves no blocker.** Only a mark does.
- **A run that has started is never stopped, replaced or paused** by an
  order or a mark. They choose only what starts next.
- **A mark lasts** until its item has landed, or until all the items its
  group held have, so a run that ends early and is offered again still goes
  first. An item that joins the group after that isn't marked.
- **A group keeps its place** when `groups --group` changes its items. A
  new group goes last, but one that takes all the items of a group the same
  call removes (a rename) takes its place and its mark.
- **With no group and no mark** the plan is what it is today, byte for
  byte.

*Kept and shown*

- **One new event, `course-ordered`**, holds the groups' order as named,
  the marks set and the marks taken off. The order in force is folded from
  the journal, as the groups are, so a compaction or a restart loses
  nothing. A journal without one gives the groups the order they were named
  in.
- **`status`** lists the groups in order, those not started yet included,
  and the marks in force, each with the blockers that moved up and those
  not on the course, in its text and its JSON.
- **`status --pane`** gives `groups` in the order in force. Each also gets
  `named`, its place by when it was first named, which never changes: the
  pane colours a room by its place, and a new order must not recolour the
  map. A new `next` lists the marks that haven't started, each an `item` or
  a `group`.

*Why a later one started*

- **When a slot goes to an item while a mark or an earlier group still has
  one that hasn't started, the step says why in one line**, at most 160
  bytes: "3616 started: everything in the docs group overlaps with running
  work". Where the reasons differ it counts them: "3616 started: nothing in
  the docs group can start (2 wait for other tickets, 1 overlaps with
  running work)". With several groups passed over, it names the first and
  says how many more.
- An earlier group whose items all run or have landed isn't passed over,
  and gets no line.
- The planner gives the reason as data, so `plan --json` has it. The line is
  in the launch's row of the step's JSON and in its prose.
- **A chat that takes its next item itself** prints the same line in the
  answer of `shuyi-crew next`. One more reason exists there: the earlier
  item needs another model or effort than the chat's.

*The `conduct` skill*

- **The user's words become the order**, in the turn they are said:
  "first", "then", "in this order" are the order of the groups; "near the
  end" and "last" are the group named after all the others, and a single
  ticket goes into the last group; "as soon as possible", "next" and "now"
  are `--next`, with `--add` for a new ticket.
- **Every group the user names goes on the course when it is set**, later
  ones included. The skill says never to keep a group or an order in notes
  and add it later by hand.
- With no order from the user, the group that frees the most goes first.
- `pause.md`'s *To let one item go first* names `--next` instead of pausing
  the others.
- The conductor passes the step's line on in the user's words.

**Out (do not do):**

- The studio pane's drawing (0282).
- Stopping, pausing or replacing a run for a marked item.
- Keeping a slot empty for an item that will soon be able to start, or that
  needs more workers than are free.
- Reading an order from milestones, or from a ticket file (`AGENTS.md`
  rule 4).
- The order pull requests merge in.

## Implementation steps

A suggested plan.

1. The planner: the course's `Params` get its order (marks, then groups).
   Compute each open item's place, lift the blockers of what is marked, and
   run the two passes per place. Add what was passed over to `Plan`. Its
   golden and property tests come with it, before the program uses it.
2. The event and its fold, beside `groups::in_force`, with the rename and
   the end of a mark.
3. The commands, then `--order` and `--next` with `--add` under one lock.
4. `step`, `next`, `status` and `status --pane`, with their schemas.
5. The docs, then the skill, once the wording of the commands is final.

## Acceptance criteria

- [ ] With groups A, B and C in that order, a free slot starts an item of A
      while A has one that can start, even one of a lower critical path or
      only speculative; then of B; then of C.
- [ ] Where every item left in A is blocked or overlaps with running work,
      the slot goes to B in the same step, and no slot stays empty while any
      item of the course can start.
- [ ] `course --order` in the middle of a course changes what the next free
      slot takes, and every run open before it is still open, unpaused and
      in its worktree. The same holds for `course --next`.
- [ ] `course --next <id>` puts that ticket ahead of every group without
      setting the course again, and `course --next "<group>"` a whole
      group; `--not-next` takes it back.
- [ ] A marked ticket that is blocked: its open blockers on the course start
      before anything else, through two levels. One not on the course is
      named, by the call and by `status`.
- [ ] `course --add <id> --next <id> --harness <h>` with one free slot
      starts that ticket, not an earlier group's.
- [ ] The order and the marks are read from the journal alone: a new process
      with no other state plans and shows the same.
- [ ] `status` and `status --pane` show the groups in order, one with
      nothing started included, and the marks; `named` doesn't change on a
      reorder.
- [ ] A launch that passed over an earlier group carries the line, in the
      step's prose and its JSON, and `shuyi-crew next` prints it. A launch
      that passed over nothing carries none.
- [ ] A rename keeps the group's place and mark, and a mark ends once what
      it names has landed.
- [ ] A plan with no group and no mark is byte for byte what it was.
- [ ] The `conduct` skill names the command for each of the user's phrases
      above, and no page of it tells a conductor to keep an order in notes
      or to pause runs so that one goes first.
- [ ] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- Golden cases in `plans.ron`: a slot to the first group; a skip past a
  group whose items are all blocked, and past one that overlaps; a
  speculative item of the first group before a clean one of the second; a
  mark that lifts its blockers; what was passed over.
- Property tests: no slot is left empty while an item can start; a running
  item is never touched; the plan doesn't depend on the order of its inputs.
- Unit, for the fold: a reorder, marks from several calls, a mark's end, a
  rename, and an old journal with no `course-ordered`.
- Integration, in `crates/shuyi-crew/tests/course.rs` with the built
  program: a free slot going to the first group; a skip past a group that
  can't start, with its line; a reorder in the middle of a course; `--next`
  pulling its blockers up and naming one off the course; `--add` with
  `--next`; and the order surviving a restart (each call is a new process,
  with the store's caches removed between two).
- Integration, in `tests/next.rs`: a chat takes its next item by the order.
- In `tests/conduct.rs`, if a guard fits there: the skill names `--order`
  and `--next`.

## Progress

Written at a hand-off (the worker's chat was compacted, E6085).

**Done, in code:** the planner (`order.rs`: places, tiers, the passed-over
line; five golden cases, a property test) and the program:
`course --order/--next/--not-next` alone or with `--add`
(`course/order.rs`), the `course-ordered` event and its fold
(`groups::in_force`), the marks in `status` and `status --pane`, the
passed-over line in `plan --json`, `step` and `next`, and the hand-written
schemas. The unit tests of both crates (686) and clippy on
`shuyi-crew --all-targets` pass.

**Not run yet:** any other integration test of `shuyi-crew`, the program itself
with the new flags, `test-touched` on this stage, the rest of rule 9.

**Next:**
1. `cargo xtask crew`, then the integration tests of the schemas, `course`,
   `status`, `step` and `next`. `docs/schemas/plan.v1.json` is blessed,
   and the tests named for the schemas pass.
2. Write the tests *Tests required* asks for: in `tests/course.rs`, in
   `tests/next.rs`, and the guard in `tests/conduct.rs`. The fold's unit
   test covers the order, the marks and their end; a rename and
   `not_next` are tested only in the planner's `pane.rs`.
3. Docs (`course.md` with its event table and what a call refuses,
   `status.md`, `live-state.md`), the conduct skill's text, and
   `changelog/0281.md`.
4. Tick the criteria, completion notes, `ticket done`, rule 9, the report,
   the pull request, Auto-fix, `land`.

**What the branch doesn't show:**
- The intent to 0271 (`aa9a8c04d1c022348`) was never sent, whatever
  `announce`'s `coordinated` line says: send it, and word the pull
  request's `Coordinated:` line so. 0271 edits `main.rs` and `lib.rs` of
  `shuyi-crew`, so `order` is a module of `course.rs` and touches neither.
- A group's mark holds the items the group had when marked, less those it
  gave up since. A run that ended early and is offered again can be marked;
  one at work, or done and waiting, needs no mark.
- `next` is left out of `status` and its pane when nothing is marked.
- The pull request is likely past 300 lines of shipping code: CodeRabbit
  once, when `land` says so.

## Completion notes

*(Filled in by the session that completes the ticket: what was done,
the choices a reader wouldn't expect (an interface or a format that
differs from what Scope names, a split), notes for Nick, and always a `Follow-ups:` line naming the
tickets it leaves, each already written and each item starting with its
id, or saying `Follow-ups: none`. A `bug` adds a `Guard:`
line: what now fails if the problem comes back, or `Guard: none, <why>`.
A criterion that wasn't done stays unticked, `- [ ] ~~…~~ (not done:
moved to NNNN)` or `(not done: dropped, <why>)`.)*
