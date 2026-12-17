---
id: "0022"
title: "Shuyi Crew plans its own tickets: a `shuyi-crew.ron` for this repository, a `Touches:` line in each ticket as its footprint, and the journal's and planner's schemas as exclusive resources"
type: infra
milestone: "0.2.0"
model: opus-5.5 / gpt-6.1-sol
effort: medium
status: done
blocked_by: ["0030"]
nick_input: none
completed: 2026-12-16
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
  plan its own tickets. 0030's Out named it "a ticket of its own if
  dogfooding wants it", and 0030 makes `work-ticket` take `plan`'s wave
  once it exists.
- The collisions are concrete: 0031 and 3730 don't block each other,
  and both add journal `Kind` variants to
  `crates/shuyi-crew/src/store.rs` and change
  `crates/shuyi-crew/schemas/journal-event.v1.json`; neither names the
  other. 3708 and 3732 both add a planner `Code` (`problem`, `failed`)
  to `crates/shuyi-crew-plan/src/model.rs` and `docs/schemas/plan.v1.json`.
- Neither the template nor `write-ticket` records the files a ticket
  expects to touch, so an overlap that isn't a dependency (two tickets
  editing `work-ticket`'s `SKILL.md`, as 0030 and this one do) can only
  be written as `blocked_by`, which serializes the tickets, or not at
  all, which leaves the collision for the PR. `write-ticket` says
  `blocked_by` is "only what truly must land first".

## Nick input

None.

## Scope

**Touches:** `shuyi-crew.ron`, `xtask/src/tickets.rs`, `xtask/src/main.rs`, `xtask/src/lib.rs`, `xtask/src/ticket_lint.rs`, `xtask/Cargo.toml`, `xtask/tests/tickets.rs`, `xtask/tests/tickets_plan.rs`, `xtask/tests/fixtures/crew-tickets/`, `crates/shuyi-crew/src/plan.rs`, `docs/shuyi-crew-ron.md`, `tickets/TEMPLATE.md`, `.claude/skills/write-ticket/SKILL.md`, `.claude/skills/work-ticket/SKILL.md`, `tickets/open/`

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
  at least 0031, 3705, 3706, 3708, 3730, 3731, 3732 and this
  repository's 00xx tickets. A ticket with no line gets an empty
  footprint and a note from `plan`.
- **`work-ticket` step 1**: skip a ready ticket whose `Touches:`
  overlap a ticket on an in-flight `origin/t*` branch, and say why.
  This holds on `plan`'s wave too, not only where this repository's
  `shuyi-crew` isn't built in the session's clone: `plan` sees only
  this clone's journal and claims, so another clone's pushed ticket is
  in flight for it only through this check (0030 skips that ticket's
  own id, not its overlaps). The check is as fresh as step 1's fetch,
  and `work-ticket` says so: two clones that fetch before either's
  claiming push lands can start two overlapping tickets (different
  branches, so both claims succeed). That window stays open (Out).

**Out (do not do):**
- Running the conductor on this repository: 3708's recorded run is the
  engine's.
- Rewriting other tickets beyond their `Touches:` line.
- Closing the window between step 1's fetch and another clone's
  claiming push for overlapping tickets (a re-check after the claim and
  a back-off rule): a documented limit. `Touches:` is an estimate, so
  the check is advisory; a race costs what a missed overlap costs
  today, a conflict found at the PR or by `land`'s rebase. Two sessions
  on the same ticket are 0030's claiming push, which this leaves as is.

## Implementation steps

A suggested plan.

1. The template line and `write-ticket`.
2. The three `xtask` commands, with tests.
3. `shuyi-crew.ron` and the open tickets' `Touches:` lines.
4. `work-ticket` step 1's overlap check.

## Acceptance criteria

- [x] `shuyi-crew plan` in this repository prints a wave, and with 0031
      and 3730 both ready it holds them apart (or plans them with a
      speculative reason) on the journal schema resource; so for 3708
      and 3732 on the planner's `Code`.
- [x] `tickets/TEMPLATE.md` has the `Touches:` line and `write-ticket`
      asks for it with its reason.
- [x] A ticket with no `Touches:` line gets an empty footprint and a note.
- [x] `work-ticket` step 1 states the overlap check and applies it to
      `plan`'s wave as well as to the hand selection: a ticket whose
      `Touches:` overlap one on another clone's `origin/t*` branch is
      skipped even when `plan` put it in the wave. It says the check is
      as fresh as its fetch, and that two clones can still start
      overlapping tickets in the window before either's claim lands.
- [x] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- Unit: `tickets ready`, `footprint` and `resources` on a fixture
  tickets folder.
- Integration: `shuyi-crew plan` on a fixture repository with two
  tickets touching the journal schema.

## Completion notes

- `cargo xtask tickets ready`, `footprint <id>`, `resources` and
  `conflicts` (an answer with no pair) in `xtask/src/tickets.rs`;
  `shuyi-crew.ron` at the root names them, rule 9's checks, and landing
  by pull request. The exclusive resources are `journal-schema`
  (`store.rs` and `journal-event.v1.json`) and `plan-schema`
  (`model.rs` and `plan.v1.json`).
- In this repository, with only 3730 and 3732 as the ready items,
  `plan` runs 3730 and holds 3732 "apart from 3730: both write
  journal-schema"; with 0052 beside them, both wait on it, 3732 on
  `journal-schema` and `plan-schema`. 0031 and 3708 were done before
  this landed, so 3730/3732 and 0052/3732 stand in for the pairs the
  ticket named. `xtask/tests/tickets_plan.rs` runs `shuyi-crew plan` on
  a fixture repository whose commands are this xtask.
- Every open ticket has a `**Touches:**` line, not only those the
  ticket listed (a subagent drafted them from each ticket's Scope; the
  file names of code not written yet are estimates). `write-ticket`
  asks for the line, with its reason.
- `plan` itself says `note: <id>'s footprint names no path and no
  resource` for an empty footprint, any project's, beside the warning
  `tickets footprint` writes for a ticket without the line.
- The overlap check is a command, `cargo xtask tickets overlaps <id>
  <in-flight ids>...`, which `work-ticket` step 1 runs: a shared path
  (files, folders, globs) or a shared exclusive resource.

Follow-ups: none
