---
id: "0299"
title: "The main chat's turn never ends with work under way and no watcher, whether or not a pull request is open"
type: bug
milestone: "0.4.2"
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: todo
blocked_by: []
nick_input: none
completed:
---

# 0299 — The main chat's turn never ends with work under way and no watcher, whether or not a pull request is open

## Context

**Fourth of 0296 to 0304 by harm to Nick.** With no watcher, nothing fills a
free place, and nobody hears an event until a worker's end or Nick opens a
turn.

**Why code.** Nick, 2026-12-31, on a step that lived only in a skill and was
forgotten three times that day: "stop adding this shit to memory add it as a
deterministic hook or mod". An audit of every such step that day found this one
(`AGENTS.md` rule 2, ticket 0135).

**What exists.** The `Stop` hook holds the main chat's turn when no watcher
runs, and gives the command (0257). But only while a pull request of the
course is open: `unwatched` in `stophook.rs` asks for a command that
`unwatched.rs` gives only then. At the start of a course, or between two
waves, no pull request is open, and the turn ends unheld. For that time the
skill's step 4 is all there is.

Crew can't start the watcher for a course of sub-agents: only a background
command of the chat's own wakes it as it exits. So the hook asks, and the chat
runs what it is given.

**Beside others:** 0278 adds pull requests to the same list, 0295 has the hook
look for pull requests first. Neither blocks it.

**Ready on landing:** nothing has to come before it.

## Nick input

None.

## Scope

**Touches:** `crates/shuyi-crew/src/stophook.rs`, `crates/shuyi-crew/src/unwatched.rs`, `crates/shuyi-crew/tests/hook.rs`, `studio/skills/conduct/SKILL.md`, `xtask/tests/skills.rs`, `docs/course.md`, `docs/studio-hooks.md`, `changelog/0299.md`

**In:**
- **The hook holds the turn** of the main chat when no watcher of its own runs
  and the course in force has any of: a run at work, a start with no worker
  yet, an item the last plan would start, or, as today, an open pull request.
- **The same limits as 0257:** three times a turn, then let go with one plain
  line to the user; nothing when the user interrupts, when each open run is
  paused, when the course is ended or done, or when the check itself fails.
- **It stays cheap:** the journal and the last plan are read, no project
  command and no host for what is new here.
- **In a course of chats** it gives `shuyi-crew watch --now --prose` in the
  foreground, as today.
- The skill's lines on when to start the watcher again go. What stays is the
  line that says to run what the hook gives.

**Out (do not do):**
- A sub-agent's turn, or another chat's.
- What ends a watcher (0263).

## Implementation steps

1. One function that says whether the course has work under way, from the
   journal and the last plan, used by the hook alone.
2. The words of the hold, which name work and not pull requests when there are
   none.

## Acceptance criteria

- [ ] **A main chat that starts no watcher and has no skill in play** is held
      with the command, with one worker at work and no pull request (a test on
      the hook's input).
- [ ] The same with only an item that can start, and with only a start that has
      no worker.
- [ ] Not held: a watcher runs; each run paused; every item landed; no course;
      a sub-agent's stop; a fourth time in one turn.
- [ ] The hook runs no project command and asks no host when no pull request is
      known (a test).
- [ ] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- Those named, in `crates/shuyi-crew/tests/hook.rs`.

**Guard (planned):** the first.

**Estimated size:** small.

## Completion notes

*(Filled in by the session that completes the ticket: what was done,
the choices a reader wouldn't expect (an interface or a format that
differs from what Scope names, a split), notes for Nick, and always a `Follow-ups:` line naming the
tickets it leaves, each already written and each item starting with its
id, or saying `Follow-ups: none`. A `bug` adds a `Guard:`
line: what now fails if the problem comes back, or `Guard: none, <why>`.
A criterion that wasn't done stays unticked, `- [ ] ~~…~~ (not done:
moved to NNNN)` or `(not done: dropped, <why>)`.)*
