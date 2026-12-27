---
id: "0055"
title: "A worker's follow-up tickets join the running course once its item lands, are planned in a later wave, and are held only where a parked title or the user's input holds any item, so nobody closes them out by hand"
type: feature
milestone: "Engine: studio"
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: done
blocked_by: ["3732", "3752"]
nick_input: none
completed: 2026-12-27
---

# 0055 — Follow-ups join the running course

## Context

Nick, 2026-12-15: today he opens pull requests only to squash-merge
them, "because there are many follow-ups he wants to close out"; in the
single-chat conductor flow, follow-ups "should join the queue of work
for the waves".

A worker that finds work outside its Scope writes a ticket
(`write-ticket`, `AGENTS.md` rule 2), names it on its done ticket's
`Follow-ups:` line, and lists it in its `work-report/v1` under
`proposed` ("Items proposed, never started",
`crates/shuyi-crew/src/report.rs`). Nothing reads that list. 3732's
course is fixed when `course <goal>` unfolds it: a follow-up a worker
writes mid-course is not on it, so it runs only if the user sets a new
course or `--fill` happens to pick it as one more ready item, without
the course's order and without unfolding its blockers. The end report
doesn't name it. The user is left to find and close it out by hand,
which is what Nick does today.

3752 gives the moment it can join: `landed { item, pr, commit, base,
title }`, written once per item however it lands (a local merge, or a
pull request merged on the host and seen after a fetch). A follow-up's
ticket file rides its parent's branch, so it exists on `main`, where
the project's commands read items (`docs/shuyi-crew-ron.md`), only from
that `landed` on.

0054 decides which green pull requests need the user. A follow-up's
pull request is a course item's like any other, so this ticket adds no
review rule of its own.

**Either order with 0054:** if 0054 is done, the end report's line for
a taken follow-up whose pull request the review level holds says it
waits for the user's review, with 0054's words for it; if not, 0054
adds that clause to this end report line.

## Nick input

None.

## Scope

**Touches:** `crates/shuyi-crew-plan/src/model.rs`, `docs/schemas/plan.v1.json`, `crates/shuyi-crew-plan/src/plan.rs`, `crates/shuyi-crew/src/store.rs`, `crates/shuyi-crew/schemas/journal-event.v1.json`, `crates/shuyi-crew/src/course.rs`, `crates/shuyi-crew/src/config.rs`, `crates/shuyi-crew/src/status.rs`, `studio/skills/conduct/references/course.md`, `studio/skills/conduct/references/worker-brief.md`, `studio/skills/conduct/references/journal-events.md`, `.claude/skills/work-ticket/SKILL.md`, `docs/course.md`, `docs/shuyi-crew-ron.md`, `docs/status.md`, `crates/shuyi-crew/src/grown.rs`, `crates/shuyi-crew/src/owed.rs`, `crates/shuyi-crew/src/step.rs`, `crates/shuyi-crew/src/landing.rs`, `crates/shuyi-crew/src/endreport.rs`, `crates/shuyi-crew/src/plan.rs`, `crates/shuyi-crew/src/wave.rs`, `crates/shuyi-crew/src/groups.rs`, `crates/shuyi-crew/src/conduct.rs`, `crates/shuyi-crew/src/report.rs`, `crates/shuyi-crew/src/main.rs`, `crates/shuyi-crew/schemas/status.v1.json`, `crates/shuyi-crew/schemas/work-report.v1.json`, `crates/shuyi-crew-plan/src/status.rs`, `crates/shuyi-crew-plan/src/plain.rs`, `crates/shuyi-crew-plan/src/lib.rs`, `crates/shuyi-crew/tests/course.rs`, `crates/shuyi-crew-plan/tests/golden/plans.ron`, `studio/tests/plain.ts`, `changelog/0055.md`

**In:**
- **What a follow-up is.** An entry of a course item's report
  `proposed` whose first word is an item id the project's commands
  list once that item has landed (the command 3732's course unfolds
  through; Shuyi Crew parses no ticket file and no `Follow-ups:` line,
  `AGENTS.md` rule 4). Any other entry is an idea that was never
  ticketed: it never runs, and the end report lists it as "proposed,
  not ticketed", since writing the ticket is the worker's step
  (`AGENTS.md` rule 2), not the conductor's. The worker brief and the
  `work-ticket` skill say so: `proposed` names each ticket the worker
  wrote, its id first, the same ids as its `Follow-ups:` line.
- **It joins when its parent lands.** The first `shuyi-crew` call that
  plans (`plan`, `status`) after a course item's `landed` (3752) reads
  that item's last `report` event, re-unfolds the course with the
  follow-ups added (each with its `blocked_by` closure, as 3732 unfolds
  a goal), and writes `course-grown { course, from, added, held,
  unknown }`: the parent item, the ids added, the ids held with their
  code, and the `proposed` entries that name no listed item. One event
  per (course, parent): a second call, a restart or two clones' calls
  write nothing more (the journal's lock refuses the second, as 3752's
  `landed`). It takes no `--ack`: it is written from events already
  recorded (a landing, a report), the user set the course, and nothing
  in it leaves the machine.
  *Decided: on `landed`, not on `report`,* because before the landing
  the ticket file is only on the worker's branch, the commands that list
  items read `main`, and a follow-up of an item that never lands was
  never written.
- **The planner takes them as course items.** `shuyi-crew-plan` (pure,
  `no_std`, `AGENTS.md` rule 7) gets the grown course as an input, as it
  gets 3732's; a follow-up is ordered like every course item (rank,
  then critical-path length) and runs in a later wave, with or without
  `--fill`.
- **Held as today.** A follow-up is held where 3732 holds any item: a
  `Parked:` title with code `parked`, a `nick_input` with code `human`
  (attended) or `hands-off`, a retry past the bound with `failed`.
  Joining the course changes none of these, and the floor stays the
  user's.
- **Generations.** A follow-up of a follow-up joins too. Each added id
  records its generation (1 for a follow-up of an item the goal
  unfolded to, n+1 for one of a generation-n follow-up). Past
  `course.follow_up_generations` in `shuyi-crew.ron` (default 2) an id
  is held with a new typed code `follow-up-depth` (pure data in
  `shuyi-crew-plan`). The user frees it by naming it in a `course` call
  (a fresh `--ack`, 3732), which adds it at generation 0. *Decided:* a loop that writes tickets and then runs them can
  feed itself without end, and burn the usage window on work further
  and further from the goal; two generations cover a fix and the
  cleanup it leaves, and the held ones stay listed, never dropped.
- **A follow-up is not a 3737 batch.** Its ticket file rides its
  parent's pull request, so the parent's review (0054's level) covers
  writing it; the follow-up's own work then gets its own pull request,
  which the level reviews like any course item's.
  3737's batch sign-off is for a goal turned into a plan the user never
  saw; a follow-up is one ticket found while working, which today Nick
  closes out without a review of its own.
- **The end report** (3732's form) gains one block after what the user
  must do: the follow-ups taken (each with its parent, its outcome:
  landed, running, waiting), the ones held (each with a plain clause
  for its hold and what frees it), and the ideas proposed but not
  ticketed. `status` gives the same block after a restart.
- **The `conduct` skill** (Shuyi Crew's own): `references/course.md`
  says the course grows on each landing and that the conductor neither
  adds nor drops a follow-up by hand; `references/worker-brief.md` and
  `references/journal-events.md` gain `proposed` and `course-grown`.
- **`docs/`:** the design page 3732 writes gains `course-grown`, the
  generation bound and `follow-up-depth`.

**Out (do not do):**
- Which pull requests need the user, and merging the rest: 0054.
- Merge order between items, drafts and `Waits on:` lines: 0052, 0053,
  0056.
- Reading a `Follow-ups:` line or a ticket's milestone: rule 4. Every
  written follow-up joins; the holds and the generation bound are the
  only filters.
- Follow-ups of work outside any course (a single `work-ticket`
  session): they stay where `write-ticket` leaves them.
- Ideas the conductor turns into tickets itself: the worker writes
  them, or the user does.
- The engine's skill text and its own follow-up habits: the engine's.

## Implementation steps

1. `follow-up-depth` and the course's generations in `shuyi-crew-plan`;
   golden cases.
2. `course-grown` in the journal's store: written once per (course,
   parent), from `landed` and the parent's last `report`.
3. The re-unfold on `plan` and `status` through the project's commands;
   `course.follow_up_generations` in `shuyi-crew.ron` and its docs
   (`docs/shuyi-crew-ron.md`).
4. The end report's block and `status`.
5. The `conduct` skill's references, the worker brief, `work-ticket`'s
   line on `proposed`; the design page.
6. A recorded run: a course in a temporary repository whose first item
   writes a follow-up, in the completion notes.

## Acceptance criteria

- [x] A course item whose report proposes a ticket it wrote: after its
      `landed`, the next `plan` writes one `course-grown` naming it,
      and a later wave runs it without `--fill`.
- [x] Before the parent's `landed` (report written, pull request open),
      the follow-up is not on the course.
- [x] A follow-up with a `blocked_by` edge off the course brings that
      blocker in, ordered first, as 3732's unfold does.
- [x] Two `plan` calls, and a `plan` after a restart, write one
      `course-grown` for one parent.
- [x] A parked follow-up is held `parked`; one with `nick_input` is held
      `human` attended and `hands-off` hands-off; none is started.
- [x] A third-generation follow-up with the default bound is held
      `follow-up-depth`, listed in the end report, and runs after a
      `course` call names it.
- [x] A `proposed` entry that names no listed item is in `course-grown`'s
      `unknown` and in the end report as proposed, not ticketed, and
      nothing runs for it.
- [x] The end report lists the follow-ups taken and held, each with a
      plain clause and no bare code or ref.
- [x] `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo nextest run --workspace`, `cargo test --workspace --doc` and `cargo deny check` pass.

## Tests required

- Unit: `plan` with a grown course (order, holds, `follow-up-depth` at
  the bound and one past it), with no float and no I/O (the planner's
  `no_floats` test still passes); `course-grown` written once per
  parent from a fixture journal.
- Integration: in a temporary repository with a `shuyi-crew.ron`, a
  course whose first item's report proposes a written ticket and an
  unticketed idea, landed locally; the follow-up runs in the next wave,
  the idea doesn't, and the end report lists both.

## Completion notes

- `crates/shuyi-crew/src/grown.rs`: `grow` runs in every call that plans
  and writes one `course-grown` for a course and a landed item, from the
  `landed` event and the item's last report; `rows` gives the end report
  and `status` the same lines. The planner holds a follow-up past the
  bound (`Course::generations`, `Code::FollowUpDepth`).
- **Attended, an item with a `nick_input` runs and its worker asks**, a
  follow-up's as any other's: since 0089 no plan writes `human`. So the
  acceptance line's "held `human` attended" reads as 0089's rule, and the
  test checks that; hands-off it is held `hands-off`.
- **A checkout behind the landing grows nothing yet.** While `graph` still
  lists the landed item as open, the checkout it reads doesn't have the
  follow-ups' files either, and each would be taken for an idea. The next
  call looks again. So with an id it doesn't list while it lacks the
  landing's commit, and with a report it can't read; until then the end
  report and `status` name the landed item (`pending`), and what is owed at
  the course's end isn't due.
- The report read is the last one of the run that landed, not of the item.
- `course-grown` also has each added item's `generation`, `blocks` (the
  follow-up an item joined for, when it is only a blocker) and `outside`.
  `held` has the holds at the moment it joined; the plan decides them anew
  each time.
- A report that proposes nothing writes no event.
- Recorded run: the integration test
  `a_follow_up_joins_the_course_when_its_parent_lands_and_an_idea_does_not`
  (a temporary repository, the built program). Its end report: "Landed 2
  of 3 items", then "0005 (tidy the format), from 0001: ready to run." and
  the two ideas under "Proposed, not ticketed, so nothing runs for them:".
- The whole suite, `cargo nextest run --workspace`, ran in CI (`AGENTS.md`
  rule 9), and here the tests the change touches.

Follow-ups: none
