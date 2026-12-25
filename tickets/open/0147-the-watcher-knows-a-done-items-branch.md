---
id: "0147"
title: "The watcher takes a branch whose item is done on main for no live run, through a project command"
type: feature
milestone: "0.4.0"
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: in-progress
blocked_by: []
nick_input: none
completed:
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

- [ ] A claim ref's branch whose item the command names done is no live
      run under `--fetch` (a test).
- [ ] Without the command, nothing changes (a test).
- [ ] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- As in the criteria, with temp repositories.

## Completion notes
