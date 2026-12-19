---
id: "0102"
title: "The conductor's bookkeeping runs off its turn: the background watcher plans, makes the worktrees and journals the starts, so a turn only answers the user and launches"
type: feature
milestone: "0.3.0"
model: opus-5.5 / gpt-6.1-sol
effort: high
status: in-progress
blocked_by: ["0098"]
nick_input: sign-off
completed:
---

# 0102 — The conductor's bookkeeping runs off its turn

## Context

0098 stopped the `Stop` hook holding the conductor's turn in Claude Code,
and cut a wake turn from 80 to 55 seconds by giving the skill exact
command lines. Nick's second try (2026-12-19, a four-ticket demo course,
two slots) still found the start slow and some turns long: "a lot of
bookkeeping ... move that off the main session similar to how you move
things off the ui thread". From its transcript:

- **The start, 49 s** before the first question could be answered:
  the skill, two reference files read, the tickets listed, `course`, two
  `git worktree add` and `journal start`, two launches, the handles, the
  watcher.
- **A wake turn, 55 s:** `journal --help` looked up although the skill
  gives the line, `journal usage` in two tries, the worktrees and
  starts, two launches.
- **D03's usage** journaled as `{}`: its numbers came in a later
  notification than the one the turn acted on.

A sentence in a skill doesn't keep a model from working a step out
again (`AGENTS.md` rule 14). What the conductor's turn must do itself is
small: answer the user, and launch a sub-agent, which only its session
can. Every other step is deterministic, and belongs in Shuyi Crew's own
code, run in the background, like work kept off a UI thread.

**Ready on landing:** it builds on 0098's conduct skill and hook, which land in the same pull request that adds it.

**Effort `high`:** it moves the loop's state changes into the watcher, a
long-running process whose failures must stay visible to the conductor.

## Nick input

**Sign-off:** run the demo course again. Does the conductor answer your
first question within moments of starting the course? Does every turn
of its end within moments, the course still going on to its end without
you?

## Scope

**Touches:** `crates/shuyi-crew/src/live.rs`, `crates/shuyi-crew/src/watch.rs`, `crates/shuyi-crew/src/conduct.rs`, `crates/shuyi-crew/src/course.rs`, `crates/shuyi-crew/src/main.rs`, `crates/shuyi-crew/tests/course.rs`, `crates/shuyi-crew/schemas/`, `studio/skills/conduct/SKILL.md`, `studio/skills/conduct/references/journal-events.md`, `studio/skills/conduct/references/worker-brief.md`, `docs/course.md`, `CHANGELOG.md`

**In:**
- **The step is one command, safe to repeat.** For the course set: the
  finished items' worktrees removed (never `--force`), `plan`, and for
  each item admitted its worktree and branch made and its start
  journaled, as the conduct skill's steps 2, 3 and 6 do by hand today.
  It prints, as JSON with a schema, each launch ready to send: the item,
  its worktree and branch, the model argument and effort, and the
  worker's prompt (`/work-ticket <item>` and the brief's lines), so the
  conductor writes nothing of its own into a launch.
- **The watcher runs it.** `watch --until-event` runs the step before it
  exits, and prints its launches with the events, so the session wakes
  with them ready; `course` prints the first ones, so the start is one
  call and the launches.
- **The handles and the usage in one call**, no file: the sub-agents'
  handles, and each ended session's reported numbers as flags (Claude
  Code: tokens, tool calls, wall time), recorded with the next step;
  usage that comes in later than its `finish` is still keyed to it.
- **The conduct skill** shrinks to that turn: answer the user first;
  launch what the watcher printed, side by side; one call for the
  handles and the usage; the watcher again; end. It reads a reference
  only for an event the step doesn't settle.

**Out (do not do):**
- Launching sub-agents from Shuyi Crew: only the conductor's session can.
- Another harness's loop beyond reading its row (0098).
- A worker's own steps (`report`, `land`).

## Implementation steps

1. The step as a command, with its schema and tests on a fixture.
2. The watcher and `course` run it and print the launches.
3. The handles and usage call.
4. The skill and the docs; Nick's sign-off on the demo.

## Acceptance criteria

- [ ] One command does a step's bookkeeping, safe to repeat, and prints
      each launch ready to send.
- [ ] `watch --until-event` and `course` print the launches the step
      made.
- [ ] The handles and every ended session's usage go in one call,
      without a file, a late usage still keyed to its start.
- [ ] The conduct skill's wake turn is: the user, the launches, one
      call, the watcher.
- [ ] Nick signs off.
- [ ] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- CLI: on a course with two slots and four items, the step makes two
  worktrees and starts and prints two launches; run again, nothing new;
  after a `finish landed`, it removes that worktree and starts the next.
- CLI: `watch --until-event` ending on a `finish` prints the next launch.
- CLI: the handles and usage call, a usage given after its `finish`.

## Completion notes

*(Filled in by the session that completes the ticket.)*
