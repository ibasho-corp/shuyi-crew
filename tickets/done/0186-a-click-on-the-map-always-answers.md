---
id: "0186"
title: "A click on any desk of the studio map opens its worker or says why it can't, and \"at work\" counts and draws only runs with a live worker: one never launched isn't, one resumed by a message is"
type: bug
milestone: "0.3.0"
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: done
blocked_by: []
nick_input: sign-off
completed: 2026-12-22
---

# 0186 — A click on the map always answers

## Context

Nick, 2026-12-21, on the map in the Claude desktop app (one room, 6
desks, one person sitting, one empty desk with a lit blue screen):

> I see it says 2 at work but I can only see one and I can't click the
> at work agent for some reaosn

The snapshot of that board (`status --pane --json`), drawn again with
`mapSvg` and `hitButtons`, gives the same: "2 at work, 4 waiting", 1
person, 5 empty desks, and no button at all, even with the app's split
view listed. The map had the two runs the wrong way round:

| Run | Really | Snapshot | Drawn |
|---|---|---|---|
| 0143, E1388 | started by `step`, never launched, no worker | `working`, `at_work: true`, `session: null` | the person |
| 0175, E1501 | its worker resumed by message | `working`, `at_work: false`, `session: null` | the empty lit desk |
| 0181, E1534 | its worker resumed by message | `waiting`, `at_work: false`, `session: null` | an empty waiting desk |

Four causes, each read in the code:

1. **A start with no handle counts as at work.** `at_work` (`pane.rs`)
   is "a run open and not idle" (0089, for a session the user started
   that passed no `--own`). It can't tell that from a start `step` made
   and nobody launched, which `step` itself knows and lists as
   `unlaunched` or `ask`: its `start` names a `harness` and no handle
   is on it.
2. **A resumed worker can't be recorded.** Its session's end was
   journaled `ended-unfinished`, so the run is idle until a `session`
   event comes. A message resumes the same sub-agent under the same id,
   and `journal sessions --handle` and `journal start --session` journal
   nothing for the handle the run already has (`step.rs`, `record`;
   `store.rs`, the start's repeat). So the run stays idle, its `session`
   `null`, for good. It also takes no slot (`plan.rs`) and `step` offers
   it again under `resume`: a second worker on live work.
3. **The count and the drawing read different facts.** The count is
   `state === 'working'`, the person is `at_work`, and `run_state` says
   `working` for any open run. 0181 said `waiting` because the plan had
   listed the idle run again and held it (`score`), and a held row
   outranks an open run; that row stays until the next plan, even once
   the run is live.
4. **A desk that can't be opened has no button** (`register.tsx`,
   `pressable`), so a click does nothing and says nothing.

Not the causes: the app's restart and the mod API. No button was drawn,
so neither `$.ui.view` nor `$.agent.list()` was reached, and Claude
Code's types still have both as the mod uses them. Whether a resumed
sub-agent is listed after a restart isn't known; the third reason under
*In* covers it when it isn't.

Builds on 0086, 0087, 0089, 0096 and 0102. 0130 (a run can be paused)
adds a state the map draws as waiting, in the same functions, and 0097
changes what a click opens: neither blocks this, but each conflicts
with it in `register.tsx` or `status.rs`. 0173 and 0179 draw the same
map and touch none of this.

## Nick input

**Sign-off:** in the desktop app, during a course with one worker
running, one resumed by a message, and one started but not launched:
the number at work equals the people sitting at desks, the resumed
worker is one of them and opens on a click, and a click on each empty
desk shows a line in the pane saying why nothing opens. Comment on any
click that does nothing, and on the words.

## Scope

**Touches:** `crates/shuyi-crew-plan/src/pane.rs`, `crates/shuyi-crew/src/status.rs`, `crates/shuyi-crew/src/store.rs`, `crates/shuyi-crew/src/step.rs`, `crates/shuyi-crew/schemas/status-pane.v1.json`, `crates/shuyi-crew/tests/status.rs`, `crates/shuyi-crew/tests/conduct.rs`, `studio/hooks/register.tsx`, `studio/hooks/model.ts`, `studio/types/index.d.ts`, `studio/tests/pane.test.tsx`, `studio/tests/fixtures.ts`, `studio/skills/conduct/SKILL.md`, `docs/status.md`, `docs/studio-plugins.md`, `docs/live-state.md`, `CHANGELOG.md`

**In:**
- **At work means a live worker.** `at_work` is false for an open start
  that names a `harness` and has no handle yet, by the same test `step`
  uses for `unlaunched` and `ask` (one function, both call it). A start
  with no `harness` and no handle, a session the user started, stays at
  work (0089).
- **A resumed worker is at work.** A handle given again on an idle run,
  by `journal sessions --handle` or `journal start --session` (and
  `--own` on a run its own session started), journals a `session` (or
  `own-session`) event and ends the idleness. On a run that isn't idle
  the same handle still journals nothing.
- **A resume by message gets recorded.** The conduct skill's `resume`
  step says to record the handle after a message as after a launch.
  Since a forgotten call would bring the fault back, `step` says it
  too: an idle run whose own worktree's branch has journaled a `claim`
  since its last `finish` gets a note naming the item and the one call
  that records its worker, beside its `resume` row. It is a note, never
  proof of life: a landing's own process can write on that branch, so
  it changes neither `at_work` nor the plan.
- **One fact for the count and the drawing.** `state` is `working` only
  where `at_work` is true; an open run with no live worker and nothing
  stronger is `waiting`. For a run with a live worker, a `held` row of
  an older plan is not read: its question, failed check, blocking
  problem and refused claim come from the journal as today. A group's
  `running` counts the live runs, and an open run with no live worker
  counts in `waiting`. So the band, the badge, the legend, the room's
  words and the people at desks agree.
- **Every desk takes a press**, on the desktop's map and the terminal's
  dots (a run at no desk, queued or landed, still takes none). A press
  opens the worker; a snag's empty desk drafts its question as today;
  any other shows one line in the pane, under the map, naming the run by
  its title or group, never its id or handle, and why:
  - no worker is at work on it right now;
  - a worker is at work on it, but its session wasn't recorded, so the
    pane can't open it;
  - its session is recorded, but the app no longer lists it or refused
    to open it.
  The line goes at the next press or when that run's part of the
  snapshot changes. The drafted `open the session of …` stays the last
  step of a worker the pane tried to open, with the third line beside it.

**Out (do not do):**
- Workers as desktop sub-sessions and the answer box: 0097.
- Pausing a run: 0130.
- Clicks in VS Code, where the map takes none (0086).
- Whether an idle run holds a slot, and when `step` resumes one.

## Implementation steps

A suggested plan; the CLI comes first, since the pane draws its answer.

1. `store.rs` and `step.rs`: the shared "never launched" test, the
   repeated handle on an idle run, `step`'s note.
2. `pane.rs` and `status.rs`: `at_work`, `run_state` and `tally` from
   the live worker; the schema's and `docs/status.md`'s words.
3. `register.tsx`: `pressable` is every run at a desk; the reason's
   line. `hitButtons` already places any run it is allowed.
4. The skill, `docs/studio-plugins.md` (a needs-you desk takes a press
   now) and `docs/live-state.md`.

## Acceptance criteria

- [x] On the board above (a never-launched start, two runs resumed under
      their own handles, recorded again, the rest held), the count at
      work is 2, the people at desks are those two, and both open.
- [x] A start by `step` with no handle is `waiting` with `at_work`
      false until its handle is recorded; a user's own start with no
      handle is `working`.
- [x] The same handle given on an idle run journals one event, and the
      run takes its slot again and leaves `step`'s `resume`; given
      again, it journals none.
- [x] In every fixture board, the number of runs `working` equals the
      number of those drawn as a person at work, and no `working` run is
      an empty desk.
- [x] Every run at a desk has a button on the desktop and the terminal,
      and each press opens a worker, drafts, or shows its line; no id or
      handle is in any line.
- [x] The checks in `AGENTS.md` rule 9 pass, and the mod's own tests.

## Tests required

- `pane.rs`: `at_work`, `state` and `tally` for a start never launched,
  a user's own start with no handle, an idle run, and a live run whose
  last plan's row is `held`.
- `tests/status.rs`: start by `step`, no handle; then its handle; then
  `finish … ended-unfinished`; then the same handle again: the snapshot
  at each point, and the journal's length after a second repeat.
- `tests/conduct.rs`: `step` offers no `resume` for the run once its
  handle is recorded again, and prints the note for an idle run whose
  branch claimed since its finish.
- `pane.test.tsx`: one press per case: a worker that opens, a desk with
  no worker, a worker with no handle, a handle the app doesn't list, an
  opening the app refuses, a snag's desk, a needs-you desk; and the
  line's end at the next press and at a changed run.
- `pane.test.tsx` or `map.test.ts`: the count against the people drawn,
  over every fixture board, as the guard.

## Completion notes

Done as Scope says. The second sighting of 2026-12-21 (0175 at an empty
lit desk, 0181 waiting while its group counted 2 running, "Up next" one
short of the legend) and `journal sessions` answering "on it already" to
a resumed worker are causes 2 and 3; none of 0175, 0181, 0182, 0183 and
0137 had fixed any of the four.

What a reader might not expect:
- "Up next" is a group's `ready` and `waiting`, so an open run with no
  worker now counts there. A worker at its desk whose own claim was
  refused is `waiting` in the legend and not in "Up next": it has begun.
- An open run with no worker is `waiting` even when the last plan offers
  it again (`run`): it was `working` before.
- `Signals` has `live` in place of `PaneItem`'s `idle`; `hitButtons`
  lost its `pressable`, as every desk has a button.
- `step`'s note comes for any idle run whose branch claimed since its
  session ended, also one the plan holds, which has no `resume` row.
- The line also goes at a press on a level's stop, as at any press in
  the pane.

Nick's sign-off is on the live mod, on this ticket's landing turn.

Guard: `the_state_and_the_counts_read_one_fact_on_every_set_of_signals`
(`pane.rs`, every row with every set of facts), and `map.test.ts`'s "the
count at work is the people drawn at work", over every board
`fixtures.ts` exports. A resumed worker's record:
`a_worker_resumed_by_a_message_is_recorded_and_no_longer_offered`.

Coordinated: no peers reachable: 0143 (its start in the journal has no session handle)

Follow-ups: none.
