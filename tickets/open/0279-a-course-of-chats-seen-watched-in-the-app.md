---
id: "0279"
title: "A course of chats seen watched in the real Claude desktop app: after a merge the main chat still starts the next chats"
type: feature
change: feature
milestone: "0.4.0"
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: in-progress
blocked_by: ["0258"]
nick_input: setup
completed:
---

# 0279 — A course of chats seen watched in the app

## Context

0258 has Shuyi Crew watch a course of chats itself, by a process outside
the main chat. Its tests, and a check by hand from a session of the app,
show that the process outlives the call that starts it, has no window and
ends without a word. One part of its acceptance was not seen, as only a
real course of chats shows it: that the app still lets the main chat start
the next chats after such a watcher journaled a merge. The app decides that
by what opened the turn (0097), and nothing here can play it.

**Ready on landing:** it waits on nothing but 0258 and Nick's setup below,
which its session asks for when it starts.

## Nick input

**Setup:** in a chat of the Claude desktop app on this repository, ask for
two or more small ready tickets "each in its own chat, one at a time". The
session watches from there; nothing else is yours to do.

## Scope

**Touches:** `docs/course.md`

**In:**
- In that course, see and note with the journal's event ids: the watcher
  started by `course … --chats` (`watcher.json` names the course); a merge
  in the journal within 10 s with no turn of the main chat opened by it;
  the next chat started by itself on the app's next notice; no window.
- See the watcher end after the course does (`watcher.ended`).
- Say in `docs/course.md`, *Where workers are chats of their own*, what was
  seen and when. What differs becomes a `bug` ticket.

**Out (do not do):**
- Changing how the watcher works.

## Implementation steps

1. Once Nick's course runs, read the journal and the store's `watcher.*`
   files; run nothing in the main chat's background.
2. Write what was seen.

## Acceptance criteria

- [ ] A merge the watcher journaled is followed by a chat the main chat
      started by itself, both named by their event ids.
- [ ] No turn of the main chat was opened by the watcher, and no window.
- [ ] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- None beyond 0258's: this is seen by hand.

**Estimated size:** small.

## Completion notes

*(Filled in by the session that completes the ticket.)*
