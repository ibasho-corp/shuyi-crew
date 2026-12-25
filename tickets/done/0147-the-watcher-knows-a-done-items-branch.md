---
id: "0147"
title: "The watcher takes a branch whose item is done on main for no live run, through a project command"
type: feature
milestone: "0.4.0"
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: done
blocked_by: []
nick_input: none
completed: 2026-12-25
---

# 0147 — The watcher knows a done item's branch

## Context

Ticket 0121 made a branch whose pull request is merged or closed at
the tip `origin` has no other clone's run under `watch --fetch`. Its
second rule, "or whose item's ticket is in `tickets/done/` on `main`",
was left out: Shuyi Crew reads no ticket file (`AGENTS.md` rule 4), and
the project's `graph` command lists open items only, so an id missing
from it may be a ticket that is new on another branch, not a done one.
A claim ref whose branch has no pull request at all (pushed, then the
item landed another way) still counts as a run.

## Nick input

None.

## Scope

**Touches:** `crates/shuyi-crew/src/others.rs`, `crates/shuyi-crew/src/config.rs`, `docs/shuyi-crew-ron.md`, `docs/live-state.md`, `shuyi-crew.ron`, `xtask/src/tickets.rs`

**In:**
- An optional project command that names the done items on `main`
  (positively, not by absence), read by `watch --fetch`: a claim ref
  whose item it names is no live run.
- This repository's `shuyi-crew.ron` names it (`cargo xtask tickets`).

**Out (do not do):**
- Parsing a ticket in Shuyi Crew; deleting any branch or claim ref.

## Implementation steps

1. Add the command to `commands` in `shuyi-crew.ron` (optional), and
   its xtask answer.
2. Pass its ids to `others::discover`, and leave out a claim's branch
   whose item is done.

## Acceptance criteria

- [x] A claim ref's branch whose item the command names done is no live
      run under `--fetch` (a test).
- [x] Without the command, nothing changes (a test).
- [x] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- As in the criteria, with temp repositories.

## Completion notes

Done: `commands.done`, optional, names the items done on the main branch,
one a line. `watch --fetch` asks it once a pass, only when a claim ref on
`origin` names an item, and a claim ref whose item it names finds no run.
Here it is `cargo xtask tickets done`: `tickets/done/` on `origin/main`,
as the pass has just fetched it.

- A done item's branch with an open pull request is still a run: the pull
  request is work whatever the item.
- When the open pull requests can't be read, such a branch is merged with
  no run, but a pair already in conflict with it isn't cleared, as for any
  branch still on `origin` (0020).
- A command that fails is a note, and every claim ref counts as before.
- Beyond `Touches:`: `live.rs` (passes the command on), `xtask/src/main.rs`
  (the subcommand and its usage), and the tests in `tests/watch.rs` and
  `xtask/tests/tickets.rs`.

Coordinated: told 0097, 0158, 0167 and 0224 before the first edit; 3752
had no session handle.
Coordinated: 0158 (it adds `context.amend` and `tickets amend` beside
`commands.done` and `tickets done`; no shared piece, so no order).

Follow-ups: none
