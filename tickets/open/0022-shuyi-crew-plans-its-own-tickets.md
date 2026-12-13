---
id: "0022"
title: "Shuyi Crew plans its own tickets: a `shuyi-crew.ron` for this repository, a `Touches:` line in each ticket as its footprint, and the journal's and planner's schemas as exclusive resources"
type: infra
milestone: First release
model: opus-5.5 / gpt-6.1-sol
effort: medium
status: todo
blocked_by: ["0011"]
nick_input: none
completed:
---

# 0022 — Shuyi Crew plans its own tickets

## Context

Found by the coordination lens and the prompt-audit doc of the second
unhobbling pass (2026-12-13), after "Unhobbling agent harnesses"
(claude.dev blog, 2026-12-08). The user doubts that a model, running
waves of tickets with no harness, finds the implicit concurrency
between them: overlaps that aren't blockers. This repository is the
cheapest place to test that Crew does, and it has the problem itself.

- This repository has no `shuyi-crew.ron`, so `shuyi-crew plan` can't
  plan its own tickets. 0011's Out named it "a ticket of its own if
  dogfooding wants it", and 0011 makes `work-ticket` take `plan`'s wave
  once it exists.
- The collisions are concrete: 3704 and 3730 are each blocked only by
  3703 (done) and `engine#3758`, and both add journal `Kind` variants to
  `crates/shuyi-crew/src/store.rs` and change
  `crates/shuyi-crew/schemas/journal-event.v1.json`; neither names the
  other. 3708 and 3732 both add a planner `Code` (`problem`, `failed`)
  to `crates/shuyi-crew-plan/src/model.rs` and `docs/schemas/plan.v1.json`.
- Neither the template nor `write-ticket` records the files a ticket
  expects to touch, so an overlap that isn't a dependency (two tickets
  editing `work-ticket`'s `SKILL.md`, as 0011 and this one do) can only
  be written as `blocked_by`, which serializes the tickets, or not at
  all, which leaves the collision for the PR. `write-ticket` says
  `blocked_by` is "only what truly must land first".

## Nick input

None.

## Scope

**In:**
- **A `**Touches:**` line** in `tickets/TEMPLATE.md`'s Scope: the files
  or modules the ticket expects to change (globs allowed). `write-ticket`
  asks for it, with its reason: it is how parallel sessions see an
  overlap that isn't a blocker. It is an estimate; the worker report
  (3708) compares the actual footprint with it.
- **This repository's commands**, in `xtask` (Shuyi Crew reads only
  their output, `AGENTS.md` rule 4):
  - `cargo xtask tickets ready`: the ready ids, one a line, by the
    ticket lint's own readiness rule (`tickets/README.md`, *Blockers*),
    with a none line `items_none` names;
  - `cargo xtask tickets footprint <id>`: the ticket's `Touches:` paths,
    each mapped through `resources`;
  - `cargo xtask tickets resources`: the journal's `Kind` with its
    schema, and the planner's `Code` with `plan.v1.json`, as
    `Exclusive` resources; other paths `Ordinary`;
  - `conflicts`: left out at first (footprints alone, 0018's note
    says so) unless one falls out of the above at no cost.
- **`shuyi-crew.ron`** at the root, naming those commands and this
  repository's checks (`AGENTS.md` rule 9).
- **The `Touches:` lines of the open tickets** that will run soonest:
  at least 3704, 3705, 3706, 3708, 3730, 3731, 3732 and this
  repository's 00xx tickets. A ticket with no line gets an empty
  footprint and a note from `plan`.
- **`work-ticket` step 1**, where this repository's `shuyi-crew` isn't
  built in the session's clone: skip a ready ticket whose `Touches:`
  overlap a ticket on an in-flight `origin/t*` branch, and say why.

**Out (do not do):**
- Running the conductor on this repository: 3708's recorded run is the
  engine's.
- Rewriting other tickets beyond their `Touches:` line.

## Implementation steps

A suggested plan.

1. The template line and `write-ticket`.
2. The three `xtask` commands, with tests.
3. `shuyi-crew.ron` and the open tickets' `Touches:` lines.
4. `work-ticket` step 1's fallback.

## Acceptance criteria

- [ ] `shuyi-crew plan` in this repository prints a wave, and with 3704
      and 3730 both ready it holds them apart (or plans them with a
      speculative reason) on the journal schema resource; so for 3708
      and 3732 on the planner's `Code`.
- [ ] `tickets/TEMPLATE.md` has the `Touches:` line and `write-ticket`
      asks for it with its reason.
- [ ] A ticket with no `Touches:` line gets an empty footprint and a note.
- [ ] `work-ticket` step 1 states the overlap fallback and when it
      applies.
- [ ] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- Unit: `tickets ready`, `footprint` and `resources` on a fixture
  tickets folder.
- Integration: `shuyi-crew plan` on a fixture repository with two
  tickets touching the journal schema.

## Completion notes
