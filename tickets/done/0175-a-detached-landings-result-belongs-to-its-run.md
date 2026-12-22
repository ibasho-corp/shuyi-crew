---
id: "0175"
title: "A detached landing's result belongs to its run: one admission at a time, a recoverable owner, and pushed told from merged"
type: bug
milestone: "0.3.0"
model: opus-5.5 / gpt-6.1-sol
effort: high
status: done
blocked_by: []
nick_input: none
completed: 2026-12-21
---

# 0175 — A detached landing's result belongs to its run

## Context

**Ready on landing:** it fixes code 0142 adds, and needs nothing else.

0142 added `land --detach`: a supervisor process runs `land`, journals
`detached-start` before it and `detached-finish` after, and keeps a
holder file (its pid and start time) beside the log while it runs.
CodeRabbit's review of 0142's PR (#132) found gaps in who owns that
result. 0142 fixed the small ones: the holder now stays when the finish
can't be journaled, `step`'s `detached` rows show only a step started
after the open run's start, and the conduct skill's `detached-finish`
row tells a push for a pull request from a merge. These remain:

- **Admission isn't atomic.** `land --detach` reads that no detached
  step is open, then appends its `detached-start` under the store lock
  without checking again. Two callers can both pass, and the second
  start replaces the first in `detach::steps`. The first's finish then
  matches no retained start, so its result is lost while
  `land --detached` reports the second's (`detach.rs`, admission and
  `steps`).
- **Startup and orphans aren't told apart.** The `detached-start` is
  journaled before the supervisor writes its holder. With no holder,
  `step` reads the step as running and tells the conductor to wait;
  admission reads the same state as free to replace. A supervisor gone
  before it wrote the holder leaves the conductor waiting with no finish
  to wake it.
- **The reader goes by item, not by run.** `land --detached <item>`
  prints the item's last detached call, whichever run started it.
- **Exit 0 isn't always landed.** On the pull-request path `land` exits
  0 once it has pushed, with the land lock held until the merge. Wherever a
  worker's brief or the conduct skill reads 0 as `finish <item> landed`,
  the run is closed, and its worktree can be removed, before anything
  merged.

**The recorded run on Shuyi Engine (0143, 2026-12-20 to 21)** met the
last of these on every ticket (record
`D:\shuyi-engine\.worktrees\crew-0143-record.md`, *0.3.0 blockers*):
the shipped worker brief says to "stay until it lands" and, on `land`'s
exit 0, to journal `finish landed`. The engine lands by pull request
and only Nick merges, so a worker would either wait hours on the
owner's merge or journal a false `landed`. The conductor rewrote each
brief by hand: the worker waits for green checks and ends, and the
conductor journals `finish landed` after the merge. Nick, 2026-12-21,
of the six problem groups the run found: "All six block". This is the
fourth; it makes this ticket a 0.3.0 blocker (0073). It is a fix
(0164's `fix` kind), made a 0.3.0 blocker by Nick's word.

## Nick input

None.

## Scope

**Touches:** `crates/shuyi-crew/src/detach.rs`, `crates/shuyi-crew/src/land.rs`, `crates/shuyi-crew/src/step.rs`, `crates/shuyi-crew/src/main.rs`, `crates/shuyi-crew/src/conduct.rs`, `crates/shuyi-crew/tests/unattended.rs`, `crates/shuyi-crew/tests/conduct.rs`, `studio/skills/conduct/SKILL.md`, `studio/skills/conduct/references/journal-events.md`, `studio/skills/conduct/references/worker-brief.md`, `docs/land.md`

**In:**
- Admission and the `detached-start` append made one step under the
  store lock: a second caller finds the first's start and starts
  nothing, so the first's result stays readable.
- One owner state, read the same way by admission, `step` and `status`:
  starting (a start with no holder, younger than a bound), running
  (holder alive), gone (holder dead, or no holder past the bound), and
  finished. A gone step is the only one that may be replaced.
- `land --detached <item>` prints the step of the item's open run, and
  says so when that run has none.
- Exit 0 of `land` told apart from a merge wherever a brief or the
  skill acts on it: pushed for a pull request means the run waits on the
  merge, never `finish landed`.
- The brief on a `PullRequest` project: the worker stays until its pull
  request is pushed and its checks are green, not until the merge, and
  ends without a `finish landed`; the merge is the course's to hear
  (0134) or the conductor's. On `LocalMain`, `land`'s exit 0 is the
  landing, as today.

**Out (do not do):**
- How many uses of a read id a detached landing charges (0176).
- Any change to foreground `land`'s own locking.

## Implementation steps

1. Recheck "no open step of this item and call" inside the lock that
   appends `detached-start`, and refuse with the open step's id.
2. Give the starting state a bound (the command deadline is a natural
   one) and write `Step::state()`, which admission, `step` and `kept`
   all use.
3. Filter `land --detached` by the open run's start, as `step` does.
4. Read `land`'s last line, or a field it adds, for pushed against
   merged, in the brief and the skill.

## Acceptance criteria

- [x] Two `land --detach` calls for one item at once: one starts, the
      other is refused naming it, and the first's finish is what
      `land --detached` prints.
- [x] A `detached-start` with no holder past the bound reads as gone in
      `step`, `status` and admission alike, and may be replaced; before
      the bound it is starting, and may not.
- [x] A run started after an earlier run's detached landing reads no
      detached result in `land --detached` until it starts one.
- [x] A landing that pushed for a pull request is never journaled
      `landed` by a worker or the conductor following the brief or the
      skill.
- [x] A test renders `step`'s brief for a `PullRequest` project and for
      a `LocalMain` one, and reads it with `references/worker-brief.md`
      and the conduct skill: on the first, nothing pairs `land`'s exit 0
      with `finish … landed` or tells the worker to stay until the
      merge; on the second, exit 0 is the landing. On today's `main` it
      fails. This is the regression test named on the completion
      notes' `Guard:` line.
- [x] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- Integration: two concurrent detached admissions; an orphaned start
  past the bound; a re-opened item's reader.
- Unit: the owner state's four cases.
- `tests/conduct.rs`: the brief's words for exit 0, rendered for both
  landing kinds, and the two skill files.

**Estimated size:** medium.

## Completion notes

`land --detach` now reads the item's open step and appends its
`detached-start` under one store lock: a second call at once is refused
(exit 3) naming the first's start. `detach::State` is the one owner
state: `starting` (no supervisor's holder yet, within the command
deadline), `running`, `gone` (holder dead, or none past the deadline)
and `finished`; admission, `step`'s `detached` rows and `status`'s clock
rows all read `Step::state`, and only `gone` is replaced. `land
--detached <item>` reads only the item's current run's landing: its open
run's, else the last since its last run ended (a landing no run started
is still read), and says which run has none.

The brief `step` writes knows the landing kind (`Place::pull_request`).
On `LocalMain` exit 0 is the landing, as before. On `PullRequest` exit 0
is a push: the worker stays until the pull request's checks are green,
then journals `ended-unfinished` with a `why` ending in
`conduct::WAITS_ON_MERGE`, and never `finish landed`; the conduct
skill's `resume` and journal-event rows read those words and resume no
such run. The first `step` or `status` after the merge journals `landed`
on proof of the tip (0183); nothing wakes on the merge itself (0134),
and the conductor sends the `[shuyi-landed]` lines. `step`'s `detached` row
for exit 0 says the same per kind.

The supervisor takes its step before it runs anything: it writes its
holder, then reads under the store lock that the step is still open. One
that comes up after its step was replaced, or can't write its holder,
runs nothing.

Not expected: the `starting` state is new in `step.v1.json` and
`status.v1.json` (an added enum value), and `kept.rs`, `allowlist.rs`
(a test's `Place`), `tests/land.rs`, the schemas and this repository's
`work-ticket` skill (its own "stays until it lands") changed outside the
Touches line.

Guard: `exit_0_is_a_landing_only_on_a_local_main_in_the_brief_and_the_skill`
in `crates/shuyi-crew/tests/conduct.rs` (fails on main);
`two_detached_landings_of_one_item_at_once_start_one_and_read_its_finish`
in `tests/land.rs`; `an_orphaned_detached_start_is_starting_then_gone_alike_everywhere`
`a_reopened_items_reader_reads_no_earlier_runs_detached_landing` and
`a_late_supervisor_of_a_replaced_detached_start_runs_nothing` in
`tests/unattended.rs`; `the_skill_reads_exit_0_as_the_brief_says_for_each_landing_kind`
in `tests/conduct.rs`; `the_owner_state_reads_starting_running_gone_and_finished`
and `a_step_stays_its_runs_past_a_childs_start_and_a_late_correction` in
`detach.rs`.

Coordinated: told 0180 (`a0d7d873752e2f76b`) and 0183 (`aeb82cd44e2c3e8b4`) before the first edit
Coordinated: 0143 (its start in the journal has no session handle) unreachable
Coordinated: 0180 (disjoint hunks in `step.rs`, `tests/conduct.rs`, `CHANGELOG.md`: no shared piece, no order; first finished lands first)
Coordinated: 0183 (disjoint hunks in `step.rs`, `main.rs`, `CHANGELOG.md`: no shared piece, no order; first finished lands first)

Coordinated: 0181 (`ac183544287310b92`; disjoint hunks in `tests/land.rs`, `docs/land.md`, `CHANGELOG.md`; 0175 lands first)
Coordinated: 0184 (`a76d2414162bd5dea`; `CHANGELOG.md`; 0175 lands first)

Follow-ups: none
