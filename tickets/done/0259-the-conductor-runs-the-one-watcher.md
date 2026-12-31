---
id: "0259"
title: "The conduct skill says the conductor runs the one watcher and writes no listener of its own, registers a pull request with no item, and asks the user to merge only on a fresh `ready`"
type: feature
change: feature
milestone: "0.4.0"
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: done
blocked_by: ["0256", "0257"]
nick_input: none
completed: 2026-12-31
---

# 0259 — The conductor runs the one watcher

## Context

The end of Nick's request of 2026-12-28 (whole in 0254; "I want it in
0.4.0."):

> Update the `conduct` skill to match: the conductor runs the one watcher
> and writes no listener scripts of its own.

That day a conductor in Shuyi Engine had started five `gh event listen`
commands by hand beside its own `watch`, because nothing of Crew's
listened there. 0255 to 0257 make that needless and enforce it; this makes
the text say what is true. It waits for both so it names commands that
exist.

**Side by side** with 0258 (which owns `chats.md`) and 0260. 0244 and 0217
change `SKILL.md` too: the second to land merges the other in.

## Nick input

None: the skill's text isn't part of how Studio looks (0132).

## Scope

**Touches:** `studio/skills/conduct/SKILL.md`, `studio/skills/conduct/references/journal-events.md`, `studio/skills/conduct/references/worker-brief.md`, `studio/skills/conduct/references/course.md`, `studio/skills/conduct/references/off-thread.md`, `.claude/skills/work-ticket/SKILL.md`, `.claude/skills/write-ticket/SKILL.md`, `xtask/tests/skills.rs`, `docs/course.md`, `changelog/0259.md`

**In:**
- **Step 4 of the skill**: the one watcher hears every open pull request of
  the course by itself, on `github.com` with nothing for the project to
  name. On another host it hears only what `land.pr_state` and
  `land.pr_wait` tell it, and the skill says so: with neither named, no
  pull request there is watched. The
  conductor and its workers never run `gh event listen`, `gh pr checks
  --watch` or a loop of their own for a course's merge, and never count
  listeners. A worker still waits for its own checks before it hands back.
- **A pull request with no item** (one that only adds tickets): in the
  same turn it is opened, `shuyi-crew pr --add <number>`.
- **What wakes it**: a row in `journal-events.md` for each: a conflict, a
  failed check, all checks finished, the watcher that can only poll, and
  the watcher another took over from. A failed check of an item is its
  worker's to fix, as today; of a pull request with no item, whoever wrote
  it. "Can only poll" is told to the user once, in the line's own words.
- **The Stop hook's reason**: run the command it gives, and nothing else.
- **Ready to merge**: the sentences on `shuyi-crew pr <item>` stay, and
  lose "where the project names" for a project on GitHub. A line that says
  `merged` ends the ask: it is never offered again.
- **`write-ticket` step 7 and the off-thread brief** name the registration
  for a pull request that only adds tickets.
- `xtask/tests/skills.rs` keeps the new sentences, and fails on a skill
  that has an agent run `gh event listen` for a course.

**Out (do not do):**
- Any change of code in `crates/`; `chats.md` (0258).
- `watch-own`, for a session with no conductor (0113): it stays.

## Implementation steps

1. Read the commands' real output first, and quote it.
2. Shorten as much as is added: the skill is read at every compaction.

## Acceptance criteria

- [x] No skill tells an agent to start or track a listener for a course's
      pull request, and the test fails when such a line is put back.
- [x] Each wake 0255 can give has its row, and each command named exists
      (the existing test of the skills' commands).
- [x] `SKILL.md` is no longer than before, in bytes.
- [x] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- `xtask/tests/skills.rs`.

**Estimated size:** small, prose and one test.

## Completion notes

The conduct skill's step 4 says the one watcher hears every open pull
request of the course, that nobody starts or counts a listener, how a pull
request with no item joins, and what to do when the `Stop` hook holds the
turn. `journal-events.md` has a row for each wake of 0255, in the words the
commands print: "… conflicts with `main`.", "A check failed on …", all checks
finished, "Pull requests aren't watched live …" and "A newer `shuyi-crew
watch` of this clone took over from this one."

- `references/off-thread.md` joined Touches: Scope names its brief.
- `docs/course.md` needed no change: 0256 to 0258 had brought it up to date.
- `work-ticket` keeps `watch-own` and no longer spells out the `gh` command
  it runs, so the test can refuse `gh event listen`, `gh pr checks` and
  "listener" in every skill, but for the one sentence that forbids them. A
  worker's brief, which Crew writes, still has it wait for its own checks.
- `SKILL.md` went from 36,679 to 36,664 bytes; what was cut was said twice.

Coordinated: no peers

Follow-ups: none
