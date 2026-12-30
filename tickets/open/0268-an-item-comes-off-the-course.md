---
id: "0268"
title: "An item kept for later comes off the course with one call and stays off, taking no worker slot; and a course set before milestones were recorded takes in no follow-up planned for a release once its own items have all landed"
type: bug
milestone: "0.4.1"
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: todo
blocked_by: []
nick_input: none
completed:
---

# 0268 — An item comes off the course

## Context

In this repository's course "Release 0.4.0" (`E4064`, set 2026-12-24), two
follow-ups planned for later joined on a landing: 0251 (milestone `Later`,
`E5015`) and 0253 (milestone `0.4.1`, `E5098`). Neither was ever launched.
Keeping them back stopped the course:

- **Ending the run doesn't hold.** 0251's run was finished `abandoned`
  (`E5024`) and started again by a step 209 seconds later (`E5034`). On
  2026-12-30 the same took 30 seconds (`E5374`, `E5379`): the item is
  still on the course, so it is ready.
- **Pausing holds, at the price of a slot.** `keeps_slot` (`store.rs`)
  counts a paused run on purpose (0130): it goes on in its place when
  resumed. Paused, 0251 and 0253 held both of the two slots the course had
  then, and nothing of the release could start.
- **An item with no run can't be paused:** `journal pause` refuses one
  with no open start. So a step had to start it first.
- **`course` only adds.** `--add` has no opposite, and 0248's *Out* left it
  so. The way out was a whole new course (`E5389`, `E5394`).

**Why 0248's rule didn't keep them off.** `E4064` was set before a `course`
event recorded its milestones. They are then read from its own items that
`graph` still lists, and `graph` lists only open items. Once all had
landed the list was empty, which `grown.rs` reads as "the goal's items
have no milestone", so every follow-up joined. A course set with 0.3.1 and
still running after the update to 0.4.0 meets the same.

`problem --blocking` holds an item with no slot, but says that something
is broken and asks the user to see to it, which isn't so here.

It is a fix, not a feature: 0055 and 0248 decide what joins a course, and
this repairs the case they get wrong. Without the call, the only repair is
to set the course anew.

## Nick input

None.

## Scope

**Touches:** `crates/shuyi-crew/src/course.rs`, `crates/shuyi-crew/src/grown.rs`, `crates/shuyi-crew/src/groups.rs`, `crates/shuyi-crew/src/store.rs`, `crates/shuyi-crew/src/endreport.rs`, `crates/shuyi-crew/src/status.rs`, `crates/shuyi-crew/schemas/journal-event.v1.json`, `crates/shuyi-crew-plan/src/model.rs`, `crates/shuyi-crew-plan/src/plan.rs`, `crates/shuyi-crew/tests/course.rs`, `docs/course.md`, `studio/skills/conduct/references/course.md`, `studio/skills/conduct/references/journal-events.md`, `studio/skills/conduct/references/pause.md`, `changelog/0268.md`

**In:**
- **`shuyi-crew course --drop <id>... [--why <text>] --ack R<n>`** takes
  items off the course in force, whether the goal named them or they
  joined. It writes one event, `course-dropped`, with the course, the
  items and the why. Dropping one that is off already is safe and writes
  nothing.
- **It lasts as long as the course.** No landing puts a dropped item back,
  whatever its milestone, and an idle slot doesn't take it with `--fill`.
  Only `course --add <id>` does, at generation 0, or a new course.
- **Its run.** One that no session works (never launched, idle or paused)
  is finished `abandoned` under the same lock, so it gives up its slot and
  no step offers it. Its branch and worktree stay, and the answer names
  the branch. An item whose run a session works is refused: stop or pause
  that worker first.
- **What waits for it.** Refused, changing nothing, while an open item left
  on the course waits for it, naming that item; both can be dropped in one
  call. For the same reason a later follow-up that waits for a dropped
  item doesn't bring it back: the plan holds the follow-up, and says it
  waits for an item taken off the course.
- **Said.** `status` and the end report name each dropped item with its why
  and `shuyi-crew course --add <id>`, beside those 0248 left out. It
  doesn't keep the course from being over, and it leaves its group.
- **A course with no milestones recorded, none of whose own items `graph`
  still lists,** has unknown milestones, not none. A follow-up that names a
  milestone is then left out and named, as 0248 names one, unless
  something on the course waits for it. One with no milestone joins.
  What joined already isn't taken off by this, as nothing shows it is
  wrong. Where some of its items are still listed, all stays as it is,
  their having no milestone included.
- The docs and the `conduct` skill: an item kept for later is dropped, never
  paused. A pause is for a run that goes on in this course.

**Out (do not do):**
- `keeps_slot`: a paused run keeps its slot, as 0130 decided.
- `journal pause` for an item with no run.
- Reading an order in milestones, or a ticket file (`AGENTS.md` rule 4).
- Dropping an item by itself, from its milestone alone: 0248 does that for
  what joined on a landing.

## Implementation steps

A suggested plan.

1. The event, and `course::now` folding it in journal order with
   `course-grown` and `course-added`: it keeps the set of dropped items,
   which `growth` in `grown.rs` and the planner's `fill` read.
2. The call, with its checks and the finish of the run in one lock.
3. The unknown milestones in `grown.rs`, for `growth` and not for `strays`.
4. `status`, the end report, the docs and the skill.

## Acceptance criteria

- [ ] The incident, as a test: with a limit of 2 and two never-launched
      items paused, `course --drop` of both frees both slots, and the next
      step starts two other items and offers neither again.
- [ ] A dropped item stays off after the landing of an item whose report
      proposes it, and with `--fill`; `course --add` takes it in again.
- [ ] Dropping an item with no run works; one a session works, and one an
      open course item waits for, are refused with nothing written.
- [ ] A paused run with commits is finished `abandoned`, and its branch and
      worktree are still there.
- [ ] `status` and the end report name a dropped item, its why and how to
      take it in, and the course is over without it.
- [ ] A `course` event with no milestones whose items all landed leaves out
      a follow-up with a milestone and takes in one without; with an item
      still open it does as before.
- [ ] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- Unit, in `grown.rs`: the unknown milestones. The second half of
  `an_older_course_reads_its_milestones_from_its_open_items` asserts
  today's behaviour and changes with it.
- Unit, in `course.rs`: `now` with drops and additions in either order.
- Integration, in `crates/shuyi-crew/tests/course.rs`: the other criteria
  with the built program. The incident's test is the guard.

## Completion notes

*(Filled in by the session that completes the ticket: what was done,
the choices a reader wouldn't expect (an interface or a format that
differs from what Scope names, a split), notes for Nick, and always a `Follow-ups:` line naming the
tickets it leaves, each already written and each item starting with its
id, or saying `Follow-ups: none`. A `bug` adds a `Guard:`
line: what now fails if the problem comes back, or `Guard: none, <why>`.
A criterion that wasn't done stays unticked, `- [ ] ~~…~~ (not done:
moved to NNNN)` or `(not done: dropped, <why>)`.)*
