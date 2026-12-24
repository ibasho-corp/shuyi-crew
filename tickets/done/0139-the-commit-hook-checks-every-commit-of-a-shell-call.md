---
id: "0139"
title: "The commit hook checks every `git commit` of a shell call, each in its own worktree, not only the first"
type: bug
milestone: "0.3.1"
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: done
blocked_by: []
nick_input: none
completed: 2026-12-23
---

# 0139 — The commit hook checks every commit of a shell call

## Context

0044's `PreToolUse` hook on a shell command (`shuyi-crew hook <harness>
PreToolUse`, `Call::shell_in` in `crates/shuyi-crew/src/hook.rs`) reads
every git call of the command, then takes the first whose subcommand is
`commit` (`calls.iter().find(|c| c.sub == "commit")`) and claims that
one's worktree. A command with two commits, `git -C ../a commit -m x &&
git -C ../b commit -m y`, or a commit here and one after a `cd` to
another Crew worktree of the same clone, has only its first checked:
the second goes through without its claim, even where another run holds
its paths exclusively. `land`'s own claim check still refuses that
branch at landing, but the commit is made, which is what the hook is
there to stop.

CodeRabbit named it on 0048's pull request (#124), which wires the same
hook into Codex (`studio/hooks/codex.json`); Claude Code's and Grok
Build's hooks read it the same way, so the fix is in the one place they
share. 0128 (a shell expansion is never claimed as a
path) and 0145 (a merge of main claims only the branch's own paths)
change the same function: whichever lands later merges.

## Nick input

None.

## Scope

**Touches:** `crates/shuyi-crew/src/hook.rs`, `crates/shuyi-crew/tests/hook.rs`, `docs/studio-hooks.md`

**In:**
- A shell command's every recognized `git commit` is checked, each in
  the worktree its own `cd` and `-C` name: the answer denies when any
  one's claim is refused, with that claim's words, and the claims of the
  ones before it in the command stand as they would have been made.
- A commit whose folder the reader can't follow (`lost`), or that isn't
  in a Crew worktree of this clone, is passed over as today, and the
  others in the command are still checked.
- The same for every harness the hook serves (Claude Code, Codex, Grok
  Build), as they share the code.
- `docs/studio-hooks.md` says so.

**Out (do not do):**
- What a single commit's claim takes (0128, 0145).
- A `git push`, which the hook doesn't serve yet (3719).
- Any `ask` or `allow` answer.

## Implementation steps

1. In `Call::shell_in`, loop over the calls whose subcommand is `commit`
   in place of the first one found; keep the per-commit logic as it is.
2. Tests, then the doc.

## Acceptance criteria

- [x] A command with two commits in two Crew worktrees of one clone,
      the second on a path another run holds exclusively, is denied with
      the claim's words (a test, for Claude Code's and Codex's input).
- [x] The same command with both paths free passes, and each worktree's
      claim is made.
- [x] A command whose first commit can't be followed and whose second
      is on a held path is denied.
- [x] A command with one commit answers as it does today.
- [x] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- `tests/hook.rs`: the four cases above on fixture repositories, through
  0044's hook harness.

## Completion notes

Done: the hook goes through every `git commit` of a shell command and
claims for the worktree each one runs in. The first refusal denies the
command with that claim's words, and the claims made before it stand.

- Two commits in one worktree make one claim: the first already takes
  every path the whole command could commit there.
- A commit whose check can't be made (a broken `shuyi-crew.ron`) doesn't
  stop the others: a refusal further on still denies, as an edit over
  several worktrees already did. With no refusal, the failure is said as
  before.

Coordinated: told 0135, 0150, 0176, 0179, 0190, 0198 and 0199 before the
first edit; 0176, 0179, 0190, 0198 and 0199 share `CHANGELOG.md`, one
entry each, so no landing order.

Guard: `tests/hook.rs`,
`every_commit_of_a_command_is_checked_in_its_own_worktree`, for each
harness.

Follow-ups: 0207 (an absolute `git -C` after a `cd` the reader can't
follow is still passed over, as before this ticket).
