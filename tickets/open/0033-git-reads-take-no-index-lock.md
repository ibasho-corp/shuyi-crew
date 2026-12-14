---
id: "0033"
title: "A waiting `land` broke another's `git add` on CI: shuyi-crew's git reads take no optional lock, so a read never holds `index.lock` while another process writes the index"
type: bug
milestone: First release
model: sonnet-5 / gpt-6.1-terra
effort: medium
status: todo
blocked_by: []
nick_input: none
completed:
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

- [ ] Every git shuyi-crew starts has `GIT_OPTIONAL_LOCKS=0`.
- [ ] A test fails if a git the crate starts lacks
      `GIT_OPTIONAL_LOCKS=0`.
- [ ] `a_waiter_past_its_deadline_never_lands_nor_touches_the_worktree`
      passes 50 runs in a row locally.
- [ ] The completion notes have a `Guard:` line naming the test.
- [ ] `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo nextest run --workspace`, `cargo test --workspace --doc` and `cargo deny check` pass.

## Tests required

- Unit: the alias test above, in `git.rs` (and one for any other place
  that starts `git`).

## Completion notes
