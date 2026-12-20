---
id: "0128"
title: "A path written with a shell expansion in a git add is never claimed as written: the commit hook claims what the worktree stages, and claim refuses a path holding one"
type: bug
milestone: "0.3.0"
model: opus-5.5 / gpt-6.1-sol
effort: low
status: todo
blocked_by: []
nick_input: none
completed:
---

# 0128 — A shell expansion is never claimed as a path

## Context

In the course "Finish 0.3.0" (2026-12-19), the conductor's claim E818
holds `["path:tickets/open/$t.md", …0120…, …0121…]`: a literal,
unexpanded shell variable, now a standing bogus claim in `<git common
dir>/shuyi-crew/claims.ron`. It came from the PreToolUse hook on a Bash
command that ran `git add "tickets/open/$t.md"` in a loop before a `git
commit`.

`hook.rs`'s `shell_in` adds each `git add` word that `added` keeps,
and `added` drops globs and `:` magic but not a word with an expansion
(`$`, a backtick, `%VAR%` or `$env:` in the Windows shells). The reader
expands nothing on purpose (`git_calls_in`'s docs), so such a word is
never a path. The worktree's own status, which the commit hook already
reads (`worktree_paths`), covers what the add really stages.

## Nick input

None.

## Scope

**Touches:** `crates/shuyi-crew/src/hook.rs`, `crates/shuyi-crew/src/claim.rs`, `crates/shuyi-crew/tests/hook.rs`

**In:**
- `added` leaves out a word holding a shell expansion, for each shell
  the hook reads (POSIX, PowerShell, cmd).
- The whole class (every writer of a claim): `claim` refuses a `path:`
  resource holding `$`, a backtick or `%…%`, naming it, so no other
  caller writes one.
- A claim already written with one is released by the next `claim` or
  `land` of its run, or is listed by `status`'s problems; the worker
  picks one and the completion notes say which.

**Out (do not do):**
- Expanding shell variables.

## Implementation steps

1. `added`'s filter, with the hook's tests.
2. `claim`'s refusal; then the standing bad claim's handling.

## Acceptance criteria

- [ ] A Bash `git add "tickets/open/$t.md" && git commit` through the
      hook claims the staged file's real path and no `$t` path (a test;
      also a PowerShell `$env:` and a cmd `%t%` form).
- [ ] `claim` of `path:a/$x.md` is refused, naming the path (a test).
- [ ] A claims file holding such a path is handled as the completion
      notes say (a test).
- [ ] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- As in the criteria.

## Completion notes
