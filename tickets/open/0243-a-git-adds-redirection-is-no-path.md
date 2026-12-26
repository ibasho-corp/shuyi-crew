---
id: "0243"
title: "A `git add -A 2>/dev/null` claims no path `2>/dev/null`: the hook reads a redirection as the shell does, not as a file the command names"
type: bug
milestone: "0.4.1"
model: opus-5.6 / gpt-6.1-sol
effort: low
status: todo
blocked_by: []
nick_input: none
completed:
---

# 0243 — A `git add`'s redirection is no path

## Context

Seen on 2026-12-26 while 3752 was worked. Its session ran `git add -A
2>/dev/null` in one shell call, 0130's ran a like one, and the journal
got a claim of `path:2>/dev/null` for each and a synthesized overlap of
the two runs on it (E4564). Nothing was refused, but both runs were told
of a clash that isn't there. The cause looks to be `added` in
`crates/shuyi-crew/src/hook.rs`, which takes every word of the command
that is no flag as a pathspec; not confirmed by a test yet.

## Nick input

None.

## Scope

**Touches:** `crates/shuyi-crew/src/hook.rs`, `crates/shuyi-crew/tests/hook.rs`

**In:**
- A redirection (`>f`, `2>f`, `2>&1`, `&>f`, `>> f`, `< f`, and its
  target when that is the next word) is no argument of the git call the
  hook reads, in every form of git call it reads, not `add` alone.
- A quoted word (`"2>x"`) stays a path.

**Out (do not do):**
- Reading more of the shell than that.

**Estimated size:** about 80 lines.

## Implementation steps

1. A failing test with the command above.
2. Drop redirections where the command is split into words.

## Acceptance criteria

- [ ] `git add -A 2>/dev/null`, `git add a.rs 2>&1` and `git add a.rs > log`
      name no path but `a.rs`; a quoted `"2>x"` is still one.
- [ ] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- Unit: each form of redirection, in both shells the hook reads.

## Completion notes

*(Filled in by the session that completes the ticket.)*
