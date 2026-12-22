---
id: "0193"
title: "A course keeps the worker limit the user gave it: every later step, course --add, plan, status and watcher uses it without being told again, and the pane shows it"
type: bug
milestone: "0.3.0"
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: done
blocked_by: []
nick_input: none
completed: 2026-12-22
---

# 0193 — The user's worker count is kept and shown

## Context

Found by 0143's second run on Shuyi Engine (2026-12-21 to 22). The
course was set with `--agents 3`, the user's limit, and Shuyi Crew
forgot it at the end of that call. The `course` event (E214) has no
field for it. So:

- **A later call can start more workers than the user allowed.**
  `course --add`, `step` or `watch --until-event` without `--agents`
  plans with the machine's number, 8 or 9 there. Only the conductor's
  memory keeps the limit, and a compaction can lose it. That run's
  conductor now writes "pass `--agents 3` on EVERY `course` and `step`
  call" in its notes.
- **Some calls can't be told.** The stop hook, `course --report`, and
  `course` and `course --add` without `--harness` call `plan::wave` with
  no count at all.
- **The pane says another number.** `status --pane` said "Up to 8 at
  once", later 9. Shuyi Studio's line would say "Automatic, up to 3 at
  once" even with the right number, as `capLine` (`studio/hooks/model.ts`)
  knows no user's count.

Nick, 2026-12-22: "ok I thought it was a UI only thing in that case
probably should be 0.3.0".

**Decided: a count given to a call that starts work changes the kept
limit; one given to a call that only reads is for that call.** `course`,
`course --add`, `step` and `watch --until-event` keep it. `plan`,
`status` and `cap` don't. The `conduct` skill passes a count only when
the user volunteered one, so a count on a starting call is the user's
word. Were it for that call only, "use 5 from now on" would be forgotten
at the next step, which is this bug again.

0134 (open) also plans to journal `--agents` with the course, beside
`--harness`. This ticket does the `--agents` half, by the same rule;
0134 keeps the harness.

**Not this fault: "10 of 10 running" with 3 workers.** A branch that
only holds claims counts on both sides (`wave::cap`;
`docs/shuyi-crew-ron.md` says so): 3 workers and 7 such branches read 10
of 3 + 7. It changed no start there.

## Nick input

None.

## Scope

**Touches:** `crates/shuyi-crew/src/store.rs`, `crates/shuyi-crew/schemas/journal-event.v1.json`, `crates/shuyi-crew/src/course.rs`, `crates/shuyi-crew/src/plan.rs`, `crates/shuyi-crew/src/step.rs`, `crates/shuyi-crew/src/live.rs`, `crates/shuyi-crew/src/main.rs`, `crates/shuyi-crew/src/groups.rs`, `crates/shuyi-crew/src/status.rs`, `crates/shuyi-crew/src/watch.rs`, `crates/shuyi-crew/tests/course.rs`, `crates/shuyi-crew/tests/status.rs`, `crates/shuyi-crew/tests/wake.rs`, `crates/shuyi-crew/tests/conduct.rs`, `studio/hooks/model.ts`, `studio/tests/map.test.ts`, `studio/skills/conduct/SKILL.md`, `docs/course.md`, `docs/shuyi-crew-ron.md`, `CHANGELOG.md`

`groups.rs`, `status.rs` and `watch.rs` are there for their tests, which
build a `Kind::Course` and need the new field: one line each.

**In:**
- **The journal keeps it.** `course` and `course-added` gain an optional
  `agents`, left out when none was given. `course::now` gives the limit
  in force: the last one given since the course was set. An event
  without the field reads as today: no limit of the user's.
- **Who writes it.** `course` and `course --add` write it in their own
  event. `step --agents <n>` with a course in force writes a
  `course-added` with only `agents`, before it plans, and nothing when
  `<n>` is the kept limit already. `watch --until-event --agents <n>`
  does so as it starts; the step it runs at its end reads the kept
  limit, so an old watcher never puts back a limit changed since.
- **Who reads it.** `plan::measure_cap`, which `plan::wave` and the pane
  both use, takes the call's count, else the kept one. That covers every
  caller, the ones with no `--agents` too. `shuyi-crew cap` does the
  same, and works as today outside a repository.
- **The lower wins**, as today (`run_cap`): the machine's number and the
  usage window still bound it.
- `--agents` no longer needs `--harness` on `course` and `course --add`.
- **A new `course` starts with no kept limit** unless given one. A count
  above the machine's gives the machine's number again. With no course
  in force, `--agents` is for that call.
- **What is shown.** `status` and the pane's snapshot carry the limit
  used in their `cap` (`cap`, `agents` and `bound`, as their schemas
  have them). `capLine` says "Up to 3 at once, as you asked" when
  `bound` is `agents`.
- The `conduct` skill: a volunteered count is given once and the course
  keeps it; a changed one is given to the next `step`. Its lines for
  `step` and `watch` lose `--agents`.

**Out (do not do):**
- The course's remembered harness: 0134.
- How the machine's number is worked out, and that a running worker
  counts in it twice: 0188.
- Runs that only wait and still take a slot: 0195.
- The words "10 of 10 running".
- Ending workers at work when the limit is lowered: no new one starts
  until enough have ended.

## Implementation steps

1. The two fields, the schema, and `course::now`.
2. `measure_cap`, then the calls that write.
3. The pane's words, the skill, the docs.

## Acceptance criteria

- [x] After a course set with `--agents 3` and more items ready, a
      `step` without `--agents` starts no fourth worker, and its cap's
      `bound` is `agents` (the guard).
- [x] The same course gives `agents` 3 in `plan`'s cap, `status --json`,
      `status --pane --json` and `cap`, and `course --add` and the
      watcher's step start no fourth worker, all without `--agents`.
- [x] `step --agents 2` lowers the kept limit, for the next `step` too;
      `plan --agents 5` and `status --agents 5` don't change it.
- [x] A watcher started with `--agents 3`, the limit then changed to 2:
      its step plans with 2.
- [x] A step given the kept limit again journals no `course-added`.
- [x] A kept limit above the machine's number gives the machine's.
- [x] A journal whose `course` has no `agents` plans as today.
- [x] The checks in `AGENTS.md` rule 9 pass, and Shuyi Studio's tests.

## Tests required

- `tests/course.rs`: the guard and the calls that keep or don't. Assert
  `bound` as well as the starts: a CI machine with few cores would start
  no fourth worker anyway.
- `tests/wake.rs`: the watcher's step. `tests/status.rs`: both
  snapshots.
- `course.rs`: `now` over an older journal, a changed limit and a new
  course.
- `map.test.ts`: the line for each `bound`.

## Completion notes

`course` and `course-added` carry an optional `agents`; `course::now`
folds the last one given, `course::limit` gives a call's own count or the
kept one, and `plan::wave`, the pane and `cap` all plan with it.
`course::keep_limit` writes a changed limit for `step` and a starting
watcher.

Choices a reader wouldn't expect:
- `limit` is applied by `measure_cap`'s two callers, `wave` and the pane,
  not inside it: `wave` holds the journal already, so nothing is read
  twice (0196).
- A watcher started with a count and no course gives it to its step only
  if there is still no course then. A course set meanwhile holds, with
  its limit or with none.
- `course --add <id already there> --agents <n>` is accepted when `<n>`
  changes the limit; the same limit is still "nothing is written".
- `cap` in a clone whose journal can't be read is an error, not a number
  without the user's limit.
- `endreport.rs` changed too, one line of a test.
- The tests hold on any machine: the guard's course of 3 checks its cap
  against the sessions the machine fits, and the others lower the limit
  to 1 (the watcher's from 3 to 1, not to 2).

Guard: `a_course_keeps_the_users_limit_for_every_later_call`
(`tests/course.rs`), through `step`, `plan`, `course --add` and the
watcher; `an_old_watcher_never_puts_back_a_limit_changed_since`
(`tests/wake.rs`). Both fail with the kept limit ignored.

Follow-ups: none.
