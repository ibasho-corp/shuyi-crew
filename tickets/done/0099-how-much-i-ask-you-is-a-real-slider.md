---
id: "0099"
title: "\"How much I ask you\" is a real slider: its bar is the control, its knob shows the level in force, and with none set it shows the default, director, which the user can change"
type: feature
milestone: "0.3.0"
model: opus-5.5 / gpt-6.1-sol
effort: medium
status: done
blocked_by: []
nick_input: sign-off
completed: 2026-12-19
---

# 0099 — "How much I ask you" is a real slider

## Context

Nick, on the studio pane during 0089's sign-off course (2026-12-18): "I
really want the bar to be a real slider, not 4 buttons at the bottom of
a bar", and "it should probably ideally have some kind of overridable
default, rather than no default as is".

Today (0046) the section is a still `Svg` of a bar with four coloured
stops (`sliderSvg`, `studio/hooks/map.ts`), and under it a row of four
text `Button`s, Engineer, Designer, Director and One-shot
(`studio/hooks/register.tsx`). A press puts "Set the level to <stop>."
in the chat as the person's own words, and the line under it says "No
level is set yet." while the snapshot's `level` is `null`, which it is
until 3710 builds the level.

**The default is decided:** 3710 reads a project with no level set as
`director`, its recommended level (3710's acceptance: "A
`shuyi-crew.ron` with no `control` reads as `director`"). So the slider
shows `director` while none is set, marked as the default, and the user
changes it.

**What the engine offers** (Claude Code 2.1.352's types): no slider
element. An `Svg` takes no press, so 0086 laid near-invisible card
`Button`s over the map, placed from the same layout the map is drawn
from, with a test that fails if the two differ. The same way works for
the bar: a press anywhere on it picks the nearest stop. A drag works only
if the engine offers one; else a press it is.

## Nick input

**Sign-off:** open the pane on the desktop at about 40, 83 and 120
columns. Does the bar read as a slider, with its knob on the level in
force? With no level set, does it show Director as the default? Does a
press anywhere on the bar move the knob to the nearest stop and put your
choice in the chat?

## Scope

**Touches:** `studio/hooks/map.ts`, `studio/hooks/register.tsx`, `studio/hooks/model.ts`, `studio/tests/`, `docs/studio-plugins.md`

**In:**
- **The bar is the control.** One `Svg` slider: a track, the four stops
  in their colours with their labels on it, and a knob on the level in
  force. No separate row of buttons.
- **The default.** With the snapshot's `level` `null`, the knob sits on
  Director and the line under it says it is the default and how to
  change it; a level that is set shows as set.
- **A press picks the nearest stop.** Near-invisible card `Button`s over
  the bar's four segments, placed from the same layout as the drawing
  (0086's way), each putting "Set the level to <stop>." in the chat as
  the person's words. A drag if the engine has one; the completion notes
  say which.
- The terminal shows the level in force (or the default) as text, and
  its four stops as before.
- `docs/studio-plugins.md`, *The pane*.

**Out (do not do):**
- Storing the level, or what each level asks: 3710 and 3712.
- A press that changes the state itself rather than putting words in the
  chat (the studio's rule since 0046).

## Implementation steps

1. The slider's layout as one pure function, which both the drawing and
   the buttons read.
2. The knob and the default line.
3. The buttons over the bar, and a guard test that they and the drawing
   agree.
4. The docs; Nick's sign-off.

## Acceptance criteria

- [x] The section is one slider: track, stops and a knob on the level in
      force; no row of buttons under it.
- [x] With no level set, the knob is on Director, marked as the default.
- [x] A press anywhere on the bar puts "Set the level to <nearest
      stop>." in the chat, at about 40, 83 and 120 columns.
- [x] A test fails if the buttons and the drawn stops ever differ.
- [x] Nick signs off.
- [x] The checks in `AGENTS.md` rule 9 pass, and `claude plugin test
      studio`.

## Tests required

- Map: the slider's layout places each stop and the knob; the knob on
  the level set, else on Director; no word leaks an id or a path.
- Plugin: a press on each segment puts that stop's words in the chat;
  the default line shows with `level: null`; the buttons' places match
  the drawn stops at three widths.

## Completion notes

The section is one slider. One `Svg`, as wide as the map, draws the
track, the four stops' rings in their colours with their labels, and,
with the snapshot's `level` null, a dashed ring and "default" on
Director (`levelInForce`, `DEFAULT_LEVEL`), with the line under it
saying it is the default and how to change it (`levelLine`). A level
that is set shows as set. `sliderLayout` is the one pure layout the
drawing and the knob read.

**A drag, not buttons.** The engine has a pointer drag: a `Client`
region (`onPointer`, down, move, up). Built first the ticket's way, with
near-invisible buttons over each quarter of the bar, Nick's review on a
preview was that it was still four buttons, and he asked for a knob that
drags and sets the level on release, with no Enter. So on the desktop
the knob is a `Client` (`studio/hooks/knob.tsx`) over the drawing,
which has no knob of its own there: it draws the knob and the track's
fill up to it, in the colour of the stop it is nearest, in pieces that
stop short of each ring, following the pointer frame by frame (the pane
doesn't redraw while the pointer is held, so a hook-drawn knob only
moved on release). Let go, or press anywhere on the bar, and it snaps to
the nearest stop and posts it; the `ui.message` hook puts "Set the level
to <stop>." in the chat. A drop isn't a press the engine counts as the
person's act, so those words go in `asUser` with no `consent`, and the
transcript names the plugin: Nick chose that over a line drafted for him
to send. A drop on the level in force says nothing, and drops made while
a turn runs replace one another (`choose`), after Nick saw six queue up.
Shaped with Nick on a preview mod over eleven rounds; the knob's place
is measured on his desktop: a cell is 7.54 CSS pixels to the region
(`CELL_PX`, from ticks that drifted 0.54% at 7.5), a row 21, a glyph's
centre 10.5 below its row's top.

The guard: `knobProps` hands the region each stop's centre from
`sliderLayout`, and tests fail if those and the rings the drawing draws
ever differ, at 240, 622 and 900 pixels and in the pane at 40, 83 and
120 columns.

VS Code has no `Client`, so its drawing keeps the knob and the stops are
a row of buttons under it; the terminal shows the level in force (or
the default) as text and its four stops as buttons.

**Nick's sign-off** (2026-12-18/19), on a preview of the slider in his
desktop app at 75 columns: "slider seems good to me now", after the
knob's size, height, fill and gaps were tuned to his screenshots. The
preview's presses and drops reached the chat each time.

**The plugin test, locally.** This machine's Claude Code is 2.1.291,
which refuses the hooks module on `main` too (as 0086 and 0089 found).
Locally the map tests run (18 pass, the knob's guard included); the pane
tests (the default line, the knob's props against the drawn rings at
three widths, a drag and a press through `ui.pointer`, a drop on the
level in force, VS Code's and the terminal's stops) run in CI's
`studio` job.

Next-id reserved 0104 for this branch by a second run; it is unused.

Coordinated: told 0098 (`local_b5b0c020-4b7e-4b71-bedd-1c010dd201cc`) and 0096 (`local_335af73c-aefd-43a3-a5fa-d5af7ae917cb`) before the first edit
Coordinated: 0096 (`studio/hooks/register.tsx`, `studio/tests/pane.test.tsx`, `docs/studio-plugins.md`, separate spots: 0096 lands first, 0099 lands second and merges `origin/main` before its push; a text merge, no draft), merged 3213164a7ebf27d6eb6aa79e03809adc0942e167

Follow-ups: 0103 (a press on the terminal's or VS Code's stops, which awaits its words, passes the engine's ten seconds while a turn runs).
