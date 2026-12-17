---
id: "0081"
title: "Click a worker on the studio map to open its session, in place of the thread buttons under the map"
type: feature
milestone: "0.3.0"
model: opus-5.5 / gpt-6.1-sol
effort: high
status: todo
blocked_by: ["0046"]
nick_input: sign-off
completed:
---

# 0081 — Click a worker on the studio map to open its session

## Context

From Nick's review of 0046's pane (2026-12-17): "better UI/UX would be
to click any of the little agents themselves to open that session
rather than a random button at the bottom". 0046 draws the studio map
as one interactive `Svg`, which takes no press, so it puts one button
per open thread under the map, and a press puts `open the session of
<group>` in the chat (the spike found a mod can call the app's
`open_session_in`, but the snapshot names runs, not sessions).

Two pieces are missing:
- **A map that takes a click on a worker.** A mod's `Client` (a surface
  module of the plugin's own, on the desktop; the terminal draws one
  too, VS Code and mobile don't) gets pointer events with their
  position, so it can tell which worker was pressed. Whether a `Client`
  can draw the map's SVG at the screen's rate, as the `Svg` does, is
  this ticket's first check.
- **Which session is a run's.** `status --pane --json` (0045) names each
  run by its `item`, a key. To open a session directly the snapshot
  needs each run's session (the harness's id, as `journal start
  --session` records it, 3730's work). Without it, a click puts `open the
  session of <the run's title or group>` in the chat, as the thread
  buttons do.

Refinement beyond `pane-v4.html` is a new ticket (0046's *Nick input*):
this is that ticket. It touches the same drawing as 0080 (the amber
worker after a refused edit); whichever lands second keeps the other's.

## Nick input

**Sign-off:** Nick clicks workers on the map beside a fixture run and
says whether it opens what he expects.

## Scope

**Touches:** `studio/hooks/register.tsx`, `studio/hooks/map.ts`, `studio/hooks/`, `studio/tests/`, `crates/shuyi-crew-plan/src/pane.rs`, `crates/shuyi-crew/schemas/status-pane.v1.json`, `docs/status.md`, `docs/studio-plugins.md`

**In:**
- A spike: a `Client` that draws the map and reports which worker a
  click lands on, and its frame rate beside the interactive `Svg`'s.
- The map drawn so a click on a worker (and a hover, its title) works on
  the desktop; the terminal keeps its text form.
- A click on a worker opens that run's session where the snapshot names
  it and the harness lets a mod do so (`open_session_in`), and otherwise
  puts `open the session of <the run's title or group>` in the chat. The
  thread buttons under the map go once a click on either talking
  worker does the same.
- The snapshot names each run's session where the journal knows it (a
  key, never drawn).

**Out (do not do):**
- Answering a question or changing the level from the map: those stay in
  the chat (0046's rule).
- The amber worker after a refused edit (0080).

## Implementation steps

1. The `Client` spike, recorded in `docs/research/3721-harness-plugins.md`
   §4a.
2. Each run's session in the snapshot.
3. The clickable map, its tests, and the thread buttons' removal.

## Acceptance criteria

- [ ] A click on a worker opens its session, or puts `open the session of
      <its title or group>` in the chat; nothing else changes in the store.
- [ ] The map still plays at the screen's rate and stays within its size
      limit at the largest fixture.
- [ ] Nick signs off the click on a fixture run.
- [ ] The checks in `AGENTS.md` rule 9 pass, and `claude plugin test
      studio`.

## Tests required

- A plugin test: a click at a worker's place sends its session's open, or
  its words to the chat.
- The snapshot's session per run, with and without a known session.

## Completion notes

*(Filled in by the session that completes the ticket.)*
