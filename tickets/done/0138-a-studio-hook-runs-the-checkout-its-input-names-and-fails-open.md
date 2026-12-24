---
id: "0138"
title: "A Shuyi Studio hook runs the build of the checkout its input names, not of the folder the process started in, and a build that is broken, stale or too old to know the hook never blocks a tool call"
type: bug
milestone: "0.3.1"
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: done
blocked_by: []
nick_input: none
completed: 2026-12-24
---

# 0138 — A Studio hook runs the checkout its input names, and fails open

## Context

On 2026-12-19, early in the course "Finish 0.3.0", every Bash call of
a session working in a worktree of this repository
(`D:\crew\.claude\worktrees\…`) was blocked by Shuyi Studio's
`PreToolUse` hook with exit code 2. The session could run no command
until the build in `D:\crew` was rebuilt by hand. Two bugs made it,
and neither has a ticket (searched `tickets/` for `handoff`, `rail.sh`
and "hand-off": 0115 made both files and plans neither fix).

1. **The hand-off goes by the process's folder.** In a project whose
   `shuyi-crew.ron` names `crew`, the installed `shuyi-crew` hands
   each call to that checkout's own build (0115,
   `crates/shuyi-crew/src/handoff.rs`). It finds the project from
   `std::env::current_dir()`. A harness starts a hook in the folder
   the session was opened in, and names the folder the tool call is
   for in the hook input's `cwd`. So a hook for a worktree session ran
   the build of `D:\crew`, the main checkout, which was older than the
   hook the worktree's code expected. `hook.rs` itself already reads
   the input's `cwd` for everything it does; the hand-off runs before
   it and never sees the input.
2. **The rail passes any exit code through.** `studio/hooks/rail.sh`
   ends with `exec shuyi-crew hook claude-code "$@"`. `hook.rs` exits
   0 always, by design: a refusal is its JSON answer, never its exit
   code. But a build that is not that `hook.rs` (too old to know the
   event, broken, crashing, or not runnable) exits with something
   else, and Claude Code reads a hook's exit 2 as "block this tool
   call". `AGENTS.md` rule 6: "a broken mod can never stall a session
   on another project". It stalled one on its own.

The class (`AGENTS.md` rule 14):
- for 1, every call whose subject folder is not the process's folder:
  each `shuyi-crew hook <harness> <event>` (the folder is in its
  input), and each call the mod makes for a session's pane (`status
  --pane` and its like, started by the app and not in the session's
  folder; the worker lists them from `studio/hooks/register.tsx` and
  says in the notes how each names its folder);
- for 2, every way a hook's process can end other than `hook.rs`
  returning: a hand-off to a build that exits non-zero, that doesn't
  start, that is killed or times out, an argument the build doesn't
  know, a panic.

Builds on 0115 (the hand-off, the rail), 0044 (`shuyi-crew hook`).

**Ready on landing:** it was written during the course and held, at
Nick's word of 2026-12-20, only until the three coordination fixes
(0124, 0125 and 0126, the last sev0) landed, which they have.

## Nick input

None.

## Scope

**Touches:** `crates/shuyi-crew/src/handoff.rs`, `crates/shuyi-crew/src/main.rs`, `crates/shuyi-crew/src/hook.rs`, `crates/shuyi-crew/tests/handoff.rs`, `crates/shuyi-crew/tests/hook.rs`, `studio/hooks/rail.sh`, `studio/hooks/register.tsx`, `studio/tests/rail.test.ts`, `docs/studio-hooks.md`, `docs/studio-plugins.md`, `changelog/0138.md`

**In:**
- **A hook is handed to the build of the checkout its input names.**
  For `shuyi-crew hook <harness> <event>`, the installed program reads
  the hook's input (bounded, as `hook.rs` bounds it), takes the folder
  from it as `hook.rs` does (`input_cwd`: `cwd`, else the harness's
  own field), finds the project from that folder, and hands the call
  to that checkout's build with the same input on its standard input.
  With no input, input that isn't JSON, or no folder in it, it uses
  the process's folder, as today. One function finds the folder for
  both the hand-off and `hook.rs`, so they can't disagree.
- **Every other call can name its folder.** A call made on behalf of
  a session elsewhere (the mod's pane calls) names the folder, by the
  means the worker picks (running the process in that folder, or one
  argument read before the hand-off), and the hand-off goes by it.
  The mod's calls are changed to do so where they don't.
- **A handed-off hook never exits non-zero.** When the call is a
  `hook`, whatever the build's end (a non-zero exit, no start, no
  exit code), the installed program exits 0 with nothing on standard
  output but what the build printed as a whole JSON answer, and one
  line on standard error saying which build failed, how, and the
  command that rebuilds it (`crew.build`). For any call that is not a
  `hook`, the build's exit code is passed on, as today.
- **A stale build doesn't answer a hook.** Where a source is newer
  than the build (`Plan::Run { stale: true }`) and the call is a
  `hook`, the installed program doesn't run the stale build: it
  answers the hook itself (it is a released `hook.rs`, which fails
  open), and says so once on standard error with `crew.build`. For
  other calls the stale build still runs with its note, as 0115
  decided.
- **The rail fails open on its own.** `rail.sh` no longer `exec`s:
  it runs `shuyi-crew hook claude-code "$@"`, passes the output on,
  and exits 0 whatever the program's exit code, with the code on
  standard error when it wasn't 0. A refusal still reaches the
  harness, because it is JSON on standard output with exit 0. It
  stays plain `sh`, with no tool beyond what git's shell has on
  Windows.
- `docs/studio-hooks.md` and `docs/studio-plugins.md` say which
  checkout's build a hook runs and that no exit code of a build
  blocks a call.

**Out (do not do):**
- Building in a hook: 0115's rule stands, a hook has a few seconds.
- Changing what any hook decides, or its JSON.
- Making `hook.rs` exit non-zero for anything.
- The hand-off's rule for `--version`, the help and `studio`.

## Implementation steps

A suggested plan; say where order matters and why.

1. The two guards first, failing: the hand-off test with the process
   in one checkout and the input's `cwd` in another, and the rail test
   with a `shuyi-crew` that exits 2. They reproduce the incident.
2. The shared folder function; the hand-off for `hook` reading the
   input and passing it on.
3. Exit 0 for a handed-off hook; the stale rule for hooks.
4. `rail.sh`.
5. The mod's calls, the docs.

## Acceptance criteria

- [x] Two checkouts of one project, each naming its own fake build
      that prints its own name: `shuyi-crew hook claude-code
      PreToolUse`, started in the first with an input whose `cwd` is
      in the second, runs the second's build, and that build receives
      the input unchanged (a test in `tests/handoff.rs`; on today's
      `main` it runs the first's).
- [x] The same call with empty input, with input that isn't JSON, and
      with JSON that has no folder goes by the process's folder and
      exits 0 (a test each).
- [x] A handed-off `hook` whose build exits 2, exits 101, can't be
      started, or prints half a JSON object and dies: the installed
      program exits 0, prints no partial answer, and its standard
      error names the build and `crew.build` (a test each).
- [x] A handed-off `status` whose build exits 2 still exits 2 (a
      test: only hooks fail open).
- [x] With a source newer than the build, a `hook` is answered by the
      installed program and the stale build isn't started (the fake
      build leaves a file when run; the test finds none); a `status`
      still runs the stale build with its note.
- [x] `rail.sh` with a fake `shuyi-crew` on `PATH` that exits 2 exits
      0; with one that prints a refusal's JSON and exits 0, the JSON
      is its output; with none on `PATH`, it exits 0 and prints
      nothing (tests that run the script with `sh`, on Windows through
      git's shell as the hook does).
- [x] A test reads `studio/hooks/rail.sh` and fails if it contains
      `exec shuyi-crew`.
- [x] Each call of `shuyi-crew` in `studio/hooks/register.tsx` names
      the session's folder, and the completion notes list them.
- [x] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- `crates/shuyi-crew/tests/handoff.rs`: the input's `cwd` picks the
  build; the three inputs without a folder; a hook's build that
  fails four ways; a non-hook's exit code passed on; the stale rule
  for a hook and for another call.
- `crates/shuyi-crew/tests/hook.rs` or `studio/tests/rail.test.ts`,
  where the script can be run in CI: the rail's three cases, and the
  no-`exec` check.

**Estimated size:** about 300 lines, more than half of them tests.

## Completion notes

A hook call reads its input once (`hook::input`), and the hand-off and
`hook.rs` find its folder by the same function (`input_cwd`), so they
can't disagree. A handed-off hook's answer is captured and passed on
only when it is a whole JSON object; the program then exits 0 whatever
the build did. `rail.sh` exits 0 on its own as well.

- **`stop-hook`**, `hook claude-code Stop`'s old name, is a hook here
  too: same folder rule, same exit 0.
- **A whole JSON answer from a build that then exits non-zero** is
  passed on, as Scope words it, with the failure on standard error.
- **Input past the 8 MiB cap** can't be handed on whole, so the
  installed program answers it, with `hook.rs`'s own words.
- **The mod's calls needed no change**: each runs its process in the
  project's folder (`cwd`), which is what the hand-off goes by for a
  call that is no hook. In `studio/hooks/register.tsx`: `shuyi-crew
  --version` (`askCrew`, `active.root`, else the start's root),
  `usage record` (`handUsage`, the root), `status --pane --json --whole`
  (`readStudio`, the root, found again when it is gone) and `claim
  --check` (`userText`, the root). The root comes from the session's own
  folder (`crewRoot`). A test now fails on a call without a `cwd`.
- **The rail's tests** are in `crates/shuyi-crew/tests/hook.rs`, beside
  the ones that already run the rail through git, not in a new
  `studio/tests/rail.test.ts`.
- `docs/shuyi-crew-ron.md`, outside `Touches:`, described the hand-off
  for every call, so it says how a hook differs.
- **The checks**: run here, the tests of the hand-off, the hooks, the
  rail and the deadlines, `fmt`, clippy on `shuyi-crew` and
  `ticket-lint`; the whole suite runs on the pull request's CI.

Guard: `crates/shuyi-crew/tests/handoff.rs` (the input's folder picks the
build; four ways a build fails, a stale one; each call of the mod names
its folder) and `crates/shuyi-crew/tests/hook.rs` (a `shuyi-crew` that
exits 2, a rail that calls it with `exec`). On the old code 8 of them
fail.

Follow-ups: none
