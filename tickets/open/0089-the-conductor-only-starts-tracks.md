---
id: "0089"
title: "The conductor only starts tracks: a piece that needs the user, or hits a snag, is owned by a live session the studio map opens, and a piece with no session at work draws as an empty desk"
type: feature
milestone: "0.3.0"
model: opus-5.5 / gpt-6.1-sol
effort: high
status: in-progress
blocked_by: []
nick_input: sign-off
completed:
---

# 0089 — The conductor only starts tracks; each piece that needs attention is a live session

## Context

Nick, signing off 0086's clickable map on screen (2026-12-18), saw a
needs-you worker and a snag worker that took no click, and asked "how
can an agent hit a snag without a session backing it? and how can an
agent demand my attn 'needs you' without a session?". Then: "the single
chat pane should only be responsible for spinning up tracks and not for
noticing a ticket needs me or hit a snag... those are session
responsibilities and we should be able to click into those sessions".

Today the conductor works differently in exactly those two places
(`studio/skills/conduct/SKILL.md`):
- **It asks the user itself.** An item that needs the user (a decision,
  a setup, a sign-off) is "asked as it is ready", in the conductor's own
  chat, and the plan holds it (`Code::Human`) so no worker starts. Its
  "needs you" has no session behind it.
- **It lands, after the worker is gone.** A worker writes its report and
  its session ends; the conductor then runs `report` and `land`. Checks
  that fail there leave a snag with no session on it.

Nick chose (2026-12-18) the model where the conductor only starts tracks
and every piece that needs attention is owned by a live session, which
a click on the map opens (0086). He had first chosen, for a piece with no
session, an empty desk instead of a little person (`chibi-desk` in
`sprites.ts`, with its state's mark), and a click on a snag's empty desk
drafting `What went wrong with <title, else group>?` in the prompt box
(a needs-you desk drafting nothing). Under this model those are left
only for the moments between sessions.

**Ready on landing:** 0086 adds each run's `session` and the click layer
this builds on; Nick chose this on 0086's sign-off.

## Nick input

**Sign-off:** run a course in the desktop app with a ticket that needs a
decision and one whose landing fails its checks. Comment on: does the
needs-you worker open onto its question, and can you answer it there;
does the snag worker open onto the session fixing it; does the
conductor's chat stay free of both.

## Scope

**Touches:** `studio/skills/conduct/SKILL.md`, `studio/skills/conduct/references/worker-brief.md`, `.claude/skills/work-ticket/SKILL.md`, `crates/shuyi-crew-plan/src/plan.rs`, `crates/shuyi-crew-plan/src/pane.rs`, `crates/shuyi-crew/src/status.rs`, `crates/shuyi-crew/schemas/status-pane.v1.json`, `crates/shuyi-crew/tests/*.rs`, `studio/hooks/map.ts`, `studio/hooks/register.tsx`, `studio/tests/`, `docs/studio-plugins.md`, `docs/status.md`

**In:**
- **A piece that needs the user gets a worker.** The plan offers an item
  that needs a decision, a setup or a sign-off to run, as it offers any
  other, instead of holding it for the conductor to ask; its worker's
  first step puts the question to the user in its own session (the
  person answers there, as the viewed worker takes the prompt's next
  Enter) and waits for the answer. Its run shows needs-you while it
  waits, with its `session`. The conductor no longer asks them. The
  level (how much the user is asked) still decides what is asked.
- **A failed landing goes back to a session.** Decide how: the worker
  lands its own item and stays until it lands or hands back, or the
  conductor starts a fresh worker on the item when its landing fails.
  Either way the snag's run has a session at work, which the map opens.
  Landing's serialization (`land`'s queue) is kept.
- **The conductor only starts tracks:** it plans, starts a worker per
  item, records each one's handle, and reads the journal; questions and
  snags are no longer handled in its chat. The `conduct` skill and
  `work-ticket` say so.
- **The empty desk, for the moments between sessions.** A piece at a
  desk with no session at work draws as an empty desk with its state's
  mark and colour, never a person, from `placeMap`, so 0086's guard
  holds it. A click on a snag's empty desk drafts `What went wrong with
  <title, else group>?`; a needs-you desk drafts nothing. "No session at
  work" isn't `session === null` alone (an idle run, and until 0087 a
  run in a session the user started, have none): decide the signal, in
  the snapshot if it needs a field (required, in the digest).
- `docs/studio-plugins.md`, *The pane*, and `docs/status.md`.

**Out (do not do):**
- Answering a question from the map itself: a click opens the session
  the question is in (0046's rule holds: the answer goes through a chat).
- Starting workers as desktop sessions instead of helpers (3708's
  choice).
- Recording a handle from a session the user started (0087).

## Implementation steps

Order matters: the workers before the conductor stops asking, so no
question is left with nobody to ask it.

1. The plan offers an item that needs the user to run; its worker asks
   and waits; its run reads needs-you with its session.
2. A failed landing back to a session, as decided.
3. The conductor's skill stops asking and landing after the worker.
4. The empty desk and the snag desk's draft; the docs; Nick's sign-off.

## Acceptance criteria

- [ ] An item that needs the user gets a worker, which asks in its own
      session; the map's needs-you worker opens onto that question.
- [ ] A failed landing leaves a session at work on it; the map's snag
      worker opens onto it.
- [ ] The conductor's chat asks no item's question and handles no
      landing failure.
- [ ] A piece at a desk with no session at work draws as an empty desk
      with its state's mark; a click on a snag's drafts `What went wrong
      with <title or group>?`, a needs-you desk's nothing; 0086's guard
      holds the desks.
- [ ] Nick signs off.
- [ ] The checks in `AGENTS.md` rule 9 pass, and `claude plugin test
      studio`.

## Tests required

- Planner: an item that needs a decision, a setup or a sign-off is
  offered to run, not held; the level still rules what is asked.
- CLI: a run that waits on the user's answer reads needs-you with its
  session; a failed landing's run has a session at work, as decided;
  the snapshot's new field, if any, and its schema.
- Map: a needs-you and a snag piece with no session at work draw
  `chibi-desk` and their marks, not a pose; with one, the pose; the
  guard over a board with both.
- Plugin: a press on a snag's empty desk fills the question; no button
  over a needs-you desk; no id in any draft.

## Completion notes

*(Filled in by the session that completes the ticket.)*
