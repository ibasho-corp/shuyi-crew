---
id: "0122"
title: "The conductor keeps its own context small: every non-trivial job runs in a sub-agent and comes back short, its chat compacts at 400K rather than the model's full window, and no command floods a wake turn"
type: feature
milestone: "0.3.0"
model: opus-5.5 / gpt-6.1-sol
effort: medium
status: in-progress
blocked_by: []
nick_input: none
completed:
---

# 0122 — The conductor keeps its context small

## Context

Nick, 2026-12-19, during the course "Finish 0.3.0", after asking whether
any ticket planned a compaction strategy for the conductor (his "main
chat": the chat running a course with the `conduct` skill), in his
words: "I think we can build a compactor or manage the context in some
way to keep EVERYTHING non trivial off the main thread... like u know,
when I ask for a new ticket, always run that thru a subsession before
doing your bookkeeping, and probably main chat should be set to 400K
compaction rather than 1M, etc".

That is his product decision, and it reverses `docs/charter.md`'s line
that Shuyi Crew "builds no compactor" as far as the conductor's own
context goes: Shuyi Crew now manages what enters the conductor's chat
and when it compacts. It still writes no summariser of its own; the
harness compacts, and the charter refusal (3705) stays the guard for a
rule a compaction drops.

What fills the conductor today, seen in the same course: it wrote 0119,
0120 and 0121 in its own chat (reading the template, the skill, the
code each touches), read a 264 KB watcher output (0121), and answered
Nick's questions by reading files itself. Each is work a sub-agent can
do and hand back in a few lines.

Nick, 2026-12-20, on learning that 400K tokens is about 1,000 pages of
prose but far fewer of code, JSON and logs: "we need to minimize all of
that clutter in the main session as much as possible and keep it to
99.9% prose". So what reaches the conductor's chat is prose: no JSON,
journal lines, diffs, logs, help text or command dumps. The detail
stays in files the conductor passes on by path.

And, the same day, so that this costs nothing in quality: "there should
be no observable quality drop from this either, like if things need to
be said, say them thru a condensing agent... 10,000 lines of json log
errors should be thru a session that says 'agent working on xyz task
failed with this specific error, here's the action that needs to
happen' if it absolutely MUST come to the conductor, otherwise it
should resolve itself".

And, about the conductor answering each background notice with a line
like "Nothing new: the 0120 worker is still waiting on its own
background checks.": "this should not have been outputted imo,
suppress this to avoid filling ur own context and from distracting
me".

This is the **prevention** side. The **recovery** side, what happens at
a compaction (`PreCompact` writing `journal --handoff`, `SessionStart`
on `compact` re-injecting `journal --compacted` and `status`), is
ticket 0042's, and this ticket adds no compaction hook. Ticket 0121
bounds the watcher's flood of `conflict` events; this ticket bounds
every other command's output to the conductor and leaves `watch` to
0121. Ticket 0120 makes adding a ticket to a running course one call;
this ticket makes the writing of that ticket run off the conductor's
thread. Neither blocks this one: if either is done, build on it; if
not, the skill's lines name the call as it stands.

## Nick input

None. (The decision is made above; the technical choices are below.)

## Scope

**Touches:** `studio/skills/conduct/SKILL.md`, `studio/skills/conduct/references/off-thread.md`, `studio/skills/conduct/references/course.md`, `studio/skills/conduct/references/worker-brief.md`, `studio/hooks/register.tsx`, `studio/README.md`, `crates/shuyi-crew/harnesses.ron`, `crates/shuyi-crew/src/harness.rs`, `crates/shuyi-crew/src/step.rs`, `crates/shuyi-crew/src/status.rs`, `crates/shuyi-crew/src/course.rs`, `crates/shuyi-crew/src/watch.rs`, `crates/shuyi-crew/tests/conduct.rs`, `docs/charter.md`, `docs/course.md`

**In:**
- **Off the thread.** The conduct skill names the jobs that never run
  in the conductor's own chat, each in a sub-agent (Claude Code: a
  background sub-agent; Codex and Grok Build: their own sub-agent or a
  new session, as `harnesses.ron`'s `ParallelWorkers` row says) that
  hands back a result of at most about 10 lines:
  - **a ticket the user asks for mid-course**: the sub-agent searches,
    reserves the id for the worker's future `t<id>-<slug>` branch,
    writes the file with `write-ticket` and runs the ticket lint; it
    commits nothing. The conductor then only adds it to the course
    (0120's call where it exists) and launches;
  - **a question the user asks** that needs more than `status --pane
    --json` or one short file read (a code question, "do we have a
    ticket for …", a PR's state);
  - **reading a large output**: a failed command's log, a worker's
    long report, a diff, a CI log. The conductor gets the sub-agent's
    verdict and the path to the whole;
  - **writing a retro or end report's long parts**, where
    `references/retro.md` asks for more than the step prints.
  Each job's brief is written out in a new reference,
  `references/off-thread.md`: the goal, the files to read, what to
  leave uncommitted, and the hand-back's shape. The skill's wake turn
  keeps its order (the user, the launches, the one call, the watcher);
  an off-thread job starts in the background in step 1 and its result
  is a wake turn of its own.
- **What stays on the thread**: answering from `status --pane --json`,
  the launches with the step's own prompts, `journal sessions`, the
  watcher, and the one-line answers. The skill says so, so the rule is
  "off unless listed", not "on unless heavy".
- **The conductor compacts at 400K tokens, never a worker.** The
  worker checks Claude Code's docs on the day for what controls the
  auto-compaction point (a setting in `settings.json`, an environment
  variable for the auto-compact window or its percentage, or a
  per-session control) and picks, in this order:
  1. a per-session control the mod (`register.tsx`) or a `shuyi-crew
     hook claude-code SessionStart` call can set for the conductor's
     session alone, when the `conduct` skill starts;
  2. an environment variable or flag given only to the conductor's
     session at its start, which Shuyi Studio sets where it starts that
     session, and the skill's first course step tells the user how to
     start it where it doesn't;
  3. where neither exists: the mod reads the conductor's context use
     (the status line's context-window fields, or `$.session`'s), and
     past 400K tokens the conductor's next wake turn ends with a
     one-line ask to the user to run `/compact`, after 0042's
     `journal --handoff` where it exists.
  Workers keep the harness's default: nothing this ticket sets reaches
  a sub-agent or a worker session (a setting a worker would inherit is
  refused for option 1 and 2). The 400K figure lives in one place
  (a constant in the mod, or a `shuyi-crew.ron`-free default in the
  CLI), named in `docs/course.md`.
- **Codex and Grok Build**: the same where their harness allows it,
  checked against their docs on the day; else a new `harnesses.ron`
  row, `ConductorCompactPoint` ("sets the conductor's compaction point
  alone"), `Known` for what was checked, `No` or `ToVerify` with what
  stands in for it, and `bare-mcp` `No`.
- **A bound on what a command prints into a wake turn.** `step`'s
  launches (one row per launch with its few-line prompt, never the
  brief's text), `journal sessions`, `course` (its answer while a
  course runs) and `status --pane --json` each print at most a fixed
  number of bytes to the conductor; past it, a count per kind and the
  path or command that prints the whole. `watch` is 0121's bound and is
  not changed here; the one limit both use is shared, if 0121 is done,
  or defined here for 0121 to use, if not.
- **Prose only in the conductor's chat** (Nick, 2026-12-20). Every
  `shuyi-crew` command the conductor runs in a wake turn has a prose
  form of a few lines, and the skill uses only that form there; the
  JSON forms stay for the mod and for workers. The step's launch rows
  (each worker's prompt and model) go to a file under the store that
  the prose names, and the conductor launches from it by path: the
  rows never pass through its context (where the harness's sub-agent
  tool needs the prompt inline, the prompt is one line naming the brief
  file, and nothing more). The answer to the user comes from a prose
  form of `status --pane` in place of its `--json`.
- **Hand-backs are prose.** A worker's or an off-thread sub-agent's
  hand-back to the conductor is a few prose lines, with the detail in a
  file it names (`references/worker-brief.md` and
  `references/off-thread.md` say so). A relayed CI or review event
  reaches the item's worker without its text entering the conductor's
  chat where the harness allows (the worker reads it from the store or
  the PR); where it doesn't, the conductor relays one line and the
  path. The conductor relays and never fixes an item's pull request
  itself (Nick, 2026-12-20, quoted in 0097). In the desktop app such
  an event stops reaching the conductor at all once 0097 lands: a
  worker's pull request is then bound to the worker's own session,
  Auto-fix there, and 0097 holds that requirement and its test.
- **Resolve first** (Nick, 2026-12-20). A failure is handled where it
  happens: by the item's worker, or by a fresh sub-agent started for it
  (`references/off-thread.md` gives its brief). It reaches the
  conductor only when the conductor or the user must act (a decision,
  a blocked item, a product question); otherwise it resolves itself
  and wakes nobody. The skill and the worker brief name which failures
  must reach the conductor; any other is the worker's.
- **A condensing sub-agent** for a failure that must reach the
  conductor: it reads the raw output and hands back three things in
  prose: which item and which task failed, the specific error (its
  exact message, quoted once), and the action needed and whose it is
  (the conductor's, the user's, or the worker's after an answer). The
  raw output stays in a file it names.
- **No quality drop.** Nothing the conductor needs to decide is lost:
  the condensed hand-back carries everything a decision needs, and the
  file holds the rest for a later look.
- **Silent when nothing is the user's** (Nick, 2026-12-20). A wake
  turn with nothing the user must know or do sends the user no message.
  The conductor speaks only for: a PR ready to merge, a decision or
  action that is the user's, a failure that reached it (above), or an
  answer to the user's own message. The skill lists these four and says
  nothing else is said.
- **Better, no wake.** Notices that need nothing of the conductor (a
  worker waiting on its own background work, a peer message between
  two workers, a worker's progress) don't wake it where the harness
  allows: the watcher doesn't end on them (in the same filter 0121
  adds for conflicts, if it is done; here, if not), and on Claude Code
  the worker's own background exits are the worker's, not the
  conductor's. Where the harness still wakes it, the turn ends with no
  message.
- `docs/charter.md`'s opening says what this ticket changed: Shuyi Crew
  keeps the conductor's own context small and sets when it compacts;
  the harness still compacts, and the charter refusal stays.

**Out (do not do):**
- Any compaction hook, handoff block or re-inject: 0042's.
- The watcher's conflict filter and output bound: 0121's (this ticket adds only the no-wake notices above).
- Changing a worker's compaction point, budget or context.
- A summariser written in Shuyi Crew, or any LLM call of its own.
- Writing to the user's or the project's tracked Claude Code settings
  to set the conductor's point (a setting there reaches every session,
  workers too).

## Implementation steps

1. Check Claude Code's, Codex's and Grok Build's docs on the day for
   the compaction point's controls, and record each in `harnesses.ron`.
   This comes first: it picks the option in Scope.
2. Write `references/off-thread.md` and the skill's lines; move the
   mid-course ticket, the question and the large-output read off the
   thread.
3. Set the conductor's compaction point by the option step 1 picked.
4. The output bound for `step`, `journal sessions`, `course` and
   `status --pane --json`, with tests.
5. `docs/charter.md`, `docs/course.md`, `studio/README.md`.

## Acceptance criteria

- [ ] The conduct skill lists the jobs that run off the conductor's
      thread, and `references/off-thread.md` gives each a brief and a
      hand-back of at most about 10 lines; the mid-course ticket's
      brief writes and lints the ticket and commits nothing.
- [ ] A test reads the skill and fails if it tells the conductor to
      write a ticket itself (a `write-ticket` step in its own chat)
      rather than through a sub-agent.
- [ ] On Claude Code, the conductor's session compacts at 400K tokens
      (or, by option 3, asks for `/compact` past 400K), and a worker's
      session started in the same course keeps the harness's default:
      shown by a test of the mod or the hook, and the option used named
      in the completion notes with the docs page and date checked.
- [ ] `harnesses.ron` has the conductor's compaction point for each
      harness, each cell `Known` with its date and source, or `No` /
      `ToVerify` with what stands in for it.
- [ ] Past its bound, `step`, `journal sessions`, `course` and `status
      --pane --json` print counts and where the whole is, not lines (a
      test each, with a temp repository).
- [ ] A test over a recorded wake turn (a fixture course: one landed
      item, one launch, one worker hand-back, one CI event) collects
      every tool result the conductor's skill calls for in that turn,
      and fails if they total more than 2 KB or if any of them parses
      as JSON, holds a journal line (`E<n>` event record), a diff hunk
      or a command's help text. The launch rows are read from the file
      the prose names, not from the turn's output.
- [ ] The worker brief and `references/off-thread.md` ask for a prose
      hand-back of a few lines with a file for the detail, and a test
      reads them for it.
- [ ] The recorded wake-turn test has a turn whose only events are a
      worker waiting on its background work and a peer message between
      two workers: the watcher doesn't end on them (no wake turn), and
      where a fixture forces the wake the turn's message to the user
      is empty. A turn with a PR ready to merge, a decision that is the
      user's, a failure that reached it, or a user message has one.
- [ ] A recorded case, a large JSON failure log (thousands of lines)
      of an item's worker that needs the user's decision: the condensed
      hand-back that reaches the conductor is a few prose lines naming
      the item and task, the exact error message, and the next action
      and whose it is, and names the file with the raw log; a test
      checks each of the three against the fixture's expected values
      and that no raw log line reaches the conductor.
- [ ] A recorded case of a failure the worker fixes itself (a failing
      test it repairs): nothing reaches the conductor and no wake turn
      starts for it (a test over the journal and the watcher).
- [ ] `docs/charter.md` no longer says Shuyi Crew builds nothing for
      the conductor's context, and names this ticket.
- [ ] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- The output bound per command, with temp repositories.
- The skill check (no in-chat ticket writing).
- The recorded wake turn's prose check (size and no JSON, journal
  lines, diffs or help text), and the launch file read by path.
- The two failure cases: the condensed hand-back of a large JSON log
  (item, exact error, action and owner, raw file named), and a failure
  that resolves itself and wakes nobody.
- The compaction point: set for the conductor's session and absent
  from a worker's (the mod's test, or the hook's in
  `crates/shuyi-crew/tests/conduct.rs`).

## Completion notes
