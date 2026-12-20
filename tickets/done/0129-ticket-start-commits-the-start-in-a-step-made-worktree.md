---
id: "0129"
title: "cargo xtask ticket start writes the start commit in a worktree a conductor's step made, rather than saying resumed with none, and work-ticket says a conductor's worker still makes the ticket claim"
type: bug
milestone: "0.3.0"
model: opus-5.5 / gpt-6.1-sol
effort: low
status: done
blocked_by: []
nick_input: none
completed: 2026-12-20
---

# 0129 — Ticket start commits the start in a step-made worktree

## Context

In the course "Finish 0.3.0" (2026-12-19), `shuyi-crew step` made each
worker's worktree and branch `t<id>-<slug>` from `main`. In it, `cargo
xtask ticket start <id> --named` printed `resumed <branch>` for 0042
and 0048 and made no start commit: `xtask/src/ticket.rs`'s `start`
returns `Resumed` whenever this worktree's own branch starts with
`t<id>-`, without looking at whether the ticket was started on it. Both
workers then wrote the `[NNNN] Start (claim …)` commit by hand, with a
claim token from `openssl rand -hex 8`. 0119's and 0121's workers
skipped the start and the ticket claim (`cargo xtask ticket claim`, the
origin push) altogether, and edited with no claim; 0119's flipped
`status` by a python edit. The brief ("Its start is written; never
start another") is about the journal's start and says nothing of this
repository's ticket steps, which it can't name (`AGENTS.md` rule 4).
Evidence: the eval's §1.

## Nick input

None.

## Scope

**Touches:** `xtask/src/ticket.rs`, `xtask/src/main.rs`, `xtask/tests/ticket.rs`, `.claude/skills/work-ticket/SKILL.md`

**In:**
- `ticket start` on this worktree's own `t<id>-…` branch whose ticket
  is still `status: todo` writes the start commit (`status:
  in-progress` with its claim token) and prints `started <branch>`;
  `resumed` only where the ticket is already in progress.
- `work-ticket` says that in a worktree a conductor's `step` made, the
  worker still runs `ticket start` (which now writes the start) and the
  claiming push `ticket claim` at the step that says so; a start commit
  is never written by hand.
- The help line in `xtask/src/main.rs`.

**Out (do not do):**
- The journal's start, which `step` writes: unchanged.

## Implementation steps

1. The `todo` check on this worktree's own branch, with a test.
2. The skill and the help.

## Acceptance criteria

- [x] In a temp repository, on a branch `t0001-x` made from `main` with
      the ticket `todo`, `ticket start 0001 --named` commits
      `status: in-progress` and prints `started t0001-x` (a test).
- [x] Run again, it prints `resumed t0001-x` and commits nothing (a
      test).
- [x] `work-ticket` says a conductor's worker runs `ticket start` and
      `ticket claim`, and never writes a start commit by hand.
- [x] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- As in the criteria.

## Completion notes

`ticket start`, on this worktree's own `t<NNNN>-…` branch, reads the
ticket at `HEAD`: still `status: todo`, it commits `status: in-progress`
as `[NNNN] Start (claim <token>)`, the ticket's file alone, and prints
`started <branch>`; otherwise `resumed`, as before. It holds named or
not. This ticket's own start commit was written by it.

Not expected: a ticket file with uncommitted changes makes that start an
error (exit 1) rather than carrying them into the start commit; other
files' changes are left alone, since nothing is switched.

Guard: `a_branch_made_for_a_todo_ticket_gets_its_start_commit` and
`a_todo_ticket_with_uncommitted_changes_is_not_started` in
`xtask/tests/ticket.rs`.

Coordinated: told 0042 (`af1664050172d43c4`), 0048 (`a44ed488ff6ffc8f8`), 0120 (`aa4f80406250a2be0`) and 0128 (`a6c788cfb3c24a8c7`) before the first edit

Follow-ups: none
