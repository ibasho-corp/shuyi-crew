---
id: "0246"
title: "A chat's last folder that Crew made is removed once its item landed and the chat is done with it, not only when another course is set or this one is ended"
type: bug
milestone: "0.4.2"
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: todo
blocked_by: ["0238"]
nick_input: none
completed:
---

# 0246 — A chat's last folder goes with its landing

## Context

In a course of chats, a chat that takes its next item itself works it in a
folder Crew makes, `.claude/worktrees/crew-<item>` (0238). Crew removes that
folder once the item landed and the chat has taken another. The chat's last
one it keeps, as the chat still sits in it (`next.rs`, `sits_in`), until the
course is over. But a course is over only when another is set or someone
calls `course --end`; the last landing doesn't end it.

**Seen** in 0238's second recorded run (2026-12-27, a private repository of
Nick's): four items, two chats, all merged and clean. `crew-N03` and
`crew-N04`, each its chat's last folder, stayed, also after the user had
both chats archived, which removes the app's own folders only. The
conductor could only say that they "may need removing separately". A next
course in that clone would have removed them.

**Why it isn't a line.** The folder can't go at the landing: the chat's own
wait for the merge (`shuyi-crew pr <item> --wait`) then wakes it for one
more turn, whose commands run there. Nothing in the journal says when that
turn is over, and an idle chat has no process in the folder.

0245 (a finished course is not today's goal) writes the rule for a course
whose items all landed. Use it here if it has landed.

**Ready on landing:** 0238's pull request finishes its only blocker.

## Nick input

None.

## Scope

**Touches:** `crates/shuyi-crew/src/next.rs`, `crates/shuyi-crew/src/step.rs`, `crates/shuyi-crew/src/conduct.rs`, `crates/shuyi-crew/tests/next.rs`, `studio/skills/conduct/references/chats.md`, `docs/course.md`, `changelog/0246.md`

**In:**
- A way for Crew to know that the chat is done with the folder. Suggested:
  when `next <item>` has nothing for a chat with no open run left, its
  answer sends the chat back to its first folder, the app's own, with
  `EnterWorktree`, and Crew notes it; `sits_in` then lets the folder go.
- The conductor's last look of the course removes it, by the same rules as
  any other folder: landed, clean, nothing running in it.
- A chat the user archived before that keeps no folder of Crew's for ever.

**Out (do not do):**
- Removing a folder with changes in it, or one the app made.
- Ending the course by itself at its last landing (0245's *Out*).

## Implementation steps

1. See in the desktop app what a chat does whose folder is gone, and that
   it can go back to the app's own.
2. The note, `sits_in`, the answer's words, the docs.

## Acceptance criteria

- [ ] In a course of chats whose items all landed, no `crew-<item>` folder
      is left after the conductor's look that follows the chats' last
      turns, with no other course set and none ended (a test).
- [ ] A folder whose chat has a turn left, or that holds a change, stays
      (tests).
- [ ] The completion notes say what step 1 showed.
- [ ] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- `crates/shuyi-crew/tests/next.rs`: each case above.

## Completion notes

*(Filled in by the session that completes the ticket: what was done,
the choices a reader wouldn't expect (an interface or a format that
differs from what Scope names, a split), notes for Nick, and always a `Follow-ups:` line naming the
tickets it leaves, each already written and each item starting with its
id, or saying `Follow-ups: none`. A `bug` adds a `Guard:`
line: what now fails if the problem comes back, or `Guard: none, <why>`.
A criterion that wasn't done stays unticked, `- [ ] ~~…~~ (not done:
moved to NNNN)` or `(not done: dropped, <why>)`.)*
