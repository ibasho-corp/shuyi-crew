---
id: "0227"
title: "The map draws a room only while it has a desk, and two workers that talk each have one small speech bubble at their own desk, never lines and bubbles across the map"
type: bug
change: feature
milestone: "0.4.0"
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: done
blocked_by: []
nick_input: sign-off
completed: 2026-12-28
---

# 0227 — No empty room, and a talking worker's bubble at its own desk

## Context

**It holds 0.4.0, so it says `change: feature`** (`tickets/README.md`,
*Releases*): the lines and bubbles come with 0167, which is unreleased, so
0.4.0 would be the first release to show them.

Nick, 2026-12-25, on the live pane of the course "Release 0.4.0" (four
workers, 19 pieces in four groups):

> the speech bubbles are not helpful as is and why are empty rooms still
> showing

Then, asked about the bubbles:

> no, I mean, their placement is nonsensical, why are there more bubbles
> than workers

On the first preview, where a worker's desk had a mark with the count of
its unread messages, he approved the rooms ("ok the rooms are fixed") and
wrote:

> idk, it would be better to adjust their placement and layout and styling
> so they're less ridiculous

> what does unread msgs mean like unread to the agent or unread to me

A number reads as a notice for him, and it is the agents' own mail. So the
map says that two workers talk, with no count and no "unread".

On the bubbles that replaced the counts:

> maybe u can hover over a worker w a bubble to see the lines again...

On the first build of those lines, one drawing in a hover group
(`hover.scope`), which the app never showed:

> dont see lines

On the second, whose lines the app shrank to the worker's own desk, with a
label shrunk too small to read:

> hovering looks terrible

On the pictures of the third, where hovering drew a square round each
partner's bubble:

> the boxes around the conversation bubbles look stupid otherwise it looks
> ok

Why, in `studio/hooks/map.ts`:

- **Empty rooms.** 0156 hid only a group with no piece at all, and 0173
  took the desks of pieces that only wait, but kept their room as a name
  and a line of counts, stretched to its row's height. "Hands-free
  merging" (5 waiting) and "Keeping track" (4 waiting, 1 landed) were big
  empty boxes.
- **Bubbles.** The map draws a dashed line and a bubble per pair of runs
  with unread messages, between their rooms. Until 0167 the CLI sent no
  pair, so nobody had seen it with real ones: that night six pairs among
  four workers and a run not started (3752). The bubbles sat between
  rooms, over titles and each other, at no one's desk.

It repairs what 0156, 0173 and 0167 left. 0156's and 0173's fixes didn't
hold: their tests asked for a piece in the room, not for a desk.

## Nick input

**Sign-off:** look at the studio pane while a course runs. Every room has
someone or something at a desk; two workers that talk each have a small
speech bubble beside their own head, and hovering one shows lines to the
workers it talks with, which go as the pointer leaves.

## Scope

**Touches:** `studio/hooks/map.ts`, `studio/hooks/model.ts`, `studio/hooks/register.tsx`, `studio/tests/map.test.ts`, `studio/tests/pane.test.tsx`, `studio/tests/fixtures.ts`, `docs/studio-plugins.md`, `studio/README.md`, `changelog/0227.md`

**In:**
- A room only for a group with a desk (`atDesk`: a live worker, or a piece
  that needs the user). The other rooms take the space. With no desk
  anywhere the ring stands alone.
- What a hidden room said stays: what waits in the legend and "Up next",
  what landed in the ring, every group in the map's alt text.
- At rest, no line and no bubble between desks. Where both runs of a thread have a
  live worker at a desk, each of the two has one speech bubble with three
  dots, in the map's pixel art, its tail at the worker, clear of its
  screen, its room's name and its state's mark, inside its own desk's
  area. A thread to a run without a worker at a desk draws nothing. The
  bubble bobs gently and moves nothing.
- On the desktop, while the pointer is on a worker with a bubble, a line
  from its desk to each worker it talks with and to no other, over no
  title, worker, mark, crate or the ring, drawn by the app's own hover: no
  hook, no poll and no call of Shuyi Crew. In place of its hover card it has
  a small card with its name and state, over nothing that is drawn.
- Nothing round a bubble: no frame, at rest or hovered.
- Six room colours and icons where there were four, so the fifth and the
  sixth group don't repeat the first two.
- The legend's "talking to each other", only while a bubble is drawn.
- No count of messages and no "unread" on the map or in its legend.

**Out (do not do):**
- What the messages say.
- Any change to the CLI or its snapshot.

## Implementation steps

1. `rooms` keeps the groups with a desk; the layout of a room without one
   goes.
2. The bubble is placed by `placeMap` with the worker, and drawn and
   explained from there; the threads' drawing and their room over the map
   go.

## Acceptance criteria

- [x] No room without a desk, in any mix of states, and every group with a
      desk has its room.
- [x] With no desk anywhere the ring stands alone, centred.
- [x] At most one bubble a worker, at its own desk, never more bubbles
      than workers drawn and never one alone, with several pairs talking
      at once and some of them to a run without a desk.
- [x] A hovered worker's lines are exactly its pairs, a desk at both ends;
      a worker without a bubble has none.
- [x] No count of messages and no "unread" on the map, its hovers or its
      legend.
- [x] At rest nothing is drawn between two desks, and messages change neither the
      map's size nor a desk's place.
- [ ] Nick signed off on the live pane. (`shuyi-crew land` asks him
      once the checks are green, and merges nothing before his yes.)
- [x] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- In `studio/tests/map.test.ts`: each criterion above but the last two,
  over every fixture board and at the narrowest and the usual width.

## Completion notes

A group has a room only while it has a desk. Two workers that talk each
have a speech bubble at their own desk, and hovering one shows its lines,
and a small card with its name and state.

In a pane so narrow that no place on the map is free for the card, the
pane keeps a strip for it under the map, only while someone talks.

Looked at before the sign-off, drawn in a browser from the map's own code
at 240, 340 and 620 px, with a pair in one room, a pair across rooms and
fuller boards: each line starts and ends at its two desks, and nothing
stays once the pointer leaves. Two bars that met at a corner could end a
pixel apart, which is fixed.

Guard: `studio/tests/map.test.ts`, the tests that name 0227, over every
fixture board at the narrowest and the usual width: no room without a
desk, at most one bubble a worker, a line's two ends at its pair's desks
and over nothing drawn, its corners flush, and no bar at a bubble.

Follow-ups: none
