---
id: "0172"
title: "Parked: The conductor's chat compacts at 400K tokens in Codex and Grok Build too, never a worker's"
type: feature
change: fix
milestone: Later
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: blocked
blocked_by: []
nick_input: none
completed:
---

# 0172 — The conductor's compaction point in Codex and Grok Build

> **Parked** (Nick, 2026-12-23, 0164): the Claude desktop app comes first,
> and it is Codex and Grok Build work only. It is
> finished and not landed, on the branch
> `t0172-the-conductors-compaction-point-in-codex-and-grok-build`: whoever
> unparks it lands that branch. Nobody starts it until Nick
> unparks it, which sets `status: todo` and a release's milestone and drops
> `Parked:` from the title.

## Context

Ticket 0122 made the conductor's own chat compact at 400K tokens in
Claude Code: Shuyi Studio's mod calls `$.session.compact()` at the end of
the conductor's own turn (`studio/hooks/compact.ts`), because every
window setting Claude Code offers reaches its sub-agents too. (The
Claude desktop app refuses that call today, so there Claude Code's own
auto-compaction does it: 0143's run, 2026-12-22.)
`harnesses.ron`'s `ConductorCompactPoint` row left Codex and Grok Build
`ToVerify`: Codex has `model_auto_compact_token_limit` (its config
reference, 2026-12-20), but whether a launch's `-c` sets it for one
session, and whether a sub-agent inherits it, wasn't checked; Grok Build
wasn't checked at all. Until then those conductors rely on the prose-only
turns and off-thread jobs alone.

## Nick input

None.

## Scope

**Touches:** `crates/shuyi-crew/harnesses.ron`, `studio/hooks/codex.json`, `studio/hooks/grok-build.json`, `crates/shuyi-crew/src/hook.rs`, `crates/shuyi-crew/tests/hook.rs`, `docs/course.md`

**In:**
- Check Codex's and Grok Build's docs on the day for a control of the
  compaction point that can be given to the conductor's session alone
  (a per-session flag or config override, a hook that can compact, or a
  hook input carrying the context's size), and record each in
  `ConductorCompactPoint`, `Known` with its date and source, or `No`
  with what stands in.
- Where one exists, set it for the conductor at 400K tokens (the figure
  `docs/course.md` names) and for no worker: through Shuyi Studio's
  hooks there, or the line the conduct skill's first course step gives
  the user to start the conductor with.
- Where none exists but a hook sees the context's size: past 400K, the
  conductor's next turn ends with a one-line ask to the user to compact.

**Out (do not do):**
- Claude Code's point (0122's).
- Writing to the user's or the project's tracked settings of either
  harness (a setting there reaches every session, workers too).

## Implementation steps

1. Check both harnesses' docs, and record the rows.
2. Set the point, or the ask, by what step 1 found.

## Acceptance criteria

- [ ] `harnesses.ron`'s `ConductorCompactPoint` cells for `codex` and
      `grok-build` are `Known` or `No`, each with its date and source.
- [ ] Where a harness has a control, the conductor's session compacts
      at 400K tokens and a worker's keeps the harness's default, shown by
      a test of the hook.
- [ ] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- The hook's test: the point set, or the ask made, for the conductor
  alone.

## Completion notes
