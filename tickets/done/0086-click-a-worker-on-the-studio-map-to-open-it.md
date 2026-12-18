---
id: "0086"
title: "A click on a worker on the studio map opens that worker: the snapshot names each run's session, and the desktop pane lays an invisible button over each worker"
type: feature
milestone: "0.3.0"
model: opus-5.5 / gpt-6.1-sol
effort: high
status: done
blocked_by: []
nick_input: sign-off
completed: 2026-12-18
---

# 0086 — Click a worker on the studio map to open it

## Context

Nick, reviewing 0046's pane on 2026-12-17: "better UI/UX would be to
click any of the little agents themselves to open that session rather
than a random button at the bottom". 0081 researched how, tried each way
on screen with Nick, and he chose this one on 2026-12-17
([`docs/research/0081-clickable-map.md`](../../docs/research/0081-clickable-map.md)).

What 0081 found (Claude Code 2.1.345, the desktop app's Code tab):

- The map is one interactive `Svg`, which takes no press, and nothing
  can wrap it. A `position: "absolute"` Box after it paints over it and
  may hold `Button`s, and a press on one fires over the animated map.
- An empty absolute Box takes the pointer, so a Box that reaches past
  another worker hides that worker's button.
- A card `Button` that paints nothing is drawn as its label alone. A
  card holding a still `Svg` of one rect at `fill-opacity` 0.01 takes
  the press over its whole box, with a faint tint: the look Nick chose.
- A button covers the map's own hover text, so a hover card replaces it.
  Nick: the card never shares a border with the worker.
- Today's workers are the conductor's background helpers. A pane
  button's `$.ui.view({ agentId })` opens a helper's conversation in the
  app's Background tasks tab, even one that has finished. Only a
  `Button`'s own press may do that on the desktop.
  `mcp__ccd_window__open_session_in` is on a mod's tool list, and opens
  only desktop sessions.
- A desktop pane row is 20 CSS pixels and a column about 7.5.

0080 adds `me` to the same snapshot (draft PR #90). Its files overlap
this ticket's, so `work-ticket`'s overlap check holds this one until it
lands. This ticket leaves `me` as it is.

**Ready on landing:** Nick chose this way in 0081 on 2026-12-17 and
asked for this ticket ready to start; 0081's research is all it needed.

## Nick input

**Sign-off:** in the desktop app, open the studio pane in the chat that
runs the workers. Make the pane narrow, middle and wide (about 40, 83
and 120 columns) and click each little worker. Comment on: does the
click open the worker you clicked; does anything show over the workers;
does the hover card read right and stay clear of the worker.

## Scope

**Touches:** `crates/shuyi-crew-plan/src/pane.rs`, `crates/shuyi-crew/src/status.rs`, `crates/shuyi-crew/schemas/status-pane.v1.json`, `crates/shuyi-crew/tests/*.rs`, `docs/status.md`, `docs/studio-plugins.md`, `studio/skills/conduct/SKILL.md`, `studio/hooks/map.ts`, `studio/hooks/model.ts`, `studio/hooks/register.tsx`, `studio/types/index.d.ts`, `studio/tests/`

**In:**
- **The snapshot names each run's session.** Each run of `status --pane
  --json` gains `session`: the journal's handle for the item's open
  start (`store::session_of`). It is `null` when there is none, when
  the run is idle (`store::idle`: its session ended and a successor is
  due; opening it could resume a cut-off turn), and when the run is
  queued or landed. A key, never drawn, like `item`. Required and
  nullable in `status-pane.v1.json`, and part of the digest.
  `docs/status.md` says all of this.
- **The handle is the one the mod can open.** The `conduct` skill (both
  copies, which a test keeps the same) says the handle it records is
  the sub-agent tool's own id: in Claude Code, the Agent tool's
  `agentId`, the `id` `$.agent.list()` gives.
- **One layout for the drawing and the clicks.** `map.ts` gains a pure
  `placeMap(snapshot)`: each room's box and, for each worker at a desk,
  its `item`, its body, its emote and its hit area, the worker's whole
  slot (one worker wide, from under the room's name to the room's
  floor). `mapSvg` and `worker()` draw only from it. `hitMap(snapshot)`
  is its workers' `{ item, hit }`.
- **The desktop map takes a click.** On the desktop only, the map's
  `Svg` sits in a Box exactly its size. After it, for each hit area
  whose run's `session` is among `$.agent.list()`'s ids, an absolute
  Box placed by percentages of the map holds one plain card `Button`:
  a still `Svg` of one rect at `fill-opacity` 0.01, the hit area's size,
  labelled with the run's title and keyed by its `item`. The Boxes are
  painted farthest from the map's top-left first, so none covers
  another worker's button.
- **What a press does** (`open(run)` in `register.tsx`): first
  `$.ui.view({ agentId: run.session })`. On a deny, if `$.tool.list()`
  has `mcp__ccd_window__open_session_in`, that with `{ session_id,
  target: "split" }`. Otherwise, or when that refuses or fails,
  `$.prompt.fill` drafts `open the session of <its title, else its
  group>` in the prompt box. The session's id is never in any text.
- **Hover.** Beside each button, in the same keyed Box and never inside
  the card, a card hidden until hover shows the worker's words (its
  title and state, as its map title says). It sits one clear column
  from the hit area, on one line, and never shares a border with the
  worker.
- **Terminal.** Each run's dot in the pane is a plain `Button` that opens
  its worker the same way. A toast says how to go back to the
  conductor, because the viewed worker takes the prompt's next Enter.
- **VS Code and mobile:** unchanged. VS Code would draw a card button as
  its label over the map, so the map stays unclickable there.
- `docs/studio-plugins.md`, *The pane*: the map opens a worker on a
  click, and how.

**Out (do not do):**
- Recording a session handle from a session the user started
  (`work-ticket`'s `journal start` with `--session`): it needs a check
  that the session is not a helper, or a helper could overwrite its
  conductor's handle. Write it as a ticket of its own.
- Starting workers as desktop sessions instead of helpers: the
  `conduct` skill's choice (3708).
- Making landed crates or queued runs clickable.
- Answering a question or changing the level from the map: those stay
  in the chat (0046's rule).
- Any store change from a click.

## Implementation steps

Order matters: the snapshot first, so the mod's fixtures carry the
field; the layout split before the buttons, so the guard holds the
drawing still while the clicks are added.

1. `session` in the pane snapshot, its schema, `docs/status.md` and the
   CLI's tests. The `conduct` skill's sentence on the handle; check on
   one conducted run that the journal's handle equals `$.agent.list()`'s
   `id`.
2. `placeMap` and `hitMap` in `map.ts`. The drawing must not change: the
   existing map tests stay green as they are. Add the guard test.
3. The buttons and `open(run)` in `register.tsx`, the hover card, and
   the mod's tests.
4. The terminal's dot `Button`s.
5. The docs, then Nick's sign-off. If percentage placement misses on
   screen at a width, place each hit area by cell offsets instead:
   across from `bodyColumns`, down from the 20 px row 0081 measured. Say
   which in the completion notes.

## Acceptance criteria

- [x] `status --pane --json` gives each open run the handle its
      `journal start --session` recorded, and `null` for an idle,
      queued or landed run and for a run with no handle.
- [x] Every worker the map draws at a desk has a hit area from the same
      layout that drew it, and a test fails if the two ever differ.
- [x] On the desktop, a click on a worker opens that worker at about 40,
      83 and 120 columns, and the map keeps its animation.
- [x] A worker that can't be opened puts `open the session of <title or
      group>` in the prompt box, never its id.
- [x] The hover card shows the worker's words and never shares a border
      with the worker.
- [x] On the terminal, a press on a run's dot opens its worker. VS Code
      draws the map as before.
- [x] No session id appears in anything the pane draws or says.
- [x] Nick signs off.
- [x] The checks in `AGENTS.md` rule 9 pass, and `claude plugin test
      studio`.

## Tests required

- CLI: the pane snapshot's `session` for a run started with
  `--session`, after a successor's handle (the latest wins), for an idle
  run (`null`), for a queued and a landed run (`null`), and for a start
  with no handle (`null`). The schema test passes with the new required
  field.
- **Guard (one source for the drawing and the clicks):** for the SKETCH,
  LARGEST and NO_GOAL fixtures and a crowded room, read every worker's
  `<use>` x, y, width and height out of `mapSvg`, in order, and check
  they equal `placeMap`'s bodies after the drawing's rounding. The count
  equals the runs at desks. Every hit area lies inside the map and its
  room, holds its worker's body and emote, and overlaps no other.
  Moving a worker without its hit area, or the reverse, fails it.
- A plugin test at `bodyColumns` 40, 83 and 120: the desktop pane draws
  one keyed `Button` per run whose session `$.agent.list()` holds, none
  for one it doesn't or a run with no session, and no buttons over the
  map on VS Code or the terminal. Each button's placement equals
  `hitMap` scaled to the map, and no Box placing one covers another
  worker's hit area.
- A plugin test of `open(run)`: a press calls `$.ui.view` with the run's
  session. On a deny it calls `open_session_in` when listed. When that
  is absent or refused it fills `open the session of <title>` (the group
  when there is no title).
- A plugin test of the hover card: drawn hidden, beside its button and
  outside the card, with a column between it and the hit area.
- A plugin test on the terminal: a press on a run's dot calls
  `$.ui.view` with its session.
- A privacy test: across the drawn tree, the SVG markup, alts, labels,
  hover cards, toasts and the drafted text, no run's `session` string
  appears.

## Completion notes

**What was done.**
- **The snapshot.** Each run of `status --pane --json` carries `session`
  (required, nullable, in the digest). The rule is the planner's
  (`pane.rs`): the CLI hands each item its open start's handle
  (`store::session_of`) and whether it is idle (`store::idle`), and the
  planner keeps the handle only for a run with a start open that isn't
  idle, queued or landed. The `conduct` skill says the
  handle is the sub-agent tool's own id, the Agent tool's `agentId`.
  That this is `$.agent.list()`'s `id` is the types' own word (Claude
  Code 2.1.345, `AgentCallRecord.agentId` and `AgentInfo.id`); a
  conducted run's check on screen is part of Nick's sign-off.
- **One layout.** `placeMap` places each room, and each worker's body,
  emote and hit area (its slot, from under the room's name to two units
  above the room's bottom edge, inside its border); `mapSvg` draws only
  from it, and `hitMap` is its workers' hit areas. The map's existing
  tests passed unchanged after the split. Guard: the layout test reads
  every worker's `<use>` and emote out of `mapSvg` and checks them
  against `placeMap`, for the sketch, the largest board, no goal and a
  crowded room of twelve.
- **The clicks.** On the desktop the map's `Svg` sits in a Box its own
  size (`alignSelf: flex-start`). Over it go one absolute Box per
  openable worker, from the map's top-left to the far corner of its hit
  area in percentages, painted lower row first, then right to left
  (`hitButtons`, pure, in `map.ts`), and in it a keyed Box holding the
  plain card `Button` (a still `Svg` rect at 0.01 opacity) and the
  hidden hover card. A press runs `open(run)`: `$.ui.view`, else
  `open_session_in` with `split` when listed, else
  `$.prompt.fill("open the session of <title, else group>")`. The
  terminal's dots for an openable run are buttons, with a toast on how
  to come back.
- **Placement: by percentages** (step 5), as 0081 chose; whether they
  land at 40, 83 and 120 columns on screen is Nick's sign-off.

**Choices a reader wouldn't expect.**
- The ids of `$.agent.list()` are kept in a `$.state` value, `agents`,
  read again with the snapshot (on the timer and at each turn's end),
  not called while drawing, so the pane redraws when they change.
- The hover card says the map's own words for the worker and its state's
  legend words ("Cascaded shadows: after lighting finishes the shared
  shader · waiting"). It sits right of the worker, or left where the
  map's right edge leaves too little room, one clear column past the
  worker's slot. Not on one line, as Scope says: on screen (Nick,
  2026-12-18) one line ran off a narrow pane, so the card is as wide as
  its words or as the room the map leaves on its side, whichever is
  less (12 columns at the least), and its words wrap.
- A Box takes only whole percentages (`/^\d{1,3}%$/`, the harness's
  check), so each span is rounded down to one and its card is cut back
  by what that takes off: the button stays inside its worker's slot,
  short of its far edges by under 1% of the map.
- `CHANGELOG.md` has the `session` line (0071), though Scope's Touches
  didn't name it.

**The plugin test, locally.** This machine's Claude Code is 2.1.291, which
refuses the hooks module on `main` too (as 0080 found) and has no
`ui.view` event at all. So locally the map tests run (15 pass, the guard
and `hitButtons` included), and the pane tests (buttons at three widths,
`open`, the hover card, the terminal's dots, privacy) run in CI's
`studio` job at 2.1.345.

Coordinated: told 0084 (`local_0ebd80b7-8f07-49ff-8d50-033172eb7388`) before the first edit
Coordinated: 0084 (`crates/shuyi-crew/tests/*.rs`: 0084 adds its own test files, 0086 only `tests/status.rs`; 0084 lands first, 0086 after, merging `origin/main`)
Coordinated: waited for 0080 to land (merged 0db25fdc7fb09e2698bd80b610a12791e88efd0d), told the peers again

**Nick's sign-off** (2026-12-18), on a preview of this branch's pane in
his desktop app (a throwaway mod over a scratch board, four idle helpers
recorded as its runs' sessions): a click opens the worker clicked, in the
Background tasks tab, at about 40, 83 and 120 columns; the hover card
reads right and stays clear of the worker. He asked that it not cut its
words off in a narrow pane, so it wraps (above). He asked why a
needs-you and a snag piece with no session draw as a worker that takes no
click. They are the conductor's: it asks an item's question in its own
chat before any worker starts, and lands after the worker's session has
ended. He chose that the conductor only start tracks, each piece that
needs him or hits a snag owned by a live session the map opens, and an
empty desk only for the moments between sessions: ticket 0089.

Follow-ups: 0087 (a session the user started records its own handle, and a helper never takes its conductor's place); 0089 (the conductor only starts tracks: a piece that needs the user or hits a snag is owned by a live session the map opens; an empty desk between sessions).
