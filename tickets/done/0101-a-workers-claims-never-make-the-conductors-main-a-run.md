---
id: "0101"
title: "A worker's claims never make the conductor's main a run: a course that lands on the local main ends with nothing left running"
type: bug
milestone: "0.3.0"
model: opus-5.5 / gpt-6.1-sol
effort: medium
status: done
blocked_by: []
nick_input: none
completed: 2026-12-19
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

- [x] An edit of a file in another worktree, its hook's `cwd` the main
      checkout, claims for that worktree's branch, never `main`.
- [x] A commit made in another worktree from the main checkout claims
      for that worktree's branch.
- [x] After such a worker's item lands on the local `main`, `status`
      lists no run on `main`.
- [x] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- CLI: the edit and the commit above, their claims read from the
  journal's `branch`.
- CLI: a landing on the local `main` after them leaves `status` with no
  `running` row.

## Completion notes

**Which calls wrote the claims.** The demo's commits, through the
commit hook, as `cd .worktrees/<id> && git add <path> && git commit`
run from the main checkout. Only the commit hook writes a `claim` in a
session (an edit's check claims nothing, 0044), and of its forms only
this one gives `main` a bare `farewell.txt`: the reader skipped the `cd`
segment, so it took the main checkout as the commit's worktree (its
status clean, `.worktrees/` ignored) and resolved the add's
`farewell.txt` against it. A `-C` commit was already claimed in its
own worktree. `D:\shuyi-crew-demo`'s journal shows the same shape (a
single added path, at `main`'s head); its transcripts weren't kept, so
the commands themselves couldn't be read back.

**What changed** (`hook.rs`):
- The shell reader follows `cd`, `chdir`, `pushd`, `Set-Location`, `sl`
  and `Push-Location` segments: each later git call runs there, its
  `-C` taken from there. A `cd` it can't follow (`cd` alone, `cd -`,
  `popd`, `~`, a variable) marks the calls after it `lost`, until an
  absolute `cd`. A commit whose folder is lost isn't claimed for any
  checkout. The session's `cwd` never stands in for a folder the
  reader can't follow, and `land`'s claim check still holds.
- A path belongs to the worktree it is in: the nearest folder at or
  above it with a `.git`, as `git` resolves it, read from the
  filesystem, with no git call when that is the `cwd`'s own root. An
  edit is checked per worktree with that worktree's `shuyi-crew.ron`
  and branch. A `git add` counts only for the commit's worktree, and a
  path it names in a nested `.worktrees/<id>` is never the outer
  checkout's.

**After CodeRabbit's review** (PR #102): a `cd` counts only for a call
that runs once the `cd` has run. The reader now keeps each segment's
separator, so `false && cd w; git commit` and `a || cd w && git commit`
leave the commit's folder unknown. An add's folder is resolved by git
(`rev-parse --show-prefix`), so a link into another worktree is that
worktree's. Only this clone's worktrees, those with one git common dir,
are checked, so another clone's `shuyi-crew.ron` never runs from here.
An edit across worktrees checks each one, and a refusal wins over
another's failure. Its finding that `if: "Bash(git *)"` misses `cd x &&
git commit` doesn't hold: Claude Code matches `if` per subcommand, any
one of which may match (code.claude.com/docs/en/hooks).

Coordinated: told 0102 (`local_345a2157-a450-4312-a155-ab4113270c96`) and 0099 (`local_6be203b1-fdfb-492d-8a2a-524597a72a59`) before the first edit.

Coordinated: 0102 (`local_345a2157-a450-4312-a155-ab4113270c96`) also writes `CHANGELOG.md`; agreed that 0101 lands second and resolves that one-line merge, with no draft.

Follow-ups: 0105 (a commit through Claude Code's `PowerShell` tool runs
no claim hook at all).

Guard: `a_workers_edit_and_commit_from_the_main_checkout_are_its_worktrees_never_main`
in `crates/shuyi-crew/tests/hook.rs` feeds the hooks the main
checkout's `cwd` for an edit and a commit in `.worktrees/a` (every
harness's edit, a `cd` commit and a `-C` commit), checks each claim's
`branch` is `ta` and none is `main`, then lands `a` on the local `main`
and checks `status` lists no run on `main`. It fails on the old
`hook.rs`. The shell reader's unit test covers `cd`, `Set-Location`,
`pushd`, a lost `cd` and an absolute one.
