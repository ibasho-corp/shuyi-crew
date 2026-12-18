---
id: "0089"
title: "The conductor only starts tracks: a piece that needs the user, or hits a snag, is owned by a live session the studio map opens, and a piece with no session at work draws as an empty desk"
type: feature
milestone: "0.3.0"
model: opus-5.5 / gpt-6.1-sol
effort: high
status: done
blocked_by: []
nick_input: sign-off
completed: 2026-12-18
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

- [x] An item that needs the user gets a worker, which asks in its own
      session; the map's needs-you worker opens onto that question. In
      the desktop app, answering it there is not done: moved to 0097
      (below, *Nick's sign-off run*).
- [x] A failed landing leaves a session at work on it; the map's snag
      worker opens onto it.
- [x] The conductor's chat asks no item's question and handles no
      landing failure.
- [x] A piece at a desk with no session at work draws as an empty desk
      with its state's mark; a click on a snag's drafts `What went wrong
      with <title or group>?`, a needs-you desk's nothing; 0086's guard
      holds the desks.
- [x] Nick signs off.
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

**What was done.**
- **Needs-you is the worker's.** Attended, `plan` no longer holds an
  item that needs a decision, a setup or a sign-off (`Code::Human` is
  written by no plan, read only in an older one); hands-off still holds
  it with `hands-off`. A worker asks in its own session: `shuyi-crew
  journal ask <item>`, then it ends its turn on the question; the user
  answers there and the worker runs `journal answered <item>`. These are
  two new journal kinds, `ask` and `answered`, written only from the
  run's own branch (exit 3 elsewhere). `store::asking` reads a start's
  ask as open until an `answered`, a `session` or a `finish` of it, and
  the pane's `question` signal reads it, so the run is needs-you with
  its `session`. Attended, a worked sign-off item keeps its slot (the
  CLI no longer frees it): its worker asks for the sign-off and records
  the user's word with `shuyi-crew sign-off` before it lands.
- **A failed landing stays with its worker.** Of the ticket's two ways,
  the worker lands its own item (`shuyi-crew report`, then `land`) and
  stays until it lands or hands back; a failing check is fixed in its
  session, the run snag with its `session` at work. `land`'s queue is
  unchanged. A worker that hands back (`finish ended-unfinished`) leaves
  an item with no session at work, which the conductor gives a fresh
  worker with `retry`, as before.
- **The conductor only starts tracks.** `conduct`'s skill, its event
  table, `course.md`, `hands-off.md` and the worker's brief say so: no
  item's question and no landing in its chat; an unanswered `ask` is left
  alone. `work-ticket` says a session asks Nick in its own session and
  doesn't end while it waits, and that a conducted worker lands its own
  item.
- **The empty desk.** Each run of the pane gains `at_work` (required, in
  the digest): a run open and not idle, neither queued nor landed.
  `session` is null whenever it is false, and a run whose start recorded
  no handle (a session the user started that passed no `--own`, 0087) is
  at work all the same. An `ask` closes on 0087's `own-session` as on a
  `session`. `placeMap` marks
  such a piece `desk` and places `chibi-desk` on the person's floor line,
  its state's mark centred over it; 0086's guard now reads desks too and
  runs over a board between sessions and a crowded room of people and
  desks. A press on a snag's desk drafts `What went wrong with <title,
  else group>?`; a needs-you desk has no button. A CLI before 0089 omits
  `at_work`, read as at work.
- Beyond Touches: the journal schema, `store.rs`, `live.rs`, `main.rs`
  and `course.rs` (the journal kinds and the slot), the planner's golden
  plans and docs, `docs/course.md`, `docs/live-state.md`,
  `docs/shuyi-crew-ron.md`, `CHANGELOG.md` (0071), the studio's model,
  types and fixtures.

**The plugin test, locally.** This machine's Claude Code is 2.1.291,
which refuses the hooks module on `main` too (as 0080 and 0086 found).
Locally the map tests run (16 pass, the desk test and the guard over
desks included); the pane tests (the snag desk's draft, no button over
a needs-you desk, no id in a draft) run in CI's `studio` job at 2.1.345.

Coordinated: told 0087 (`local_7e6ec4de-72e1-45f9-9ddf-29a10a4c5809`) before the first edit
Coordinated: 0087 (0087 owns its shared pieces in `store.rs`, `live.rs`, the journal schema, `work-ticket` and `docs/status.md` and lands first; 0089 writes against them and lands second)

**Nick's sign-off run** (2026-12-18), a course of three demo tickets in
a scratch repository, in the desktop app with this branch's pane loaded
as a session mod. The map drew each piece right; the farewell ticket's
landing failed its check and its worker fixed it and landed within
seconds, its snag shown only that long; the team list landed. The
decision ticket's worker asked in its own session (an `ask` in the
journal), but Nick couldn't answer it: the worker had ended its turn to
wait, the engine drops a finished helper from `$.agent.list()`, so it
lost its button, and a helper's view in the desktop app has no input
box. Nick chose workers as desktop sub-sessions, answered from an answer
box in the pane and never through the conductor: 0097. He also asked
that the conductor's turns stay short (0098), and that "How much I ask
you" be a real slider with a default (0099). He signed off 0089 as it
is, with answering a needs-you worker in the desktop app moved to 0097
(2026-12-18).

Follow-ups: 0097 (in the desktop app a worker is a sub-session, answered
from an answer box in the pane); 0098 (the conductor's turns stay
short); 0099 ("How much I ask you" is a real slider with a default).
