---
id: "0080"
title: "The pane's snapshot names this worktree's run, so Shuyi Studio turns a refused worker amber on the map"
type: feature
milestone: "0.3.0"
model: opus-5.5 / gpt-6.1-sol
effort: medium
status: done
blocked_by: []
nick_input: none
completed: 2026-12-18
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

- [x] `status --pane --json` run in a run's worktree names that run as
      `me`, and in a worktree with no open run `me` is `null`.
- [x] After a refused edit, the studio map draws that session's worker
      amber, in the waiting pose, and the row keeps the CLI's user text.
- [ ] The checks in `AGENTS.md` rule 9 pass, and `claude plugin test
      studio`. (All pass but `the_plugin_ships_the_conduct_skill_…`,
      which fails on `main` too and 0083 fixes; `claude plugin test
      studio` is left to CI's `studio` job, see the notes.)

## Tests required

- The snapshot's `me` in a run's worktree and outside one.
- A plugin test: a refused edit, then the map's `me` worker is amber.

## Completion notes

`status --pane --json` gains `me`: the planner's `PaneInput` takes the
item of the open run on the worktree's branch (`git symbolic-ref`, then
the journal's open starts), and `pane` keeps it only when that run is on
the board. A detached `HEAD`, `main` or a branch with no open run gives
`null`; a git failure is a warning and `null`, as the snapshot still
draws. The schema requires it, and `docs/status.md` says what it is for.

**The digest keeps `me`.** A branch switched in a worktree changes `me`
with no journal event, so a digest without it would let `--since` answer
`unchanged` over a stale `me`. Two worktrees of one store may then give
two digests, and nothing compares them: each session's pane asks with
its own (`docs/status.md`, *No clock*; the schema's description).

The mod keeps a `refusal` atom, set on a refused edit: the map (and the
pane's dots) draw the `me` run, while `working`, as `waiting`
(`afterRefusal` in `map.ts`, pure). It ends at the first snapshot that
changes from a refresh begun after the refusal, or after 12 ticks of
the 5 s timer (about a minute). A needs-you or snag `me` run keeps its
state: they outrank waiting.

**The plugin test, locally.** This machine's Claude Code is 2.1.291,
older than the plugin's `engines.claude-code` (2.1.345, CI's pin), and
its harness refuses the mod's hooks module on `main` too (a nested hook
redeclaring `$` and `next`, a `Button` with a child). So the plugin test
was run here only with a throwaway patch of those (not committed): the
new test passed, and `map.test.ts` passes as it is. CI's `studio` job
runs them at 2.1.345.

Coordinated: told 0083 (`local_1a06dfac-0152-4fbc-9db9-e9136891c228`), 0079 (`local_6c205062-1afc-4fc7-9316-f936f8e6af3c`) and 0081 (`local_d9e97e83-eeb4-4661-91a6-e7c1fa093859`) before the first edit

Follow-ups: none.
