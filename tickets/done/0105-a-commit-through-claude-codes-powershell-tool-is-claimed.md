---
id: "0105"
title: "A commit run through Claude Code's PowerShell tool is claimed and checked before it runs, as one through Bash is"
type: bug
milestone: "0.3.0"
model: opus-5.5 / gpt-6.1-sol
effort: medium
status: done
blocked_by: []
nick_input: none
completed: 2026-12-19
---

# 0105 — A commit run through Claude Code's PowerShell tool is claimed and checked

## Context

Found while working 0101. Shuyi Studio's Claude Code hooks file
(`studio/hooks/claude-code.json`) runs the commit hook only on the
`Bash` tool (`matcher: "Bash"`, `if: "Bash(git *)"`), and
`hook::run` reads a shell command only from Claude Code's `Bash` tool.
On Windows, Nick's machine, Claude Code also offers a `PowerShell` tool,
and agents often run `git commit` through it. Such a commit is neither
claimed nor checked before it runs: only `land`'s claim check catches a
held path, after the work is done, and the run's paths go unclaimed
until then, so a parallel session sees no hold.

0101 taught the shell reader PowerShell's `Set-Location`, `sl` and
`Push-Location`, and its segments already split on `;`, `&&` and `||`;
what is missing is the hook being called for the tool at all.

## Nick input

None.

## Scope

**Touches:** `studio/hooks/claude-code.json`, `crates/shuyi-crew/src/hook.rs`, `crates/shuyi-crew/tests/hook.rs`, `docs/studio-hooks.md`, `CHANGELOG.md`

**In:**
- The hooks file runs `hook claude-code PreToolUse` for Claude Code's
  `PowerShell` tool on a git command, with the Bash hook's timeout.
- `hook::run` reads the `PowerShell` tool's `tool_input.command` as it
  reads `Bash`'s: its commit is claimed, and a held path denies it.
- What PowerShell quoting the reader needs for a commit's paths (a
  backtick escape, `"..."` with `$` left as is), decided in the ticket's
  work and documented.

**Out (do not do):**
- Other shells' tools of other harnesses (Codex, Grok Build have their
  own rows).
- Running or parsing PowerShell scripts a command calls.

## Implementation steps

1. Check the `if` rule's syntax for the `PowerShell` tool in Claude
   Code's hook docs, and add the entry.
2. Read the tool in `hook::run`; reuse `Call::shell`.
3. Tests: the plugin's hooks file fed a `PowerShell` tool input, as the
   `Bash` ones are.

## Acceptance criteria

- [x] A `git commit` through Claude Code's `PowerShell` tool over a path
      another run holds is denied, with the CLI's two texts.
- [x] One over a free path claims it for the worktree's branch.
- [x] The hooks file still never loosens a permission (the existing
      test holds).
- [x] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- CLI: `hook claude-code PreToolUse` with a `PowerShell` tool input,
  denied and claimed as above; the hooks file's entry found and run as
  Claude Code runs it.

## Completion notes

Shuyi Studio's hooks file has a `PowerShell` entry, the `Bash` one's
twin: `matcher: "PowerShell"`, `if: "PowerShell(git *)"`, timeout 30.
Claude Code's hooks docs give the tool's `tool_name` as `PowerShell`,
its command in `tool_input.command`, and say an `if` names one tool, so
each gets its own handler. `hook::run` reads that tool's command for
`claude-code` through `Call::shell_in`, which is `Call::shell` with a
`Shell` (POSIX or PowerShell) for the reader.

The quoting decided (`docs/studio-hooks.md`, *What it reads*): `\` is
never an escape (a Windows path's separator), a backtick escapes outside
quotes and in `"..."` and continues a line before a newline, `''` and
`""` are the quote itself, a here-string is one word, and `$` is left as
written. Without that, `git add src\a.rs` read as POSIX lost its
separators, and a here-string message's `;` split it into segments.

Tests: the reader's PowerShell cases (unit); a `PowerShell` commit
claimed for its worktree's branch, then denied over that held path with
the CLI's two texts (CLI); and the plugin's hooks-file tests find and
run the new entry, never-loosens included.

The overlap check named `CHANGELOG.md` with 0102 (PR #103): one line
under Unreleased, so it was started without waiting. Its claiming push
came after the first edits, not before.

Coordinated: told 0102 (`local_345a2157-a450-4312-a155-ab4113270c96`) and 0108 (`local_d9e4e423-a90c-49f5-a716-cb8f7897434f`) before the first edit

Guard: `a_commit_through_the_powershell_tool_is_claimed_or_denied_as_through_bash`
(`tests/hook.rs`), `powershell_is_read_with_its_own_quotes_and_escapes`
(`src/hook.rs`), and the plugin's hooks-file tests, which run every
entry the file has.

Follow-ups: none.
