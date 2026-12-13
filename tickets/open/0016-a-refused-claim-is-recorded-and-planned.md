---
id: "0016"
title: "A refused claim is recorded: a `refused` event under the same lock, and `plan` reads it as a discovered edge from the refused run's item to the holder's"
type: feature
milestone: First release
model: opus-5.5 / gpt-6.1-sol
effort: medium
status: todo
blocked_by: []
nick_input: none
completed:
---

# 0016 — A refused claim is recorded and planned

## Context

Found by the coordination lens of the second unhobbling pass
(2026-12-13), after "Unhobbling agent harnesses" (claude.dev blog,
2026-12-08). The user doubts that a model finds implicit
cross-dependencies between parallel tickets unaided; a claim that grows
into another run's exclusive resource mid-run is the clearest such
case, and today it leaves no trace.

`claim()` builds its refusals and returns `Err("refused: ...")` before
any append, and the journal's `Kind` has no refused or blocked
variant. So the conductor can't pause or re-order on it, the planner
gets no `Discovered` edge (the refused run should land after the
holder; `shuyi-crew-plan` has the edge type, with no writer), and the
conflict learner never counts the missed pair. 3708's journal-event
table names a `blocked_on` with no defined writer.

## Nick input

None.

## Scope

**In:**
- A refused `claim` writes one `refused { resources, holder_branch,
  holder_item }` event under the same lock, claiming nothing. A second
  refusal on the same pair and resource writes no new event while the
  first is open; the event closes when the holder releases or lands.
- `plan` reads an open `refused` as a `Discovered` edge from the refused
  run's item to the holder's item, with code `discovered`.
- The refusal message names the edge written.
- `docs/live-state.md` and the journal schema (a minor version) gain
  the event. **Either order with 3708:** if 3708 is done, its
  journal-event table's `blocked_on` is this event; if not, 3708 uses
  it. **Either order with 3730:** if 3730 is done, its addressing sends
  the event to the holder's run; if not, 3730 adds it.

**Out (do not do):**
- The refusal's wording otherwise: 0015.

## Implementation steps

A suggested plan.

1. The event in `store.rs` and the schema.
2. The append in `claim()`, under the lock it holds.
3. The edge in `plan`'s inputs.

## Acceptance criteria

- [ ] Two worktrees, B refused on A's exclusive resource: the journal has
      one `refused`; `plan --json` shows the edge from B's item to A's
      with code `discovered`; a second refusal on the same pair writes
      no new event.
- [ ] After A releases, the edge is gone from `plan`.
- [ ] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- Unit: the edge from a fixture journal; the dedup of a second refusal.
- Integration: two worktrees and a bare remote.

## Completion notes
