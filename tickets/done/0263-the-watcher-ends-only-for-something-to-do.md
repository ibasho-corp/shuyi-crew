---
id: "0263"
title: "`shuyi-crew watch --until-event` ends only when there is something for the conductor to do or tell, so a course that only waits starts no turn, and what it passed over is counted at its next end"
type: feature
change: feature
milestone: "0.4.0"
model: opus-5.6 / gpt-6.1-sol
effort: high
status: done
blocked_by: ["0255"]
nick_input: none
completed: 2026-12-30
---

# 0263 — The watcher ends only for something to do

## Context

Nick, 2026-12-28: "Which ticket will make it so you no longer need to
emit a response? Do that so you don't have to spam "."" 0262 has the
counts and the part of Shuyi Studio's mod. This is what Shuyi Crew can do
alone, whatever the harness: each end of the conductor's background
watcher starts a turn, and from 21 to 28 December 218 of the 319
background commands that ended in the main chat were answered with only a
"·", 18 of 25 on the 28th.

**What it ended on that day, with nothing to do:**

- **Overlaps and conflicts between runs that nobody is told of** (E4937,
  E5033, E5087, E5113 to E5116, E5118 to E5122): most name the one file
  `tickets/open/0225-…`, and in several both runs only waited for their
  merge. 0205 says such a run is never told; the watcher still ends.
- **A `cleared`** (E5075) of a pair for which no run was paused.
- **One end of a run told twice**: its `finish` with `waits: merge`
  (E4915, E4940, E5107), then its verdict `ready` a minute later (E4916,
  E4941, E5108).
- **A verdict that didn't change**: GitHub answered "No server is
  currently available", so `ready` became `waiting: land.pr_ready failed`
  (E5109), and `ready` again 97 s later (E5110). Two turns.

The main chat had to write its own loop around `watch` to get even this
far (`course-watch.sh`, in its scratch folder): it drops every overlap,
conflict and `cleared` line, remembers the `ready` lines it has read, and
starts `watch` again. Dropping every conflict is more than is safe. The
rule belongs here, tested.

It waits for 0255, which rewrites when the watcher looks and adds events,
on the same files; 0259 says in the skill who runs the watcher.

## Nick input

None: nothing Studio draws changes.

## Scope

**Touches:** `crates/shuyi-crew/src/watch.rs`, `crates/shuyi-crew/src/live.rs`, `crates/shuyi-crew/src/now.rs`, `crates/shuyi-crew/src/ready.rs`, `crates/shuyi-crew/src/step.rs`, `crates/shuyi-crew/src/stophook.rs`, `crates/shuyi-crew/tests/watch.rs`, `crates/shuyi-crew/tests/ready.rs`, `crates/shuyi-crew/tests/wake.rs`, `studio/skills/conduct/references/journal-events.md`, `docs/course.md`, `docs/live-state.md`, `changelog/0263.md`, `crates/shuyi-crew/src/store.rs`, `crates/shuyi-crew/src/watch/question.rs`, `crates/shuyi-crew/src/watch/question/tests.rs`

**In:**
- **One question, asked in one place** by `watch --until-event`, `watch
  --now` and the Stop hook: do these events, with the step's answer, hold
  something for the conductor? Yes for any of:
  - the step has a launch, a resume, an unlaunched start, an ask, a
    detached landing that ended, something owed and due, or an error;
  - a session ended, unless it only waits (below);
  - an item landed, or a pull request was closed;
  - a verdict that differs from the last one *printed* for that pull
    request, the first `ready` always among them, and 0255's conflict,
    failed check and all checks finished;
  - a conflict or an overlap where one side is a run of the course at
    work, so there is someone to tell; a `cleared` where a side is paused;
  - every other kind the watcher ends on today (`problem`, `refused`,
    `preview` and the rest), as today.
- **An unknown answer is a yes**: an event of a kind the question doesn't
  name, a run whose state can't be read, a step that failed.
- **A run that ended and only waits for its merge** ends the watcher once,
  with its verdict. If no verdict has come after 2 minutes, or the project
  has none, its `finish` alone ends it.
- **A read that failed is no verdict**: the last one stands and the pull
  request is read again at each pass. After 10 minutes of failures one
  line says so, once.
- **Nothing is lost.** The events passed over are in the journal, and
  `handled` doesn't move past them. The next end prints them with the
  rest, within the prose bound, after a line `Passed over since E<n>: 4
  overlaps, 1 cleared`, so they can be counted too.
- **The step runs once per new event**, not at each pass while something
  is passed over.
- The conductor needs no loop of its own around `watch`:
  `journal-events.md` says which events no longer end it.

**Out (do not do):**
- What is journaled, and when a landing is held: unchanged.
- A flag to choose what ends it.
- Notices that aren't the watcher's: 0262.
- The line a watcher ends on when another took over from it (0255).

**Estimated size:** about 250 lines, more of tests.

## Implementation steps

1. The question as a pure function over the events, the runs' states and
   the step's answer, with a table test.
2. `tell` in `live.rs`, then `now.rs` and `stophook.rs`, on it.
3. The failed read and the one end of a waiting run, in `ready.rs`.

## Acceptance criteria

- [x] A test replays each case of the list in Context as a journal: the
      watcher doesn't end on it, and ends on the next launch, printing the
      line that counts what it passed over.
- [x] A `finish` with `waits: merge` followed by `ready` is one end; with
      no verdict, it still ends within 2 minutes.
- [x] `ready`, a failed read, `ready` ends nothing; `ready`, `needs a
      fix`, `ready` ends it twice.
- [x] Each of these still ends it, a test each: a launch, a resume, an ask,
      a run that ended with work left, a blocking problem, a landing, a
      closed pull request, a first `ready`, a conflict with a run at work,
      a `cleared` for a paused run, and an event of an unknown kind.
- [x] The Stop hook doesn't continue a turn for what the watcher passes
      over, and both ask the one function (a test).
- [x] A watcher started again with the same `--after` prints what an
      earlier one passed over.
- [x] While something is passed over, further passes start no step (a test
      counts them).
- [x] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- The table test in `watch.rs`; the replays in `tests/watch.rs` and
  `tests/ready.rs`; the Stop hook's in `tests/wake.rs`.

## Progress

Implemented, pushed at `a4576cd5` as pull request #237, every CI check
green there. CodeRabbit's one review is in and used up: ask for no other.
Its four findings were read against the code and look right. None is fixed
yet. Next: fix them in one push, with a test for each that fails without
its fix.

1. `watch/question.rs` near line 296, `Verdicts::of`, first in weight: the
   lines remembered in `told.json` win over newer journal verdicts between
   `told.through` and `asking.after` (the `Stop` hook's say moves the
   cursor), so a pull request ready again may never be said. Apply the
   journal up to `through`, then the remembered lines, then the journal in
   `through+1..=after`. `Told::printed` needs the same replay before it
   adds what it prints, so it needs the events (`live::say`, called from
   `live.rs` and `now.rs`).
2. `watch/question.rs` near line 81, `Told::printed`: skip the step's
   `unread` lines, so the verdict told before stands.
3. `ready.rs` near line 1388, `Watching::found`: when the base moves, all
   of `look.lines` is written, unread ones too. Pass those through the
   unread rule of `changed`, and keep the base and ended information.
4. `ready.rs` near line 1412, `Watching::changed`: once a long outage is
   written, a good read that isn't `ready` is not, so a second long outage
   is never said. Idea: count a good read after `is_unread_long(was)` as
   news. Then check that `differs` in `question.rs` neither wakes for that
   recovery nor swallows the second outage's line.

2 to 4 are one class: an unread answer never replaces a known verdict.

Then: merge `origin/main`, run the checks, push once, answer and resolve
the three threads (the finding on line 1388 is only in the review's
summary), wait for green, file the report again, a fresh `charter` id, and
`shuyi-crew land 0263 --ack R<n>`. Not tried on a live course.

## Completion notes

- The question is `ask` in `crates/shuyi-crew/src/watch/question.rs`: a
  pure function over the events, the time, what the conductor was last
  told and the step's answer. The watcher, `watch --now` and the `Stop`
  hook all call it.
- What was last *printed* is kept in the store's `told.json`, as the
  step's own pull request lines are in no event. A watcher started again
  from before it takes it as never read, and tells again.
- The journal's kinds that wake nobody are now listed too (`QUIET`), so a
  kind in neither list ends the wait; a test holds the two lists to the
  journal's schema.
- An item the step could not start ends the wait too, beside the rows
  Scope names: the conductor has to settle it.
- A base that moved with no verdict changed is passed over. A pull request
  that merged or closed still ends the wait, with every other one's line.
- An overlap or a conflict with a run at work on one side still ends it,
  as Scope says: there is someone to tell.
- Since when a pull request can't be read is kept in the store's
  `unread.json`, so a watcher that ends meanwhile starts no count anew.
- The replay is in `tests/wake.rs`, beside the course's fixture, and in the
  table test, not in `tests/watch.rs`.

Coordinated: 0244 only waits, not told
Coordinated: 0261 only waits, not told
Coordinated: 0262 only waits, not told

Follow-ups: none
