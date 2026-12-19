---
id: "0103"
title: A studio press answers at once while a turn runs, so the app never reports it skipped
type: bug
milestone: "0.3.0"
model: opus-5.5 / gpt-6.1-sol
effort: medium
status: in-progress
blocked_by: []
nick_input: none
completed:
---

# 0103 — A studio press answers at once while a turn runs, so the app never reports it skipped

## Context

Seen on 0099's preview of the level slider (2026-12-18): a press on a
stop made while a turn was under way put its words in the chat, but the
app also reported the press skipped: `ui.press hook skipped: threw
ui.press: <plugin> did not answer within 10000ms`.

The cause: `say` (`studio/hooks/register.tsx`) awaits
`$.prompt.submit({ text, asUser: true, consent })` inside the Button's
`onPress`. A submit waits for the conversation to be idle, so while a
turn runs the press outlasts the engine's ten seconds for a hook. Today
`say` serves the level's stop buttons on the terminal and in VS Code
(0099 kept them there); the desktop's knob (0099) already answers within
its time (`Promise.race` with `$.clock.sleep`).

The fix has to keep the press the person's act: `consent` counts only
for a submit made in the press (the engine's `PromptSubmitArgs`), so the
call is made in `onPress`, not deferred past it; only the wait on its
answer goes.

## Nick input

None.

## Scope

**Touches:** `studio/hooks/register.tsx`, `studio/tests/pane.test.tsx`

**In:**
- Every studio press that submits words (`say`, and any other `onPress`
  that awaits `$.prompt.submit`) makes its call in the press and answers
  within a hook's time, whether or not a turn is under way.
- A run of presses made while a turn runs comes in as one line, the
  latest, as the knob's drops do (0099's `choose`).

**Out (do not do):**
- What a level means, or storing it: 3710, 3712.
- The desktop's knob: 0099.

## Implementation steps

1. Make `say` start the submit in the press and wait on it at most a
   moment (as the knob's drop does), sharing 0099's coalescing so
   presses during a turn don't queue.
2. A plugin test whose `prompt.submit` stub never answers: the press
   still returns, and its words were submitted once.

## Acceptance criteria

- [ ] A press on a stop while a turn runs answers within a hook's time
      and its words reach the chat once.
- [ ] Presses made while a turn runs come in as one line, the latest.
- [ ] A test fails if a press waits on the submit's answer past a
      moment again.
- [ ] The checks in `AGENTS.md` rule 9 pass, and `claude plugin test
      studio`.

## Tests required

- Plugin: a press with a `prompt.submit` that holds its answer returns,
  with the submit made once; two such presses submit the latest only.

## Completion notes

*(Filled in by the session that completes the ticket.)*
