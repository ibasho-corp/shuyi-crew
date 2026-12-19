---
id: "0102"
title: "The conductor's bookkeeping runs off its turn: the background watcher plans, makes the worktrees and journals the starts, so a turn only answers the user and launches"
type: feature
milestone: "0.3.0"
model: opus-5.5 / gpt-6.1-sol
effort: high
status: done
blocked_by: ["0098"]
nick_input: sign-off
completed: 2026-12-19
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

- [x] One command does a step's bookkeeping, safe to repeat, and prints
      each launch ready to send.
- [x] `watch --until-event` and `course` print the launches the step
      made.
- [x] The handles and every ended session's usage go in one call,
      without a file, a late usage still keyed to its start.
- [x] The conduct skill's wake turn is: the user, the launches, one
      call, the watcher.
- [x] Nick signs off.
- [x] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- CLI: on a course with two slots and four items, the step makes two
  worktrees and starts and prints two launches; run again, nothing new;
  after a `finish landed`, it removes that worktree and starts the next.
- CLI: `watch --until-event` ending on a `finish` prints the next launch.
- CLI: the handles and usage call, a usage given after its `finish`.

## Completion notes

`shuyi-crew step --harness <h>` is the step: it fetches `origin` for a
project landing by pull request; removes the worktrees of the starts it made whose item
landed (`git worktree remove`, never forced: one git refuses is `kept`
and tried again); plans; and for each item admitted makes
`.worktrees/<item>` in the conductor's checkout (the folder ignores
itself) on its branch from the `main` it lands on, and journals its
start. It prints `shuyi-crew/step/v1` on one line
(`crates/shuyi-crew/schemas/step.v1.json`): `launches`, each with the
worker's whole prompt (`conduct::worker_prompt`, the brief of
`worker-brief.md` in code), `resume` (idle runs the plan offers again,
left to the skill's judgment), `unlaunched` (starts with no handle yet),
`not_started` with why, `removed`, `kept` and `notes`. A lock in the
store keeps two steps of one clone from both starting an item. `watch
--until-event --harness <h>` runs it before it exits, and `course
--harness <h>` runs it and answers with its plan (one plan, not two),
each printing its answer as the last line, a failed step as a line with
`error`. `shuyi-crew journal sessions` journals the handles (`--handle
<item>=<handle>`, a `session` event) and the usage (`--usage <handle>
--tokens --tool-calls --wall-ms`) it is given, all checked before any
is written, and plans nothing. The conduct skill's wake turn is now the
user, the launches, `journal sessions`, and the watcher; the start runs
`course` in the background; it reads `journal-events.md` only for an
event the step doesn't settle.

Choices a reader wouldn't expect:
- **The handles and usage call is `journal sessions`, and plans
  nothing.** A first cut had it as `step` with flags, but on the demo a
  plan takes about 14 seconds (each project command starts PowerShell),
  all of it inside the conductor's turn; the watcher's step fills a slot
  freed meanwhile instead. For the same reason the skill runs `course`
  in the background, and `course --harness` answers with the step's plan
  rather than planning twice (41 seconds before, on the demo). A usage is keyed by the session's handle to the
  start that handle is on, open or closed, and carries the handle
  (`usage.session`), so it is journaled once however late it comes; the
  role is the worker's for a start's first handle, a successor's after.
- **How an item starts comes from the project's `graph`**, which gains
  optional `branch`, `model`, `effort` and `agents` (graph v1, additive;
  `cargo xtask tickets graph` prints the ticket's lines and the
  `t<NNNN>-<slug>` branch `ticket start` names), since Shuyi Crew reads
  no ticket file (rule 4). An item without a model and effort is
  `not_started`; without a branch, it works on `crew/<id>`. This touched
  `answers.rs`, `xtask/src/tickets.rs`, `docs/schemas/graph.v1.json` and
  `docs/shuyi-crew-ron.md`, beyond the Scope's list.
- **A `start` records the `harness` and `effort`** it was launched at,
  so a later usage needs neither (journal-event v1, additive).
- **0078's taken check moved into the step**: the skill no longer runs
  `cargo xtask ticket taken` before a worktree; the step fetches
  `origin --prune`, and `tickets ready` leaves out what another clone
  took. `xtask/tests/taken.rs`'s guard on the skill reads the new words,
  and `a_step_fetches_origin_for_a_project_landing_by_pull_request`
  guards the code.
- `course` and `watch` take `--agents` beside `--harness`, for a count
  the user volunteered.

The stop hook's harnesses (Codex) keep the old path: without
`--harness`, `watch` and `course` print what they did before.

Nick's sign-off (the demo course run again) is asked in this session
once the PR is open: only he can run his course.

His first run of it (2026-12-19, `D:\shuyi-crew-demo-0102`): "better...
still some delays". Its transcript showed two: a question of his
answered after 40 seconds, the conductor having run `status` (which runs
the project's commands) to answer it; and each launch taking about 9
seconds, the conductor writing out a 2.7 KB prompt. The skill now
answers the user from `status --pane --json` (the store alone, 0.2
seconds), and the step writes each worker's brief to the store's
`briefs/<start>.md`, the launch prompt a few lines naming it. The run
also journaled D01's usage empty before its numbers came, and refused
the numbers as journaled before: an empty usage now gives way to the
numbers that come later. And D03 landed before its report: 0107.

Nick signed off on 2026-12-19 after his second run (`D:\shuyi-crew-demo-0102-2`): "much faster now".

Coordinated: told 0099 (`local_6be203b1-fdfb-492d-8a2a-524597a72a59`) and 0101 (`local_64739b5c-db6a-4202-a2d7-5a25b39fa611`) before the first edit
Coordinated: 0101 (no shared piece; 0102 lands first, 0101 lands second and resolves the one-line CHANGELOG.md merge; no draft)

Follow-ups: 0107 (a conductor's item lands only after its report: in the sign-off demo, D03 landed before its worker's `report`).
