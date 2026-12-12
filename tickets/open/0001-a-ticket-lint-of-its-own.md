---
id: "0001"
title: "A ticket lint of Shuyi Crew's own: the frontmatter, and every blocked_by id known, engine# ids checked on GitHub"
type: infra
milestone: First release
model: sonnet-5 / gpt-6.1-terra
effort: medium
status: todo
blocked_by: []
nick_input: none
completed:
---

# 0001 — A ticket lint of Shuyi Crew's own

## Context

The seed (Shuyi Engine's ticket `engine#3757`) gave this repository
tickets and a light process, but nothing checks them: a typo in
`blocked_by` or a missing field shows only when a session trips on it.
Shuyi Engine's lint (`cargo xtask ticket-lint`) stays the engine's
(`AGENTS.md`, rule 4: no engine crate here), so Shuyi Crew gets its own,
small one. The tickets moved from the engine (`engine#3758`) come in
on top of it.

## Nick input

None.

## Scope

**In:**
- A `cargo xtask`-style command of this repository (an `xtask` crate,
  or a `shuyi-crew lint-tickets` subcommand; the agent decides) that
  reads `tickets/open/` and `tickets/done/` and fails on:
  - a file whose frontmatter is missing a field of
    `tickets/README.md`'s, or holds a value outside its list;
  - an `id` that doesn't match its file name's number, or two files
    with one id;
  - a `blocked_by` id that is neither this repository's ticket nor an
    `engine#NNNN` or `game#NNNN`;
  - a `Parked:` title without `status: blocked`;
  - a done ticket without a `Follow-ups:` line in its completion notes.
- `engine#NNNN` ids checked against Shuyi Engine's open and done tickets
  on GitHub (`gh api repos/ibasho-corp/shuyi-engine/contents/tickets/open`
  and `…/done`): an unknown one fails. Offline, or `gh` failing, it is a
  warning that names the ids it couldn't check, never a failure.
- A CI step running it on every PR, and a line in `AGENTS.md`'s rule 9.

**Out (do not do):**
- `game#` ids checked on GitHub (the game is private): accepted by form.
- The planner, or a ready list: `work-ticket` holds the selection until
  the planner exists.

## Implementation steps

1. Write the lint and its tests over fixture folders.
2. Add the CI step and the `AGENTS.md` line.
3. Run it over this repository's tickets; fix what it finds.

## Acceptance criteria

- [ ] Each failure above has a test whose fixture fails it.
- [ ] An `engine#` id that doesn't exist fails, and with `gh` unreachable
      the run warns and passes (both tested, the second by an injected
      failure, not the network).
- [ ] CI runs it on every PR, and it passes on `main`.
- [ ] `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` and `cargo deny check` pass.

## Tests required

- One fixture a failure, and one clean fixture that passes.

## Completion notes

*(Filled in by the session that completes the ticket: what was done,
deviations, notes for Nick, and always a `Follow-ups:` line naming the
tickets it leaves or saying `Follow-ups: none`. A `bug` adds a `Guard:`
line: what now fails if the problem comes back, or `Guard: none, <why>`.
A criterion that wasn't done stays unticked, `- [ ] ~~…~~ (not done:
moved to NNNN)` or `(not done: dropped, <why>)`.)*
