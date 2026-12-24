---
id: "0172"
title: The conductor's chat compacts at 400K tokens in Codex and Grok Build too, never a worker's
type: feature
milestone: "0.3.1"
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: done
blocked_by: []
nick_input: none
completed: 2026-12-24
---

# 0172 — The conductor's compaction point in Codex and Grok Build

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

- [x] `harnesses.ron`'s `ConductorCompactPoint` cells for `codex` and
      `grok-build` are `Known` or `No`, each with its date and source.
- [x] Where a harness has a control, the conductor's session compacts
      at 400K tokens and a worker's keeps the harness's default, shown by
      a test of the hook.
- [x] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- The hook's test: the point set, or the ask made, for the conductor
  alone.

## Completion notes

- **Codex: `Known`.** `codex -c model_auto_compact_token_limit=400000
  --enable subagent_default_context_limits` sets the one session's
  point. A sub-agent copies its parent's settings, the limit included,
  unless that feature (0.163.0 and later, off by default, marked under
  development) clears it, so the line has both halves. The line is data
  (`harnesses.ron`'s `conductor_start`), `shuyi-crew harness codex`
  prints it, and the conduct skill's first course step gives it to the
  user, for the next chat they conduct from: a chat already running
  can't take it.
- **Grok Build: `No`.** Its env variable and settings are resolved again
  for each sub-agent, and only `preCompact` gives a hook the context's
  size, too late to ask. Its own auto-compaction is at 400K on Grok 4.5
  and 4.6 (80% of 500K).
- **The test is not a hook's.** The control is a launch line, not a
  hook, so `studio/hooks/*.json` and `hook.rs` are unchanged, and the
  test is `harness.rs`'s
  `a_start_line_sets_the_conductors_point_and_never_a_workers`: the
  line's figure is `compact.ts`'s, the sub-agents' half is there, and
  neither a worker's limits line nor the hooks of either harness name a
  point.
- **No ask in Codex's desktop app**, which takes no launch line. A
  `PostModelRequest` hook could count the tokens there, at a process for
  each model request of every session and a new trust prompt, to ask at
  400K where Codex compacts by itself at 450K at the latest (90% of its
  models' largest default window).
- **Not run for real.** Neither program is installed here: this follows
  their docs and source as read on 2026-12-23 (Codex `rust-v0.180.0`,
  `xai-org/grok-build` at `2bdd1d6`). A first real Codex run is 0140's.
- Follow-ups: none.
- Coordinated: told 0176 before the first edit; 0135, 0150, 0154, 0179,
  0190, 0198, 0199, 0201 and 0202 waiting, not messaged (0205).
