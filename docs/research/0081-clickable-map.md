# 0081: a click on a worker on the studio map opens its session

Research for ticket 0081, 2026-12-17, in the desktop app's Code tab on
Windows 11: Claude Code 2.1.345, the app as 0046's spike had it (19.9903.1).
Nick asked, reviewing 0046's pane, to "click any of the little agents
themselves to open that session rather than a random button at the
bottom".

**The answer.** One invisible `Button` per worker, laid over the
animated map, placed by percentages of the map from the same layout that
draws it. A press opens that worker's conversation with `$.ui.view`. The
map keeps its animation at the screen's rate. The snapshot gains each
run's session, a key that is never drawn. Nick chose this way on
2026-12-17; the build is ticket [0086](../../tickets/open/0086-click-a-worker-on-the-studio-map-to-open-it.md).

How it was done: seven readers in parallel (a `Client` map, buttons over
the map, every other route in the mods API, where a run's session comes
from, what a click does per surface, the map's geometry, and a throwaway
mod), one verifier that re-read every claim the choice rests on, one
writer and one critic. Then four rounds of the throwaway mod on screen,
each result Nick's own. The mod was never committed. A claim marked
*unverified* was neither read in the types nor seen on screen.

## 1. What the mods API allows

From the types Claude Code 2.1.345 writes (`types/claude-code.d.ts`, read
2026-12-17), with their lines:

- **An `Svg` takes no press.** An interactive one is drawn in a sandboxed
  frame with no scripts and no event attributes; presses "go on an
  enclosing element" (19457-19466).
- **Nothing can enclose the animated map.** A card `Button` refuses an
  interactive `Svg` and an absolute Box (1616-1627). A `Client` takes no
  children (`ClientProps`, 2155-2208).
- **A `Client` cannot draw an `Svg`.** Its tree has the terminal's
  elements less `Client`, `Raster`, `Image` and `Progress` (2061), and the
  terminal's table is "the one without `Svg`" (5666). So a `Client` map is
  text cells, not the pixel workers.
- **An absolute Box paints over the siblings before it** (1350-1356). Its
  offsets count in cells (1364-1371); its width and height may be
  percentages (1426-1429).
- **`$.ui.view({ agentId })` puts an agent's conversation in view**, and
  only while it answers the person's own input; on the desktop "only a
  Button's press moves its window" (3547-3564, 23443-23452). A `Client`'s
  post is code, not a press, so it can't drive it.
- **No other route.** The desktop's right-click menu opens only on
  transcript rows (16170-16181), `ui.pointer` fires only for the Backdrop
  (6003-6009), and no event reports a link inside an `Svg` (23010).

## 2. Each way tried

On screen at the pane docked beside the chat, 90 columns wide (Nick,
2026-12-17). The hit at 40, 83 and 120 columns is the mod's own tests
(`claude plugin test`, trees, 2026-12-17) and the geometry of §3; 0086's
sign-off clicks all three widths on screen.

| Way | Frame rate | Hit at 40 / 83 / 120 columns | Hover | Terminal | VS Code | Verdict |
| --- | --- | --- | --- | --- | --- | --- |
| **A1. Invisible buttons over the animated map, placed by percentages** | the screen's rate: the map stays one interactive `Svg` (240 a second, 0046) | on screen at 90: every worker, once a button paints something (§2a); tests: each box on its worker at all three | the map's own hover text is lost under a button; a hover card replaces it | no map; each run's dot can be a button | the map as an image, no click | **chosen** |
| A2. The same buttons, placed by cell offsets | the screen's rate | on screen at 90: every worker took the click; at a guessed 17 px row the boxes sat below the workers, at 20 px on them | as A1 | as A1 | as A1 | works, but rests on a row's pixel height |
| B2. A transparent `Client` over the animated map | the screen's rate | on screen at 90: sized "100%" it heard only the map's top edge; sized in rows, every worker | its own label only | no map | no `Client` | can't open a worker: its click is a post, not a press |
| B1. A `Client` draws the map | its frame clock, rate not given | on screen: the most exact (Nick) | its own label | draws (the test kit's terminal run) | no `Client` | no: text cells only, "worst gfx" (Nick) |
| C. A row of buttons under the map | the screen's rate | exact | unchanged | the same buttons | the same buttons | the fallback Nick turned down in 0046 |

### 2a. What each round showed (Nick, on screen, 2026-12-17)

1. **Round 1** (a row guessed at 17 px).
   - A2: all six buttons took the click over the animated map. Across,
     each sat on its worker; down, each sat lower the further down the
     map it was, by about 1.17 times.
   - The calibration strip (a box 10 rows tall beside a bar of 170 px)
     read the same 1.17: a pane row is about 20 CSS pixels.
   - A1: only three of six took the click. Each A1 button hangs off an
     empty absolute Box spanning from the map's top-left to its worker,
     and a later one reaching past an earlier worker covered its button
     (bo's covered ada, di's cy, fu's ed): **an empty absolute Box takes
     the pointer**.
   - B2: sized `height="100%"`, the layer heard only the map's top edge.
     It showed that the desktop does run a `Client` inside a pane.
2. **Round 2** (a row of 20 px; A1's boxes painted farthest first; B2
   sized in rows).
   - The strip matched: **a desktop pane row is 20 CSS pixels**.
   - A1 and A2: every worker took the click, but only while the hit boxes
     were outlined. A card that paints nothing is drawn as its label
     alone (1623-1624), so only a small floating label took the click.
   - B2: a click anywhere on a worker registered.
   - The map's own hover text didn't show under a button.
   - `$.tool.list()` listed `mcp__ccd_window__open_session_in` (520 tools).
3. **Round 3** (four ways for a hit box to draw; a hover card; `$.ui.view`).
   - Outline: works, and covers the worker's name. A border in the color
     `transparent`: drew the same as the outline. A bare Box: only its
     floating label took the click. **A still `Svg` of one rect at
     `fill-opacity` 0.01**: the whole box took the click, with a faint
     tint; Nick: it "looks best".
   - The hover card showed, and covered the worker.
   - A pane button's `$.ui.view({ agentId })` opened a background helper's
     conversation in the app's Background tasks tab, a helper that had
     already finished. `$.ui.view({})` came back.
4. **Round 4**: the hover card one clear column right of the hit box, on
   one line. Nick: the gap is clear; the card never shares a border with
   the worker.

## 3. The map's geometry

Every worker's place is a pure function of the snapshot, in a viewBox
336 units wide (`studio/hooks/map.ts`). The pane gives the `Svg` a width
of `floor(bodyColumns × 7.5)` pixels, so one unit is that width over 336
on both axes. A worker's whole slot (one worker wide, from under the
room's name to its floor) is at least 25, 52 and 76 pixels wide at 40,
83 and 120 columns in the fullest fixture, wide enough for any of the
placements above. A worker's size has no floor: it shrinks as a room
fills, which 0086 tests with a crowded room.

Percentages need no pixel figure, so A1 holds if the app's font or zoom
changes a row's height. A2 would need the 20 px row, which is the app's,
not ours.

## 4. Which session is a run's

- **Today's workers are the conductor's background helpers** (the
  `conduct` skill starts them with the harness's sub-agent tool), and the
  conductor records each one's handle with `journal start <item>
  --session <handle>`: on the start event, a successor's as a `session`
  event, read back by `store::session_of` (`crates/shuyi-crew/src/store.rs`).
- **That handle opens with `$.ui.view`**, which takes the `id`
  `$.agent.list()` gives (types 193-201). That the handle the conductor
  passes is exactly that id is *unverified*: 0086 makes the skill say so
  and tests it.
- **`open_session_in` opens desktop sessions**, not helpers: its ids come
  from `start_session` or `list_sessions`. It is the second try, for a
  worker that is a session of its own; the app may ask the person first
  for one this session didn't start, and refuses an archived one.
- **Not these:** `$.session.id()` and a hook's `session_id` are the
  transcript's id, not the app's; the environment variable some builds
  set is undocumented.
- **3730's session handles add nothing here**: its addresses are for
  messages between sessions, not this.
- **The snapshot field:** `runs[].session`, the handle of the item's open
  start, `null` when there is none, when the run is idle (its session
  ended and a successor is due: opening it could resume a cut-off turn),
  or queued or landed. A key, never drawn, like `item`. 0080's `me` (the
  run of the worktree the command runs in) is a different field and
  stays as it is.
- **Only the conductor's chat can open a worker directly**, because the
  workers are its helpers. In another chat `$.ui.view` is denied, and the
  press falls back.

## 5. What a click does

- **Desktop:** `$.ui.view({ agentId })`, which opens the worker in the
  Background tasks tab (seen, §2a). On a deny, `open_session_in` with
  `split` when it is listed. Else the press drafts `open the session of
  <its title, else its group>` in the prompt box, for the person to send
  or not, never with an id in it.
- **Terminal:** no map (`Svg` is not on its table). Each run's dot can
  be a button doing the same; the viewed worker then takes the prompt's
  next Enter (3551-3552).
- **VS Code:** the map draws as an image with no hover and no click; a
  card button would draw as its label over it (1623). Its own list of
  running agents opens a worker.
- **Mobile:** no pane.
- A click answers no question and changes no level: those stay in the
  chat (0046's rule).

## 6. The recommendation, and Nick's decision

A1, with each hit box a still `Svg` rect at `fill-opacity` 0.01, the
boxes painted farthest first so none covers another, a hover card one
clear column from the worker, and `$.ui.view` then `open_session_in` then
a drafted line. Nick chose it on 2026-12-17 and asked for the build
ticket, ready to start: [0086](../../tickets/open/0086-click-a-worker-on-the-studio-map-to-open-it.md).

## Sources

- The `plugin-authoring` skill of Claude Code 2.1.345: `reference.md`,
  `examples/` and `types/claude-code.d.ts`, read 2026-12-17.
- The schemas of `mcp__ccd_window__open_session_in` and
  `mcp__ccd_session_mgmt__get_session`, read (never called) 2026-12-17.
- This repository at e04a7e6: `studio/hooks/{map,register,model}.ts*`,
  `crates/shuyi-crew/src/store.rs`, the `conduct` skill, tickets 0045,
  0046, 0080 and 3730, and [`3721-harness-plugins.md`](3721-harness-plugins.md) §4a.
- The throwaway mod's four rounds, on screen, Nick, 2026-12-17.
