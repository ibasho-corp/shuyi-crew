---
id: "0013"
title: "Git probes say when git can't answer: a failed `show-ref`, `config` or `symbolic-ref` is an error, never \"absent\" or \"detached\", and the sweep never lets go of a run it couldn't check"
type: bug
milestone: First release
model: opus-5.5 / gpt-6.1-sol
effort: medium
status: done
blocked_by: []
nick_input: none
completed: 2026-12-15
---

# 0013 — Git probes say when git can't answer

## Context

Found by the harness-audit doc of "Unhobbling agent harnesses"
(claude.dev blog, 2026-12-08), second pass of 2026-12-13: H4, a failure
that looks like success.

`crates/shuyi-crew/src/git.rs` says a failure is an error naming the
command and git's reason. But `has_branch`, `has_ref` and `has_remote`
return `run(..).is_ok_and(success)`, so git failing to start, a locked
repository or a `safe.directory` refusal all read as "absent". The
sweep (`claim.rs`, `sweep`) checks `!git::has_branch` and
`!Path::new(&worktree).exists()`, and `Path::exists` is false on any
I/O error too. Every `claim` and every `watch` pass sweeps first. So a
transient error is taken as "this run is gone": the sweep releases a
live run's claims, deletes its refs on origin and journals
`outcome-unknown` for its open start, while the run is still working.
Its exclusive resources are then free to others, `plan` sees its item
as not running, and nothing reports the probe failure. A failed
`has_remote` likewise skips pushing exclusive refs without a word.

`git::branch` maps every failure of `git symbolic-ref` to "HEAD is
detached here: a run works on a branch", and `Writer::here` drops the
error, so git missing from `PATH`, a directory that isn't a repository,
or git's "dubious ownership" refusal (common on Windows with worktrees
on another drive) all tell the agent its HEAD is detached. It then
switches branches or gives up on a false premise.

## Nick input

None.

## Scope

**In:**
- `has_branch`, `has_ref` and `has_remote` return `Result<bool, String>`.
  `has_ref` runs `show-ref --exists` (git 2.43 and later): exit 2 means
  absent. `show-ref --verify --quiet` won't do: it exits 1 both for a
  missing ref and for a broken one (a loose ref holding garbage), where
  `--exists` exits 2 and 1. `config --get` exiting 1 means absent. Any
  other exit (a broken ref, a repository git can't open, an older git
  that lacks `--exists`) or a failed spawn is an error carrying
  `git::reason`.
- The sweep uses `Path::try_exists`. A run whose liveness can't be read
  is skipped, with a note naming the run and the error, and is never
  released or closed.
- `git::branch`: only `symbolic-ref --quiet` exiting 1 means detached;
  any other failure returns git's reason. `Writer` keeps the error, so
  `claim` and `journal` report it.
- Every caller of these probes (claims, the watcher, `plan`, the
  release) handles the error: the class is fixed, not one call site.

**Out (do not do):**
- `plan`'s own check of dead runs: 0018.
- What `release --holder` prints: 0015.

## Implementation steps

A suggested plan.

1. The probes' signatures and their callers.
2. The sweep's skip and note.
3. `git::branch` and `Writer`.

## Acceptance criteria

- [x] With git unable to answer (a root that isn't a repository, or a
      fake `git` on `PATH` that exits 128), the sweep writes no release
      and no `outcome-unknown`, and prints a note naming the run.
- [x] `has_remote` failing makes `claim` report the error instead of
      skipping the push silently.
- [x] In a directory that isn't a repository, `journal start` and
      `claim` report git's reason, not "HEAD is detached".
- [x] No probe in `git.rs` reads a failure as `false`: a test calls
      each with a failing git.
- [x] `has_branch` on a branch whose loose ref holds garbage is an
      error, and on a missing branch is `Ok(false)`; the sweep skips a
      run on the broken branch with a note.
- [x] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- Unit: each probe with a present name, an absent one and a failing
  git, and `has_ref` with a broken ref; `branch` in a non-repository.
- Integration: the sweep with a fake `git` that exits 128.

## Completion notes

`git.rs`'s probes answer `Result`: `has_branch` and `has_ref` run
`show-ref --exists` (exit 2 is absent), `head` runs `rev-parse --verify
--quiet` (exit 1 is no commit), and `current_branch` runs `symbolic-ref
--quiet` (exit 1 is detached, `Ok(None)`); `branch` maps only that to
"HEAD is detached". Any other exit, or a git that doesn't start, is an
error naming the command and git's reason. `head` was not named in the
ticket but read a failure as "no commit" the same way, so it is fixed
with its class.

Deviation: `has_remote` runs `remote get-url` (exit 2 is "no such
remote") rather than `config --get`, which outside a repository, or
under a `safe.directory` refusal, reads the global configuration and
exits 1, "absent".

The sweep reads `has_branch` and `Path::try_exists`; a run whose
liveness can't be read is kept, untouched, with a warning naming it and
the error. A refused claim now carries the sweep's notes too, which it
used to drop. `Writer` keeps git's reason (`unreadable`); `claim`,
`journal start`, `finish` on this branch and `problem` report it through
`Writer::on_branch` / `readable`. Every caller handles the error:
`claim`, `release`, the watcher's conflicts, `land`, `GitOrigin::new`
(now `Result`, and so `id::origin` and xtask's `ids::origin`), the
charter's worker name and `GitOrigin::branch`. `docs/live-state.md`
says the sweep keeps what it can't check.

The fake-`git` integration tests are `cfg(unix)` (a shell script on
`PATH`; Windows finds only `git.exe`); CI runs them on Linux and macOS.
On every platform the broken-branch test covers the sweep through real
git, and the unit tests cover each probe outside a repository.

Guard: `git::tests::every_probe_tells_absent_from_a_failing_git`,
`store::tests::a_writer_git_cant_read_says_why_and_not_detached`,
`live::a_run_on_a_broken_branch_is_kept_with_a_note_never_let_go`,
`live::a_git_that_cant_answer_makes_the_sweep_keep_every_run`,
`live::a_git_that_cant_read_the_remote_makes_claim_fail_with_its_reason`,
`live::outside_a_repository_start_and_claim_say_why_not_detached`.
Follow-ups: none.
