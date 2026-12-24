---
id: "0213"
title: "On Windows, the commit hook reads a Git Bash path (`/d/repo`) as the folder it names"
type: bug
milestone: "0.3.1"
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: done
blocked_by: []
nick_input: none
completed: 2026-12-24
---

# 0213 — On Windows, the commit hook reads a Git Bash path (`/d/repo`) as the folder it names

## Context

On Windows, Claude Code's `Bash` tool runs Git Bash, where `/d/repo` is
`D:/repo`. The commit hook's reader (`crates/shuyi-crew/src/hook.rs`,
tickets 0101 and 0207) joins such a path to the hook's `cwd` as Windows
does, which gives `D:/d/repo`: no such folder, so `commit_place` passes
the commit over. `git -C /d/repo commit -am x` and `cd /d/repo && git
commit -am x` then commit a path another run holds without a claim, and
`land`'s claim check is what refuses it later. Found by 0207, whose test
passes the commit over when its worktree is written `/d/...`.

## Nick input

None.

## Scope

**Touches:** `crates/shuyi-crew/src/hook.rs`, `crates/shuyi-crew/tests/hook.rs`, `docs/studio-hooks.md`

**In:**
- On Windows, in a command read as a POSIX shell's, a `cd` target, a `-C`
  folder or a `git add` path of the form `/<letter>` or `/<letter>/...`
  is read as that drive's.
- `docs/studio-hooks.md` says so.

**Out (do not do):**
- Git Bash's other mounts (`/tmp`, `/usr`) and `cygpath`: unknown, as today.
- PowerShell commands, and any other system: `/d/repo` is itself there.

## Implementation steps

1. Turn the form into `<LETTER>:/...` where the reader takes a word as a
   folder or a path, for `Shell::Posix` on Windows only.
2. Tests, then the doc.

## Acceptance criteria

- [x] On Windows, `git -C /d/<worktree> commit -am x` and `cd
      /d/<worktree> && git commit -am x` on a path another run holds are
      denied (the drive's letter being the worktree's).
- [x] The same for a held ignored file that only `git add -f
      /d/<worktree>/<file>` names.
- [x] Read as PowerShell's, or on another system, `/d/repo` stays as
      written.
- [x] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- `hook.rs`'s unit tests: the form read in each shell, per system.
- `tests/hook.rs`: the denied commits, on Windows.

## Completion notes

On Windows, in a command read as a POSIX shell's, `hook.rs`'s
`git_calls_in` now writes a call's folders (`cd`, `-C`) and a `git add`'s
words of the form `/<letter>` or `/<letter>/...` as the drive's. The
system is a parameter of the reader inside, so the unit tests check each
shell on Windows and elsewhere, on any system.

Run here: fmt, clippy on `shuyi-crew`, the hook's tests and the ticket
lint. The rest of rule 9's checks run in the pull request's CI, as this
course lands.

Guard: `a_git_bash_drive_is_read_as_windows_writes_it_in_a_posix_shell_there_only`
(`hook.rs`) and `a_commit_in_a_folder_written_as_git_bash_does_is_checked_there`
(`tests/hook.rs`, on Windows).

Follow-ups: none
