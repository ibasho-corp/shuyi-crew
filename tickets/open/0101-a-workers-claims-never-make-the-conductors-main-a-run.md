---
id: "0101"
title: "A worker's claims never make the conductor's main a run: a course that lands on the local main ends with nothing left running"
type: bug
milestone: "0.3.0"
model: opus-5.5 / gpt-6.1-sol
effort: medium
status: in-progress
blocked_by: []
nick_input: none
completed:
---

# 0101 — A worker's claims never make the conductor's main a run

## Context

In 0098's sign-off demo (2026-12-19: a scratch repository, `land: (to:
LocalMain)` by default, four items, workers started as Claude Code
background sub-agents of the conductor, each in `.worktrees/<id>` on its
own branch), every item landed, yet `shuyi-crew status` ended with:

```text
running      branch:main on main (journal:E65, 0 events ago); holds path:farewell.txt path:tickets path:team.txt
next         Wait for a running item to report or land: branch:main.
```

`main` is no item. The journal shows `claim` events written on branch
`main` while the workers ran: `path:farewell.txt` (E10, at `main`'s
first commit, before any landing), `path:tickets` (E29) and
`path:team.txt` (E46): each a path a worker wrote in its own worktree.
Every later command run in the main checkout (the conductor's `journal
usage`) refreshed the run, and only `release --holder --force`, which is
the user's, frees it. So the course's own stop condition ("nothing is
running") never holds after a course that lands on the local `main`,
and the next course would find those paths held.

The likely cause: a sub-agent shares its conductor's session, so the
hooks Shuyi Studio registers (`hook claude-code PreToolUse`, 0044) get
the conductor's `cwd`, the main checkout, while the tool call acts in the
worker's worktree; the claim is then made for the checkout `cwd` names
(`Writer::here(root)`), not the worktree the path is in. A worker's own
`git commit` run from the main checkout with `-C` or `cd` would do the
same. Which of these wrote each claim is for this ticket to find.

## Nick input

None.

## Scope

**Touches:** `crates/shuyi-crew/src/hook.rs`, `crates/shuyi-crew/src/live.rs`, `crates/shuyi-crew/tests/hook.rs`, `docs/studio-hooks.md`, `CHANGELOG.md`

**In:**
- Find which calls wrote the three claims on `main` (an edit's check, a
  commit's claim, another).
- A claim is made for the worktree the path, or the commit, is in: an
  edit of a file under another worktree of the clone claims for that
  worktree's branch; a commit's claim for the repository the command
  commits in. A session's `cwd` alone never makes its checkout a run.
- A course that lands its items on the local `main` ends with no run on
  `main`.

**Out (do not do):**
- The conduct skill's text (0098 owns it now).
- Releasing a run on the user's behalf.

## Implementation steps

1. Reproduce: a clone, a worktree `.worktrees/a` on `ta`, and the hooks
   fed `cwd` = the main checkout with an edit of
   `.worktrees/a/x.txt` and a `git -C .worktrees/a commit`.
2. Resolve the worktree from the path (or the command's directory), and
   claim there.
3. Tests and docs.

## Acceptance criteria

- [ ] An edit of a file in another worktree, its hook's `cwd` the main
      checkout, claims for that worktree's branch, never `main`.
- [ ] A commit made in another worktree from the main checkout claims
      for that worktree's branch.
- [ ] After such a worker's item lands on the local `main`, `status`
      lists no run on `main`.
- [ ] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- CLI: the edit and the commit above, their claims read from the
  journal's `branch`.
- CLI: a landing on the local `main` after them leaves `status` with no
  `running` row.

## Completion notes

*(Filled in by the session that completes the ticket.)*
