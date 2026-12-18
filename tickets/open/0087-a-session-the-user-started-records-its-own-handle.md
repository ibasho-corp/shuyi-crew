---
id: "0087"
title: "A session the user started records its own handle, so the studio map opens it, and a conductor's helper never takes its conductor's place"
type: feature
milestone: "0.3.0"
model: opus-5.5 / gpt-6.1-sol
effort: high
status: in-progress
blocked_by: []
nick_input: none
completed:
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

- [ ] A run worked in a session the user started has its `session` in
      the pane's snapshot.
- [ ] A helper's `journal start` never replaces or pre-empts the handle
      its conductor records, in either order.
- [ ] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- CLI: a user's session records its handle and the snapshot carries it;
  on an idle run, the conductor's record and a helper's `journal start`
  in both orders leave the conductor's handle.

## Completion notes

*(Filled in by the session that completes the ticket.)*
