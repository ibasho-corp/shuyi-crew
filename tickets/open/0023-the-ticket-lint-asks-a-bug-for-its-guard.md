---
id: "0023"
title: "The ticket lint asks a done bug for its `Guard:` line, as `AGENTS.md` rule 14 says it does"
type: bug
milestone: "0.3.0"
model: opus-5.5 / gpt-6.1-sol
effort: low
status: in-progress
blocked_by: []
nick_input: none
completed:
---

# 0023 — The ticket lint asks a done bug for its `Guard:` line

## Context

Found by the keep-list review of the second unhobbling pass
(2026-12-13), after "Unhobbling agent harnesses" (claude.dev blog,
2026-12-08). `AGENTS.md` rule 14 says a fixed bug's completion notes
name its guard "on a `Guard:` line, which the ticket lint asks for",
and the template and `work-ticket` step 5 ask for it too. But
`xtask/src/ticket_lint.rs` checks the completion notes only for
`Follow-ups:` (its module doc and `check_ticket`), and `Guard` appears
nowhere in `xtask/src`. Rule 14's own guard is missing, and 0030's
first draft repeated the claim that it exists. The effort is `low`: one
check beside an existing one.

## Nick input

None.

## Scope

**Touches:** `xtask/src/ticket_lint.rs`, `xtask/tests/ticket_lint.rs`

**In:**
- The lint fails a ticket in `tickets/done/` with `type: bug` whose
  completion notes have no `Guard:` line (`Guard: none, <why>` passes),
  naming the file, as it does for `Follow-ups:`.
- The module doc lists the check.
- A done bug that lacks the line today gets it, written from its PR and
  completion notes, in this PR.

**Out (do not do):**
- Checking what a `Guard:` line says.

## Implementation steps

A suggested plan.

1. The check beside `has_follow_ups`.
2. Any done bug that fails it.

## Acceptance criteria

- [ ] A fixture done bug without `Guard:` fails the lint, naming it; with
      `Guard: none, <why>` it passes; a done feature without it passes.
- [ ] `cargo xtask ticket-lint` passes on this repository.
- [ ] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- Unit: the lint on the three fixtures above.

## Completion notes
