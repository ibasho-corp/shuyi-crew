---
id: "0013"
title: "Git probes say when git can't answer: a failed `show-ref`, `config` or `symbolic-ref` is an error, never \"absent\" or \"detached\", and the sweep never lets go of a run it couldn't check"
type: bug
milestone: First release
model: opus-5.5 / gpt-6.1-sol
effort: medium
status: todo
blocked_by: []
nick_input: none
completed:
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

- [ ] With git unable to answer (a root that isn't a repository, or a
      fake `git` on `PATH` that exits 128), the sweep writes no release
      and no `outcome-unknown`, and prints a note naming the run.
- [ ] `has_remote` failing makes `claim` report the error instead of
      skipping the push silently.
- [ ] In a directory that isn't a repository, `journal start` and
      `claim` report git's reason, not "HEAD is detached".
- [ ] No probe in `git.rs` reads a failure as `false`: a test calls
      each with a failing git.
- [ ] `has_branch` on a branch whose loose ref holds garbage is an
      error, and on a missing branch is `Ok(false)`; the sweep skips a
      run on the broken branch with a note.
- [ ] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- Unit: each probe with a present name, an absent one and a failing
  git, and `has_ref` with a broken ref; `branch` in a non-repository.
- Integration: the sweep with a fake `git` that exits 128.

## Completion notes
