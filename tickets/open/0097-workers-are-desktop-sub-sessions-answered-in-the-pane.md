---
id: "0097"
title: "In the desktop app a worker is a sub-session of the conductor's, and the studio pane answers a needs-you worker in an answer box whose words reach that session as the user's own"
type: feature
milestone: "0.3.0"
model: opus-5.5 / gpt-6.1-sol
effort: high
status: todo
blocked_by: ["0096"]
nick_input: sign-off
completed:
---

# 0097 — Workers are desktop sub-sessions, answered in the pane

## Context

Nick ran 0089's sign-off course in the desktop app (2026-12-18, a
scratch repository of three demo tickets). The conductor only started
tracks, the map drew each piece right, and the snag worker fixed its
failed landing in its own session. Answering the needs-you worker failed
on two facts of a helper (a sub-agent the Agent tool starts), the kind
of worker 3708 chose:

- **It drops off the map's click list.** The worker asks, then ends its
  turn to wait. The engine drops a finished sub-agent from
  `$.agent.list()` seconds after it ends (Claude Code 2.1.352's types,
  `agent.list`), and the pane makes a worker clickable only while its
  `session` is in that list (0086). So the needs-you worker was
  clickable while it ran, then not, though its run stays open and
  asking.
- **Its view has no input.** In the desktop app, a helper's transcript
  in the Background tasks tab is read-only. Only the terminal lets a
  person type to a viewed helper (`$.ui.view`: "on the terminal the
  viewed agent takes the prompt's next Enter").

Nick chose (2026-12-18):
- **Workers are sub-sessions:** real desktop sessions the conductor
  starts, linked to its own, each with its own chat. This reverses
  3708's choice of helpers, for the desktop app.
- **An answer box in the pane** is the best way to answer: click the
  needs-you worker, answer its question, and be back at the map. It is
  built on sub-sessions.
- **Not through the conductor:** the answer never routes through the
  conductor's chat, to keep context out of it.

What the engine offers (Claude Code 2.1.352's types):
`$.session.send({ to: { sessionId }, text })` delivers text to another
session, but the recipient reads it inside the engine's envelope as
another session's message, not the user's. A decision, a setup step or
a sign-off must reach the worker as the user's own words, so a plain
`session.send` isn't enough on its own. The desktop app's session tools
start a linked session (`start_session`, with a `local_…` id) and show
one beside the chat (`open_session_in`, which 0096 makes the map use).

0096 (blocked_by) makes the map open a run that a desktop session
works, not only a helper. 3751 builds a waiting item's question as data
(`questions --json`) and a needs-you card in the pane. **Either order
with 3751:** whichever lands second makes the card and this answer box
one surface.

**Either order with 0124:** 0124 makes a course's run find its peers
in the journal by the session handle the conductor journals; whichever
lands second makes that handle and the sub-session's id one address.

**Ready on landing:** 0096 makes the map open a desktop session's run,
which the sub-sessions here are.

## Nick input

**Sign-off:** run a course in the desktop app with a ticket that needs a
decision. Does each worker show as its own session in the sidebar? Does
a click on the needs-you worker show its question with an answer box,
and does your answer reach the worker and send you back to the map? Does
the needs-you worker stay clickable while it waits? Does the conductor's
chat stay free of the question and the answer?

## Scope

**Touches:** `studio/skills/conduct/SKILL.md`, `studio/skills/conduct/references/worker-brief.md`, `studio/skills/conduct/references/journal-events.md`, `crates/shuyi-crew/harnesses.ron`, `crates/shuyi-crew/src/harness.rs`, `studio/hooks/register.tsx`, `studio/hooks/map.ts`, `studio/hooks/model.ts`, `studio/types/index.d.ts`, `studio/tests/`, `docs/studio-plugins.md`, `docs/status.md`

**In:**
- **A worker is a sub-session in the desktop app.** The conductor starts
  each worker as a desktop session linked to its own, in the item's
  worktree, its first message `/work-ticket <item>`, the context pack
  and the brief, and records its `local_…` id as the run's handle
  (`journal start <item> --session <id>`). The harness matrix gains a
  row (or a cell) saying where a harness offers sessions; where it
  doesn't (the terminal, Codex), helpers stay the way.
- **The map opens it in any state.** A worker that waits stays
  clickable: its handle is a session, not a helper the engine drops.
- **The answer box.** A click on a needs-you worker shows its question
  (that session's last message) and a text field in the pane. Send puts
  the words into that session as the user's own message, and the pane
  shows the map again. Decide how the words count as the user's: a call
  that submits to that session as its user, if the engine has one; if
  2.1.352 has none, the box opens the session beside the chat with the
  words in its prompt box for the user to send, and the completion notes
  say so. Nothing upstream is filed (`AGENTS.md`, rule 12).
- **The worker's brief:** it asks in its own session (`journal ask`) and
  waits there; its session stays open while it waits.
- `docs/studio-plugins.md` (*The pane*) and `docs/status.md`.

**Out (do not do):**
- The conductor relaying a question or an answer (Nick: no).
- 3751's question data, its revisions and its card for posted questions.
- Answering from the map in anything but the user's own words (0046).
- Changing a helper's worker on the terminal or in Codex.

## Implementation steps

Order matters: the sub-session first, then the box that answers it.

1. Find how a conductor starts a linked desktop session and how its id
   reads in `$.agent.list()` or the session tools; add the harness
   matrix's cell.
2. The conduct skill and the worker's brief start and record
   sub-sessions in the desktop app; helpers elsewhere.
3. The map's click opens a sub-session (0096's path).
4. The answer box, and how its words reach the session as the user's.
5. The docs; Nick's sign-off.

## Acceptance criteria

- [ ] In the desktop app, each worker of a course is a session linked
      to the conductor's, and a click on it on the map opens it,
      needs-you included, while it waits.
- [ ] A click on a needs-you worker shows its question and an answer
      box; Send reaches that session as the user's own words, the worker
      goes on, and the pane shows the map again.
- [ ] The conductor's chat holds neither the question nor the answer.
- [ ] Where a harness offers no sessions, workers are helpers as before.
- [ ] No session id appears in anything the pane draws or says.
- [ ] Nick signs off.
- [ ] The checks in `AGENTS.md` rule 9 pass, and `claude plugin test
      studio`.

## Tests required

- Plugin: a needs-you worker's press shows the answer box with its
  question; Send delivers the words to its session by the chosen call,
  and draws the map again; no id in any text.
- Plugin: a worker whose handle is a sub-session stays pressable whether
  its session is working or waiting.
- CLI: the harness matrix's new cell, and `harness launch` saying which
  kind of worker to start.

## Completion notes

*(Filled in by the session that completes the ticket.)*
