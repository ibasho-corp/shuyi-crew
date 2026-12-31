---
id: "0301"
title: "A worker's build always runs at its share of the machine: the shell hook refuses one started past shuyi-crew run and gives the right line"
type: bug
milestone: "0.4.2"
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: todo
blocked_by: []
nick_input: none
completed:
---

# 0301 — A worker's build always runs at its share of the machine

## Context

**Sixth of 0296 to 0304 by harm to Nick:** a build started without
`shuyi-crew run --` takes every core at normal priority while he works.

**Why code.** Nick, 2026-12-31, on a step that lived only in a skill and was
forgotten three times that day: "stop adding this shit to memory add it as a
deterministic hook or mod". An audit of every such step that day found this one
(`AGENTS.md` rule 2, ticket 0135).

**What exists.** `shuyi-crew run -- <command>` gives a build its worker's share
of the cores, below the priority of the user's programs (0229). That it is
used, and one build at a time, is a line of the worker's brief and of the
`work-ticket` skill. Studio's shell hook runs only for `git` commands (the
`if` in `claude-code.json`), so it never sees a build.

**Crew knows no build tool** (`AGENTS.md` rule 4), but `shuyi-crew.ron` names
the project's checks and its own build, and their first word is the program
that builds: `cargo` here.

**Beside others:** 0251 learns the memory a worker needs from builds run this
way, so it gains from it. 0275 runs a project's checks by one command, which
takes the share itself.

**Ready on landing:** nothing has to come before it.

## Nick input

None.

## Scope

**Touches:** `studio/hooks/claude-code.json`, `crates/shuyi-crew/src/hook.rs`, `crates/shuyi-crew/src/run.rs`, `crates/shuyi-crew/src/conduct.rs`, `crates/shuyi-crew/tests/hook.rs`, `.claude/skills/work-ticket/SKILL.md`, `studio/skills/conduct/references/worker-brief.md`, `xtask/tests/skills.rs`, `docs/studio-hooks.md`, `docs/shuyi-crew-ron.md`, `changelog/0301.md`

**In:**
- **`PreToolUse` refuses a bare build**, for `Bash` and `PowerShell`: a segment
  whose program is one the project's `checks` or `crew.build` start with. The
  refusal is the same line with `shuyi-crew run --` in front. Where that
  program is a shell or an interpreter, only the whole check line counts.
- **Whose:** a call in the worktree of an open run, and, while a course is in
  force, any call of the main chat's session, its sub-agents' included. A
  chat of the user's with no run is left alone.
- **One at a time:** a second `shuyi-crew run --` in one worktree waits for
  the first. One started inside another goes straight on.
- **Cheap for every other command:** the hook now starts for more than `git`.
  A command that can't be a build is let go before the store or the project is
  read, and the time each shell call pays is measured. If that is more than
  0.1 s, the entries of `claude-code.json` name the usual build tools
  instead, and the notes say which.
- The brief's and the skill's lines on `shuyi-crew run --` go.

**Out (do not do):**
- A new field in `shuyi-crew.ron`.
- Changing the command in the harness's place: a hook here refuses or adds
  context, and never allows (`docs/studio-hooks.md`).
- What a script starts by itself.

## Implementation steps

1. The programs, from the config, with the segment reader `hook.rs` has.
2. The hook's entries, and the time they cost on Windows.
3. The wait in `run.rs`.

## Acceptance criteria

- [ ] **With a worker told nothing about builds**, its `cargo test` is refused
      with the line to run, and that line runs (a test); the same in
      PowerShell, after a `cd`, and behind `A=b`.
- [ ] `shuyi-crew run -- cargo test`, a `git` command and `ls` pass.
- [ ] A chat with no run, and one in a repository without a `shuyi-crew.ron`,
      is never refused.
- [ ] Two `run` calls in one worktree don't overlap, and a nested one doesn't
      hang (a test).
- [ ] The notes have the time a plain shell call pays before and after.
- [ ] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- Those named, in `crates/shuyi-crew/tests/hook.rs` and `run.rs`.

**Guard (planned):** the first.

**Estimated size:** small to medium.

## Completion notes

*(Filled in by the session that completes the ticket: what was done,
the choices a reader wouldn't expect (an interface or a format that
differs from what Scope names, a split), notes for Nick, and always a `Follow-ups:` line naming the
tickets it leaves, each already written and each item starting with its
id, or saying `Follow-ups: none`. A `bug` adds a `Guard:`
line: what now fails if the problem comes back, or `Guard: none, <why>`.
A criterion that wasn't done stays unticked, `- [ ] ~~…~~ (not done:
moved to NNNN)` or `(not done: dropped, <why>)`.)*
