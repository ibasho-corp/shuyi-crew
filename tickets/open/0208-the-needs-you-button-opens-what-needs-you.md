---
id: "0208"
title: "The \"needs you\" button above the message box opens the worker that needs you, the next one on each press, and says why when it can't"
type: bug
milestone: "0.3.1"
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: in-progress
blocked_by: []
nick_input: sign-off
completed:
---

# 0208 — The "needs you" button opens what needs you

## Context

Nick, 2026-12-23, in the desktop app, about the band above the message
box while 0199's worker waited for his sign-off:

> also the needs you button doesn't link to anything so I have to look
> in the studio to find the needs me

Why, read in `studio/hooks/register.tsx`:

- The button (key `needs`, in the `AbovePrompt` render) only calls
  `$.ui.open` on the Studio pane. With the pane already open that only
  sets its title again, so the press shows nothing.
- A desk on the map does more: its press goes through `press()`, which
  opens the worker (`$.ui.view`, else the app's split view) or leaves the
  line saying why it can't (0186). The button never got that.
- The toast "A question needs you: it is in the studio pane." names
  neither the piece nor a way to it.
- The words are "2 needs you" for more than one: the band and the
  terminal's pane here, and the Codex status line in `mcp.rs`, whose test
  expects "3 needs you". The map's room badge already says "need you"
  (`map.ts`).

**A press may still not reach the worker.** A helper that asks ends its
turn, and the app then drops it from `$.agent.list()` within seconds
(0097's Context), so the item that needs Nick is often the one that can't
be opened. Then the button must lead to the item in the pane and say why.

**0097 is not a blocker** (0.4.0: workers become real sub-sessions, with
an answer box). This ticket works with today's helpers. Once 0097 lands,
the same press opens the sub-session or its answer box, as the button
and the map share one path; whichever lands second keeps it one.

**Overlaps, no blockers:** 0179 (in flight) rebuilds the band's row in
`model.ts` and keeps this button's press as it is, so its pill's words
and width need the plural too; 0199 (in flight) and 0197 edit
`register.tsx`; 0173 changes the map's rooms. The second to land merges.
0051's needs-you card is later and separate.

Builds on 0046, 0086, 0096 and 0186.

## Nick input

**Sign-off:** in the desktop app, with the studio pane already open,
during a course:
1. One item needs you: press the button. Do you land on that worker, as
   when you click it on the map?
2. Two or more need you: does each press take you to the next one?
3. A worker that can't be opened: is its item easy to spot in the pane,
   and do the words say why?

Comment on any press that seems to do nothing, and on the words.

## Scope

**Touches:** `studio/hooks/register.tsx`, `studio/hooks/model.ts`, `studio/hooks/map.ts`, `studio/types/index.d.ts`, `studio/tests/pane.test.tsx`, `studio/tests/map.test.ts`, `crates/shuyi-crew/src/mcp.rs`, `docs/studio-plugins.md`, `CHANGELOG.md`

**In:**
- **One item:** the button does what a press on that item's desk does,
  through the same function, never a copy of it.
- **Several items:** each press goes to the next one, in the board's
  order (`runs`), and starts again after the last. "Next" is counted from
  the item the button last went to, even if that one no longer needs the
  user; an item that can't be opened takes its turn like any other. No
  list of choices: the map already is one, and a list would add a press
  to every answer.
- **An item that can't be opened:** the press opens the studio pane, and
  there the item is marked: a ring round its desk on the map that no
  other desk has (on the terminal, its dot in bold or inverse), with
  0186's line saying why. A toast says the same line, since the pane may
  be open already, scrolled, or have no room to be drawn. The mark comes
  and goes with that line. The draft that a failed opening leaves in the
  prompt box stays as on the map.
- **A count with no item:** the count is the larger of the items that
  need the user and the snapshot's `questions`. With no such item on the
  board, the press opens the pane and a toast says that a question waits
  but no piece on the map holds it.
- **The toast when a question arrives.** A toast takes no press (Claude
  Code 2.1.355's `$.ui.toast` takes a text and options for its time and
  place only), so it names the item, by its title or else its group, and
  points at the button, which leads there: "<name> needs you: press "1
  needs you" above the message box." If several arrive at once, it gives
  their number. The button's first press after that toast goes to the
  item it named, the first of them if several.
- **"1 needs you", "2 need you"** everywhere a count is said: the band's
  text and label, the terminal pane's line, the map's legend and hover
  words, and the Codex status line, from one function on each side. The
  state's own name stays "needs you".
- `docs/studio-plugins.md`, *Where it shows*, and a `CHANGELOG.md` line.

**Out (do not do):**
- Answering in the pane, sub-sessions, or keeping an ended helper
  openable: 0097.
- A question's card or its context: 3751, 0051.
- How wide the band's row is and what it drops: 0179.
- What counts as needing the user (the CLI's snapshot).
- Mobile, where the pane draws nothing.

## Implementation steps

1. `model.ts`: the count's words, and a pure function giving the next
   item that needs the user from the board and the last one gone to.
2. `register.tsx`: have `open()` and `press()` answer whether something
   opened. The band reads `agents` and `canSplit` as the pane does, so
   both use one `canOpen`. `$.ui.view` answers only the person's own
   press, so call it within the button's handler.
3. The mark: `Unopened` already holds the pressed `item`; the map draws
   its ring from that. Mark it for a press on the map too, so there is
   one rule. If the stored value's shape changes, change its `shape`.
4. The toast, `mcp.rs`, the docs.

## Acceptance criteria

- [ ] With one item that needs the user and a worker that opens, the
      button makes the same calls as a press on its desk and leaves the
      pane alone, whether the pane is open or closed.
- [ ] With three such items, four presses go to the first, second, third
      and first; when the last one gone to stops needing the user, the
      next press goes to the one after it.
- [ ] Where the worker isn't listed, wasn't recorded, isn't at work, or
      the app refuses to open it, the press opens the pane, marks that
      item's desk and no other, shows the line, and toasts it.
- [ ] No press of the button ends with nothing opened, nothing marked
      and nothing said, the count with no item included.
- [ ] The arrival toast names the item, and the button's next press goes
      to that item.
- [ ] No count above one says "needs you" in the pane, the band or the
      Codex status line.
- [ ] No id, handle, branch or path is in any drawn or toasted string.
- [ ] Nick signs off.
- [ ] The checks in `AGENTS.md` rule 9 pass, and `claude plugin test
      studio`.

## Tests required

- `pane.test.tsx`: the button's press on the desktop and the terminal
  for one item, three in turn, one answered between presses, each reason
  a worker can't be opened, and a count with no item; the arrival toast
  for one and for two, and the press after it.
- `pane.test.tsx`, as the guard: over boards with each kind of item that
  needs the user, a press of the button and one on that item's desk make
  the same opening calls.
- `map.test.ts`: the ring is on the marked desk only, and the legend and
  hover words for counts of 1 and 2.
- `mcp.rs`: the status line at 1 and 3.

## Completion notes

*(Filled in by the session that completes the ticket: what was done,
the choices a reader wouldn't expect, notes for Nick, a `Guard:` line,
and always a `Follow-ups:` line.)*
