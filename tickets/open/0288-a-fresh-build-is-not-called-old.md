---
id: "0288"
title: "Right after `cargo xtask crew`, `shuyi-crew` no longer says its build is older than its sources because a test or a page changed"
type: bug
milestone: "0.4.2"
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: todo
blocked_by: []
nick_input: none
completed:
---

# 0288 — A fresh build isn't called old

## Context

Seen in 0258's worktree during the 0.4.0 course: `shuyi-crew` said "this
checkout's own build is older than its sources: `cargo xtask crew` rebuilds
it" on every call, and went on saying it right after `cargo xtask crew`.

**Reproduced** on `main` at 17417bac, 2026-12-31, in a fresh worktree: `cargo
xtask crew`, then a new modification time on `crates/shuyi-crew/tests/course.rs`,
then `cargo xtask crew` again. Cargo finished in 0.31 s with nothing to
compile, the program kept its time of 15:00:11 beside the test's 15:01:46,
and the next call said the line. Bringing `main` in, or editing a test, does
the same to a worktree; which of the two it was in 0258's isn't known.

**Why.** The hand-off (`plan` in `crates/shuyi-crew/src/handoff.rs`) calls a
build stale when any file under `crew.sources` is newer than the program.
This repository names `crates`, `Cargo.toml` and `Cargo.lock`, so a test, a
`README.md` or a schema only a test reads counts. Cargo knows that the
program doesn't depend on those, builds nothing, and leaves the program's
time as it was. So the advice can never be satisfied.

It costs more than a line: **a hook doesn't run a stale build** (0138), so in
such a worktree the installed `shuyi-crew` answers every hook in place of the
code being changed. After a while nobody believes the line when it is true.

## Nick input

None.

## Scope

**Touches:** `xtask/src/crew.rs`, `crates/shuyi-crew/src/handoff.rs`, `crates/shuyi-crew/tests/handoff.rs`, `docs/shuyi-crew-ron.md`, `changelog/0288.md`

**In:**
- After the command `crew.build` names has succeeded, the hand-off calls the
  build fresh until a source changes again, whether or not the command had
  anything to compile. A source changed *while* it ran still makes it stale.
- **How** is the implementer's. The plain way: `cargo xtask crew` notes when
  it began, and once the build succeeded gives the program that time where
  its own is older. Check that cargo then rebuilds neither the program nor
  the tests that depend on it at the next call; if it does, a small file
  beside the program, which the hand-off reads too, does the same.
- `docs/shuyi-crew-ron.md` (`crew`) says what a project's own `build` command
  has to do for this.

**Out (do not do):**
- Building from the hand-off: it never builds (0115).
- Leaving the tests out of `crew.sources` by a list: a list of what a program
  is built from goes stale itself, and cargo has the true one.

## Implementation steps

A suggested plan.

1. The case above as a failing test of xtask's part.
2. The time or the file, then what cargo does at the next build.

## Acceptance criteria

- [ ] In a built checkout, a changed file under `crates/shuyi-crew/tests/`,
      then `cargo xtask crew`: the next `shuyi-crew` call says nothing of an
      older build, and a hook runs the checkout's own.
- [ ] A source changed after the build, or while it ran, is still said.
- [ ] A second `cargo xtask crew` with nothing changed compiles nothing.
- [ ] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- xtask: a build with nothing to compile leaves a program the hand-off calls
  fresh; one with a source changed meanwhile doesn't.
- `crates/shuyi-crew/tests/handoff.rs`: both, for a line and for a hook.

## Completion notes

*(Filled in by the session that completes the ticket: what was done,
the choices a reader wouldn't expect (an interface or a format that
differs from what Scope names, a split), notes for Nick, and always a `Follow-ups:` line naming the
tickets it leaves, each already written and each item starting with its
id, or saying `Follow-ups: none`. A `bug` adds a `Guard:`
line: what now fails if the problem comes back, or `Guard: none, <why>`.
A criterion that wasn't done stays unticked, `- [ ] ~~…~~ (not done:
moved to NNNN)` or `(not done: dropped, <why>)`.)*
