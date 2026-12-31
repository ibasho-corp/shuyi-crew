---
id: "0279"
title: "A course of chats seen watched in the real Claude desktop app: after a merge the main chat still starts the next chats"
type: feature
change: feature
milestone: "0.4.0"
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: done
blocked_by: ["0258"]
nick_input: setup
completed: 2026-12-31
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

**Moved to a separate demo project** (2026-12-31), `D:/shuyi-crew-demo-0279`:
this repository's own course was running, and a new `course` replaces the one
in force. Nick started it there with "Work the ready tickets, each in its own
chat, one at a time."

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

- [x] A merge the watcher journaled is followed by a chat the main chat
      started by itself, both named by their event ids.
- [x] No turn of the main chat was opened by the watcher, and no window.
- [x] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- None beyond 0258's: this is seen by hand.

**Estimated size:** small.

## Completion notes

**Done:** seen in a real course of chats, and written in `docs/course.md`.
Nothing differed from what 0258 says, so there is no `bug` ticket.

**The run** (2026-12-31, the desktop app, Claude Code 2.1.358, Windows; a
build of `a18f7d7a`, which has 0258; three tickets, one at a time). Read from
the demo's journal, its stand-in host's records and the four chats'
transcripts; times in UTC, event ids the demo's:

| | Merged | Watcher's `finish landed` | The worker's chat ended its turn | Next item's start | Its chat's handle |
| --- | --- | --- | --- | --- | --- |
| W01 | 17:06:06 | E21, 17:06:08 | 17:06:20 | W02: E25, 17:06:31 | E26 |
| W02 | 17:08:54 | E42, 17:08:56 | 17:09:11 | W03: E46, 17:09:19 | E47 |
| W03 | 17:11:43 | E62, 17:11:45 | 17:12:02 | none left | |

- *The watcher* was started by the course's own call (`course ... --chats`,
  E3); its record names the course E3.
- *Turns of the main chat:* four. The first is Nick's one message; the other
  three are the app's notice that a worker's chat finished a turn. None was
  opened by the watcher: at each merge the main chat was idle, and its next
  turn began with that notice. The app refused no start.
- *Who journaled the merges:* the watcher. The main chat made no call between
  its turns, and `land` writes only the `merge-done`.
- *Its end:* `watcher.ended` says "nothing is open", 17:11:53, about 10 s
  after the last merge and before the main chat's last turn. The course was
  not ended by hand, so this is 0258's end with nothing open.
- *Reported by Nick,* asked whether a black window flashed up or he had to
  type anything in the main chat: "No, neither".

**Not part of this run: GitHub's own listener.** The demo has no GitHub
repository: `origin` is a bare repository in its `.git`, and a script stood in
for the host through `land.pr_state`, `pr_ready`, `pr_wait` and `merge`. So
the 2 to 3 s are the watcher's with `pr_wait`, not GitHub's. What the app
decides by, the kind of turn, is the same either way.

Follow-ups: none
