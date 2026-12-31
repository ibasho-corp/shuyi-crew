---
id: "0296"
title: "A worker that stopped is never counted as at work: Crew journals its end, its return and the user's answer by itself, from the hooks"
type: bug
milestone: "0.4.2"
model: opus-5.6 / gpt-6.1-sol
effort: high
status: todo
blocked_by: []
nick_input: none
completed:
---

# 0296 — A worker that stopped is never counted as at work

## Context

**First of the nine tickets of 2026-12-31 (0296 to 0304), by harm to Nick.**
A worker that stops without `journal finish` counts as at work for good. Its
place stays taken, no step offers its item again, and its pull request is
never called `ready`, however green ("its worker is still at work", `worker`
in `ready.rs`). So Nick isn't told of it.

**Why code.** Nick, 2026-12-31, on a step that lived only in a skill and was
forgotten three times that day: "stop adding this shit to memory add it as a
deterministic hook or mod". An audit of every such step that day found this one
(`AGENTS.md` rule 2, ticket 0135).

**What exists**, read at bb05fb26:

- `idle` in `store.rs` knows only a `finish`. The conduct skill has the main
  chat write one for a worker that returned with none, or that a limit or an
  error ended.
- The `SubagentStop` hook runs already, and only removes the ceiling's record
  (`lifecycle` in `hook.rs`).
- **The other way round:** `journal sessions --handle` reopens an ended run
  (`takes` in `store.rs`; 0186, for a worker resumed by a message). The main
  chat gives handle and usage in one call, after the end. On 2026-12-31 that
  reopened 0281, 14 seconds after its worker's own `finish` (E6148, E6149),
  and a second `finish` had to be typed (E6151). In the journal the
  same three events follow each other within two minutes for 0134, 0173, 0205,
  0209 and 0214 (read in the events, not looked into one by one).
- `journal answered` is typed by the worker after the user's answer. Until
  then the map says "needs you".

**Not covered by:** 0217 (the mod journals usage, once a `finish` is there),
0285 (which start a usage goes to), 0270 (the question's text, and the answer
to a sub-agent that ended).

**Ready on landing:** nothing has to come before it.

`effort: high`: a worker wrongly taken for ended could get a second one beside
it.

## Nick input

None.

## Scope

**Touches:** `crates/shuyi-crew/src/hook.rs`, `crates/shuyi-crew/src/stophook.rs`, `crates/shuyi-crew/src/rehydrate.rs`, `crates/shuyi-crew/src/store.rs`, `crates/shuyi-crew/src/step.rs`, `crates/shuyi-crew/src/conduct.rs`, `crates/shuyi-crew/tests/ended.rs`, `studio/skills/conduct/SKILL.md`, `studio/skills/conduct/references/journal-events.md`, `studio/skills/conduct/references/worker-brief.md`, `xtask/tests/skills.rs`, `docs/live-state.md`, `docs/studio-hooks.md`, `changelog/0296.md`

**In:**
- **The end.** When the session whose handle is on an open run stops, with no
  `finish` since it last worked, no open `ask` and no pause, Crew writes
  `ended-unfinished` itself, its `why` saying that the worker stopped without
  a word. `SubagentStop` does it for a sub-agent, `Stop` for a worker's own
  chat. The next step then offers the run under `resume`.
- **A wait is no end.** Sub-agents here often end a turn only to wait on their
  own background commands. Claude Code marks that notice "is waiting on its
  own background work" (`notices.ts` reads it). Such a stop writes nothing.
- **If a hook can't tell the two apart** (step 1), the mod's `agent.report`
  does, by that notice, and calls Crew. If it can't either, `SubagentStop`
  holds the worker once, naming `journal finish` and `journal ask`; a second
  stop with neither counts as an end.
- **Never two workers on one run.** A run ended this way is offered to its own
  session first (a message to its handle), a fresh worker only when that
  session is gone.
- **The return.** A hook call that carries a worker's own id (its commit, its
  edit) reopens its ended run, so a worker resumed by a message is at work
  with nobody recording it.
- **A handle given again reopens nothing by itself.** With a `--usage` of the
  same session in the call, or with no sign of that session since its
  `finish`, it writes no event. A new handle is recorded as today.
- **The answer.** In a worker's own chat with an open `ask`, the user's next
  message journals `answered`. Another session's message, a report or a
  finished command doesn't: the hook hears those too.
- The lines that ask for these calls go: in the conduct skill, its
  journal-event table, the worker's brief and `conduct.rs`. Their phrases in
  `xtask/tests/skills.rs` go or become forbidden ones.

**Out (do not do):**
- Calling a run ended because it was quiet for long.
- `journal finish` and `journal answered` as commands: a worker that says why
  it stopped says more than Crew can.
- Codex and Grok Build (`AGENTS.md` rule 3): their lines stay where only they
  need them.

## Implementation steps

1. **First**, as the rest hangs on it: record what `SubagentStop`, `Stop` and
   `UserPromptSubmit` get in real runs of a sub-agent that is done, one that
   waits on a background command and one that hit a limit, and of a user's
   message beside a peer's. Write it in `docs/studio-hooks.md`, and choose
   the way above by it.
2. `takes` and the reopening, which need none of that.
3. The end, then the answer, then the texts.

## Acceptance criteria

- [ ] **With a worker and a main chat that journal nothing**, a worker that
      stops is idle in the journal, its place is free, and the next step
      offers its item (a test from the hook's input to the step's answer).
- [ ] A worker that stops only to wait on its background work stays at work,
      and nothing is written (a test on the real input of step 1).
- [ ] One with a `finish`, an open `ask` or a pause gets no second event.
- [ ] `sessions --handle` with `--usage` right after a `finish` leaves the run
      ended and its place free (a test on E6148 to E6150's order).
- [ ] A commit by that worker after its `finish` puts it back at work, with no
      `--handle` given.
- [ ] The user's message in a chat with an open `ask` ends "needs you"; a
      peer's message doesn't.
- [ ] No skill or brief for Claude Code asks for these calls (`skills.rs`).
- [ ] In a repository without a `shuyi-crew.ron` the hooks do nothing.
- [ ] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- Those named, in `crates/shuyi-crew/tests/ended.rs`.

**Guard (planned):** the first and the fourth.

**Estimated size:** medium to large.

## Completion notes

*(Filled in by the session that completes the ticket: what was done,
the choices a reader wouldn't expect (an interface or a format that
differs from what Scope names, a split), notes for Nick, and always a `Follow-ups:` line naming the
tickets it leaves, each already written and each item starting with its
id, or saying `Follow-ups: none`. A `bug` adds a `Guard:`
line: what now fails if the problem comes back, or `Guard: none, <why>`.
A criterion that wasn't done stays unticked, `- [ ] ~~…~~ (not done:
moved to NNNN)` or `(not done: dropped, <why>)`.)*
