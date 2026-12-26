---
id: "0240"
title: "Two calls that write one small state file at the same moment both succeed: each writes beside it under a name of its own"
type: bug
milestone: "0.4.1"
model: opus-5.6 / gpt-6.1-sol
effort: low
status: todo
blocked_by: []
nick_input: none
completed:
---

# 0240 — Two writers of one state file don't collide

## Context

`Store::write_small` writes `<name>.new`, then renames it over `<name>`.
The name is the same for every process, so of two that write at once, one
renames the other's file away and its own rename fails: "No such file or
directory". A watcher that meets this exits 1 and is lost.

Seen in CI on 0097's pull request (#200, run 51892299377, test
(macos-latest), 2026-12-25): `two_watchers_write_one_landing_and_release_once`
of `tests/hosted.rs` failed as one of its two watchers ended on
`.../shuyi-crew/handled: No such file or directory (os error 2)`. The code
is on `main` since 3732; 0097 didn't change it. `kept.rs`, `effort.rs`,
`work.rs` and the clone id in `store.rs` already put the process id in the
name.

## Nick input

None.

## Scope

**Touches:** `crates/shuyi-crew/src/store.rs`, `crates/shuyi-crew/src/usage.rs`, `crates/shuyi-crew/src/claude_settings.rs`

**In:**
- One function writes a file whole, beside it under a name no other
  process or thread has, then renamed over, and removes its own file when
  it fails. Every writer of that kind in `crates/shuyi-crew/src/` uses it:
  `write_small`, the other fixed `.new` names in `store.rs`, `usage.rs`'s
  and `claude_settings.rs`'s, and those that name the process already.
- On Windows, a rename refused because another writer or a reader has the
  file open for a moment is tried again, for a short bounded time.

**Out (do not do):**
- A lock around these files: the last writer wins, as today.

## Implementation steps

1. The function and its test.
2. Move each writer to it.

## Acceptance criteria

- [ ] Several threads and two processes that write one state file over and
      over all succeed, a reader never sees half a file, and nothing named
      `.new` is left.
- [ ] No writer in `crates/shuyi-crew/src/` names its temporary file by
      itself.
- [ ] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- Unit: the writers side by side, few and short (`AGENTS.md` rule 9 on
  stress runs).
- A guard that fails when a source file outside the function builds such a
  name.

## Completion notes

*(Filled in by the session that completes the ticket.)*
