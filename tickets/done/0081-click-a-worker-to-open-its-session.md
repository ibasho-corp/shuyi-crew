---
id: "0081"
title: "Research: how a click on a worker on the studio map can open that run's session"
type: research
milestone: "0.3.0"
model: opus-5.5 / gpt-6.1-sol
effort: high
status: done
blocked_by: ["0046"]
nick_input: decision
completed: 2026-12-18
---

# 0081 — Research: click a worker on the studio map to open its session

## Context

From Nick's review of 0046's pane (2026-12-17): "better UI/UX would be
to click any of the little agents themselves to open that session
rather than a random button at the bottom". He dropped 0046's thread
buttons and asked for research on how to make the clickable map work.

What 0046 found and built: the studio map is one interactive `Svg`
(CSS and SMIL animation at the screen's rate, hover titles), and an
`Svg` takes no press. A mod can call the desktop app's
`open_session_in`, but the pane's snapshot (`status --pane --json`,
0045) names each run by its `item`, a key, not by its session. The
spike's results are in `docs/research/3721-harness-plugins.md` §4a.

The questions:
- **A press on a worker.** A mod's `Client` (a surface module of the
  plugin's own; the desktop and the terminal draw one, VS Code and
  mobile don't) gets pointer events with their position. Can a `Client`
  draw the map's SVG with its animation at the screen's rate, and tell
  which worker a click lands on? Or do buttons laid over the map
  (`position: "absolute"` Boxes, card `Button`s with a still `Svg`)
  line up with the workers on every pane width? What else does the
  mods API offer?
- **Which session is a run's.** Where does the session's id come from
  (`journal start --session`, 3730's session handles), and what may the
  snapshot carry of it (a key, never drawn)?
- **What a click does.** Open the session (`open_session_in`, and when
  the app asks the user first), else put `open the session of <its title
  or group>` in the chat; and on the terminal, which has no map.

## Nick input

**Decision:** once the research reports, which way the map takes a
click, and whether the build ticket it writes starts.

## Scope

**Touches:** `docs/research/0081-clickable-map.md`, `docs/studio-plugins.md`, `tickets/open/`

**In:**
- A throwaway mod (never committed) in the desktop app that tries each
  way, on a fixture: frame rate, hit accuracy at several pane widths,
  hover, what the terminal draws.
- `docs/research/0081-clickable-map.md`: each way, what it costs, a
  recommendation; the design page's *The pane* names it.
- The build ticket for the recommended way, with the snapshot's session
  field if it needs one.

**Out (do not do):**
- Building it, or changing the snapshot: the build ticket does.
- Answering a question or changing the level from the map: those stay
  in the chat (0046's rule).

## Implementation steps

1. The throwaway mod: a `Client` map, and buttons over a still map.
2. Where a run's session id can come from.
3. The report, the recommendation, the build ticket.

## Acceptance criteria

- [x] The report says, for each way tried, the frame rate, whether a click
      lands on the right worker at three pane widths, and what the
      terminal and VS Code draw, each with its date. (On screen at the
      docked pane's 90 columns; at 40, 83 and 120 by the throwaway mod's
      tests and the map's geometry. 0086's sign-off clicks all three
      widths on screen.)
- [x] It recommends one way, and the build ticket for it is written.
- [x] Nick decides which way.
- [x] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- None: research. The build ticket names its tests.

## Completion notes

Wrote [`docs/research/0081-clickable-map.md`](../../docs/research/0081-clickable-map.md):
what the mods API of Claude Code 2.1.345 allows, each way tried, four
rounds of a throwaway mod on screen with Nick (never committed), the
map's geometry, where a run's session comes from, and what a click does
per surface. *The pane* in `docs/studio-plugins.md` now says how a click
opens a worker and names the report.

Nick chose, on 2026-12-17, invisible buttons over the animated map: a
card `Button` holding a still `Svg` rect at `fill-opacity` 0.01 on each
worker, placed by percentages of the map, a hover card one clear column
from the worker, and a press that opens the worker with `$.ui.view`.
He asked for the build ticket ready to start: 0086, with no
`blocked_by`; `work-ticket`'s overlap check holds it until 0080 lands,
whose files it shares.

What a reader may not expect:
- The ticket asked how to open a run's *session*; today's workers are
  the conductor's background helpers, not sessions of their own, so the
  click opens a helper's conversation with `$.ui.view` (seen on screen),
  and `open_session_in` is only the second try.
- A `Client` can draw no `Svg`, so a `Client` map was dropped from the
  types, before the screen.
- On screen: a desktop pane row is 20 CSS pixels; an empty absolute Box
  takes the pointer; a card that paints nothing is drawn as its label.

Recording a session handle from a session the user started, and
starting workers as desktop sessions, are named in 0086's Out, for
tickets of their own when it is built.

Follow-ups: 0086 (the build).
