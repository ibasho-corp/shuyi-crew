---
id: "0142"
title: "The conductor's unattended workers: the allowlist, a worker waiting at a prompt, the workflow script, fresh workers after a compaction, detached long calls, restarts and kept worktrees"
type: feature
milestone: "0.3.0"
model: opus-5.5 / gpt-6.1-sol
effort: high
status: todo
blocked_by: ["0042"]
nick_input: none
completed:
---

# 0142 — The conductor's unattended workers

## Context

Split from 0042 (`tickets/done/`), which built the mod's compaction hooks
(`journal --handoff`, the re-inject after a compaction, Grok Build's
`postToolUse` form) and the sub-agent ceiling (`shuyi-crew hook`'s
events, `agents` on each `start`), as `docs/studio-hooks.md` says. The
rest of 0042's Scope is here, apart from the recorded run on Shuyi
Engine (0143). Each bullet is 3708's Scope as 0042 carried it; read
0042's Context for the detail.

**Ready on landing:** it builds on 0042's hooks and its `agents` field,
and needs nothing else.

## Nick input

None.

## Scope

**Touches:** `crates/shuyi-crew/src/land.rs`, `crates/shuyi-crew/src/status.rs`, `crates/shuyi-crew/src/step.rs`, `crates/shuyi-crew/src/store.rs`, `crates/shuyi-crew/schemas/journal-event.v1.json`, `crates/shuyi-crew/harnesses.ron`, `studio/skills/conduct/SKILL.md`, `studio/skills/conduct/references/worker-brief.md`, `studio/skills/conduct/scripts/`, `docs/live-state.md`, `docs/land.md`, `docs/status.md`, `crates/shuyi-crew/tests/conduct.rs`

**In:**
- **The proposed allowlist** for unattended workers: the `shuyi-crew`
  subcommands the brief names, rule 9's commands, and git on the
  worker's own `t<id>-*` branch. The user installs it and only the user
  widens it; no worker runs with an allow-all mode. `harnesses.ron`'s
  `UnansweredPermissionPrompt` and `ReportsWaitingForInput` cells are
  checked, and the conductor's handling of a waiting worker (a blocking
  `tool` problem, the session stopped, the slot freed once it ended)
  runs against a fixture.
- **The example Claude Code workflow script** under the skill, read by
  a test of `shuyi-crew` in this repository's CI.
- **Fresh workers after a compaction**: a worker that reports a
  compaction or reaches the harness's hard context limit stops at its
  next checkpoint, and a fresh worker continues from the progress note
  and the branch (`journal start --session <new handle>`, 3708's
  `session` event); during it, the journal has no release and no
  `outcome-unknown` for the run. No hook injects a budget or usage
  figure into a worker's tool results.
- **Long calls on a harness without exit notification**: `land
  --detach` (and `done --detach` once 3714 adds `done`): the call
  returns once the step's start is journaled, the step writes its own
  finish, and the conductor reads it at its next step. A `--detach`
  call's return is never journaled `capped`; capped calls past their
  own bound hold the item with a `tool` problem.
- **Restart safety with a real conductor**: killing it after it launches
  a worker and before the worker's first command, then restarting it,
  leaves one start, one branch, one worktree; killing it while its
  worker runs leaves one worker (reattached, or stopped first; where
  the harness can't tell, nothing launched until the user answers).
- **What `status` adds**: its kept worktrees with their disk use (a
  failed, capped, held or problem-holding item's, kept until the user
  asks), an open detached step, and in its unhashed clock block the
  worker's backstop used and limit (when one is set). The conductor
  removes a landed item's worktree only with `git worktree remove`
  without `--force`.

**Out (do not do):**
- Anything 0042 landed (the hooks, `journal --handoff`, the ceiling).
- Writing or widening the harness's permission settings: the user's.
- A budget number in `harnesses.ron` before 3717 compares the stop on
  compaction with the old budget.
- Waking a conductor on a harness with no exit notification: a
  detached step read at the user's next message is a documented limit.
- The recorded run on the engine: 0143.

## Implementation steps

1. The proposed allowlist and the waiting-worker fixture.
2. The workflow script and its test.
3. Worker replacement after a compaction; `land --detach`.
4. Restarts; `status`'s kept worktrees and detached step.

## Acceptance criteria

- [ ] A fixture worker reported waiting at a permission prompt is held
      with a blocking `tool` problem and stopped, and its slot is freed
      only after its session has ended.
- [ ] A fixture worker calling a command outside the allowlist is
      denied, not paused, and the rest of the wave lands; no conductor
      step writes to the harness's settings.
- [ ] A fixture worker that reports a compaction stops at its next
      checkpoint, a fresh worker resumes from its progress note and
      branch, and the journal has no release and no `outcome-unknown`
      for the run meanwhile.
- [ ] Killing the conductor after it launches a worker and before the
      worker's first command, then restarting it, leaves one start, one
      branch and one worktree for the item.
- [ ] Killing the conductor while its worker keeps running, then
      restarting it, leaves one worker on the item: the restarted
      conductor reattaches to it or stops it before it launches, and
      where the harness can't tell, it launches nothing until the user
      answers.
- [ ] On a harness without exit notification, a `land` run with
      `--detach` writes its `finish` after the call returns, and the
      conductor acts on it at its next step; with no other step
      scheduled, the conductor's turn ends naming the open step, and
      the next turn reads its `finish`. A `--detach` call's return is
      never journaled `capped`; capped calls past their bound hold the
      item with a `tool` problem and are not retried.
- [ ] The skill's example workflow script is read by a test of
      `shuyi-crew` in CI.
- [ ] `status` lists kept worktrees with their disk use and any open
      detached step; a failed item's worktree survives the wave, and a
      landed one with uncommitted changes is not removed.
- [ ] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- Integration: a denied command outside the allowlist; a waiting
  worker; `land --detach` and the capped-call bound; conductor restarts
  before the worker's first command and with it running; a replacement
  with no release; kept worktrees in `status`.
- Integration: the workflow script read by a test.

## Progress

The code, the fixture tests (`tests/unattended.rs`, `tests/land.rs`),
the workflow script and its test, the skill text and the docs are
committed. Left: rule 9's checks on the whole workspace, the archive,
the report and `land`.

Coordinated: told 0048 (`a44ed488ff6ffc8f8`), 0120 (`aa4f80406250a2be0`), 0128 (`a6c788cfb3c24a8c7`), 0129 (`a04fd86852e1c3548`) and 0153 (`a9c18c6643bd4be04`) before the first edit
Coordinated: 0048 and 0129 merged, and `main` with them is merged in here
Coordinated: 0120 (`store.rs`, `journal-event.v1.json`, `step.rs`, the conduct skill) lands first, 0142 second
Coordinated: 0128 (`hook.rs`, `tests/hook.rs`) lands first, 0142 second

The PR opens as a draft while #126 (0120) or 0128's PR is open: draft,
waits on #126 and 0128's PR (builds-on); after each merges: merge
`origin/main`, run the checks, `gh pr ready`.

## Completion notes
