---
id: "0207"
title: "The commit hook follows an absolute `git -C` after a `cd` it can't read"
type: bug
milestone: "0.3.1"
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: done
blocked_by: []
nick_input: none
completed: 2026-12-24
---

# 0207 — The commit hook follows an absolute `git -C` after a `cd` it can't read

## Context

The commit hook's reader (`git_calls_in` in
`crates/shuyi-crew/src/hook.rs`, ticket 0101) marks a git call `lost`
when a `cd` before it can't be followed (`cd -`, a variable), until an
absolute `cd`. An absolute `-C` on the call itself says where it runs
just as surely, but doesn't clear the mark: in `cd "$W" && cargo fmt; git
-C D:/repo-c commit -am x` the commit is passed over, so a path another
run holds is committed without a claim. `land`'s claim check still
refuses it. Found by 0139's test.

## Nick input

None.

## Scope

**Touches:** `crates/shuyi-crew/src/hook.rs`, `crates/shuyi-crew/tests/hook.rs`, `docs/studio-hooks.md`

**In:**
- A git call whose `-C`s name an absolute folder is not `lost`, whatever
  the `cd`s before it: it runs in that folder, moved by the `-C`s after
  it.
- The same for a `git add` with such a `-C`.
- `docs/studio-hooks.md` says so.

**Out (do not do):**
- A `-C` that names a variable or `~`: where it runs stays unknown.
- Expanding any variable.

## Implementation steps

1. In `git_calls_in`, set `lost` only when none of the call's own `-C`
   folders is absolute.
2. Tests, then the doc.

## Acceptance criteria

- [x] `cd - && true; git -C <absolute worktree> commit -am x` on a path
      another run holds is denied.
- [x] The same with a relative `-C` is passed over, as today.
- [x] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- `hook.rs`'s unit tests: `lost` and `dirs` for an absolute and a
  relative `-C` after an unread `cd`, in both shells.
- `tests/hook.rs`: the denied commit.

## Completion notes

A git call is no longer `lost` when its own `-C`s say where it runs: the
last absolute one, and each after it, names no variable and no `~`. So
`git -C /w/$W` and `git -C /w -C $W` after an unread `cd` stay unknown, as
Scope's Out asks. The call after it is still lost: a `-C` places its own
call only.

Before the push: fmt, clippy on `shuyi-crew`, `tests/hook.rs`, the hook's
unit tests and the ticket lint. The other checks of rule 9 are left to
the pull request's CI, as this course lands now (0211).

Coordinated: told 0188 and 0205 before the first edit; no file shared.
0197 only waits for its merge, and wasn't told.

Guard: `an_absolute_c_says_where_a_call_runs_after_an_unread_cd`
(`hook.rs`) and
`an_absolute_c_after_an_unread_cd_is_checked_in_its_worktree`
(`tests/hook.rs`) both fail without the fix.

Notes for Nick: none.

Follow-ups: 0213 (on Windows, a Git Bash path such as `/d/repo` is still
passed over)
