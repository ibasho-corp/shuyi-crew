---
id: "0080"
title: "The pane's snapshot names this worktree's run, so Shuyi Studio turns a refused worker amber on the map"
type: feature
milestone: "0.3.0"
model: opus-5.5 / gpt-6.1-sol
effort: medium
status: in-progress
blocked_by: []
nick_input: none
completed:
---

# 0080 — The pane's snapshot names this worktree's run

## Context

From 0046. When the edit's hook refuses an edit (another live run holds
what it writes), Shuyi Studio's mod draws the tool's row with the CLI's
user text, in amber. The design also turns that worker amber on the
studio map ([`docs/studio-plugins.md`](../../docs/studio-plugins.md),
*The pane*). The mod can't: `status --pane --json` (0045) lists every
run by its `item`, a key, and says nothing of which one is the run of
the worktree the session stands in. The mod holds no logic (ADR-0187
§6), so it must not work that out itself from the branch's name or the
journal.

`claim --check` claims nothing and writes no journal event, so the
snapshot's state for that run stays what it was (`working`) after a
refused edit: the CLI's `waiting` state covers a refused *claim* still
open (0016), not a refused check.

## Nick input

None.

## Scope

**Touches:** `crates/shuyi-crew-plan/src/pane.rs`, `crates/shuyi-crew/src/status.rs`, `crates/shuyi-crew/schemas/status-pane.v1.json`, `docs/status.md`, `studio/hooks/register.tsx`, `studio/hooks/map.ts`, `studio/types/index.d.ts`, `studio/tests/`

**In:**
- `status --pane --json` gains `me`: the `item` of the open run whose
  branch is the worktree's the command runs in, else `null`. It is a
  key, never drawn, and stays out of the digest only if two worktrees of
  one store must keep one digest (decide and say so in `docs/status.md`).
- The mod keeps the time of the last refused edit; while it is recent
  (the next snapshot that changes, or a short time the mod names), the
  map draws the `me` run's worker in the waiting pose, amber.
- The snapshot's schema and its tests; the mod's tests on a fixture with
  `me`.

**Out (do not do):**
- Recording a refused check in the journal (a check claims nothing,
  0044).
- Any change to the refusal's texts (0015, 0044).

## Implementation steps

1. `me` in the snapshot, its schema and `docs/status.md`.
2. The mod's amber worker, and its tests.

## Acceptance criteria

- [ ] `status --pane --json` run in a run's worktree names that run as
      `me`, and in a worktree with no open run `me` is `null`.
- [ ] After a refused edit, the studio map draws that session's worker
      amber, in the waiting pose, and the row keeps the CLI's user text.
- [ ] The checks in `AGENTS.md` rule 9 pass, and `claude plugin test
      studio`.

## Tests required

- The snapshot's `me` in a run's worktree and outside one.
- A plugin test: a refused edit, then the map's `me` worker is amber.

## Completion notes

*(Filled in by the session that completes the ticket.)*
