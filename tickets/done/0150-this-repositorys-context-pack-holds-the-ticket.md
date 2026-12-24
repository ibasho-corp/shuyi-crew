---
id: "0150"
title: "This repository's context pack holds the ticket: shuyi-crew.ron names a context.item command, so a worker's pack shows its ticket's text and acceptance instead of a line to read it yourself"
type: feature
change: fix
milestone: "0.3.1"
model: opus-5.6 / gpt-6.1-sol
effort: low
status: done
blocked_by: []
nick_input: none
completed: 2026-12-23
---

# 0150 — This repository's context pack holds the ticket

## Context

Every worker's brief starts with "Your pack first: run `shuyi-crew
context <item>` … and work from what it prints". In this repository the
pack prints, for its first section:

```text
shuyi-crew.ron names no `context.item`: read the item yourself.
Acceptance: none given.
```

and "the paths only" for the decisions, the outlines and the docs,
because this repository's `shuyi-crew.ron` names no `context` commands
([`docs/shuyi-crew-ron.md`](../../docs/shuyi-crew-ron.md),
[`docs/context.md`](../../docs/context.md)). The engine's profile names
one for every section (crew#0041). Seen by each worker of the course
"Finish 0.3.0" (2026-12-19 and 20); the worker of 0120 noted it as a
friction of adding a ticket mid-course, since a worker started on a
given branch has only its pack to find its ticket by.

## Nick input

None.

## Scope

**Touches:** `xtask/src/tickets.rs`, `xtask/src/main.rs`, `xtask/tests/tickets.rs`, `shuyi-crew.ron`, `docs/shuyi-crew-ron.md`

**In:**
- `cargo xtask tickets item <id>`: the open ticket as
  `shuyi-crew/item/v1` JSON
  ([`docs/schemas/item.v1.json`](../../docs/schemas/item.v1.json)): its
  title, its Context, Scope, steps and tests as the text, each
  acceptance box as a line. It reads the worktree it runs in, so a
  ticket only its branch carries (0120) is found.
- `shuyi-crew.ron` names it as `context.item`.
- `docs/shuyi-crew-ron.md`'s part on this repository's own file says so.

**Out (do not do):**
- `context.decisions`, `context.outlines` and `context.docs`: a ticket
  of their own if the packs show the need.
- Any change to `shuyi-crew context` itself.

## Implementation steps

1. The command and its test, then the line in `shuyi-crew.ron`.

## Acceptance criteria

- [x] `cargo xtask tickets item <id>` prints item/v1 for an open ticket,
      its acceptance boxes one each (a test).
- [x] `shuyi-crew context <id>` in this repository shows the ticket's
      text and acceptance, within the pack's budget.
- [x] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- The command on a ticket fixture; an id no open ticket has.

## Completion notes

`cargo xtask tickets item <id>` answers item v1, and `shuyi-crew.ron`
names it as `context.item`. This ticket's own pack went from 8,025 to
10,574 of its 24,576 bytes, now with its text and three acceptance lines.

- **A done ticket answers too**, though Scope says the open one: a run
  resumed to land its item finds the ticket already in `tickets/done/` on
  its branch, and an error there would fail its whole pack. An id no
  ticket has is an error.
- **Prose outside the acceptance boxes** (3710, 0173) stays in the text,
  under its heading, so the pack loses none of it.
- **The longest tickets are over the budget**: the packs of 0134, 3751,
  3752 and 3768 are 27 to 35 KB, printed whole with `shuyi-crew context`'s own
  warning, as it never cuts an item ([`docs/context.md`](../../docs/context.md)).

Coordinated: told 0135, 0145, 0176, 0191 and 0198 before the first edit.
Coordinated: 0135 (its two lines of `xtask/src/main.rs`'s `ticket-lint`
usage, my `tickets item` lines; no shared piece, no landing order).
Coordinated: 0198 (its `deadlines` parts of `docs/shuyi-crew-ron.md`; no
shared piece, no landing order).

Follow-ups: none
