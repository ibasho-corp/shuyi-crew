---
id: "0099"
title: "\"How much I ask you\" is a real slider: its bar is the control, its knob shows the level in force, and with none set it shows the default, director, which the user can change"
type: feature
milestone: "0.3.0"
model: opus-5.5 / gpt-6.1-sol
effort: medium
status: in-progress
blocked_by: []
nick_input: sign-off
completed:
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

- [ ] The section is one slider: track, stops and a knob on the level in
      force; no row of buttons under it.
- [ ] With no level set, the knob is on Director, marked as the default.
- [ ] A press anywhere on the bar puts "Set the level to <nearest
      stop>." in the chat, at about 40, 83 and 120 columns.
- [ ] A test fails if the buttons and the drawn stops ever differ.
- [ ] Nick signs off.
- [ ] The checks in `AGENTS.md` rule 9 pass, and `claude plugin test
      studio`.

## Tests required

- Map: the slider's layout places each stop and the knob; the knob on
  the level set, else on Director; no word leaks an id or a path.
- Plugin: a press on each segment puts that stop's words in the chat;
  the default line shows with `level: null`; the buttons' places match
  the drawn stops at three widths.

## Progress

Coordinated: told 0098 (`local_b5b0c020-4b7e-4b71-bedd-1c010dd201cc`) and 0096 (`local_335af73c-aefd-43a3-a5fa-d5af7ae917cb`) before the first edit
Coordinated: 0096 (`studio/hooks/register.tsx`, `studio/tests/pane.test.tsx`, `docs/studio-plugins.md`, separate spots: 0096 lands first, 0099 lands second and merges `origin/main` before its push; a text merge, no draft)

## Completion notes

*(Filled in by the session that completes the ticket.)*
