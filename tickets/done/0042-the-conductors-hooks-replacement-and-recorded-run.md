---
id: "0042"
title: "The conductor's hooks, its workflow script, fresh workers after a compaction, detached long calls, and the recorded run on the engine"
type: feature
milestone: "0.3.0"
model: opus-5.5 / gpt-6.1-sol
effort: high
status: done
blocked_by: ["3708", "3721", "0044", "0046"]
nick_input: none
completed: 2026-12-20
---

# 0042 — The conductor's hooks, replacement and recorded run

## Context

Ticket 3708 (the conductor) estimated about 1,600 lines and said: past
1,000, split off the hooks, the workflow script and the worker
replacement into a new ticket. Its PR landed the CLI and the skill
(over 3,000 lines with tests): the closed set of finish outcomes, the
`session`, `usage`, `report`, `problem` and `resolved` events, the
`problem` hold in the planner, idle runs that free their slot and are
offered again, `--parent` sub-agent branches, `watch --until-event`,
land-step durations, `harnesses.ron` with checked model arguments, and
`.claude/skills/conduct/`. This ticket is the rest, as 3708's Scope
says it (read it in `tickets/done/`):

- **The mod's hooks.** `studio/README.md` says no hook is written before
  3721's research, so these wait for it: `PreCompact` (`shuyi-crew
  journal --handoff`, which `shuyi-crew` doesn't have yet: this ticket
  adds it, the handoff block written from the journal, the claims and
  `status`, never from the chat) and `SessionStart` on compaction
  (`shuyi-crew journal --compacted`, then `shuyi-crew status`) in
  Shuyi Studio's mod (`studio/`), failing open (`AGENTS.md`, rule 6),
  never in a project's tracked `.claude/settings.json`; Codex gets the
  same `SessionStart` hook on `compact`, checked against its docs on
  the day. They only re-inject state and add no rule of their own.
- **The sub-agent ceiling in code**: a pre-tool hook on the sub-agent
  tool that counts the item's live sub-agents (start and stop hooks,
  keyed by the run's open start) and refuses a spawn past `agents` less
  one with the CLI's message; it fails open without a `shuyi-crew.ron`.
  `harnesses.ron`'s `RefuseSubagentSpawn` cell for Claude Code becomes
  `Known` once it is checked; until then `report`'s overrun note is the
  check (3708).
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
  own bound hold the item with a `tool` problem. 3708 added each land
  step's `ms`; `done`'s lines get theirs with 3714.
- **Restart safety with a real conductor**: killing it after it launches
  a worker and before the worker's first command, then restarting it,
  leaves one start, one branch, one worktree; killing it while its
  worker runs leaves one worker (reattached, or stopped first; where
  the harness can't tell, nothing launched until the user answers).
- **What `status` adds** that 3708 left: its kept worktrees with their
  disk use (a failed, capped, held or problem-holding item's, kept until
  the user asks), an open detached step, and in its unhashed clock block
  the worker's backstop used and limit (when one is set) and the usage
  window left (where the harness's `ReportsUsageOrRateLimit` cell is
  `Known`; none is yet). The conductor removes a landed item's worktree
  only with `git worktree remove` without `--force`: a fixture shows a
  failed item's worktree survives the wave and a landed one with
  uncommitted changes isn't removed.
- **The recorded run**: one run on Shuyi Engine with a cap of 3 over at
  least six tickets, recorded in this ticket's completion notes.

**From 3721 (done)** (`docs/research/3721-harness-plugins.md`, §5 and
§7; `docs/studio-plugins.md`): the research is done, and its shape
holds for this ticket's hooks. The compaction hooks and the sub-agent
ceiling go in `studio/`'s plugin (0046) as settings hooks, not as the
mod's own hooks, which the mods guard can turn off. Each is a call of
`shuyi-crew hook <harness> <event>` (0044), which holds the harness's
JSON, the root discovery and the fail-open rule, so the logic of each
is written in the CLI, with tests. The other harnesses' forms:

- **Codex**: the `SessionStart` hook on `compact`, and the ceiling as
  `PreToolUse` on `spawn_agent`.
- **Grok Build** (report §1, §5): `preCompact` only observes and
  `sessionStart` is fire-and-forget, so nothing is injected at the
  compaction itself. `shuyi-crew hook grok-build preCompact` writes the
  handoff (`journal --handoff`) and records the compaction for the
  session under `<git common dir>/shuyi-crew/hooks/`; the session's
  next `postToolUse` injects once, as `additional_context`, what the
  `SessionStart` hook injects (`journal --compacted`, then `status`),
  and clears the record. A `postToolUse` with nothing recorded reads
  only the store and runs no project command. The ceiling is
  `subagentStart`'s deny.

**Either order with 0048:** if 0048 is done, add the Codex hooks to its
`hooks/codex.json`, each `shuyi-crew hook codex <event>`; if not, write
them into `studio/hooks/codex.json` in that form, and 0048's manifest
names the file. **Either order with 0049:** if 0049 is done, add the
Grok Build events to its `hooks/grok-build.json`, each `shuyi-crew hook
grok-build <event>`, and check them in each of its surfaces; if not,
write them into `studio/hooks/grok-build.json` in that form, and 0049
names the file in its manifest and checks them in each surface.
**Either order with 0050:** the usage window left in `status` is
0050's reading (its `cap.usage`): if 0050 is done, `status`'s clock block
(above) shows it from there; if not, leave it out, and 0050 adds it.

## Nick input

None.

## Scope

**Touches:** `crates/shuyi-crew/src/hook.rs`, `crates/shuyi-crew/src/charter.rs`, `crates/shuyi-crew/src/live.rs`, `crates/shuyi-crew/src/land.rs`, `crates/shuyi-crew/src/status.rs`, `crates/shuyi-crew/src/store.rs`, `crates/shuyi-crew/schemas/journal-event.v1.json`, `crates/shuyi-crew/harnesses.ron`, `studio/hooks/claude-code.json`, `studio/hooks/codex.json`, `studio/hooks/grok-build.json`, `studio/skills/conduct/SKILL.md`, `studio/skills/conduct/references/worker-brief.md`, `studio/skills/conduct/scripts/`, `docs/live-state.md`, `docs/land.md`, `docs/status.md`, `crates/shuyi-crew/tests/conduct.rs`

**In:** the bullets above.

**Out (do not do):**
- Anything 3708 landed, but where a bullet above extends it.
- Writing or widening the harness's permission settings: the user's.
- A budget number in `harnesses.ron` before 3717 compares the stop on
  compaction with the old budget.
- Waking a conductor on a harness with no exit notification: a
  detached step read at the user's next message is a documented limit.

## Implementation steps

1. `journal --handoff`, then the compaction hooks and the sub-agent
   hook, as events of `shuyi-crew hook` (0044), in Claude Code's,
   Codex's and Grok Build's forms.
2. The proposed allowlist and the waiting-worker fixture.
3. The workflow script and its test.
4. Worker replacement after a compaction; `land --detach`.
5. The recorded run.

## Acceptance criteria

- [ ] ~~After a forced `/compact` in the recorded run, the next state-changing call is refused once, then succeeds after the charter is read.~~ (not done: moved to 0143)
- [ ] ~~The recorded run lands at least six tickets with no renumber commit.~~ (not done: moved to 0143)
- [ ] ~~In the recorded run, a worker replaced mid-ticket finishes from its progress note, and the successor redoes no work already committed (the journal and the branch show it); no worker is stopped below its budget unless it reported a compaction.~~ (not done: moved to 0143)
- [x] On a harness whose `harnesses.ron` row says it can refuse a
      sub-agent spawn, with `agents: 1` the mod's hook refuses a
      worker's spawn with the CLI's message, and in a repository
      without a `shuyi-crew.ron` it exits 0.
- [ ] ~~A fixture worker reported waiting at a permission prompt is held with a blocking `tool` problem and stopped, and its slot is freed only after its session has ended.~~ (not done: moved to 0142)
- [ ] ~~A fixture worker calling a command outside the allowlist is denied, not paused, and the rest of the wave lands; no conductor step writes to the harness's settings.~~ (not done: moved to 0142)
- [x] No hook injects a budget or usage figure into a worker's tool
      results.
- [x] In Grok Build's form, after a `preCompact` the session's next
      `postToolUse` carries the re-inject once and the one after it
      carries nothing; a `postToolUse` with nothing recorded runs no
      project command.
- [ ] ~~Killing the conductor after it launches a worker and before the worker's first command, then restarting it, leaves one start, one branch and one worktree for the item.~~ (not done: moved to 0142)
- [ ] ~~Killing the conductor while its worker keeps running, then restarting it, leaves one worker on the item: the restarted conductor reattaches to it or stops it before it launches, and where the harness can't tell, it launches nothing until the user answers.~~ (not done: moved to 0142)
- [ ] ~~On a harness without exit notification, a `land` run with `--detach` writes its `finish` after the call returns, and the conductor acts on it at its next step; with no other step scheduled, the conductor's turn ends naming the open step, and the next turn reads its `finish`. A `--detach` call's return is never journaled `capped`; capped calls past their bound hold the item with a `tool` problem and are not retried.~~ (not done: moved to 0142)
- [ ] ~~During a worker replacement, the journal has no release and no `outcome-unknown` for the run.~~ (not done: moved to 0142)
- [ ] ~~Each `land` step and `done` line in the recorded run has its duration in the journal, and the notes give the share of calls that hit the harness's tool-call limit.~~ (not done: moved to 0143)
- [ ] ~~The recorded run's notes give its wall-clock time and the same tickets' summed worker time, and the user typed no `/compact` or `/clear` in it.~~ (not done: moved to 0143)
- [ ] ~~The skill's example workflow script is read by a test of `shuyi-crew` in CI.~~ (not done: moved to 0142)
- [ ] ~~`status` lists kept worktrees with their disk use and any open detached step; a failed item's worktree survives the wave, and a landed one with uncommitted changes is not removed.~~ (not done: moved to 0142)
- [x] `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo nextest run --workspace`, `cargo test --workspace --doc` and `cargo deny check` pass.

## Tests required

- Integration: `journal --handoff`; the sub-agent hook with and without
  a `shuyi-crew.ron`; golden I/O of each compaction and ceiling event
  in each harness's form, Grok Build's `postToolUse` with and without a
  record (a fixture `shuyi-crew.ron` whose commands fail if run); a denied command outside the allowlist; a waiting
  worker; `land --detach` and the capped-call bound; conductor restarts
  before the worker's first command and with it running; a replacement
  with no release.
- Integration: the workflow script read by a test.

## Completion notes

Split. This PR built the mod's hooks: Implementation step 1 and the
criteria it meets. The rest moved to two new tickets: 0142 (the
allowlist and a waiting worker, the workflow script, fresh workers after
a compaction, `land --detach`, restarts, kept worktrees in `status`) and
0143 (the recorded run on Shuyi Engine, which a one-slot worker can't
conduct). Both are now in 0073's `blocked_by`.

- `shuyi-crew journal --handoff [--as <worker>]` (new module
  `crates/shuyi-crew/src/rehydrate.rs`) prints the worker's state and
  keeps it under `<git common dir>/shuyi-crew/hooks/`. It is built from
  the journal and the claims only: open start, `agents` sentence,
  asking, claims, open problems, last 8 events, next step.
- `shuyi-crew hook` takes Claude Code's `PreCompact`, `SessionStart`,
  `SubagentStart` and `SubagentStop`, Codex's `SessionStart` and
  `SubagentStop`, and Grok Build's `preCompact`, `postToolUse`,
  `subagentStart` and `subagentStop`. `PreToolUse` on Claude Code's
  `Agent`/`Task` and Codex's `spawn_agent` is the ceiling. Hooks files:
  `studio/hooks/claude-code.json`, and the new `codex.json` and
  `grok-build.json` (0048 and 0049 name them in their manifests).
- `step` journals the item's slots as `agents` on its `start` (store,
  schema). A start without one (a user's own session) has no ceiling.
- Claude Code's `RefuseSubagentSpawn` cell is `Known`, checked against
  its hooks docs on 2026-12-20 and the ceiling's tests.

Choices a reader wouldn't expect:
- The compaction re-inject points at `status` instead of running it.
  `status` runs the project's commands, which a hook's timeout doesn't
  allow, and a Grok Build `postToolUse` must run none. The handoff gives
  the state; the next step it names is `context <item>`, then `status`.
- The count of live sub-agents is records that the spawn and stop
  hooks add and remove. Claude Code's `SubagentStart` names only the
  child, so the child is bound to the oldest unbound record. Two spawns
  in the same instant can swap which run a child counts against, and
  `report`'s overrun note stays the check after the fact.
- A conductor's worker is found by the `agent_id` its hooks carry when
  the conductor recorded it as the start's session handle, since its
  hooks' `cwd` is the conductor's checkout (0101).

Coordinated: told 0048, 0119, 0120 and 0121 before the first edit after
the pause (the journal's peers). Agreed with 0048 on
`studio/hooks/codex.json` (each side keeps its own entries), with 0121
on `live.rs` and with 0120 on `store.rs` and `step.rs`; no order, and
0120 waits for this one to land.

Follow-ups: 0142 (the conductor's unattended workers), 0143 (the
recorded run on Shuyi Engine).
