---
id: "0257"
title: "`step`, `status` and `status --pane` name each open pull request of the course that isn't watched live and why, and the Stop hook holds the conductor's turn while one is open and no live watcher runs, never for good"
type: feature
change: feature
milestone: "0.4.0"
model: opus-5.6 / gpt-6.1-sol
effort: high
status: done
blocked_by: ["0255"]
nick_input: none
completed: 2026-12-30
---

# 0257 — An unwatched pull request is named, and holds the turn

## Context

From Nick's request of 2026-12-28 (whole in 0254; "I want it in 0.4.0."):

> 5. Enforced, not only written in a skill:
>    - `step`, `status` and `status --pane` name any open pull request of
>      the course that is not being watched live, and why.
>    - Where the harness has a Stop hook, it does not let the conductor's
>      turn end while a course pull request is open and no live watcher
>      runs.

**What is there.** The Stop hook (`stophook.rs`, `hook.rs`) holds no turn
on Claude Code since 0098, as the watcher's exit wakes the conductor
there. That rests on the watcher running, which nothing checks. This is
the one new reason to hold there; 0098's other reasons stay off, and a
worker's waiting line (0097) stays as it is. 0255 gives the watcher a lock
and a record, so whether one is alive is read from this computer alone.

**Side by side** with 0256 and 0261 once 0255 has landed. 0244 (pull
request #227, open on 2026-12-28) changes `status.rs` and the pane's
schema: start from a `main` that has it, if it landed.

## Nick input

None. What Studio draws of it is 0260's, with his sign-off.

## Scope

**Touches:** `crates/shuyi-crew/src/stophook.rs`, `crates/shuyi-crew/src/hook.rs`, `crates/shuyi-crew/src/hosted.rs`, `crates/shuyi-crew/src/status.rs`, `crates/shuyi-crew/src/step.rs`, `crates/shuyi-crew/src/unwatched.rs`, `crates/shuyi-crew/src/store.rs`, `crates/shuyi-crew/src/live.rs`, `crates/shuyi-crew/src/listen.rs`, `crates/shuyi-crew/src/kept.rs`, `crates/shuyi-crew/src/mcp.rs`, `crates/shuyi-crew/src/main.rs`, `crates/shuyi-crew/src/endreport.rs`, `crates/shuyi-crew-plan/src/lib.rs`, `crates/shuyi-crew-plan/src/pane.rs`, `crates/shuyi-crew/schemas/status-pane.v1.json`, `crates/shuyi-crew/schemas/step.v1.json`, `crates/shuyi-crew/schemas/status.v1.json`, `crates/shuyi-crew/tests/hosted.rs`, `crates/shuyi-crew/tests/status.rs`, `crates/shuyi-crew/tests/hook.rs`, `crates/shuyi-crew/tests/conduct.rs`, `docs/status.md`, `docs/studio-hooks.md`, `docs/course.md`, `docs/live-state.md`, `changelog/0257.md`

**In:**
- **What counts as watched live.** A watcher holds 0255's lock, its last
  look is under 3 minutes old, its session is the conductor's (the one
  noted by `step`, `scope::is_conductor`), and its record says `live` for
  that pull request. A watcher of a chat that was closed wakes nobody, so
  it counts as none.
- **`step`, `status` and `status --pane`** (its prose and its `--json`)
  name each open pull request that isn't, with why, in the watcher's own
  words: "no watcher runs", "checked every 15 seconds: GitHub allows no
  more live connections", "checked every 15 seconds: `gh` isn't signed
  in". With no watcher it is one line for all of them that ends with the
  command to run. Nothing is said when all are live. `step` as the watcher
  runs it says nothing of the watcher that is ending.
- **`status --pane --json` stays without the network**: it reads the
  record, and gains one optional field, `unwatched`, a list of number,
  title and why. Studio of today ignores it.
- **The Stop hook holds the conductor's turn** when a pull request of the
  course is open and no live watcher runs, with one action to do: the
  watcher's command, ready to run, `--after` filled in.
  - *It reads little.* With a watcher alive it answers from the lock and
    the record. Only with none does it ask the host, once, for at most 5 s;
    if that fails, what the record and the journal last had open counts.
  - *It gives a watcher just started 3 s* to take its lock.
  - *A watcher that only polls is a running one.* Where live watching
    can't work, the hook wants the watcher, not the stream: the watcher has
    said why, and `status` goes on saying it.
- **It never traps the conductor.** In one turn it holds at most 3 times.
  Then it lets go, with one plain line to the user: "These pull requests
  aren't watched: #12, #14." The next turn starts anew. It also holds
  nothing:
  - when the user interrupts (no Stop hook runs then);
  - with no course in force, after `course --end`, or with every open run
    of the course paused by the user;
  - when its own check fails: an error lets the turn end (rule 6), with the
    hook's failure line once a session;
  - in a repository without a `shuyi-crew.ron` (rule 6).
- **Hands-off changes nothing here.** Nobody is there to notice a dead
  watcher, so it holds as when attended, with the same 3 times; it asks
  the user nothing. The line it then says is in the end report too.
- **Only the conductor's chat.** The session's id must be the noted
  conductor's, not only its folder: another chat of Nick's in the same
  folder, a worker's chat and a sub-agent are never held by this.
- **Where the harness has no such hook** (Grok Build's `Stop`, a bare MCP
  client), the lines of `step` and `status` are what there is, and
  `docs/studio-hooks.md` says so. Codex has the hook, and gets the reason
  beside its others; nothing more is done for Codex (Nick, 2026-12-23).

**Out (do not do):**
- What Studio draws: 0260.
- A course of chats, where `watch --until-event` is refused: there the
  hook holds nothing until 0258, and the lines are said.
- Any other reason to hold a turn on Claude Code.

## Implementation steps

1. "Watched live" as one function over the record, with a reason for each
   way it isn't.
2. The lines and the pane's field.
3. The hook: whose chat, what is open, the 3 times, each way out.

## Acceptance criteria

- [x] `a_killed_watcher_shows_up_in_status` (the second half of Nick's
      third test): the watcher's process is killed, and the next `status`,
      `status --pane` and `step` each name its pull requests and why.
- [x] `the_stop_hook_refuses_to_end_a_turn_with_an_open_unwatched_pull_request`
      (Nick's test), on Claude Code's input, with the command in its
      answer; with that command running, the next end passes.
- [x] The fourth end of one turn passes, with its line; a new turn is held
      again.
- [x] It holds nothing in each case listed in Scope (a test each), nor for
      a worker's chat, a sub-agent, or a second chat in the conductor's
      folder.
- [x] A watcher that only polls passes the hook, and `status` names its
      pull requests with the reason.
- [x] Hands-off, it holds and lets go as attended.
- [x] With a watcher alive the hook starts no `gh` and no `git` of the
      network (a test), and it answers in under 300 ms on the fixture.
- [x] `status --pane --json` makes no network call, and its schema's test
      has the new field.
- [x] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- The named ones, in `tests/status.rs` and `tests/hook.rs`.
- One real conductor's chat on Claude Code held once and let go, seen by
  hand, in the completion notes.

**Estimated size:** medium, about 450 lines of code.

## Completion notes

**Done:** as in Scope. `unwatched.rs` holds what counts as watched live
and the words; the lines, the pane's `unwatched` and the `Stop` hook all
read it. What a reader wouldn't expect:

- **`status --json` has the list too**, as `clock.unwatched`, and `step
  --json` as `unwatched`, with its lines as `watching`.
- **`--after` in the command is the last event handled**, not the last one
  printed, so news is told at least once.
- With a watcher alive, a pull request its record doesn't list yet isn't
  named: its next look finds it.
- Where nothing can read the project's pull requests (not on GitHub, no
  `land.pr_state`), nothing is named and no turn is held:
  no watcher could hear them.
- **A turn let go is journaled** as `watching`, why `no-watcher`, once for
  each pull request until it is watched again: that is how the end report
  has the line.
- On Codex this reason comes after its others, with the same 3 times.
- Files added to Touches: `unwatched.rs` (new), `store.rs`,
  `live.rs`, `listen.rs`, `kept.rs`, `mcp.rs`, `main.rs`, `endreport.rs`,
  the planner's `lib.rs` and `status.v1.json`. The tests are in
  `tests/hosted.rs`, where the fixture with a real watcher is, and not in
  `tests/status.rs` and `tests/hook.rs`.

- **CodeRabbit's review of #241** found 11 things. Fixed, each with a test:
  a course set with `--chats` counts as one of chats though no chat works
  it; a watcher that starts no longer makes a closed pull request look open;
  a line names ten pull requests at most; the let-go line is journaled once
  a course, and again where it only counts other ones. For Codex,
  `docs/course.md` says that any chat in the conductor's folder is held,
  as `step` has no session of its own to note there.

**Seen by hand** in the real main chat on 2026-12-30 (Claude desktop app,
its checkout with `71ff18a1` merged and built, #241 open), as the conductor
reported it:

- `status --pane` named #241: no watcher runs, and the command to run.
- With no watcher the turn was held three times, with the reason and the
  command. The fourth end went through with "This pull request isn't
  watched: #241." (E5760, `no-watcher`).
- The next turn was held once. The command, run as given in the background,
  had "Watched live again: #241." within 25 s (E5761), and the pane no
  longer named it.

Follow-ups: 0278 (a pull request given with its item is heard before the
item's worker starts)
