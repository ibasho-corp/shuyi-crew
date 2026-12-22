---
id: "0195"
title: "A finished run that only waits, for its pull request's merge or for the land lock, takes no worker slot, and step offers it again only when there is something for a worker to do"
type: bug
milestone: "0.3.0"
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: done
blocked_by: []
nick_input: none
completed: 2026-12-22
---

# 0195 — A run that only waits takes no worker slot

## Context

Found by 0143's second run on Shuyi Engine. On 2026-12-22 at 00:57:30 a
`step` with `--agents 3` answered with two `resume` rows and no launch
(`steps/E312-1.json` in that clone's store), while 3079 was at work:

- 2847, whose `finish` (E306) says "waits on its pull request's merge";
- 4250, finished, its `land` queued behind 2847 (`land-queued` E302,
  then `finish ended-unfinished` E303).

The two rows filled the cap of 3, so four ready tickets stood still. At
23:42 a step had already offered 4250 alone, with the lock still held.

**The fault.** `live_runs` (`plan.rs`) leaves every idle run out, so the
planner sees its item as a ready one and gives it a slot, and `step`
turns that into a `resume` row. Nothing tells a run that waits from one
whose work is unfinished: both end `ended-unfinished`, and the
difference is only in the `why`. The `conduct` skill tells the conductor
not to resume a run that waits on its merge, so the slot is taken and
nobody uses it. 0183 closed the runs whose pull request has merged; this
is the time before.

**The fix is small because the case exists.** A run with `started:
false` is in the plan already (a branch that only holds claims, a run in
another clone): it takes no slot (`wave::cap` gives it back), its item
isn't planned, and its files still hold other items apart. A waiting run
becomes one of those. It must not simply be left out: its files would
then look free while its pull request is open.

**What bounds the waiting runs: nothing new is needed.** `land` lets one
item hold the lock until its pull request merges, so normally one run
waits on a merge. The queue for the lock can grow to the course's
length, but a waiting run has no session: it costs a worktree's disk,
and the cap falls with free disk.

## Nick input

None.

## Scope

**Touches:** `crates/shuyi-crew/src/store.rs`, `crates/shuyi-crew/schemas/journal-event.v1.json`, `crates/shuyi-crew/schemas/step.v1.json`, `crates/shuyi-crew/src/live.rs`, `crates/shuyi-crew/src/plan.rs`, `crates/shuyi-crew/src/wave.rs`, `crates/shuyi-crew/src/step.rs`, `crates/shuyi-crew/src/land.rs`, `crates/shuyi-crew/src/merged.rs`, `crates/shuyi-crew/src/others.rs`, `crates/shuyi-crew/src/conduct.rs`, `crates/shuyi-crew/src/course.rs`, `crates/shuyi-crew/src/endreport.rs`, `crates/shuyi-crew/src/status.rs`, `crates/shuyi-crew/tests/course.rs`, `crates/shuyi-crew/tests/conduct.rs`, `studio/skills/conduct/SKILL.md`, `studio/skills/conduct/references/journal-events.md`, `studio/skills/conduct/references/worker-brief.md`, `docs/shuyi-crew-ron.md`, `docs/land.md`, `CHANGELOG.md`

`course.rs`, `endreport.rs` and `status.rs` are there for their tests,
which build a `Kind::Finish` and need the new field.

**In:**
- **The finish says what it waits for.** `journal finish <item>
  ended-unfinished --waits merge|lock` writes an optional `waits` on the
  `finish`; any other outcome refuses it. The worker's brief gives
  `--waits merge` in its closing call, and `--waits lock` for a worker
  that ends while its `land` is queued.
- **Without the field** (an older journal, or a call that forgot it), a
  run whose last `finish` is `ended-unfinished` waits:
  - for its merge, when the `why` holds `WAITS_ON_MERGE`'s words;
  - for the lock, when its item's last `land-queued` since its start has
    no `take` of the lock by that item after it.
  Any other idle run is unfinished, and is offered as today.
- **A waiting run is in the plan with `started: false`**, under its own
  item, with its branch's claims: no slot, no `resume` row, its files
  still held.
- **When a wait for the merge ends.** Merged: 0183's `finish landed`.
  Closed unmerged, by the same read 0183 makes (`land.pr_state`, or
  `gh`'s list, at the branch's tip): the run is unfinished again, and is
  offered. A read that fails leaves it waiting, with 0183's note.
- **When a wait for the lock ends.** `step` and `plan` look at the lock
  as `land` does (`see` and `verdict` in `land.rs`), without changing
  it, and only when a run waits for it: no journal event says a merge
  freed it until the next `land` runs. When the lock is free or would be
  let go of, one run is offered: the first in the queue, by
  `land-queued`. None is while a run at work is ahead in that queue (its
  last `land-queued` has no `take` after it). A run a blocking problem
  holds is passed over. A look that fails leaves them waiting, with a
  note.
- **The run whose turn it is takes a slot, before any new item**, so new
  work can't keep finished work from landing. It waits for a slot when
  the cap is full.
- **`wave::cap` gives a slot back only for a run the planner counts.**
  Today a branch with no start whose item also has a started run gives
  one back too, though the planner counts that item once: one worker too
  many could start.
- **Nothing waits unseen.** The step's answer gains `waiting`: each such
  run's item, start, branch, what it waits for and, for the lock, who
  holds it. The prose says it in one line.
- The skill, `journal-events.md`, the brief's page and the docs say so,
  and lose the exception that a `resume` row may be one not to resume.

**Out (do not do):**
- More than one pull request open at a time, or CI before an item's
  turn.
- Hearing the merge the moment it happens: 0134. Whether an open pull
  request can still merge: 0185.
- What a resumed worker's brief says.
- The kept worker limit: 0193. The machine's number: 0188.
- A sign-off item waiting for the user, and a worker still at work that
  waits: as today.

## Implementation steps

1. The field, its schema and flag; one function that says what an idle
   run waits for, fallback included.
2. `live_runs` and `wave::cap`, with the guard test.
3. The look at the lock, taken out of the lander so both use it; the
   queue; the closed pull request.
4. The step's `waiting`, then the brief, the skill and the docs.

## Acceptance criteria

- [x] Cap 3, one run at work, one waiting on its merge and one waiting
      for the lock that is held: `step` starts two new items and gives
      no `resume` row (the guard).
- [x] The same from a journal with no `waits`, with the events E302,
      E303 and E306 have.
- [x] An item that writes an exclusive resource a waiting run holds is
      still held.
- [x] The lock free and two runs in its queue: one `resume` row, the
      first's, ahead of the new items; with that run resumed and its
      `land` not run yet, the second still waits.
- [x] A pull request closed unmerged: its run is offered again.
- [x] A run that ended `capped`, `errored`, or `ended-unfinished` with
      neither wait is offered as today.
- [x] A claims-only branch whose item also has a started run doesn't
      raise the number of workers started.
- [x] Every waiting run is in the step's `waiting` and its prose.
- [x] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- `tests/course.rs`: the guard, and each criterion over a fixture
  project with a fake `land.pr_state` and a bare `origin` for the lock.
- `store.rs`: what an idle run waits for, over journals with and without
  the field.
- `wave.rs`: the slots given back.
- `tests/conduct.rs`: the brief's calls and the skill's words.

## Completion notes

Done as Scope says. A run that only waits is one of the plan's runs with
no slot (`waiting.rs`), and the run whose turn it is takes a slot before
any item. The lander's look at the lock (`see`) is a function `land`,
`step`, `plan`, `status` and `course` share.

What a reader wouldn't expect:
- The run whose turn it is isn't weighed against the others: its work is
  done, and two runs of one queue that `conflicts` holds apart would wait
  on each other for good. What the planner holds an item for on its own
  (off the course, past its retry bound, the user, a refused claim)
  passes it over, as a blocking problem does.
- A lock held by the push of a run whose session ended with no merge to
  come (its pull request closed, its worker cut off, or it says it waits
  for the lock) is that run's turn, whoever is ahead: only its next `land`
  can go on.
- A wait for a merge also ends when the pull request merged without the
  branch's tip: 0183 leaves that run open as work, and no merge is still
  to come. Where `gh` is read, an open pull request on the branch keeps
  the wait.
- The step's `waiting` rows have a `lock` word (`held`, `free`,
  `unread`) beside `held_by`, so a run waiting while the lock is free
  says so.
- `land` on a local main tries its lock for a moment before it says it is
  held, since a look has that lock for an instant.
- The stop hook and `course --report` don't look at the lock or the pull
  requests: to them such a run waits on.
- A pull request closed on purpose, its branch kept on `origin` and no
  `land.pr_state` named: `step` offers that run under `resume`, with a
  note that its pull request closed unmerged, and the runs behind it stay
  under `waiting`, held by it. The lock rule is as it was.

Guard: `tests/course.rs`
`a_run_that_only_waits_takes_no_slot_and_is_not_offered` and
`an_older_journals_runs_that_wait_take_no_slot`, both seen to fail with
the waits not read; `wave.rs`
`a_slot_is_given_back_only_for_a_run_the_planner_counts`.

Follow-ups: none.
