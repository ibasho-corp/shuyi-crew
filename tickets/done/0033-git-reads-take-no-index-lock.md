---
id: "0033"
title: "A waiting `land` broke another's `git add` on CI: shuyi-crew's git reads take no optional lock, so a read never holds `index.lock` while another process writes the index"
type: bug
milestone: First release
model: sonnet-5 / gpt-6.1-terra
effort: medium
status: done
blocked_by: []
nick_input: none
completed: 2026-12-13
---

# 0033 — shuyi-crew's git reads take no optional lock

## Context

CI's `test (macos-latest)` failed on PR #18 (run 49182138921, at
`cb2a070`), in `land`'s test
`a_waiter_past_its_deadline_never_lands_nor_touches_the_worktree`. PR #18
doesn't touch `land`, and the same test passed on every OS one commit
earlier. The first lander failed at its bless step:

```
`git add --all` failed: fatal: Unable to create
'…/deadline/repo/.git/worktrees/repo-a/index.lock': File exists.
```

The second `land` of that worktree waits for the land lock, and before
that it checks the worktree is clean with `git status --porcelain
--untracked-files=all` (`crates/shuyi-crew/src/land.rs`, `clean`).
`git status` refreshes the index when it can, and takes `index.lock` to
do so: an *optional* lock. When that read runs while the lander's `git
add --all` writes the index, one of them finds the lock taken. Here it
was the lander, so a read failed a landing.

The class is every git read shuyi-crew runs in a worktree that another
process may be writing: the waiter's `status`, the watcher's reads
(`watch.rs`, `live.rs`), `plan`'s and `claim`'s. Git's own answer is
`GIT_OPTIONAL_LOCKS=0` (or `--no-optional-locks`): a read then never
takes the index lock, and only skips refreshing the stat cache.

## Nick input

None.

## Scope

**In:**
- `crates/shuyi-crew/src/git.rs`'s `run` sets `GIT_OPTIONAL_LOCKS=0` on
  every git it starts, so no read shuyi-crew makes takes an optional lock.
  A git that writes (`add`, `commit`, `update-ref`) still takes the locks
  it needs: the variable only drops the optional ones.
- Every other place shuyi-crew starts `git` outside `git::run` (for
  example `refs::commit_with`'s `Command::new("git")`) does the same.
- A guard test that fails if a read takes the lock again.

**Out (do not do):**
- Retrying a failed `git add` on `index.lock`: the lock is the reader's
  to not take, not the writer's to wait out.
- Changing `land`'s order of steps or its waiting.
- `xtask`'s own git calls: they run in a checkout no shuyi-crew process
  writes.

## Implementation steps

1. `git::run` (and the other `Command::new("git")` in the crate) sets
   `GIT_OPTIONAL_LOCKS=0`.
2. A guard test that every git the crate starts carries the setting:
   through `git::run`, a git alias that prints the variable (`git -c
   'alias.optional=!echo $GIT_OPTIONAL_LOCKS' optional`) answers `0`. A
   read that holds the lock doesn't fail itself (`status` refreshes the
   index only if it can), so the race can't be shown by holding the lock;
   the setting is what is checked.
3. Run the `land` tests on a loop locally to check the flake is gone.

## Acceptance criteria

- [x] Every git shuyi-crew starts has `GIT_OPTIONAL_LOCKS=0`.
- [x] A test fails if a git the crate starts lacks
      `GIT_OPTIONAL_LOCKS=0`.
- [x] `a_waiter_past_its_deadline_never_lands_nor_touches_the_worktree`
      passes 50 runs in a row locally.
- [x] The completion notes have a `Guard:` line naming the test.
- [x] `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo nextest run --workspace`, `cargo test --workspace --doc` and `cargo deny check` pass.

## Tests required

- Unit: the alias test above, in `git.rs` (and one for any other place
  that starts `git`).

## Completion notes

All four places the crate started git (`git::run`, `refs::commit_with`,
`land`'s `with_index` and `rebase`) now build it with one constructor,
`git::command`, which sets `GIT_OPTIONAL_LOCKS=0` (with the
`GIT_TERMINAL_PROMPT=0` and null standard input `git::run` already had,
so `commit_with` and `with_index` now get those too).

Deviation: besides the alias test the ticket asks for, a second test
scans `src/` and fails if any file but `git.rs` starts `git` itself
(`::new("git")`), so a new call site can't skip the setting. That stands
in for the "one test per other place" of *Tests required*, since there
are no other places left.

`a_waiter_past_its_deadline_never_lands_nor_touches_the_worktree`
passed `cargo nextest run --stress-count 50` (50/50) on Windows.

Guard: `git::tests::every_git_takes_no_optional_lock` and
`git::tests::no_git_is_started_but_through_command`
(`crates/shuyi-crew/src/git.rs`).

Follow-ups: none. (On the first full `cargo nextest run` here, two of
`land`'s timing tests, `a_pr_state_too_slow_or_cut_short_keeps_the_lock`
and `a_projects_pr_state_says_whether_a_pushed_lock_is_merged_or_closed`,
failed once while clippy built alongside; they passed alone three times
and in the next full run. Not ticketed on one sighting under load.)
