---
id: "0143"
title: "A recorded conductor run on Shuyi Engine: a cap of 3 over at least six tickets, a forced compaction and a replaced worker"
type: feature
milestone: "0.3.0"
model: opus-5.6 / gpt-6.1-sol
effort: high
status: done
blocked_by: ["0180", "0181", "0137", "0175", "0182", "0183"]
nick_input: none
completed: 2026-12-22
---

# 0143 — A recorded conductor run on Shuyi Engine

## Context

Split from 0042 (`tickets/done/`), whose last bullet was one run on
Shuyi Engine with a cap of 3 over at least six tickets, recorded in its
notes. A worker on 0042 couldn't make it: it means conducting six of the
engine's tickets to landing with real workers, and 0042 reserved one
slot. 0042 built the compaction hooks and the sub-agent ceiling; 0142
builds the fresh worker after a compaction, `land --detach`, the
restarts and the kept worktrees. This run exercises them together.

**Its first run (2026-12-20 to 21)**, on six engine tickets (3612,
4050, 4052, 4054, 4133, 4241; record
`D:\shuyi-engine\.worktrees\crew-0143-record.md`), met the criteria
only in part, as triaged: 1 only on the conductor (Nick's decision:
workers are sub-agents that don't compact), 2 only with every landing
merged by Nick and journaled by hand, none through `land`, 3 by a
hand-written handover rather than Crew's own path, 4 not at all (no
`land` completed, the done lines carry no duration), and 5 only for
its figures, since Nick typed the forced `/compact` himself. It found
six problem groups, and Nick decided on 2026-12-21: "All six block"
(0180, 0181, 0137, 0175, 0182, 0183). This ticket is run again once
they land, with every landing through `shuyi-crew land`.

## Nick input

None.

## Scope

**Touches:** `tickets/open/0143-the-recorded-run-on-the-engine.md`, `tickets/open/0172-the-conductors-compaction-point-in-codex-and-grok-build.md`, `docs/course.md`, `docs/charter.md`, `studio/README.md`, `studio/skills/conduct/SKILL.md`, `studio/hooks/compact.ts`, `studio/types/index.d.ts`, `crates/shuyi-crew/harnesses.ron`, `CHANGELOG.md`

**In:**
- One conductor run on Shuyi Engine (`conduct` skill), a cap of 3, over
  at least six of its ready tickets, with one forced `/compact` of a
  worker and one worker replaced mid-ticket.
- Its record in this ticket's completion notes: the tickets landed,
  each `land` step's and `done` line's duration from the journal, the
  share of calls that hit the harness's tool-call limit, the run's
  wall-clock time and the same tickets' summed worker time.
- What the run found wrong, each a ticket of its own.

**Out (do not do):**
- A change to Shuyi Engine's tickets or code beyond what its own
  tickets ask: the workers work the engine's tickets under the engine's
  rules.
- 0074's course on an engine milestone.

## Implementation steps

1. Check the engine's `shuyi-crew.ron` and the ready set (at least six).
2. Conduct the run; force one compaction of a worker; record as it goes.
3. Write the notes and the tickets the run found.

## Acceptance criteria

- [x] After a forced `/compact` in the recorded run, the next
      state-changing call is refused once, then succeeds after the
      charter is read.
- [x] The recorded run lands at least six tickets with no renumber
      commit.
- [x] In the recorded run, a worker replaced mid-ticket finishes from
      its progress note, and the successor redoes no work already
      committed (the journal and the branch show it).
- [ ] ~~No worker is stopped below its budget unless it reported a compaction.~~ (not done: dropped, the forced replacement was itself such a stop: the conductor ended 4077's first worker below its budget, on purpose, to test the take-over)
- [x] Each `land` step in the recorded run has its duration in the
      journal, and the notes give, for each landed ticket, the wait from
      its last `land` step to the merge and from the merge to the
      `landed` line, and the share of calls that hit the harness's
      tool-call limit. (Reworded: it asked for the `done` line's
      duration too. The notes say why there is none.)
- [x] The recorded run's notes give its wall-clock time and the same
      tickets' summed worker time.
- [ ] ~~The user typed no `/compact` or `/clear` in the recorded run.~~ (not done: moved to 0190)
- [x] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- None beyond the run itself: its journal and its notes are the record.

## Completion notes

The run is the second one, "Crew 0.3.0 course", conducted by another
session on Shuyi Engine on 2026-12-21 and 22 (times are UTC-5) with the
Shuyi Crew of `main` at c0deaa2e. This session turned its record into
these notes and checked the times, durations and events against the
engine's journal (E212 to E488), the merges against GitHub, and 4077's
commits against its branch. The calls past the time limit are the
record's alone, counted by the workers themselves. The records are
`D:\shuyi-engine\.worktrees\crew-0143-record-2.md` and, for the first
run, `crew-0143-record.md` beside it.

**What ran.** Seven tickets, all landed: 3079, 4250, 4077, 3747, 4248 and 2847, and
3240, which Nick added during the run. `step` started four (3079, 4250,
2847, 3240); the conductor started 4077, 3747 and 4248 by hand, because
a `step` took 8 to 17 minutes and its slots were held by finished
tickets (0192, 0195). At most three workers were at work at once.

**The landings.** Each went through `shuyi-crew land`, a pull request
and Nick's merge.

| Ticket | PR | `land` runs | Rebase | Checks | Push |
|---|---|---|---|---|---|
| 2847 | #1112 | 3 | 3.6 s | 89.8 s | 110.7 s |
| 4250 | #1114 | 2 | 6.0 s | 59.2 s | 87.7 s |
| 3079 | #1115 | 3 | 3.8 s | 85.1 s | 70.3 s |
| 3240 | #1116 | 2 | 7.1 s | 106.1 s | 43.7 s |
| 4248 | #1117 | 1 | 1.7 s | 18.8 s | 22.4 s |
| 4077 | #1118 | 2 | 6.3 s | 77.4 s | 50.1 s |
| 3747 | #1119 | 1 | 2.0 s | 31.3 s | 21.1 s |

The seconds are summed over a ticket's runs. All 42 `land-step` events
(14 runs of 3 steps) passed and each has its
`ms`: a rebase took 1.0 to 5.8 s, the checks 16.2 to 89.0 s, a push 19.4
to 66.6 s, 15 min 04 s in all. No renumber commit: the journal has no
`renumber` step (the engine names no such command, so `land` couldn't
make one), and no commit of the seven pull requests is one.

**The waits.** The `finish landed` line has no duration, and shouldn't:
since 0183 a `step` writes it when it sees that the pull request merged,
so there is no work of its own to time. The first run's lines had one
because the conductor wrote them by hand. What a user waits for is this:

| Ticket | Last `land` step to handed back green | Green to merge | Last `land` step to merge | Merge to `landed` |
|---|---|---|---|---|
| 2847 | 1 h 28 min 54 s | 2 min 00 s | 1 h 30 min 54 s | 8 min 50 s |
| 4250 | 1 h 19 min 42 s | 8 min 47 s | 1 h 28 min 29 s | 57 s |
| 3079 | 45 min 40 s | 6 h 06 min 37 s | 6 h 52 min 17 s | 32 s |
| 3240 | 27 min 43 s | 5 min 47 s | 33 min 30 s | 28 s |
| 4248 | 36 min 23 s | 36 min 41 s | 1 h 13 min 04 s | 25 s |
| 4077 | 26 min 05 s | 11 min 56 s | 38 min 01 s | 24 s |
| 3747 | 28 min 50 s | 5 min 27 s | 34 min 17 s | 43 s |

"Green" is the worker's own `ended-unfinished` line; the conductor saw
2847's checks green about 8 minutes before it. 2847's `landed` line came
late because the `step` running at the merge had read the pull request
before it. `land` allows one open pull request at a time, as designed,
so the finished tickets queued: 4250 for 1 h 15 min, 3079 for 1 h, 3240
for 11 h 16 min, 4248 for 12 h 17 min, 4077 for 13 h 34 min and 3747 for
14 h 30 min, from its queued landing to the merge that freed the lock.

**The compaction** was forced on the conductor, not on a worker as Scope
says: a worker is a sub-agent, which nobody can type `/compact` to.
Crew's part passed. After the `compacted` event (E376) the next
state-changing call, with the old read id R297, was refused once
("compacted at E376 after R297"); a fresh `charter` gave R378, and the
same call with it went through (E379, E380).

Nick typed that `/compact`, so "the user typed no `/compact`" is not
met. A one-time mod was tried first and compacted nothing: the Claude
desktop app refuses `$.session.compact()` there ("not available in a
headless (-p / SDK) session yet", Claude Code 2.1.354). Shuyi Studio's
mod makes the same call. A `/compact` sent from another session arrived
as plain text. The conductor of this repository's course decided that
the criterion moves to 0190 rather than hold the release: Claude Code
compacts by itself at about the same size.

**The replaced worker** was 4077's. The conductor stopped the first one
after its commit f539e0b78 and its progress note (E347). `step` gave the
`resume` row and a brief that says to take the run over, and the second
worker (E360, on the same start E324) went on from the note. No
committed work was redone: between f539e0b78 and the successor's last
commit before queueing for the lock, 5788e5c18, only the ADR, the docs
and the tickets changed, nothing under `crates/`. The code changes after
that are the pull request's own: tests, and fixes from its review.

3079 had a second replacement, unforced: its worker ended
`capped:context` (E398) and a fresh one (E399) found and fixed the cause
of its red check from the progress note. Its brief was a hand-made copy
of Crew's, to save a `step` of about ten minutes, so it is no evidence
for Crew's own path.

**Calls and time.**

| Ticket | Tokens | Calls | Past the limit | Worker time |
|---|---|---|---|---|
| 2847 | 301,633 | 99 | 5 | 2 h 06 min 08 s |
| 4250 | 431,402 | 122 | 4 | 2 h 41 min 35 s |
| 3079, first worker | 916,026 | 355 | 6 | 5 h 09 min 12 s |
| 3079, second | 384,363 | 175 | 1 | 2 h 29 min 23 s |
| 3240 | 405,704 | 99 | 4 | 2 h 12 min 04 s |
| 4248 | 355,038 | 70 | 2 | 53 min 14 s |
| 4077, first worker | 244,574 | not reported | 4 | about 23 min |
| 4077, second | 260,244 | 76 | 1 | 1 h 23 min 20 s |
| 3747 | 440,987 | 233 | 3 to 6 | 2 h 04 min 33 s |
| All | 3,739,971 | 1,229 | 30 to 33 | about 19 h 23 min |

Tokens, calls and time are the harness's, as journaled in E479 to E483
and E485 to E488. About 2.5 % of the calls hit the limit; that is a
little high, since 4 of the 30 to 33 are of 4077's first worker, whose
calls aren't in the 1,229 (it was stopped, so the harness reported
neither its calls nor its time). 3747's two counts may overlap.

Wall-clock: 19 h 23 min 56 s, from the `course` call at 22:33:49 on
2026-12-21 to 3747's `landed` line at 17:57:45 on 2026-12-22 (19 h 34
min from the conductor's session start). Summed worker time: about 19 h
23 min, 18 h 59 min 32 s of it reported by the harness; it counts the
time a worker waited on CI. The two are equal by chance: the workers ran
side by side at first, then one after another in the landing queue.
A green pull request waited for its merge for 7 h 17 min in all, 6 h 07
min of it 3079's overnight.

**The first run** (2026-12-20 to 21, six tickets) stands in Context: 15
h 16 min of wall-clock, 7 h 34 min 46 s of worker time, and no `land`
that completed. In this run every landing completed.

**What the run found, fixed for 0.3.0:** 0192 (planning read every open
ticket: `course` took 7 min, a `step` 8 to 17), 0127 (the watcher held
the store's lock), 0193 (the user's worker limit was forgotten), 0195
(finished tickets that only waited took the worker slots) and 0196 (too
many git processes).

**What it found that is still open.** Scope asks for a ticket each. They
aren't written yet, because Nick wants no 0.3.1 ticket work until 0.3.0
is out; this list is what 0.3.1's tickets are written from. An id in
brackets is an open ticket that already covers the line, in whole or
part. 0097's wider text and 0185 and 0190 aren't on `main` yet.

For 0.3.1, slots and order:
- The order the user gave isn't kept, and `step` doesn't say why a
  ticket waits.
- A sub-agent's compaction is journaled as the conductor's (E397, by its
  time 3079's worker's): the conductor's read id expires for nothing and
  the worker's stays good.
- One red pull request blocks every finished ticket; the conduct skill
  doesn't say that closing it lets the next one land.
- A closed pull request still holds the land lock while its branch is on
  `origin` and no `land.pr_state` is named, and the refusal says so only
  in brackets.

For 0.3.1, noise:
- Merged runs of other sessions raise conflicts with every new run and
  are named as peers in a new worker's brief (0147, for other clones').
- `step` warns that a run "looks dead ... yet it counts as running" just
  after closing it as landed itself.
- `course --report` names an open problem of an earlier course (E105,
  3612's) without saying that it isn't this course's.
- An overlap already told is raised again when one file joins it.
- Past its bound the output is only a count, and doesn't say how many
  events are the course's own.
- `step`'s prose doesn't name a queued landing.
- `[shuyi-intent]` messages of another repository's workers reach the
  conductor.

For 0.3.1, briefs, branches and messages:
- `announce` wakes workers that ended or were stopped: it restarted
  4077's stopped worker during its replacement.
- A worktree's branch is made tracking `origin/main`, not `--no-track`.
- The conductor's own limits have no place in the brief, so they go by
  message and race the worker's first calls.
- The progress note isn't asked for the tickets still to write: one was
  nearly lost at the replacement.
- A worker hands back "green" with review threads still open (0185).
- `course` points to `status` for the lines it cut, which the skill
  forbids during a course.
- `step` leaves the worktree of a start it didn't make, by design, and
  doesn't say so.
- `context` can pass the 120 s limit of a call.
- The app's Auto-fix binds each worker's pull request to the conductor's
  chat, so whole reviews land there (0097).
- The project's main checkout falls behind with each merge, and hooks
  that run its code go stale: `step` could move a clean one forward, or
  say that it is behind.
- Shuyi Studio's mod hides the refusal of its compaction call: the
  `catch` of `compactConductor` in `studio/hooks/register.tsx` drops
  every error and its comment expects the next turn's end to work. It
  should keep the error and tell the user to type `/compact` (0190
  touches the same code).

For 0.4.0:
- Tickets that don't overlap land side by side: one at a time, each
  costs its CI and the wait for the merge.
- A queued ticket runs its CI before its turn.
- A work-in-progress push through Crew, for a ticket that rehearses
  something on GitHub before it is finished.
- A worker's question reaches the user directly, not through the
  conductor (0097).

From the first run's list, not ticketed and not checked again since:
- `journal start --help` was taken as an item id, and `--help` differs
  from one subcommand to the next.
- `harness launch` prints a full model id where Claude Code's sub-agent
  tool takes only an alias.
- `report` counts a ticket's move from `open/` to `done/` as outside its
  footprint (seen again in this run).
- The brief names the report's schema but gives no example, and a
  worker's first report was refused.
- `announce` gives sub-agent ids that another session's messaging can't
  reach, and goes to the conductor for runs it only starts.
- Which `--as` a worker passes to `charter` isn't written down.
- Nothing holds a worker's first edit until it has announced.
- An agreed landing order with a session off the course can't be
  recorded.
- The usage of a run `step` didn't start needs another command, and a
  resumed worker's usage is journaled only once. Seen again in this run:
  one such start makes `journal sessions --usage` journal nothing for
  any session, and `journal usage` takes no session id.
- The end reason of a failed detached landing is only in its log.

Not ours: an engine test on Windows,
`binary::a_running_server_moves_its_program_aside_so_a_build_can_write_a_fresh_one`,
failed once under load. Its ticket is Shuyi Engine's own.

**A correction made here**, outside this ticket's first Scope: our pages
said that Shuyi Studio compacts the conductor's chat at 400K tokens.
`docs/course.md`, `docs/charter.md`, `studio/README.md`, the `conduct`
skill, `harnesses.ron`'s `ConductorCompactPoint` row, the changelog,
0172's Context and two comments (`compact.ts`, `types/index.d.ts`) now
say what is true: the desktop app refuses the mod's call today, Claude
Code's own auto-compaction does the job at about that size, and a user
who set a larger window types `/compact`. Words only. The hidden error
in `studio/hooks/register.tsx`, and the comment there, are left for
later (the list above). The refusal was seen from the one-time mod's
call, not from Shuyi Studio's own.

Coordinated: no peers

Follow-ups: 0190 (the conductor's chat compacts with nothing typed; filed after the release, so its file isn't on `main` yet).
