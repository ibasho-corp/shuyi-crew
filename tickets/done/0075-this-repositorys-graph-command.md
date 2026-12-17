---
id: "0075"
title: "This repository's `shuyi-crew.ron` names a `graph` command, so a course runs on Shuyi Crew's own tickets"
type: feature
milestone: "0.3.0"
model: sonnet-5 / gpt-6.1-terra
effort: medium
status: done
blocked_by: ["3732"]
nick_input: none
completed: 2026-12-17
---

# 0075 — This repository's `graph` command

## Context

0022 gave this repository a `shuyi-crew.ron` whose commands are `cargo
xtask tickets ready`, `footprint`, `conflicts` and `resources`, so
`shuyi-crew plan` plans its own tickets. 3732 added the optional
`commands.graph` (`shuyi-crew/graph/v1`, `docs/shuyi-crew-ron.md`, *The
graph JSON*): every open item, ready or not, with what it waits for,
what it needs of the user and whether it is parked. `course` needs it,
and `plan` reads each item's need from it; without it no course can be
set here, and no ticket of this repository is held for Nick.

The xtask already reads every field the answer needs from the tickets'
frontmatter: `blocked_by` (less the done ids), `nick_input`, the
`Parked:` title, `milestone` and `title`.

## Nick input

None.

## Scope

**Touches:** `xtask/src/tickets.rs`, `xtask/tests/tickets.rs`, `shuyi-crew.ron`, `docs/shuyi-crew-ron.md`

**In:**
- `cargo xtask tickets graph`: every open ticket as `graph` v1 JSON:
  `id`, `title`, `milestone`, `waits_for` (its `blocked_by` ids not in
  `tickets/done/`; an `engine#` id as written, read as `ready` reads
  it), `human` from `nick_input` (`decision`, `setup`, `sign-off`; none
  for `none`), `parked` from a `Parked:` title, and `reason` for an
  `in-progress` or `blocked` status.
- `shuyi-crew.ron` names it as `commands.graph`.
- Its answer checked against `docs/schemas/graph.v1.json` in a test,
  on the xtask's ticket fixtures.

**Out (do not do):**
- The engine's own `graph` command: the engine's ticket (0074 waits on
  it).

## Implementation steps

1. The command beside `ready`, reusing its readers.
2. The schema test on the fixtures; the line in `shuyi-crew.ron`.

## Acceptance criteria

- [x] `cargo xtask tickets graph` prints every open ticket as `graph`
      v1, and its answer validates against `docs/schemas/graph.v1.json`.
- [x] A fixture ticket with `nick_input: decision` reads `"human":
      "decision"`, a `Parked:` one `"parked": true`, and one blocked by a
      done ticket waits for nothing.
- [x] `shuyi-crew course <id>` on this repository unfolds a ticket with
      its open blockers.
- [x] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- Unit or integration on the xtask's ticket fixtures, the schema check
  included.

## Completion notes

`cargo xtask tickets graph` (`xtask/src/tickets.rs`) prints every open
ticket as `graph` v1, and `shuyi-crew.ron` names it as `commands.graph`.
It shares `ready`'s blocker check, now one helper, so an `engine#` id is
read the same way by both: it stays in `waits_for` as written until
Shuyi Engine's `main` has it done, and a blocker that can't be checked
(the engine unreadable, a `game#`) waits, with a warning. A
`nick_input` other than `none`, `decision`, `setup` or `sign-off` is read
as none, with a warning. `reason` is `in progress` for `status:
in-progress` and `status: blocked` for a blocked ticket that isn't
parked; a parked one says only `parked`.

The tests check the answer on the fixtures (two new: `0011`, a
`decision`; `0012`, `status: blocked` with one blocker done and one
open) and on this repository's own tickets against
`docs/schemas/graph.v1.json`. `shuyi-crew course 0042`, run in a scratch
clone so no course was set in this clone's shared state, unfolded 0042
with 0044 and 0045 in wave 1 and 0046 in wave 2.

Follow-ups: none.
