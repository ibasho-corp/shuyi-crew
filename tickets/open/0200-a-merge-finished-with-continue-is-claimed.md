---
id: "0200"
title: "`git merge --continue` claims what it commits, as `git commit` does"
type: bug
milestone: "0.3.1"
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: in-progress
blocked_by: ["0145"]
nick_input: none
completed:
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

- [ ] `git merge --continue` with a conflict resolved in a held path is
      denied; in a free path it claims that path only.
- [ ] `git merge --abort` and `git merge <branch>` still claim nothing.
- [ ] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- `tests/hook.rs`: the cases above, on 0145's stopped merge fixture.

## Completion notes

*(Filled in by the session that completes the ticket: what was done,
the choices a reader wouldn't expect, notes for Nick, and always a
`Follow-ups:` line naming the tickets it leaves or saying `Follow-ups:
none`. A `bug` adds a `Guard:` line: what now fails if the problem comes
back, or `Guard: none, <why>`.)*
