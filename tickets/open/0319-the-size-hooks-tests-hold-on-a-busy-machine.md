---
id: "0319"
title: "The size hook's tests hold on a busy machine, and a size it couldn't count is told from one that crosses no number"
type: bug
milestone: "0.4.2"
change: fix
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: todo
blocked_by: []
nick_input: none
completed:
---

# 0319 — The size hook's tests hold on a busy machine, and a size it couldn't count is told from one that crosses no number

## Context

Found in 0304, on 2027-01-02. In a run of `cargo xtask test-touched` with 8
test threads, two tests of 0273 in `crates/shuyi-crew/tests/hook.rs` failed:

- `a_size_is_said_at_the_commit_that_crosses_a_number_and_never_refuses`, at
  its step of 101 lines: `assertion left == right failed: 101:`;
- `a_size_is_of_what_the_commit_takes_alone`, at `git commit -m x free.txt`.

In each the hook said nothing where a line was due. Alone, minutes later on
the same build, both passed, in 22 and 25 seconds.

`hook.rs` takes `size_hook::line(…).ok().flatten()`, so an error and "no
number crossed" look the same. Which call failed isn't known. A git call cut
off by the hook's time is a guess, not a finding.

**Ready on landing:** nothing has to come before it.

## Nick input

None.

## Scope

**Touches:** `crates/shuyi-crew/src/hook.rs`, `crates/shuyi-crew/src/size_hook.rs`, `crates/shuyi-crew/tests/hook.rs`

**In:**
- Find why the hook said nothing, and fix that cause.
- Where the size can't be counted, the reason is kept where a test, and a
  person who looks, can read it. The hook still refuses nothing for it.
- The other tests of the size hook, for the same cause.

**Out (do not do):**
- A longer wait or a retry in the tests in place of the cause.
- Refusing a commit whose size can't be counted.

## Implementation steps

1. Keep the error first, as it names the cause.
2. Slow the call it names in a test, then fix it.

## Acceptance criteria

- [ ] The cause is named in the completion notes, with what shows it.
- [ ] A test makes that cause happen without a busy machine, and fails
      without the fix.
- [ ] A size that can't be counted leaves its reason, and the commit goes on.
- [ ] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- Those named, in `crates/shuyi-crew/tests/hook.rs`.

**Estimated size:** small.

## Completion notes

*(Filled in by the session that completes the ticket.)*
