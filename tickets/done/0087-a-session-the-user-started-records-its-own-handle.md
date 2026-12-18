---
id: "0087"
title: "A session the user started records its own handle, so the studio map opens it, and a conductor's helper never takes its conductor's place"
type: feature
milestone: "0.3.0"
model: opus-5.5 / gpt-6.1-sol
effort: high
status: done
blocked_by: []
nick_input: none
completed: 2026-12-18
---

# 0087 — A session the user started records its own handle

## Context

0086 made a click on a worker on the studio map open it: each run in
`status --pane --json` carries `session`, the journal's handle for its
open start, and the pane opens it with `$.ui.view` (a helper's `agentId`)
or `mcp__ccd_window__open_session_in` (a desktop session's id). Only the
conductor records a handle today (the `conduct` skill's `journal start
<item> --session <handle>`, the Agent tool's `agentId`), so a ticket
worked in a session the user started (`/work-ticket NNNN` in a chat of
its own) has no handle and its worker can't be clicked open.

0086 left this out on purpose (its *Out*): `work-ticket`'s own `journal
start` is also run by every helper the conductor starts, and a helper
passing a handle of its own could take its conductor's place. In
`live.rs`, `journal start --session` on an idle open start writes a
successor's `session` event, and on a busy one writes nothing. So when
the conductor relaunches an idle run, whichever of the conductor's
record and the new helper's own `journal start` comes first wins: if the
helper's does, the handle is one the conductor's chat can't open (a
desktop session's id where `$.ui.view` needs an `agentId`), and the
conductor's own record says "already started" and is lost.

**Ready on landing:** 0086 adds the `session` field this ticket fills in.

## Nick input

None.

## Scope

**Touches:** `.claude/skills/work-ticket/SKILL.md`, `crates/shuyi-crew/src/live.rs`, `crates/shuyi-crew/src/store.rs`, `crates/shuyi-crew/tests/live.rs`, `docs/status.md`

**In:**
- **Who may record.** A session the user started records its own
  handle at `work-ticket` step 2's `journal start` (in the desktop app,
  its `sessionId` from `get_session` of `self`). A helper never does:
  decide how the CLI tells them apart, or how the skill keeps a helper
  from passing one, so the conductor's handle can't be overwritten or
  pre-empted. A check in the CLI is the guard (AGENTS.md rule 14 holds
  for a race like this); a sentence in a skill is not.
- **The kind of handle.** The journal says which kind a handle is (a
  helper's `agentId`, or a desktop session's id) if the pane needs it to
  choose `$.ui.view` or `open_session_in` first; otherwise say why not.
- `docs/status.md` and `work-ticket` say who records a handle and when.

**Out (do not do):**
- Starting the conductor's workers as desktop sessions (the `conduct`
  skill's choice, 3708).
- Any change to the pane's drawing or its buttons (0086's).

## Implementation steps

1. Reproduce the race in a CLI test: an idle run, the conductor's
   `--session` and a helper's `--session` in either order.
2. The CLI check, then the skill's step.
3. The docs.

## Acceptance criteria

- [x] A run worked in a session the user started has its `session` in
      the pane's snapshot.
- [x] A helper's `journal start` never replaces or pre-empts the handle
      its conductor records, in either order.
- [x] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- CLI: a user's session records its handle and the snapshot carries it;
  on an idle run, the conductor's record and a helper's `journal start`
  in both orders leave the conductor's handle.

## Completion notes

**What was done.**
- **Who may record.** `journal start <item> --own <handle>` is a session
  the user started recording its own handle; `--session` stays the
  conductor's record of its worker. `--own` is journaled as a new kind,
  `own-session {start, session}`: on the start it makes, and on an open
  start only when `store::owns_its_handle` holds, i.e. an `own-session`
  event already names that start (its own session made it) and no
  conductor's handle is on it (none on the start, no `session` event).
  The conductor makes its worker's start before it launches it, without
  a handle, so a worker's `--own` finds a start no `own-session` names
  and journals nothing, whether it comes before the conductor's
  `--session` or after; on an idle run the conductor relaunches, the
  run already has the conductor's handle. Such an `--own` says
  "`--own` journaled nothing" and exits 0, so a worker that passes one
  by mistake isn't stopped. `--own` with `--session` or `--parent` is
  bad usage. `session_of` and `idle` read `own-session` as they read
  `session`, so the snapshot's `session` gives it with no change to
  `status`.
- **The skill.** `work-ticket` step 2 says a session the user started
  records `--own` with its `sessionId` from `get_session` of `self` (and
  a new chat that resumes it does too), and a conductor's worker (its
  brief says its start is written) passes neither flag.
- **The docs.** `docs/status.md` says who records a handle and when;
  `docs/live-state.md`, the journal schema and the help name `--own`
  and `own-session`. This session recorded its own handle with it.

**Choices a reader wouldn't expect.**
- **The kind is a new event kind, not a field.** A field on `start` or
  `session` would raise the journal's `v` (`live-state.md`,
  *Versions*), and an older build would refuse the journal; a new kind
  keeps `v: 1`, and an older build passes over it (the run then shows no
  handle there).
- **The snapshot carries no kind.** The pane needs none to choose: it
  tries `$.ui.view`, then `open_session_in`, then a drafted line. The
  journal tells the two apart for the guard. But the map draws a worker
  as one to open only when its handle is among `$.agent.list()`'s, so a
  run the user's own session works has its `session` in the snapshot
  and isn't clickable yet: the pane is this ticket's *Out*, so 0096
  draws it.
- The ticket's *Context* says `--session` on a busy run writes nothing;
  it writes a `session` event for any handle new to the run, busy or
  idle (3708). The race was real either way, and the guard doesn't rely
  on it.

Coordinated: told 0089 (`local_72e890f3-1730-4fc2-92d0-d95b1da14cf3`), after the first edit: its local branch wasn't on origin when step 1 checked the overlaps.
Coordinated: 0089 (0087 owns its shared pieces in `store.rs`, `live.rs`, the journal schema, `work-ticket` and `docs/status.md` and lands first; 0089 writes against them and lands second)

Follow-ups: 0096 (the studio map opens a run the user's own session works, not only a conductor's helper).
