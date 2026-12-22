---
id: "0143"
title: "A recorded conductor run on Shuyi Engine: a cap of 3 over at least six tickets, a forced compaction and a replaced worker"
type: feature
milestone: "0.3.0"
model: opus-5.6 / gpt-6.1-sol
effort: high
status: todo
blocked_by: ["0180", "0181", "?land-takes-a-worktree-holding-the-workers-report", "0175", "0182", "0183"]
nick_input: none
completed:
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
(0180, 0181, ?land-takes-a-worktree-holding-the-workers-report, 0175, 0182, 0183). This ticket is run again once
they land, with every landing through `shuyi-crew land`.

## Nick input

None.

## Scope

**Touches:** `tickets/open/0143-the-recorded-run-on-the-engine.md`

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

- [ ] After a forced `/compact` in the recorded run, the next
      state-changing call is refused once, then succeeds after the
      charter is read.
- [ ] The recorded run lands at least six tickets with no renumber
      commit.
- [ ] In the recorded run, a worker replaced mid-ticket finishes from
      its progress note, and the successor redoes no work already
      committed (the journal and the branch show it); no worker is
      stopped below its budget unless it reported a compaction.
- [ ] Each `land` step and `done` line in the recorded run has its
      duration in the journal, and the notes give the share of calls
      that hit the harness's tool-call limit.
- [ ] The recorded run's notes give its wall-clock time and the same
      tickets' summed worker time, and the user typed no `/compact` or
      `/clear` in it.
- [ ] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- None beyond the run itself: its journal and its notes are the record.

## Completion notes
