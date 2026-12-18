---
id: "0078"
title: "A ticket another session has taken is held, not offered: `tickets ready` leaves out one with a branch on origin or an open pull request, `tickets graph` says why, and the conductor checks before it starts a worker"
type: bug
milestone: "0.3.0"
model: opus-5.5 / gpt-6.1-sol
effort: medium
status: done
blocked_by: []
nick_input: none
completed: 2026-12-18
---

# 0078 — A taken ticket is held, not offered

## Context

On 2026-12-17, `shuyi-crew plan` in one clone of this repository put
0025 in its `run` wave while another session had it in review as #79
(branch `t0025-either-order-clauses-name-each-other` on origin). A
course on 0.3.0 would have started a second worker on it.

The cause is in this repository's own commands, not in Crew:

- `cargo xtask tickets ready` (`xtask/src/tickets.rs`, `fn ready`)
  reads only the ticket files: `status: todo`, not parked, blockers
  done. The `in-progress` status that marks a ticket taken is committed
  on the ticket's own branch, so `main` still says `todo`.
- `plan` removes only the runs this clone knows: its journal's open
  starts, its claims, and its refused claims
  (`crates/shuyi-crew/src/plan.rs`). 0020's discovery of other clones'
  runs (`others.rs`) feeds only `watch --fetch`, and this repository's
  `work-ticket` never pushes a claim ref anyway: its claim is the branch
  push of `cargo xtask ticket claim` (0027).
- `work-ticket` step 1 skips a taken ticket (0030), but the conductor
  makes the item's worktree and branch and runs `journal start` before
  the worker exists (the `conduct` skill, step 3). The worker's
  `ticket start` then finds its own branch checked out and resumes
  (`xtask/src/ticket.rs`), before any taken check. So no check stands
  between `plan`'s offer and a second worker.

Keeping `AGENTS.md` rule 4, the fix is the project's: the `t<NNNN>-`
branch name and the `[NNNN]` pull request title are this repository's
conventions, which Crew must not learn. graph v1 already has a `reason`
for an item that isn't ready (`docs/shuyi-crew-ron.md`, *The graph
JSON*), so Crew's schema doesn't change.

The engine's `items` (`cargo xtask-process tickets ready`) has the same
gap; that fix is the engine's ticket to write (Out).

## Nick input

None.

## Scope

**Touches:** `xtask/src/tickets.rs`, `xtask/src/ticket.rs`, `xtask/tests/*.rs`, `.claude/skills/conduct/SKILL.md`, `docs/shuyi-crew-ron.md`

**In:**
- **Taken**, one rule shared by `ready`, `graph` and `ticket start`: a
  ticket is taken when origin has a `t<NNNN>-*` branch or an open pull
  request titled `[NNNN] …`, **unless** that branch is checked out in a
  worktree of this clone (`git worktree list`), which is this clone's
  own run, a conductor's worker or one that crashed and will be resumed.
- `tickets ready` leaves a taken ticket out. `tickets graph` lists it
  with `reason` `taken: origin/<branch>` or `in review: #<n>`.
- Origin's branches are read as last fetched; the open pull requests
  with `gh pr list`. When `gh` can't answer, `ready` and `graph` still
  answer from the branches and print one warning on standard error, as
  `ticket start` does: they fail open, never stall a plan.
- The `conduct` skill, step 3: before making an item's worktree, run
  the taken check (`cargo xtask ticket taken <id>` or the shared rule's
  command) and hold the item with the answer's reason instead of
  starting it.

**Out (do not do):**
- Teaching Crew the branch or title convention (rule 4).
- The engine's `tickets ready`: an engine ticket.
- A pull request closed unmerged whose branch stays on origin: it reads
  as taken until its branch is deleted, which is the safe side.

## Implementation steps

1. Move `ticket start`'s taken check into one function both commands
   call, with the worktree exemption.
2. `ready` and `graph` call it; the skill's step 3 names it.
3. The guard tests.

## Acceptance criteria

- [x] With a fixture origin holding `t0002-x` and no local worktree on
      it, `tickets ready` leaves 0002 out and `tickets graph` gives it
      `reason: "taken: origin/t0002-x"`.
- [x] With a fake `gh` listing an open `[0003] …` pull request, 0003 is
      left out with `reason: "in review: #<n>"`.
- [x] With `t0002-x` checked out in a worktree of the same clone, 0002
      is still ready.
- [x] With `gh` failing, `ready` answers from the branches and warns
      once.
- [x] The `conduct` skill's step 3 runs the check before it makes a
      worktree.
- [x] `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo nextest run --workspace`, `cargo test --workspace --doc` and `cargo deny check` pass.

## Tests required

- One test per acceptance line above, in a scratch repository with a
  bare origin and a fake `gh` on `PATH`.

## Completion notes

One rule, `ticket::holds` (all tickets) and `ticket::taken` (one), in
`xtask/src/ticket.rs`: origin's `t<NNNN>-*` branches as last fetched and
the open PRs titled `[NNNN] …` (one `gh pr list` for all of them), less
any whose branch is checked out in a worktree of this clone; a branch
holds before a PR. `ticket start` now calls it in place of its own
checks, and keeps its `taken by <what>` line. `tickets ready` leaves a
held ticket out; `tickets graph` gives it `reason` `taken:
origin/<branch>` or `in review: #<n>`, ahead of a status reason, never
on a parked one. Both fail open: without `gh` one warning, and a
repository git can't read leaves nothing held, with a warning.

The check for one ticket is a new command, `cargo xtask ticket taken
<NNNN>`: the reason and exit 3, or `free`. The `conduct` skill's step 3
fetches and runs it before it makes an item's worktree, and holds an
item it names. `docs/shuyi-crew-ron.md` says both.

The tests give the fake `gh` through `XTASK_GH`, the program the
commands already run in `gh`'s place, rather than on `PATH`: on Windows
a script on `PATH` isn't found as `gh`.

Coordinated: told 0046 (`local_c9bc03ef-bb15-471b-afc7-808111572af2`) and 0079 (`local_6c205062-1afc-4fc7-9316-f936f8e6af3c`) before the first edit

Follow-ups: none here; the engine's `tickets ready` has the same gap,
which is the engine's ticket to write (Out).

Guard: `xtask/tests/taken.rs` fails if `tickets ready` offers, or
`tickets graph` gives no reason for, a ticket with a branch on origin or
an open PR, if a branch in this clone's own worktree holds its ticket,
if `gh` failing stalls `ready` or warns more than once, or if the
`conduct` skill's step 3 makes a worktree before `ticket taken`.
