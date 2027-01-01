---
id: "0295"
title: "A pull request the main chat or one of its sub-agents opens during a course joins it by itself, and the main chat is told once when it is green and the user's to merge"
type: bug
change: fix
milestone: "0.4.1"
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: done
blocked_by: []
nick_input: none
completed: 2027-01-01
---

# 0295 — The main chat's pull requests join the course by themselves

## Context

**High priority, for 0.4.1** (Nick, 2026-12-31: "add to 0.4.1 it is high
fking prio"). That day the main chat's sub-agents opened three pull requests
that only add tickets (#251, #252, #254). None joined the course, so nobody
told Nick when they turned green, and he had to ask: "this should be built in
behavior of crew so what the hell is going on here".

**0256's fix didn't hold.** It made `shuyi-crew pr --add <number>`, which an
agent has to remember. The skills say to run it; the journal of this
repository has two `pull-request-added` events in all (#242, #246), and none
for those three. Nick wants it deterministic: code, never a memory or a line
of a skill (`AGENTS.md` rule 2; ticket 0135).

**What works already.** Once added, a pull request is heard: #242 got
`checks-finished` and 13 s later a `pull-requests` line, `ready`, which wakes
the main chat. But the line doesn't say that the merge is the user's; only
the conduct skill's table does. And #246 was last told as "the host hasn't
worked out yet whether it merges", then nothing until it was merged 8 hours
later. Whether a watcher ran in between wasn't looked into: step 4.

**How they are told apart from other chats' pull requests**, which 0256 gave
as its reason not to look for them (the main chat deals only with its own;
0214). Read in the code and the journal at bb05fb26:

- Crew notes the main chat's session (`conductor-session`,
  `scope::is_conductor`). A sub-agent has its parent's session id, seen in
  the environment of a sub-agent of the main chat; another chat, and a worker
  that is a chat of its own, has another.
- Studio's rail on `git` already starts `shuyi-crew hook` before each `git
  commit`, a sub-agent's too, with that session id and the worktree the
  commit is in. So Crew can note which branches the main chat's session
  worked on, with no new hook.
- A hook on `gh pr create` alone would miss a pull request opened by a
  script, by `gh api` or on the website. A branch that was noted finds it
  however it was opened, and also after a restart or with no watcher running.
- The author doesn't tell: every chat posts from Nick's account. Nor does the
  worktree's folder: other chats have theirs beside the main chat's.

**Ready on landing:** nothing has to come before it.

## Nick input

None.

## Scope

**Touches:** `crates/shuyi-crew/src/joined.rs`, `crates/shuyi-crew/src/hook.rs`, `crates/shuyi-crew/src/hosted.rs`, `crates/shuyi-crew/src/ready.rs`, `crates/shuyi-crew/src/stophook.rs`, `crates/shuyi-crew/src/main.rs`, `crates/shuyi-crew/src/store.rs`, `crates/shuyi-crew/src/watch/question.rs`, `crates/shuyi-crew/src/watch/question/tests.rs`, `crates/shuyi-crew/schemas/journal-event.v1.json`, `crates/shuyi-crew/schemas/step.v1.json`, `crates/shuyi-crew/tests/joined.rs`, `docs/live-state.md`, `docs/studio-hooks.md`, `changelog/0295.md`

**In:**
- **The note.** While a course is in force, the rail on `git` notes the
  branch and the worktree of each `git commit` and `git push` of the main
  chat's session, its sub-agents' included, in Crew's own state. The hook
  runs before the command, so a branch or a worktree the same command makes
  is found by the folder it names. A note that can't be written never holds
  up the commit.
- **The look.** The watcher, as it starts and at each timed pass, and the
  `Stop` hook of the main chat ask GitHub for an open pull request of each
  noted branch, and put each one found on the course as `pr --add` does: the
  same `pull-request-added` event, checks and refusals. The `Stop` hook then
  holds the turn when nothing watches it, as for any other (0257).
- **Never joined by itself:** a branch with a run of an item, whose pull
  request is the item's; one taken off with `pr --drop`; a fork's; a branch
  only other sessions worked on.
- **The line says whose the merge is.** A pull request with no item that is
  `ready` is told once for each head commit in words that need no skill:
  that every check is green, and that the user is to be told it is theirs to
  merge. Told again beside another's merge, it says that they were told.
- `pr --add` and `--drop` stay, for a pull request the note can't know.
- The new code is a module of its own, `joined.rs`, called from the places
  named above: 0291 and 0294 change `hosted.rs`, 0291 `stophook.rs`, 0294
  `ready.rs`. Whichever lands later merges.

**Out (do not do):**
- Any line of a skill, a brief or a memory as a part of the fix. The lines
  that ask for `pr --add` do no harm and stay for now.
- A line in Studio's pane: a change of its look waits for a sign-off.
- Codex and Grok Build, other hosts than `github.com`, and a project that
  names `land.pr_state` (as `pr --add` today).
- Merging such a pull request, or a `finish`, claim or step for it.

## Implementation steps

1. The note, by the rail, one file a branch so that two hooks at once never
   write the same one. It goes once its pull request ended or the course did.
2. The look, sharing `add`'s code in `ready.rs`. It asks for the noted
   branches in the read the watcher makes anyway.
3. The words of the line.
4. #246's silence: a test in which the host settles after the first line. If
   the watcher stays silent, that is fixed here.

## Acceptance criteria

- [x] **With a main chat that never runs `pr --add`**, and no skill or brief
      in play, a pull request one of its sub-agents opened during a course is
      on the course within two timed passes of the watcher, and its turning
      green wakes the main chat with the line above, once (a test from the
      hook's input to the watcher's output).
- [x] The same where the main chat itself opened it, where the branch, the
      commit and the push are one command, and where it was opened while no
      watcher ran: the `Stop` hook finds it (a test each).
- [x] One whose branch only another session committed to never joins, also
      from a worktree beside the main chat's; nor does an item's, nor one
      that was dropped (a test each).
- [x] With no course in force nothing is noted and nothing joins (a test).
- [x] One the host settles late is told as ready once it has (a test).
- [x] In a repository without a `shuyi-crew.ron` the hook does nothing, as
      before.
- [x] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- Those named, in `tests/joined.rs`, on the stand-in `gh`.

**Guard (planned):** the first criterion's test. It runs no `pr --add`, so it
fails once following a pull request depends on an agent again.

**Estimated size:** medium.

## Completion notes

The rail's hook notes the branch of each `git commit` and `git push` of the
main chat's session in the store's `joined/`; the watcher, `watch --now` and
the `Stop` hook ask GitHub for the open pull requests of the noted branches and
put them on the course (`joined.rs`). Where a command makes a branch and
doesn't name it, its folder is noted and git's log of `HEAD` there says which.

What a reader may not expect:

- **A call of its own.** The look asks for the noted branches in one light
  call beside the watcher's own read, not in it: what joined is then read and
  listened for by the next look at once, and a slow answer never holds up a
  merge. It runs after that read, and only when there is nothing to tell.
- **The folder is the likely one**, not the sure one a claim needs: `cd x &&
  check 2>&1 | tail && git commit` and a variable set in the command are read.
  A folder that can't be read (`cd "$(...)"`) is noted only where a push names
  the branch.
- **"Once for each commit" starts anew after `needs a fix`**, as the user heard
  otherwise in between. A wait in between (GitHub working out the merge, a
  check run again) says nothing new.
- **Two new fields** of a pull request's line, `head` and `told`, in the
  journal and in `step`'s answer, for one with no item only.
- **The main chat is who last ran `step`**, as for the `Stop` hook: what a new
  chat commits between `course` and its first `step` isn't noted.

**#246's silence:** the journal has nothing at all between its last line
(E5992) and E5993 eight hours later, so no watcher looked in between. One that
runs tells it once the host settles, by a path that needed no change and that
`one_the_host_settles_late_is_told_as_ready_once_it_has` now holds.

Guard: `a_sub_agents_pull_request_joins_by_itself_and_its_green_is_told_once`
in `tests/joined.rs`, from the hook's input to the watcher's words, with no
`pr --add` in the file. 0256 had this problem before; its fix didn't hold, as
an agent had to remember it.

Follow-ups: none
