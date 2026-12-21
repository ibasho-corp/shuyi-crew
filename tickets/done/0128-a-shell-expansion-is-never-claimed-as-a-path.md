---
id: "0128"
title: "A path written with a shell expansion in a git add is never claimed as written: the commit hook claims what the worktree stages, and claim refuses a path holding one"
type: bug
milestone: "0.3.0"
model: opus-5.5 / gpt-6.1-sol
effort: low
status: done
blocked_by: []
nick_input: none
completed: 2026-12-20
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

- [x] A Bash `git add "tickets/open/$t.md" && git commit` through the
      hook claims the staged file's real path and no `$t` path (a test;
      also a PowerShell `$env:` and a cmd `%t%` form).
- [x] `claim` of `path:a/$x.md` is refused, naming the path (a test).
- [x] A claims file holding such a path is handled as the completion
      notes say (a test).
- [x] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- As in the criteria.

## Completion notes

`added` (`hook.rs`) leaves out a `git add` word holding `$`, a backtick
or `%NAME%`, in every shell the hook reads; the commit hook's claim is
then the worktree's status, which names what the add stages.
`claim::claim`, which every writer of a claim calls, refuses a `path:`
resource holding one of them, naming the path, and writes nothing.

The stored claim: of the two ways Scope offers, the next `claim` of its
run lets go of it (under the store's lock, with a `release` event whose
`why` says so, and a note); `land` and `status` are unchanged. Another
run's claim leaves it alone.

Not expected: the refusal reads the text alone, as Scope asks, so a file
really named with `$`, a backtick or `%…%` can't be claimed or committed
in a Crew project until 0154. A `%` alone (`100%.md`) is taken.

Guard: `a_git_add_of_a_shell_expansion_claims_the_staged_file_never_the_word`
and `claim_refuses_a_path_with_a_shell_expansion_and_lets_go_of_a_stored_one`
in `crates/shuyi-crew/tests/hook.rs`, and `added`'s unit test in `hook.rs`.

Follow-ups: 0154 (a real file whose name holds a shell character can be
claimed).
