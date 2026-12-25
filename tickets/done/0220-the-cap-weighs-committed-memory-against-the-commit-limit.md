---
id: "0220"
title: "On Windows the cap weighs a worker's committed memory against the room under the commit limit, beside its resident memory against free memory, so it never starts more workers than Windows can give memory to"
type: feature
milestone: "0.4.0"
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: done
blocked_by: []
nick_input: none
completed: 2026-12-25
---

# 0220 — The cap weighs committed memory against the commit limit

## Context

0187 measured a worker of this repository
([`docs/research/0187-worker-memory.md`](../../docs/research/0187-worker-memory.md)):
at its peak a cold build has 4307 MiB resident and 9344 MiB committed.
Windows refuses memory at the commit limit whatever is still free, so a
build can fail on the second figure with memory to spare.

`cap` reads only free physical memory. 0187 set this repository's
`memory_mib` from the resident peak, 5888 with the harness's share and a
quarter, and raised it to 6144 by hand, the first step at which the workers
the cap starts also fitted under the commit limit in every reading of that
day. That holds only while the machine's other programs commit about as much
as they did then: with 6 workers 821 MiB was left. Each figure should be
weighed against its own limit.

0189 learns the need from resident samples and touches the same files;
whichever of the two tickets lands second fits the other's fields.

## Nick input

None.

## Scope

**Touches:** `crates/shuyi-crew/src/cap.rs`, `crates/shuyi-crew/src/config.rs`, `crates/shuyi-crew/src/plan.rs`, `crates/shuyi-crew/src/main.rs`, `crates/shuyi-crew/tests/cap.rs`, `shuyi-crew.ron`, `docs/shuyi-crew-ron.md`, `changelog/0220.md`

**In:**
- An optional `session.commit_mib` in `shuyi-crew.ron`. Where it is set,
  on Windows, the cap has a fourth quotient: the room under the commit
  limit, with what the running workers have committed added back as 0188
  does for memory, divided by it. The lowest quotient still wins, and
  `shuyi-crew cap` prints the line and says when it binds.
- Without the field, or where the system has no commit limit to read, the
  cap is as today.
- This repository sets `memory_mib: 5888`, back from 6144, and
  `commit_mib: 12288`, both worked out in 0187's record.

**Out (do not do):**
- Learning either number (0189), or measuring again.
- Changing `SessionNeed::DEFAULT`.
- Linux's and macOS's own limits.

## Implementation steps

1. The reading: the commit total and limit from `GetPerformanceInfo`, as
   0187's script reads them.
2. The quotient, its line in `cap`, and the field.
3. This repository's two numbers, and the docs.

## Acceptance criteria

- [x] With 0187's figures (37098 MiB free, 56885 MiB under the commit
      limit, no worker running) the cap's memory quotient is 6 and its
      commit quotient 4.
- [x] A `shuyi-crew.ron` without `commit_mib` gives the same cap and the
      same output as before.
- [x] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- The two criteria above, on given figures and not the machine's.

## Completion notes

`session.commit_mib` is read, and where it is set, on Windows, the cap has
a fourth quotient, `commit`, after cores, memory and disk; the lowest wins,
the first on a tie. What the running workers have committed (the private
bytes of the processes 0188 finds) is added back, each up to its need. On
Nick's machine, with four workers at work, `shuyi-crew cap` printed 6 by
memory and 4 by commit.

What a reader wouldn't expect:
- A new dependency, on Windows alone: `winsafe` 0.0.29 (MIT), for its safe
  `GetPerformanceInfo`. The workspace forbids `unsafe`, and `sysinfo` gives
  the commit total only once it passes the machine's memory.
- `Fit` keeps its three shares and has the fourth as `commit`, an option;
  `SessionNeed::new` takes a fourth argument and `Machine::memory_held`
  gives both figures of a worktree (`MemoryHeld`), which 0189 can sample.
- `sessions_bound` in `status` and the pane's snapshot may be `commit`: both
  schemas and the studio's type say so.
- A Shuyi Crew before this ticket refuses a `shuyi-crew.ron` with
  `commit_mib`, as it does any field it doesn't know.

Coordinated: told 0097 (`afc1f6d686cd048fa`), 0151 (`af080cc2bef68be96`) and
0167 (`a5a666188a4c0eeee`) before the first edit; 0167 changes other parts
of the two schemas and 0097 of `studio/types/index.d.ts`, so no order.
Coordinated: 3752 (its start in the journal has no session handle)
unreachable.

Follow-ups: none
