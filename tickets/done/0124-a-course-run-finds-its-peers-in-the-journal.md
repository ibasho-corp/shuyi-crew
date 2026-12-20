---
id: "0124"
title: "A course's run finds its peers in the journal, not in the harness's session list, so a sub-agent worker tells the other runs of its course what it starts on and never records no peers while they work"
type: bug
milestone: "0.3.0"
model: opus-5.5 / gpt-6.1-sol
effort: high
status: done
blocked_by: []
nick_input: none
completed: 2026-12-20
---

# 0124 — A course's run finds its peers in the journal

## Context

**The sev0 blocker: the course's priority, at Nick's request (2026-12-19).** Nick calls this ticket, with the other two of 0124, 0125 and 0126, the sev0 blocker. In the
course "Finish 0.3.0" the eval of how its five workers coordinated
graded it D. Nick asked that its three core faults, this one, 0125
(landing order) and 0126 (overlaps before a commit), be fixed first:
every other worker of the course is paused until they land, then
resumes on the fixed behaviour. So this ticket waits on nothing, 0042
included, though 0042's paused work edits some of the same files.

**The bug.** A course's workers are sub-agents (Claude Code's Agent
tool) of the conductor's chat. The announce step (`shuyi-crew announce
--step`, `crates/shuyi-crew/src/announce_step.md`, ticket 0066) finds
peers through the desktop app's `list_sessions` and the session's own
address through `get_session` of `self`. From a sub-agent:

- `get_session self` returns **the conductor's session**
  (`local_1c033760…`), so 0042's and 0048's workers both announced
  with the conductor's address as their own;
- `list_sessions` lists desktop sessions only, and none of the four
  sibling sub-agents. `announce 0042 --me … --sessions … --json` gave
  `tell: []`, and 0042 and 0048 recorded `Coordinated: no peers` while
  four peers of their course were working. That record is false.

No peer message was sent in the whole course, though 0042 and 0048
both create `studio/hooks/codex.json` and both edit `hook.rs`,
`tests/hook.rs` and `main.rs`, 0042 and 0121 both edit `live.rs`, and
0042's own file even says "0048's manifest names this file". Evidence:
the eval's §2 (transcripts of agents `a321f459…` and `a0847be7…`).

The course already knows its runs: each open `start` in the journal,
with the `session` handle the conductor journaled at launch (E133,
E134, E812, E819, E820). `announce` already reads the journal's open
starts (`announce.rs`, *who is told*); it only places them through the
harness's session list.

0097 makes a worker a desktop sub-session in the desktop app, where
`list_sessions` would list it; it is blocked on 0096 and keeps helpers
on the terminal and in Codex. This ticket is for any worker kind.
**Either order with 0097:** whichever lands second makes the journal's
handle and the sub-session's id one address. 3730 and 3731 (the
journal's `say` and `inbox`, hooks that deliver them) are the full
message channel, milestone "Engine: studio"; this ticket uses the
harness's own messaging and, only if step 1 finds none between
siblings, the narrow journal fallback below, which 3730 later
replaces.

## Nick input

None.

## Scope

**Touches:** `crates/shuyi-crew/src/announce.rs`, `crates/shuyi-crew/src/announce_cmd.rs`, `crates/shuyi-crew/src/announce_step.md`, `crates/shuyi-crew/src/announce/tests.rs`, `crates/shuyi-crew/src/conduct.rs`, `docs/announce.md`, `docs/schemas/announce.v1.json`, `studio/skills/conduct/SKILL.md`, `studio/skills/conduct/references/worker-brief.md`

**In:**
- **Peers from the journal.** `announce <item>` in a worktree whose
  branch has an open `start`: every other open start (of the course,
  when one runs; else of this clone) is a peer, its address the
  `session` handle on that start (or its later `session` event), its
  item and branch from the start. They are judged as today (done item,
  merged PR, another repository), with no `--sessions` needed. A
  harness session list, where given, adds sessions outside the journal
  as today.
- **Its own address from its start.** `--me` defaults to the handle on
  this worktree's open start; `announce` never takes the conductor's
  session as the asking one (a session that is the course's conductor
  is never `me` of a run, and never a peer to tell of a run's files).
- **Sending between siblings.** Step 1 checks on the day whether a
  Claude Code sub-agent reaches a sibling sub-agent with `SendMessage`
  by the handle the conductor journals (and Codex's own sub-agents,
  where `harnesses.ron` says they exist). Where it does, the step says
  to use it. Where it doesn't, `announce` writes each `[shuyi-intent]`
  to the journal as an event addressed to the peer's item, and the
  peer's next `announce` and its `shuyi-crew hook … PreToolUse` output
  point at it in one line (the peer's text never pasted into a hook's
  context, as 3731 requires); the completion notes say which.
- **`Coordinated:` is true.** `no peers` only when the journal and the
  list have none; a course run with open peers it couldn't reach
  records `no peers reachable`, naming them.
- **The step's text and the brief.** `announce_step.md` says how a
  course's run lists its peers (no `list_sessions`, no `get_session
  self`); the worker's brief (`conduct.rs`'s `worker_brief`,
  `references/worker-brief.md`) says the worker announces before its
  first edit and answers an intent from a peer of its course.
- **Resuming the paused workers.** The conduct skill's line for
  resuming a paused run tells it to announce again with the fixed
  command before its next edit and to replace a `Coordinated: no peers`
  it already wrote.

**Out (do not do):**
- The journal's `say`, `reply`, `inbox` and their hooks: 3730, 3731.
- A worker as a desktop sub-session: 0097.
- Telling another clone's runs (`others.rs`'s): unchanged.

## Implementation steps

1. Check `SendMessage` between sibling sub-agents (and the handle form
   it takes) on the day; it picks the send path in Scope.
2. Place the journal's open starts as peers in `announce.rs`'s pure
   part, with tests, then `--me` from the start.
3. The step text, the brief, the conduct skill's resume line, the docs
   and the schema (additive).

## Acceptance criteria

- [x] In a temp repository with a course of three open starts, each
      with a session handle, `announce <one> --json` with no
      `--sessions` tells the other two, at their handles (a test: the
      guard for "a course run's announce names the other open starts of
      its course").
- [x] With `--sessions` holding only the conductor's session, the
      conductor is neither `me` nor told, and the two peers still are
      (a test).
- [x] A run with open peers it can't reach records `no peers
      reachable`, never `no peers` (a test).
- [x] The step text names no `list_sessions` or `get_session self` for
      a course's run, and the brief tells the worker to announce before
      its first edit (a test reads both).
- [x] The conduct skill tells a resumed worker to announce again with
      the fixed command and correct an earlier `Coordinated: no peers`.
- [x] The completion notes name the send path step 1 found, with the
      date checked.
- [x] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- Unit (`announce.rs`'s pure part): peers placed from open starts, the
  conductor never `me`, `Coordinated:` lines.
- Integration: `announce --json` in a temp repository with a journal
  of open starts.

## Completion notes

`announce` in a worktree whose branch has an open start reads the
journal's other open starts (of the course when one runs and holds the
run's item, else of the clone) as sessions at their current handle
(`session_of`: the conductor journals it in a `session` event after the
start, which the old read missed), places and judges them as before,
and takes `--me` from the run's own handle. A listed session whose
`cwd` is the course conductor's worktree is left out as `conductor`.
Runs it can't reach go to a new `unreachable` list and their own
`Coordinated:` lines. `--sessions` without `--me` is now refused at run
time (exit 1, not 2) and only when no open start names a handle.

**Send path (step 1, checked 2026-12-19):** a Claude Code sub-agent
reaches another sub-agent of the same chat with `SendMessage`, `to` the
raw handle the conductor journals (the Agent tool's `agentId`, e.g.
`a9263b…`): this worker's send to its own journaled handle was queued
and delivered. So the step and the brief say to use it, and the journal
fallback (a `[shuyi-intent]` event and its hook pointer) was not built.
Codex's sub-agents were not checked from here (no Codex session):
proposed as a follow-up item in the report.

Coordinated: no peers (this run's announce from the journal on
2026-12-19: no other open start of its course).

Guard: `a_course_runs_announce_tells_the_other_open_starts_at_their_handles`
in `crates/shuyi-crew/tests/announce.rs`, with
`a_course_runs_peers_are_the_other_open_starts_of_its_course_at_their_handles`,
`the_conductor_is_neither_me_nor_told`,
`a_run_with_peers_it_cant_reach_never_records_no_peers` and
`the_step_lists_no_sessions_for_a_course_run` (unit) and the brief's
check in `conduct.rs`'s `a_workers_brief_is_whole_and_its_prompt_short`.

Follow-ups: ?codex-subagent-sends-to-a-sibling (does a Codex sub-agent
reach a sibling by its handle: the journal fallback only if not).
