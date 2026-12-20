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

- [x] A fixture worker reported waiting at a permission prompt is held
      with a blocking `tool` problem and stopped, and its slot is freed
      only after its session has ended.
- [x] A fixture worker calling a command outside the allowlist is
      denied, not paused, and the rest of the wave lands; no conductor
      step writes to the harness's settings.
- [x] A fixture worker that reports a compaction stops at its next
      checkpoint, a fresh worker resumes from its progress note and
      branch, and the journal has no release and no `outcome-unknown`
      for the run meanwhile.
- [x] Killing the conductor after it launches a worker and before the
      worker's first command, then restarting it, leaves one start, one
      branch and one worktree for the item.
- [x] Killing the conductor while its worker keeps running, then
      restarting it, leaves one worker on the item: the restarted
      conductor reattaches to it or stops it before it launches, and
      where the harness can't tell, it launches nothing until the user
      answers.
- [x] On a harness without exit notification, a `land` run with
      `--detach` writes its `finish` after the call returns, and the
      conductor acts on it at its next step; with no other step
      scheduled, the conductor's turn ends naming the open step, and
      the next turn reads its `finish`. A `--detach` call's return is
      never journaled `capped`; capped calls past their bound hold the
      item with a `tool` problem and are not retried.
- [x] The skill's example workflow script is read by a test of
      `shuyi-crew` in CI.
- [x] `status` lists kept worktrees with their disk use and any open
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

All of the Scope is written, tested and committed, with `main` at
0153's merge (`de927281`, which has 0120's too) merged in. Nothing is
pushed and no PR is open. Left, in order:

1. Rule 9's checks on the whole workspace. After the last merge only
   the tests nearest the changes were run (27 passed); fmt, clippy and
   `cargo deny check` passed before it, and the whole suite then had
   one failure, since fixed (`deadline`'s guard on `detach.rs`). Tick
   the last acceptance box when they pass.
2. `cargo xtask ticket done 0142` (the completion notes below are
   written; trim this note to what still holds), then commit.
3. The report (`work-report/v1`), `shuyi-crew report`, `shuyi-crew
   land`. If `land` answers queued (exit 3), say so: never push around
   it.
4. The PR: a draft with `Waits on: #<0128's PR> (builds-on)` while
   0128 hasn't landed (agreed: it lands first, on `hook.rs` and
   `tests/hook.rs`); after it merges: merge `origin/main`, run the
   checks, `gh pr ready`. 0120 (#126) and 0153 (#129) have landed and
   are merged in, so nothing waits on them.
5. `@coderabbitai review` once, after the last planned push with the
   checks green (the PR is past rule 10's count).

After this branch's merges of `main`, the last `shuyi-crew release` was
before 0120's: if `land`'s claim check names a file this ticket didn't
change (ticket 0145's false claims), run it then.

## Completion notes

- **The allowlist.** `shuyi-crew harness allowlist <harness>` (new
  module `allowlist.rs`) prints the proposal as JSON: the `shuyi-crew`
  subcommands the worker's brief names, git on the worker's own branch,
  and the project's `checks` and `crew.build`; for Claude Code also as
  `permissions.allow` rules and one hook entry. It writes no file. A
  unit test keeps every command the brief names on the list.
- **A waiting worker.** Claude Code's `UnansweredPermissionPrompt` and
  `ReportsWaitingForInput` cells are `Known`, checked against its hooks
  docs on 2026-12-20. `shuyi-crew hook claude-code PermissionRequest`
  denies a conductor's worker's request while the mode is hands-off and
  journals `denied`. The conductor's handling (a blocking `tool`
  problem, the session stopped, the slot freed once it ended) runs in
  `tests/unattended.rs`.
- **The workflow script**, `studio/skills/conduct/scripts/wave.js`,
  read by `tests/conduct.rs`.
- **Fresh workers after a compaction.** The re-injected hand-off tells
  a conductor's worker to go on to its next checkpoint and end its
  session `capped:context`; the next step's `resume` row launches the
  fresh one, whose brief has a take-over line.
- **`land --detach`**, new module `detach.rs`: kinds `detached-start`
  and `detached-finish`, the reader `land --detached <item>`, and the
  refusal of `finish <item> capped:time` while one is open. `land`
  counts its own cut-offs from the journal and holds the item past
  `retry.bound`.
- **Restarts.** `step`'s `unlaunched` rows carry `before`; a start on a
  harness that can't list its sessions is under `ask`, with no prompt.
- **`status`**, new module `kept.rs`: `kept`, `detached` and `backstop`
  lines in the clock block, outside the digest.

Choices a reader wouldn't expect:
- The plugin registers no `PermissionRequest` hook. 0046's test and
  CI's `claude plugin validate` step refuse that event in the plugin's
  hooks file, and a hook that answers permission requests is a
  permission setting, which is the user's. So the CLI takes the event,
  and its hook entry is part of the proposal the user installs.
  Without it, a worker's prompt is shown to the user in the conductor's
  session (attended), or the conductor holds the item as the event
  table says.
- The hook denies only in hands-off, and only a conductor's worker.
  Attended, the user is there to answer, and denying would take the
  answer from them. A `denied` wakes no conductor: the worker goes on,
  or writes a `problem`, which does.
- "Git on the worker's own branch" has no `git push`: `land` pushes,
  and a push is a floor action. It has no edit rule either: the edit
  mode a worker runs in is the user's choice.
- On Windows the detached landing is started through PowerShell's
  `Start-Process`, and a second `shuyi-crew` process supervises it. A
  child started by Rust's std inherits the caller's pipes there, so the
  harness's call wouldn't return, and the workspace forbids the
  `unsafe` a creation flag needs. On Unix it is a process group of its
  own with null stdio.
- A cut-off landing is read from the journal: a `land-lock` `taken`
  with nothing after it. For that to be unambiguous, a landing that
  ends with the ref still held now journals `land-lock` `keep` (a new
  action of an existing kind). The hold is written by the next `land`
  call, since a process that was cut off can't write it.
- After a compaction only a conductor's worker (a start `step` made)
  stops at its checkpoint. A session the user runs themself goes on as
  before: nobody would start its replacement.
- A workflow script is given no id of the agents it starts, so the
  example records no handle and says so; the skill keeps the sub-agent
  tool as the way to launch workers the pane and the hooks must know.
- `status` counts a kept worktree's disk use up to 200,000 entries
  (then `at least`) and lists at most 6, so a large one can't slow it.

Coordinated: told 0048 (`a44ed488ff6ffc8f8`), 0120 (`aa4f80406250a2be0`), 0128 (`a6c788cfb3c24a8c7`), 0129 (`a04fd86852e1c3548`) and 0153 (`a9c18c6643bd4be04`) before the first edit
Coordinated: 0048 and 0129 merged first, and `main` with them is merged in here
Coordinated: 0120 (`store.rs`, `journal-event.v1.json`, `step.rs`, the conduct skill) landed first (#126), and `main` with it is merged in here
Coordinated: 0128 (`hook.rs`, `tests/hook.rs`) lands first, 0142 second

Follow-ups: none (0143, the recorded run, was split off with this
ticket).
