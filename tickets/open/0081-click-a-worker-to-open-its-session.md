---
id: "0081"
title: "Research: how a click on a worker on the studio map can open that run's session"
type: research
milestone: "0.3.0"
model: opus-5.5 / gpt-6.1-sol
effort: high
status: in-progress
blocked_by: ["0046"]
nick_input: decision
completed:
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

- [ ] The report says, for each way tried, the frame rate, whether a click
      lands on the right worker at three pane widths, and what the
      terminal and VS Code draw, each with its date.
- [ ] It recommends one way, and the build ticket for it is written.
- [ ] Nick decides which way.
- [ ] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- None: research. The build ticket names its tests.

## Completion notes

*(Filled in by the session that completes the ticket.)*
