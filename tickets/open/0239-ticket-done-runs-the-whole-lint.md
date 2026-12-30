---
id: "0239"
title: "`cargo xtask ticket done` runs the whole ticket lint, so it never says a branch passes that CI then refuses"
type: bug
milestone: "0.4.1"
model: opus-5.6 / gpt-6.1-sol
effort: low
status: todo
blocked_by: []
nick_input: none
completed:
---

# 0239 — `ticket done` runs the whole lint

## Context

`cargo xtask ticket done` ends on `ticket-lint: passes`, but it calls only
`ticket_lint::lint`, which reads each file. `cargo xtask ticket-lint` also
compares the branch with its base (`ticket_lint::landing`, ticket 0079;
the id reservations; the changelog; the marketplace). Archiving a ticket is
what most often changes that answer: a ticket the same branch adds becomes
ready once its blocker is in `tickets/done/`.

Seen on 0097's pull request (#200, 2026-12-25): `ticket done` said passes,
the branch was pushed on it, and CI's `tickets` check refused 0226, which
had no `**Ready on landing:**` line.

**Either order with 0271:** if 0271 is done, the shared rules are Shuyi
Crew's own `tickets lint`, and the one function calls it and then this
repository's rules; if not, 0271 moves them there and keeps the function.

## Nick input

None.

## Scope

**Touches:** `xtask/src/ticket.rs`, `xtask/src/main.rs`, `xtask/tests/ticket.rs`

**In:**
- `ticket done` runs, after the move, the same checks as `ticket-lint` with
  no arguments, by one shared function, and prints and exits as it does.
- Where the base can't be read (no `origin`), it warns as `ticket-lint`
  does.

**Out (do not do):**
- Changing what any check asks for.

## Implementation steps

1. Move the body of `ticket-lint`'s repository checks in `main.rs` into a
   function both commands call.
2. Call it from `ticket done`.

## Acceptance criteria

- [ ] `ticket done` fails, naming the ticket, when the branch adds a ticket
      whose only blocker is the one just archived and that has no
      `**Ready on landing:**` line.
- [ ] On one tree, `ticket done`'s lint and `ticket-lint` give the same
      errors.
- [ ] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- `xtask/tests/ticket.rs`: the case above, in a scratch repository with an
  `origin`.

## Completion notes

*(Filled in by the session that completes the ticket.)*
