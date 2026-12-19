---
id: "0103"
title: A studio press answers at once while a turn runs, so the app never reports it skipped
type: bug
milestone: "0.3.0"
model: opus-5.5 / gpt-6.1-sol
effort: medium
status: done
blocked_by: []
nick_input: none
completed: 2026-12-19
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

- [x] A press on a stop while a turn runs answers within a hook's time
      and its words reach the chat once.
- [ ] Presses made while a turn runs come in as one line, the latest.
- [x] A test fails if a press waits on the submit's answer past a
      moment again.
- [x] The checks in `AGENTS.md` rule 9 pass, and `claude plugin test
      studio`.

## Tests required

- Plugin: a press with a `prompt.submit` that holds its answer returns,
  with the submit made once; two such presses submit the latest only.

## Completion notes

`say` makes its submit in the press, with its `consent`, and answers
once the words are in or after `PRESS_WAIT_MS` (the knob's two seconds,
`Promise.race` with `$.clock.sleep`), so a press while a turn runs never
outlasts a hook's time; its words still come in once, when the turn
ends.

**The second criterion is met only in part, and can't be met with the
press kept the person's act.** A run of presses made while a turn runs
doesn't come in as one line: each press of another stop comes in, in
the order pressed, so the latest decides the level; a press that repeats
the latest one still waiting makes no submit. One line would mean taking
back an earlier press's submit once a later press comes, and the engine
offers neither way: a waiting `$.prompt.submit` has no cancel, and a
plugin's own `prompt.submit` hooks never hear its own prompts (tried: a
hook that dropped every prompt dropped none of the studio's). The other
way, the knob's `choose`, defers the later presses' submits past the
press, without `consent`, which the ticket rules out, and still sends
two lines (the first and the latest). Keeping every line the person's
act was chosen over that: the line that sets the level is always one the
person pressed.

**How the tests stand for the engine.** The kit's `press` settles only
once the work a press left running has settled, and its plugins' calls
reach the test's stubs at once, with no turn. So the tests load an
inline plugin in the outermost tier, `TURN`, that holds each plugin
prompt on a read the machine answers when the test ends the turn (as a
submit waits for idle), and reports each press's handler answering (its
`ui.press` hook, matched with `{ plugin: '*' }`) by a read the machine
records.

**The plugin test, locally.** This machine's `claude` is 2.1.291, which
refuses the hooks module on `main` too; the tests ran on the desktop
app's bundled 2.1.352 (45 pass, `validate --strict` passes). CI runs its
pin, 2.1.345.

Guard: the two 0103 tests in `studio/tests/pane.test.tsx` fail when a
press waits on its submit's answer (checked by putting back `await
$.prompt.submit` in `say`: both fail, the press not answering while the
turn runs).

Coordinated: told 0102 (`local_345a2157-a450-4312-a155-ab4113270c96`) and 0101 (`local_64739b5c-db6a-4202-a2d7-5a25b39fa611`) before the first edit

Follow-ups: none.
