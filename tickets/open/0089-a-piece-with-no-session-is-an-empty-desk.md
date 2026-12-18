---
id: "0089"
title: "A piece with no session at work draws as an empty desk with its state's mark, so a worker on the studio map always means a session, and a click on a snag's desk drafts a question about it"
type: feature
milestone: "0.3.0"
model: opus-5.5 / gpt-6.1-sol
effort: medium
status: todo
blocked_by: []
nick_input: sign-off
completed:
---

# 0089 — A piece with no session is an empty desk

## Context

Nick, signing off 0086's clickable map on screen (2026-12-18): a worker
that needs him, and a worker in a snag, drew as little people but took no
click. "How can an agent hit a snag without a session backing it? and how
can an agent demand my attn 'needs you' without a session?"

It can't. The map draws each piece of today's goal in its state, and
every piece neither queued nor landed gets a worker at a desk, whether
or not a session works it. A needs-you piece is often a ticket that asks
the user something before any worker starts (`human: decision`): the
plan holds it and no session ever ran. A snag with no session is a piece
whose session ended and which is stuck with nobody on it: its landing's
checks failed, or a blocking problem holds it. A little person there
says an agent is at it, and none is.

Nick chose (2026-12-18):
- **A worker always means a session.** A piece at a desk with no session
  at work draws as an empty desk (`chibi-desk` in `sprites.ts`) with its
  state's mark over it (the needs-you hand, the snag cloud, the waiting
  hourglass), in its state's colour, never a person.
- **A click on a snag's empty desk** drafts `What went wrong with <its
  title, else its group>?` in the prompt box (`$.prompt.fill`), for the
  person to send or not. A needs-you desk drafts nothing: its question
  is in the chat.

0086 adds each run's `session` to the snapshot and the click layer over
the map. **Ready on landing:** 0086 lands both; Nick chose this on its
sign-off.

## Nick input

**Sign-off:** in the desktop app, open the studio pane on a board with a
needs-you and a snag piece that no session works, beside workers at
work. Comment on: does an empty desk read as "nobody is on this"; does a
click on the snag's desk draft the right question.

## Scope

**Touches:** `studio/hooks/map.ts`, `studio/hooks/register.tsx`, `studio/tests/`, `docs/studio-plugins.md`, `crates/shuyi-crew-plan/src/pane.rs`, `crates/shuyi-crew/src/status.rs`, `crates/shuyi-crew/schemas/status-pane.v1.json`, `docs/status.md`

**In:**
- **What "a session at work" is.** `session` is `null` for an open run
  whose start recorded no handle (a session the user started, until
  0087) and for an idle run, so `session === null` alone would draw a
  worker someone is at as an empty desk. Decide the signal: the
  snapshot may say whether a run has a start open and not idle (a field
  of its own, required, in the digest), or 0087 may make every open run
  carry a handle. Say which in the completion notes.
- The empty desk: drawn from `placeMap`, so 0086's guard holds it (its
  `<use>` read out of `mapSvg` matches the layout), with its state's mark
  where the worker's emote would be and the map's hover text for it.
- The click on a snag's desk: a button from the same layout, on the
  desktop only, as 0086 lays them; the draft never names an id.
- `docs/studio-plugins.md`, *The pane*: what an empty desk means.

**Out (do not do):**
- A click on a needs-you desk that answers, or drafts an answer: the
  answer stays in the chat (0046's rule).
- Any change to how a worker with a session opens (0086's).

## Implementation steps

1. The signal for a session at work, in the snapshot if it needs one.
2. The empty desk in `placeMap` and `mapSvg`, the guard extended.
3. The snag desk's button and its draft; the docs; Nick's sign-off.

## Acceptance criteria

- [ ] A piece at a desk with no session at work draws as an empty desk
      with its state's mark and colour, never a person; one a session
      works draws as before.
- [ ] A click on a snag's empty desk drafts `What went wrong with <title
      or group>?`; a needs-you desk drafts nothing.
- [ ] 0086's guard holds the empty desks too.
- [ ] Nick signs off.
- [ ] The checks in `AGENTS.md` rule 9 pass, and `claude plugin test
      studio`.

## Tests required

- Map: a needs-you and a snag piece with no session draw `chibi-desk`
  and their marks, not a pose; with a session, the pose. The guard over
  a board with both.
- Plugin: a press on a snag's desk fills the question; no button over a
  needs-you desk; no id in the draft.
- CLI, if the snapshot gains a field: it for an open, an idle, a queued
  and a landed run, and the schema.

## Completion notes

*(Filled in by the session that completes the ticket.)*
