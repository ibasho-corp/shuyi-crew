---
id: "0237"
title: "On macOS too, what a call starts just as it is being stopped is stopped with it"
type: bug
change: fix
milestone: "0.4.1"
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: todo
blocked_by: []
nick_input: none
completed:
---

# 0237 — A stop on macOS misses nothing either

## Context

`deadline::stop` stops a call past its deadline and a watcher's
`land.pr_wait`, with all they started. A process started between its look
at the process table and the kill of its parent was missed, and ran on by
itself. 0224 closed that on Linux by holding each process found
(`SIGSTOP`) until two looks find no other, and on Windows an ended
process's id still names it as a parent.

On macOS it stays open. The hold was tried there and taken back: in CI run
51737715052 (test (macos-latest), commit 6e85abde) both tests that stop a
call ended by `SIGHUP`, the stop's own test and a watcher's. The likely
reason is that the system hangs up a process group that has a held
process once a parent in it is killed, and the caller is in that group;
only the signal was seen, not the reason. So there each process is killed
as it is found, and one whose parent has just ended has no parent left to
find it by.

What is left behind is small: it ends by itself, as a `land.pr_wait` does,
or runs its command to the end. Crew is used on Windows today.

## Nick input

None.

## Scope

**Touches:** `crates/shuyi-crew/src/deadline.rs`

**In:**
- On macOS a stop finds what was started while it looked, without a held
  process in the caller's own process group. A group of the call's own,
  as a hooked push has (`mod group`), is one way, where Ctrl-C and a
  terminal's passphrase prompt still reach the call; a mark in the
  environment alone isn't enough, since macOS hides that of its own
  programs.
- `what_a_child_starts_while_it_is_stopped_is_stopped_too` runs on macOS.

**Out (do not do):**
- The hold on Linux and the kill on Windows, which work.
- `unsafe` code, or ignoring `SIGHUP` in the whole program.

## Implementation steps

1. Let the test run on macOS and see it fail in CI.
2. Close it there.

## Acceptance criteria

- [ ] The test above passes on macOS in CI, and fails there without the
      fix.
- [ ] Ctrl-C at a terminal still stops the call and what it started.
- [ ] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- The test above, on macOS.

**Estimated size:** about 40 lines.

## Completion notes

*(Filled in by the session that completes the ticket: what was done,
the choices a reader wouldn't expect (an interface or a format that
differs from what Scope names, a split), notes for Nick, and always a `Follow-ups:` line naming the
tickets it leaves, each already written and each item starting with its
id, or saying `Follow-ups: none`. A `bug` adds a `Guard:`
line: what now fails if the problem comes back, or `Guard: none, <why>`.
A criterion that wasn't done stays unticked, `- [ ] ~~…~~ (not done:
moved to NNNN)` or `(not done: dropped, <why>)`.)*
