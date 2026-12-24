---
id: "0198"
title: "A push that runs the project's pre-push hook has a deadline of its own that leaves time for the hook, says so when it runs out, and leaves no process and no doubt behind"
type: bug
milestone: "0.3.1"
model: opus-5.6 / gpt-6.1-sol
effort: high
status: done
blocked_by: []
nick_input: none
completed: 2026-12-23
---

# 0198 — A push that runs the project's hook has time for it

## Context

On 2026-12-23 a course on Shuyi Engine ran six workers on one computer,
and its landings failed at the push. The engine's pre-push hook
(`scripts/git-hooks/pre-push`) runs `cargo xtask gates --fast`: about
20 s on an idle machine by the conductor's report, 60 to 90 s with about
90 cargo and rustc processes running (its journal, E645). Shuyi Crew
stops a push after 60 s.

The engine's journal has five such `land-step push` failures, each with
no exit code: 4322 (E607, E658, E667), 3390 (E619) and 4261 (E642). The
report spoke of six; the journal shows five. 4322 went through at E675,
in 25 s, by the report once the other workers had stopped building.

**Read in the code:**

- **One deadline for two things.** `git::finish` gives every git call
  that reaches a remote `deadlines.network_git_secs`, 60 by default,
  sized from plain network calls (`docs/shuyi-crew-ron.md`, *Deadlines*).
  A push also runs the project's hook inside that time.
- **Two pushes run the hook:** `land`'s (`push_args`) and `push-main`'s
  (`push_main_args`, both `land.rs`), as they carry code and never skip
  it (0181). Every other push of Crew's (claims, ids, the land ref's
  swaps) goes through `refs.rs` with `--no-verify`.
- **The message names neither cause.** It says "timed out after 60s:
  `git push …`": not the field to raise, nor that a hook ran.
- **Each failure costs the whole landing.** `land` puts the branch back
  and lets go of the lock, so the next try rebases and runs the checks
  again, on the same busy machine.
- **`land` settles whether the push arrived**, by reading the land ref
  and the branch on `origin`, and says "may or may not have reached" when
  that doesn't tell. **`push-main` doesn't:** it journals `failed` and
  prints "the push of main failed" for a push that may have arrived.
- **The hook's processes** are stopped by `deadline::stop`, which follows
  the parent chain from git in one look at the process table. When git
  itself has ended and only something it started still holds its pipes,
  `collect` gives up without stopping anything.

**Not confirmed:** whether any of the hook's processes outlived a
timed-out push. The five steps took 67 to 120 s in the journal, for a
deadline of 60 s. Stopping the processes and reading `origin` on a loaded
machine may be the rest; nobody has measured it. The chain may also break
on Windows, where git runs the hook through its own shell.

**Decided:** a new `deadlines.push_secs`, not `checks_secs`: at 3600 s, a
push stalled on the network would hold the land lock for an hour.

Until this lands, a project raises `deadlines: (network_git_secs: …)` in
its `shuyi-crew.ron`, which also makes a stalled fetch or claim wait that
long.

Builds on 0024 (the deadlines), 0181 (the pushes that run the hook) and
0082 (the walk of the processes). 0131 and 0134 also change `land.rs`:
no contract between them, whichever lands second merges `main`.

## Nick input

None.

## Scope

**Touches:** `crates/shuyi-crew/src/deadline.rs`, `crates/shuyi-crew/src/git.rs`, `crates/shuyi-crew/src/land.rs`, `crates/shuyi-crew/src/config.rs`, `crates/shuyi-crew/src/store.rs`, `crates/shuyi-crew/schemas/journal-event.v1.json`, `crates/shuyi-crew/tests/deadline.rs`, `crates/shuyi-crew/tests/land.rs`, `docs/shuyi-crew-ron.md`, `docs/land.md`, `CHANGELOG.md`

**In:**
- **`deadlines.push_secs`**, default 1200 (ten times the slowest step
  above): the deadline of each push that goes through the project's
  hooks, where the clone has a `pre-push` hook (git's own answer for
  where hooks are, so `core.hooksPath` counts). With no such hook, that
  push keeps `network_git_secs`, as does every push with `--no-verify`.
- **The class.** A push of Crew's either skips the hooks or runs under
  `push_secs`: one function decides it from the arguments, so a push
  added later can't get the short deadline with a hook inside.
- **It says what it waits for.** Once such a push has run for
  `network_git_secs`, `land` and `push-main` say once on standard error
  that the project's pre-push hook may still be running, and until when
  they wait.
- **The message** of a push stopped at its deadline names the field that
  set it (`deadlines.push_secs` or `deadlines.network_git_secs`) and,
  where there is one, the pre-push hook. It is still told as a timeout
  (`is_timed_out`).
- **What a stopped push leaves:**
  - no process of the hook still runs, also when git ended first, or a
    process started another during the stop; where one can't be stopped,
    the message says so;
  - whether it arrived is read from `origin` after the stop, by `land` as
    today and by `push-main` too: arrived is a success, not arrived a
    failure, and unread is "may or may not have reached", journaled so
    and never as plain `failed`.
- The docs: the deadlines' table, the default and where it comes from,
  and *What the error means* for both pushes.

**Out (do not do):**
- Skipping the project's hook, or running it apart from the push (0181).
- Trying the push again by itself, or keeping the rebase and the checks
  after a failed push.
- A deadline that follows the machine's load.
- The engine's hook, its gates or its `shuyi-crew.ron`.
- How many workers build at once: 0188.

## Implementation steps

1. The tests that fail today: a hook slower than `network_git_secs`; a
   `push-main` stopped after its push arrived; a hook that leaves a
   process behind.
2. The deadline and the one function that picks it.
3. The stop and what it leaves, then the messages and the docs.

## Acceptance criteria

- [x] With `network_git_secs: 1` and a pre-push hook that takes longer, a
      `land` to a pull request and a `push-main` go through (a test
      each).
- [x] With `push_secs` shorter than the hook, each stops, its message
      names `deadlines.push_secs` and the pre-push hook, and nothing
      reached `origin`; `land`'s branch and lock are as after any failed
      push.
- [x] With no pre-push hook, a stalled push ends at `network_git_secs`
      and names that field; so does a claim's push in a clone that has a
      hook.
- [x] A hook under `core.hooksPath` counts as one.
- [x] After a stopped push, no process the hook started is alive, also
      one whose parent had ended: on Windows, Linux and macOS in CI.
- [x] A `push-main` stopped after its push arrived says it is pushed; one
      whose `origin` can't be read is not journaled `failed`.
- [x] A test fails when a push in `crates/shuyi-crew/src/` neither has
      `--no-verify` nor runs under `push_secs`.
- [x] `shuyi-crew check` refuses `push_secs: 0`, naming it, as the other
      deadlines.
- [x] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- `tests/land.rs`: the slow hook, both pushes, `core.hooksPath`, and what
  a stopped push leaves.
- `tests/deadline.rs`: the processes left behind; the claim's push.
- `config.rs`: the field, its default and its refusal.

## Completion notes

`git::finish` picks each git call's limit in one function, `limit`: a
push without `--no-verify`, in a clone where git finds a pre-push hook,
runs under the new `deadlines.push_secs` (1200) in
`deadline::hooked_push`; every other call that reaches a remote keeps
`network_git_secs`. Git is asked with `git hook list pre-push`, and an
older git with `rev-parse --git-path`; when neither answers, the push
gets the longer limit.

What a reader wouldn't expect:

- **How a process whose parent has ended is found.** The push carries an
  environment variable, `SHUYI_CREW_PUSH`, that all it starts inherits,
  and the stop looks for it. A process can hide its environment (macOS's
  own programs) or clear it, so on Linux and macOS the push also has a
  process group of its own. Not in a terminal: there `ssh` couldn't read
  a passphrase from outside the terminal's group, so the push stays in
  it, and what may be left of the hook is named, not stopped. Whatever
  still holds the push's output after the stop is told of too.
- **A Ctrl-C stops the push the same way**, instead of waiting for what
  the hook left behind.
- **`push-main` reads `origin` where it pushes** (`pushurl`), under the
  target's deadlines, and in a shallow clone says `unknown` rather than
  take a history cut short for a commit that isn't there.
- **Git is stopped first**, then the hook: a hook whose command is
  stopped could go on and succeed, and git would push.
- **`push-main`'s third outcome** is a new `state` in the journal,
  `unknown`. `origin` is read after any failed push of it, not only one
  that was stopped, as `land` does.
- **`push-main` is tested from its push on** (`push_commit`, in
  `land.rs`'s own tests): no answer unlocks the command yet (0031).
- **`land`'s slow-hook test** uses 30 s for a network call, not 1: a
  landing's own fetches take over 1 s on a busy machine. `push-main`'s
  uses 1.
- A push that arrived though it reported a failure is a success, and now
  says on standard error what it ended with.

The changelog's entry is `changelog/0198.md`, which 0206 collects at the
release.

Not measured: whether a hook's processes outlived a stopped push before
this change.

Coordinated: told 0135 (`af72c25f0a7de74e6`), 0145 (`aa16c22debc84c2ca`), 0176 (`a95f4eb98874fa68e`) and 0191 (`a5142c475dcbca22c`) before the first edit
Coordinated: 0145 (`git.rs`, `CHANGELOG.md`), 0176 (`tests/land.rs`, `docs/land.md`, `CHANGELOG.md`) and 0191 (`CHANGELOG.md`): no shared piece, so no landing order

Follow-ups: none

Guard: `git.rs`'s `every_push_of_the_crate_skips_the_hooks_or_runs_under_push_secs`
reads the crate's sources and fails on a push that `limit` doesn't know
as one, or a git not run by `git::finish`. In `tests/land.rs`,
`a_landing_waits_for_a_pre_push_hook_slower_than_a_network_call`,
`a_landing_whose_hook_outlasts_push_secs_stops_all_of_it_and_pushes_nothing`
and `a_process_the_hook_leaves_behind_is_stopped_and_the_push_that_arrived_counts`,
and `land.rs`'s four `push_main_…` tests, hold the deadline, the stop and
what is said of a push that may have arrived.
