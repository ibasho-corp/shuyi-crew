---
id: "0079"
title: "A ticket that waits on a ticket not yet written says so in `blocked_by`, and the ticket lint refuses a new ticket that would be ready only because its pull request finished its blockers"
type: bug
milestone: "0.3.0"
model: opus-5.5 / gpt-6.1-sol
effort: medium
status: in-progress
blocked_by: []
nick_input: none
completed:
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

- [ ] A ticket with `blocked_by: ["engine#?graph-command"]` passes the
      lint, is not in `tickets ready`, and `tickets graph` gives its
      reason.
- [ ] A pull request that adds a ticket blocked only by a ticket it
      moves to `done/` fails the lint, naming the ticket and both ways
      out; with a `**Ready on landing:**` line it passes.
- [ ] A pull request that moves a ticket to `done/` with a `Follow-ups:`
      item that names no id fails the lint.
- [ ] 0074's frontmatter carries the placeholder, and `tickets ready`
      leaves it out.
- [ ] `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo nextest run --workspace`, `cargo test --workspace --doc` and `cargo deny check` pass.

## Tests required

- One test per acceptance line, including the shape of #67 itself:
  a pull request that moves 3732 to `done/` and adds 0074 blocked only
  by it.

## Completion notes

*(Filled in by the session that completes the ticket: what was done,
deviations, notes for Nick, and always a `Follow-ups:` line naming the
tickets it leaves or saying `Follow-ups: none`. A `bug` adds a `Guard:`
line: what now fails if the problem comes back, or `Guard: none, <why>`.
A criterion that wasn't done stays unticked, `- [ ] ~~…~~ (not done:
moved to NNNN)` or `(not done: dropped, <why>)`.)*
