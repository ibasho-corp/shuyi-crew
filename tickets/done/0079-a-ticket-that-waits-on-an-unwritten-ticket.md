---
id: "0079"
title: "A ticket that waits on a ticket not yet written says so in `blocked_by`, and the ticket lint refuses a new ticket that would be ready only because its pull request finished its blockers"
type: bug
milestone: "0.3.0"
model: opus-5.5 / gpt-6.1-sol
effort: medium
status: done
blocked_by: []
nick_input: none
completed: 2026-12-18
---

# 0079 — A ticket that waits on an unwritten ticket

## Context

0074 (a recorded course on an engine milestone) was split from 3732 in
#67, with `blocked_by: ["3732"]`, the ticket that same pull request
moved to `done/`. Its real precondition is a `graph` command in the
engine's `shuyi-crew.ron`, an engine ticket nobody had written, and that
lives only in its prose ("This ticket is ready once…"). So 0074 was
ready the moment #67 merged, and `plan` and a course on 0.3.0 offered a
worker a ticket that can't be worked. The same pull request's
`Follow-ups:` line promised "the engine's ticket for its answer" with no
id, and the lint passed it.

Three things let it through:

- **No way to write the blocker.** `blocked_by` takes `NNNN`,
  `engine#NNNN` or `game#NNNN`, each of which must exist. A ticket that
  waits on one not yet written can only say so in prose, or set
  `status: blocked`, which `tickets/README.md` describes only for
  parked tickets.
- **No check of a split's leftovers.** A ticket a pull request adds,
  whose every blocker that pull request finishes, is ready on merge.
  That is sometimes meant, and was not here; nothing asks.
- **No check of `Follow-ups:`.** An item with no id passes.

A lint on prose ("is ready once") would fit 0074's sentence and miss the
next one; the guard has to be structural (`AGENTS.md` rule 14).

0074 itself is held by hand in the pull request that adds this ticket
(`status: blocked` with a `**Blocked:**` line); this ticket gives it the
real form.

## Nick input

None.

## Scope

**Touches:** `xtask/src/ticket_lint.rs`, `xtask/src/tickets.rs`, `xtask/tests/*.rs`, `tickets/README.md`, `tickets/TEMPLATE.md`, `.claude/skills/write-ticket/SKILL.md`, `tickets/open/0074-*.md`

**In:**
- **An unwritten blocker** in `blocked_by`: `engine#?<slug>`,
  `game#?<slug>` or `?<slug>` (lowercase words and hyphens). The lint
  accepts it; `tickets ready` never counts it done; `tickets graph`
  gives the ticket `reason: "waits on <slug>, not yet a ticket"`. When
  the ticket is written, the placeholder is replaced by its id.
- **A split's leftovers** (in the `--base` pass the reservations check
  already runs): a ticket the pull request adds whose every blocker is
  done on the base or moved to `done/` by the same pull request fails,
  unless its Context has a `**Ready on landing:**` line saying why it
  may start at once. The message names both ways out: a real blocker
  (an id or a placeholder), or that line.
- **Follow-ups that name what they leave:** for a ticket the pull
  request moves to `done/`, each `Follow-ups:` item starts with an id
  (`NNNN`, `engine#NNNN`, `game#NNNN`) or a placeholder, or the line is
  `Follow-ups: none`. Done tickets already on the base are not checked.
- `tickets/README.md` (*Blockers*), the template's comment and
  `write-ticket` say how to write a blocker not yet ticketed.
- 0074: `blocked_by: ["3732", "engine#?graph-command"]`, back to
  `status: todo`, its `**Blocked:**` line gone.

**Out (do not do):**
- A lint on the body's wording.
- Writing the engine's ticket: the engine's.

## Implementation steps

1. The placeholder form in the lint, `ready` and `graph`.
2. The two `--base` checks.
3. The docs, then 0074.

## Acceptance criteria

- [x] A ticket with `blocked_by: ["engine#?graph-command"]` passes the
      lint, is not in `tickets ready`, and `tickets graph` gives its
      reason.
- [x] A pull request that adds a ticket blocked only by a ticket it
      moves to `done/` fails the lint, naming the ticket and both ways
      out; with a `**Ready on landing:**` line it passes.
- [x] A pull request that moves a ticket to `done/` with a `Follow-ups:`
      item that names no id fails the lint.
- [x] 0074's frontmatter carries the placeholder, and `tickets ready`
      leaves it out.
- [x] `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo nextest run --workspace`, `cargo test --workspace --doc` and `cargo deny check` pass.

## Tests required

- One test per acceptance line, including the shape of #67 itself:
  a pull request that moves 3732 to `done/` and adds 0074 blocked only
  by it.

## Completion notes

A blocker not yet a ticket is `engine#?<slug>`, `game#?<slug>` or
`?<slug>` (`ticket_lint::placeholder`): the lint accepts it by its form
and never asks Shuyi Engine about it, `tickets ready` never counts it
done (and doesn't warn, as it is no blocker that can't be checked), and
`tickets graph` keeps it in `waits_for` and gives `reason: "waits on
<slug>, not yet a ticket"` (after `in progress` and `status: blocked`,
never on a parked ticket). `ticket_lint::landing` is the PR's half: in
`ticket-lint`'s `--base` pass, against the base's tree, a ticket the PR
adds (`status: todo`, not parked) whose every blocker is done on the
base or moved to `done/` by the PR fails without a `**Ready on
landing:**` line in its Context, and each ticket the PR finishes needs
`Follow-ups:` items that each start with an id or a placeholder, or
`none`. Replayed on #67's merge, it names 0074, 0075 (which then needed
the `**Ready on landing:**` line) and 3732's "the engine's ticket for its
answer". 0074 now waits on `engine#?graph-command`, `status: todo`, its
`**Blocked:**` line gone.

Choices a reader might not expect:
- A ticket with `blocked_by: []` isn't a leftover: "every blocker done"
  needs at least one, or every new ready ticket would fail.
- The checks also run on a local `ticket-lint` (base: where `HEAD` left
  `main`), as errors, so `ticket done` catches them before the PR; a
  local run that can't read the base only warns.
- A `Follow-ups:` list is read up to its first sentence's end, split at
  `;` when it has one (an item may then hold a comma), else at commas
  and `and`, outside parentheses.
- `docs/shuyi-crew-ron.md`, outside **Touches**, gained the graph
  `reason` sentence (0078's session was told).

Coordinated: told 0046 (`local_c9bc03ef-bb15-471b-afc7-808111572af2`) and 0078 (`local_1a06dfac-0152-4fbc-9db9-e9136891c228`) before the first edit, and again for `docs/shuyi-crew-ron.md`.

Follow-ups: none

Guard: `ticket-lint --base` fails a PR that adds a ticket its finished
tickets alone unblock, or finishes one with an unnamed follow-up
(`ticket_lint_with_base_fails_a_split_leftover`, the `landing` tests in
`xtask/tests/ticket_lint.rs`); `ticket_0074_waits_on_the_engines_unwritten_ticket`
fails if 0074 loses its placeholder.
