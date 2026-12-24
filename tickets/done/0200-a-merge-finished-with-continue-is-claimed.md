---
id: "0200"
title: "`git merge --continue` claims what it commits, as `git commit` does"
type: bug
milestone: "0.3.1"
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: done
blocked_by: ["0145"]
nick_input: none
completed: 2026-12-24
---

# 0200 — A merge finished with `--continue` is claimed

## Context

Found while working 0145. Shuyi Studio's hook claims before a commit by
finding a `git commit` in the shell command (`Call::shell_in` in
`hook.rs`). `git merge --continue` commits the same index and is not
read as a commit, so a conflict resolved in a file another run holds
exclusively passes unclaimed and unrefused, until `land`'s check. A
session that types `git commit` instead is refused.

**Ready on landing:** it only waited for 0145's `git::Merging`, which this pull request
brings, and is a small fix of its own.

## Nick input

None.

## Scope

**Touches:** `crates/shuyi-crew/src/hook.rs`, `crates/shuyi-crew/tests/hook.rs`, `docs/studio-hooks.md`

**In:**
- The hook reads `git merge --continue` as the commit it is: the same
  claim, with 0145's narrowing to the branch's own paths.
- `docs/studio-hooks.md` says so.

**Out (do not do):**
- `git merge <branch>` that commits at once (0145: it claims nothing).
- `git rebase --continue` and `git cherry-pick --continue`.

## Implementation steps

1. Widen the search for the commit call in `shell_in`; test; doc.

## Acceptance criteria

- [x] `git merge --continue` with a conflict resolved in a held path is
      denied; in a free path it claims that path only.
- [x] `git merge --abort` and `git merge <branch>` still claim nothing.
- [ ] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- `tests/hook.rs`: the cases above, on 0145's stopped merge fixture.

## Completion notes

The hook now asks each git call whether it commits the index
(`GitCall::commits`): a `git commit`, or a `git merge` with `--continue`
or an abbreviation of it that git takes. Both go through the same claim,
so 0145's narrowing to the branch's own paths holds for both.

Before the push: fmt, clippy on `shuyi-crew`, the merge tests of
`tests/hook.rs`, the hook's unit tests and the ticket lint. The other checks of rule 9 are left to the pull
request's CI, as this course lands now (0211).

Guard: `a_merge_continued_over_a_held_path_is_denied_and_an_abort_claims_nothing`
and the `continue` case of
`a_merges_commit_claims_the_resolved_path_and_none_the_merge_brought`
(`tests/hook.rs`) fail when a continued merge isn't claimed.

Notes for Nick: none.

Follow-ups: none
