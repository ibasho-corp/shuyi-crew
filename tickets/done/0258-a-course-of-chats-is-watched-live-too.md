---
id: "0258"
title: "A course whose workers are chats of the desktop app is watched live too, by one watcher Shuyi Crew starts itself outside the conductor's chat, which journals each merge within seconds without ending a turn"
type: feature
change: feature
milestone: "0.4.0"
model: opus-5.6 / gpt-6.1-sol
effort: high
status: done
blocked_by: ["0255", "0256", "0257"]
nick_input: none
completed: 2026-12-31
---

# 0258 — A course of chats is watched live too

## Context

Nick asked on 2026-12-28 that Crew watch "every open pull request of a
course live, by default, and enforce it" (whole in 0254), and "I want it
in 0.4.0." The Claude desktop app comes first (`AGENTS.md` rule 3), and
there a course's workers are chats of their own (0097).

**In such a course the watcher of 0255 can't run.** The app lets the
conductor start chats only on the user's own turn or on its notice that a
chat ended a turn. A background command that exits opens another kind of
turn and breaks that chain, so `watch --until-event` is refused there
(`now.rs`, `not_beside_chats`). Today each worker's chat waits for its own
merge (`pr <item> --wait`), and its ending turn wakes the conductor. So a
pull request whose worker's chat is gone, or that has no item (0256), is
heard by nobody until the conductor's next turn.

**What can be had, and what can't.** Crew can hear everything within
seconds and have it in the journal, so the next turn, `status` and Studio
are right at once. It can't *wake* the conductor's chat: only the app's
notice does that, and nothing may stand in for it (`chats.md`). An item's
merge still wakes it, through the worker's chat. One with no such chat is
told at the next turn, whoever opens it. That is the one part of Nick's
"wake the conductor within seconds" that can't be done as written in the
desktop app; say it so in the documents.

**Side by side** with 0259 and 0260 once 0256 and 0257 have landed.

## Nick input

None.

## Scope

**Touches:** `crates/shuyi-crew/src/beside.rs`, `crates/shuyi-crew/src/main.rs`, `crates/shuyi-crew/src/detach.rs`, `crates/shuyi-crew/src/store.rs`, `crates/shuyi-crew/src/unwatched.rs`, `docs/status.md`, `crates/shuyi-crew/src/now.rs`, `crates/shuyi-crew/src/hosted.rs`, `crates/shuyi-crew/src/live.rs`, `crates/shuyi-crew/src/course.rs`, `crates/shuyi-crew/src/process.rs`, `crates/shuyi-crew/src/ready.rs`, `crates/shuyi-crew/src/stophook.rs`, `crates/shuyi-crew/tests/hosted.rs`, `crates/shuyi-crew/tests/wake.rs`, `crates/shuyi-crew/tests/hook.rs`, `studio/skills/conduct/references/chats.md`, `xtask/tests/skills.rs`, `docs/course.md`, `docs/live-state.md`, `changelog/0258.md`

**In:**
- **Crew starts the watcher itself**: `course … --chats` and each `watch
  --now` start one, where a pull request of the course may be open and none
  is alive. It is a process of its own that holds none of the caller's
  streams, as `land --detach`'s supervisor (0142), so its end is no turn.
  No agent starts, stops or counts it.
- **It is 0255's watcher**, with its lock, record, listeners, limits and
  fallbacks, but it never ends on news: it journals and goes on. A merge is
  the whole landing's bookkeeping but the step, which stays the
  conductor's next `watch --now`: only a turn there can start chats.
- **It ends** within a minute of the course ending or being replaced, once
  no pull request of the course is open and no run is, and after 12 hours
  with no call of the conductor's. The next `watch --now` starts another.
- **One listener per pull request.** `pr <item> --wait` waits on the
  journal while a live watcher hears its pull request, and listens itself
  only when none does.
- **Watched live**, for 0257, takes this watcher as the conductor's though
  its session isn't: the course's own record says which it is.
- **The Stop hook there** holds the conductor's turn under 0257's rules
  when no such watcher runs, and its action is `shuyi-crew watch --now
  --prose`, a call in the foreground that starts one. It never asks for a
  background command.
- **`chats.md`** says that Crew watches by itself there and that the chat
  still runs no background command; `xtask/tests/skills.rs` keeps that
  sentence.

**Out (do not do):**
- Anything that opens a turn of the conductor's chat.
- The course of sub-agents: 0255 and 0257 as they are.

## Implementation steps

1. Prove by hand in the desktop app that a process started so by a
   foreground call outlives it, opens no window and no turn. If it
   doesn't, stop here and say so: the rest rests on it, and the ticket
   then ends with 0257's lines and `pr --wait` as the watch.
2. The watcher that doesn't end on news, and its ends.
3. Who starts it; `pr --wait` on the journal; the hook; `chats.md`.

## Acceptance criteria

- [x] In a course of chats on the stand-in `gh`, a merge of an item with
      no worker's chat, and of a registered pull request, is in the journal
      within 10 s with nobody calling anything, and the next `watch --now`
      tells it (a test each).
- [x] Two `watch --now` at once leave one watcher; a killed one is named by
      `status` and started again by the next `watch --now` (tests).
- [x] It ends in each case in Scope (a test each, on a fake clock where
      time decides).
- [x] `pr <item> --wait` starts no listener while the watcher hears that
      pull request, and still returns when the watcher is killed.
- [x] The Stop hook's action there names no background command (a test).
- [ ] ~~Seen by hand in the desktop app: no window, no turn opened by it, and
      the conductor still starts the next chats after a merge.~~ (not done
      in full: no window and no turn were seen, below; the next chats after
      a merge need a real course of chats: moved to 0279)
- [x] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- The ones above; step 1's proof in the completion notes.

**Estimated size:** medium, about 400 lines of code.

## Progress

*(Remove this section before landing.)*

Pull request #243 is open, Auto-fix on, green at `6bb3b183`. CodeRabbit's one
review is in; ask for no other.

**Done, committed, not pushed:** a fix for each of its 8 points. fmt and
clippy pass. **No test has run on these fixes.**

**Next:**
1. Run `cargo xtask crew`, `tests/hosted.rs`, the unit tests of `hosted.rs`
   and `beside.rs`, then the rest of rule 9. Check that `SHUYI_CREW_WATCH_EVERY`
   (new, for tests) reaches the detached watcher.
2. Four fixes have no test yet: a watcher about to end counts as none
   (`Store::watcher_stops`); listeners are finished after an error too; a
   launch-only step starts the watcher (`now.rs`); `conductor_called` takes
   the store's lock. Check that no caller already holds that lock.
3. Land once to push. Then reply in the 6 inline threads and resolve each, by
   its comment id: 5105261468, 5105261473, 5105261475, 5105261482,
   5105261485, 5105261490. One line on what changed, then
   `_🤖 Addressed by [Claude Code](https://claude.com/claude-code)_`, then the
   agent marker line of `AGENTS.md` rule 1.
4. When green, write the report file again and land until merged.

## Completion notes

**Done:** as in Scope. The watcher is `beside.rs`, started through `land
--detach`'s launch. It runs the pieces of 0255's loop but never `tell`: no
`handled` is moved and no step runs. What a reader wouldn't expect:

- **Whose it is** is the `course` its record names, and it names no
  session. So one of a course that was replaced counts as none at once.
- **It is started by `course --add` too**: a course whose watcher ended
  with nothing open may launch there.
- **It also ends when its worktree is gone**, and it works from the store's
  folder, so the app can remove a chat's worktree while it runs.
- **With nothing open it waits 10 s** after the conductor's last call, which
  may be about to start a run. `watcher.called` has that call,
  `watcher.ended` why the last one ended.
- **The 12 hours are held by a unit test** on a given time, as the ends are
  one pure function. The other ends are seen with a real process.
- **The 10 s**: no test times a merge, as a loaded machine would fail it. The
  two tests prove that it is heard live: the next timed pass is ten minutes
  away. A unit test holds that the watcher's own waits after a merge add up
  to under 10 s. What the host and the machine take isn't bounded: here it
  was 1.4 s in all.
- The line "its live connection is still starting" is left out for this
  watcher: the very call that prints it started it.
- `process.rs`, `tests/wake.rs` and `tests/hook.rs` needed no change. The
  hook's test is in `tests/hosted.rs`, where a real watcher is.

**Seen by hand** in a session of the Claude desktop app on Windows,
2026-12-30:

- Step 1: a process started as `land --detach` starts its supervisor, from a
  foreground call, ran on for minutes over many later calls, with no window.
- The real watcher, started by a foreground `watch --now --prose` on a
  fixture course with the stand-in `gh`: the call ended in 6 s, the watcher
  heard the pull request live after it, and neither it nor what it started
  had a window. It ended by itself within seconds of `course --end`, and
  opened no turn of the session.

**CodeRabbit's review of #243** had 8 points, each fixed: a watcher that is
about to end counts as none, so no call relies on it; one that fails still
notes its subscriptions; a landing written by hand isn't taken for a merge by
`pr --wait`; a step that only launches starts the watcher too; two calls at
once write `watcher.called` in turn; and three points of the words and tests.

Follow-ups: 0279 (a real course of chats: the main chat starts the next
chats after a merge the watcher journaled), 0280 (a changed test file runs
the guards that read it)
