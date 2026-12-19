---
id: "0098"
title: "The conductor's turns stay short: each takes the step that is due and ends, and its watcher wakes it, so the user can talk to it at any time"
type: feature
milestone: "0.3.0"
model: opus-5.5 / gpt-6.1-sol
effort: medium
status: done
blocked_by: []
nick_input: sign-off
completed: 2026-12-18
---

# 0098 — The conductor's turns stay short

## Context

In 0089's sign-off course (2026-12-18), Nick found that the conductor's
chat "holds a turn for very long... its turns should be short so I can
keep yapping to it". Each long turn was the conductor's `Stop` hook at
work ("Hook re-prompted Claude"): `shuyi-crew hook claude-code Stop`
(`crates/shuyi-crew/src/stophook.rs`, 3732, 0044) continues the turn
whenever `plan` admits an item into a free slot or the journal has an
event the conduct skill's table acts on. While the turn runs, what the
user types waits.

Claude Code doesn't need the turn held: a background command's exit
wakes the session (the harness matrix's `NotifiesOnBackgroundExit`,
Known for Claude Code). The conduct skill already runs `shuyi-crew watch
--until-event --after E<n>` in the background, so the watcher's exit
can start a short turn for each event, and the user's messages fit in
between. Since 0089 the conductor only starts tracks, so each turn's
work is small: plan, start a worker, record its handle, or act on one
event.

## Nick input

**Sign-off:** run a course in the desktop app and talk to the conductor
while it runs. Does each of its turns end within moments? Does what you
type get an answer while workers run? Does the course still go on to its
end without you?

## Scope

**Touches:** `crates/shuyi-crew/src/stophook.rs`, `crates/shuyi-crew/src/hook.rs`, `crates/shuyi-crew/harnesses.ron`, `crates/shuyi-crew/tests/hook.rs`, `studio/skills/conduct/SKILL.md`, `studio/skills/conduct/references/course.md`, `docs/course.md`, `docs/studio-hooks.md`, `CHANGELOG.md`

**In:**
- **No held turn where the harness wakes the session.** Where the
  harness row says `NotifiesOnBackgroundExit` is Known, the `Stop` hook
  continues no turn; the watcher's exit wakes the conductor instead.
  Where it isn't, the hook keeps continuing as today, so a harness with
  no wake still runs the loop.
- **One step a turn.** The conduct skill: each turn does what is due
  (plan and start what is admitted, record handles, act on the events
  the watcher printed), restarts the watcher in the background after the
  last event it handled, and ends. It never sleeps, polls or waits in
  the turn.
- **Nothing is missed.** An item admitted into a free slot is started at
  the turn that frees it (a `finish` wakes the watcher), so dropping the
  `Stop` hook's `plan` reason leaves no slot idle; a test shows it.
- `docs/course.md`, `docs/studio-hooks.md` and `CHANGELOG.md`.

**Out (do not do):**
- Changing another harness's loop beyond reading its row.
- 0042's workflow script, or detached long calls.

## Implementation steps

1. The harness row read by `hook <harness> Stop`: no continuation where
   the session is woken on a background exit.
2. The conduct skill's loop as one step a turn, the watcher restarted at
   each turn's end.
3. Tests and docs; Nick's sign-off.

## Acceptance criteria

- [x] In Claude Code, the `Stop` hook continues no conductor turn, and
      a course still runs to its end: each event the watcher prints
      starts a short turn.
- [x] Where the harness doesn't wake the session, the hook continues the
      turn as before.
- [x] The conduct skill takes one step a turn and ends it, the watcher
      running in the background.
- [x] Nick signs off.
- [x] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- CLI: `hook claude-code Stop` prints no continuation with an event
  waiting and a free slot; the same input for a harness whose row has no
  wake continues as today.
- CLI: a `finish` that frees a slot is an event the watcher's
  `--until-event` ends on, so the admitted item starts at that wake.

## Completion notes

`hook <harness> Stop` now reads the harness's matrix row: where
`NotifiesOnBackgroundExit` is `Known` (Claude Code), it continues no
turn, before it reads the store or plans; elsewhere (Codex, Grok Build,
a bare client) it continues as before. `stop-hook`, the old name of
`hook claude-code Stop`, follows it. The conduct skill takes one step a
turn: it starts `watch --until-event` in the background after the last
event the turn handled and ends, and answers the user between turns.

The existing stop-hook tests in `tests/course.rs` (not `tests/hook.rs`,
where the ticket's Scope put them) now run through `hook codex Stop`,
the harness with no wake; two new ones there show Claude Code holding no
turn with an event waiting and a free slot, and a `finish` ending the
background watcher so that `plan` admits the next item at that wake.

Nick's sign-off (a course run in the desktop app, talked to while it
runs) is asked in the PR, as this session can't run his course.

Nick's first try (a demo course, 2026-12-19): no turn was continued by
the hook, and the course ran to its end alone, but a wake turn still
took 80 seconds, his messages waiting behind it. Half of it was the
conductor working out `journal usage`'s file and flags (the skill gave
`journal usage ...`), most of the rest writing each worker's context
pack into its launch. The skill now gives the exact `journal usage`
line, has the worker read its own pack, and sets a wake turn's order:
the user's message first, the bookkeeping in one shell call, every
launch side by side, then the watcher. The same course showed a run on
`main` left holding the workers' paths: 0101.

His second try (same day): more responsive, the slowest wake turn 55
seconds and the start 49 before his first question was answered; the
conductor still looked up a command the skill gives. The rest of the
bookkeeping moves off the conductor's turn, into Shuyi Crew run by the
background watcher: 0102.

Nick signed off on 2026-12-19, after the second try, with 0102 taking up
the rest.

Coordinated: told 0096 (`local_335af73c-aefd-43a3-a5fa-d5af7ae917cb`)
and 0099 (`local_6be203b1-fdfb-492d-8a2a-524597a72a59`) before the first
edit.

Follow-ups: 0101 (a worker's claims made a run of the conductor's `main`), 0102 (the conductor's bookkeeping runs off its turn).
