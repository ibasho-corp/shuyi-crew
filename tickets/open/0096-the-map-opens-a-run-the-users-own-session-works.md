---
id: "0096"
title: "The studio map opens a run the user's own session works, not only a conductor's helper"
type: feature
milestone: "0.3.0"
model: opus-5.5 / gpt-6.1-sol
effort: medium
status: in-progress
blocked_by: []
nick_input: none
completed:
---

# 0096 — The studio map opens a run the user's own session works

## Context

0086 made a click on a worker on the studio map open it, and 0087 made a
session the user started (`/work-ticket NNNN` in a chat of its own)
record its own handle, `journal start <item> --own <handle>`, so its run
has a `session` in `status --pane --json`: in the desktop app, the
session's own `sessionId`.

The map still doesn't open that run. `studio/hooks/register.tsx` draws a
worker as one to open only when its `session` is among this session's
agents (`$.agent.list()`, `canOpen`), and a desktop session's id never
is. 0087 left the pane alone (its *Out*: the pane's drawing and buttons
are 0086's).

The pane needs no kind of handle to choose how to open one: `open` tries
`$.ui.view`, then `mcp__ccd_window__open_session_in`, then a drafted
line, and the journal already tells the two apart (`session` and
`own-session` events) should a later need arise. What is open is which
runs draw a button, and whether `$.ui.view` refuses an id it doesn't
know (a `deny`, or a throw) or does nothing and returns, which would
stop `open` before `open_session_in`.

**Ready on landing:** 0087 records the handle this ticket opens.

Overlaps 0089 on `studio/hooks/register.tsx`, `studio/hooks/map.ts` and
`studio/tests/`, a merge to resolve, not a blocker.

## Nick input

None.

## Scope

**Touches:** `studio/hooks/register.tsx`, `studio/tests/pane.test.tsx`, `docs/status.md`, `docs/studio-plugins.md`

**In:**
- A run whose `session` isn't among `$.agent.list()` draws as one to
  open where the app lists `mcp__ccd_window__open_session_in`, on the
  desktop map and its dot on the terminal; a press opens it there.
- Check what `$.ui.view` answers for an id that isn't an agent's, and
  make `open` reach `open_session_in` for one: skip `$.ui.view` for a
  handle not among the agents if it doesn't refuse it.
- `docs/status.md` (*A run's `session`*, which says such a run isn't
  clickable yet) and `docs/studio-plugins.md`, *The pane*.

**Out (do not do):**
- Any change to how a handle is recorded (0087's).
- Starting workers as desktop sessions (3708's choice).

## Implementation steps

1. Find what `$.ui.view` answers for an unknown id, in the mod's own
   runtime.
2. `canOpen` and `open`, then the pane tests.
3. The docs.

## Acceptance criteria

- [ ] A run whose `session` is a desktop session's id draws as one to
      open where `open_session_in` is listed, and a press opens it with
      `open_session_in`.
- [ ] A helper's run opens as before, with `$.ui.view`.
- [ ] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- Plugin: a run whose `session` isn't among the agents draws a button
  with `open_session_in` listed and none without it; a press calls
  `open_session_in` with that id.

## Completion notes

*(Filled in by the session that completes the ticket.)*
