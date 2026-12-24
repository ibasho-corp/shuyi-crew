---
id: "0207"
title: "The commit hook follows an absolute `git -C` after a `cd` it can't read"
type: bug
milestone: "0.3.1"
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: in-progress
blocked_by: []
nick_input: none
completed:
---

# 0207 — The commit hook follows an absolute `git -C` after a `cd` it can't read

## Context

The commit hook's reader (`git_calls_in` in
`crates/shuyi-crew/src/hook.rs`, ticket 0101) marks a git call `lost`
when a `cd` before it can't be followed (`cd -`, a variable), until an
absolute `cd`. An absolute `-C` on the call itself says where it runs
just as surely, but doesn't clear the mark: in `cd "$W" && cargo fmt; git
-C D:/repo-c commit -am x` the commit is passed over, so a path another
run holds is committed without a claim. `land`'s claim check still
refuses it. Found by 0139's test.

## Nick input

None.

## Scope

**Touches:** `crates/shuyi-crew/src/hook.rs`, `crates/shuyi-crew/tests/hook.rs`, `docs/studio-hooks.md`

**In:**
- A git call whose `-C`s name an absolute folder is not `lost`, whatever
  the `cd`s before it: it runs in that folder, moved by the `-C`s after
  it.
- The same for a `git add` with such a `-C`.
- `docs/studio-hooks.md` says so.

**Out (do not do):**
- A `-C` that names a variable or `~`: where it runs stays unknown.
- Expanding any variable.

## Implementation steps

1. In `git_calls_in`, set `lost` only when none of the call's own `-C`
   folders is absolute.
2. Tests, then the doc.

## Acceptance criteria

- [ ] `cd - && true; git -C <absolute worktree> commit -am x` on a path
      another run holds is denied.
- [ ] The same with a relative `-C` is passed over, as today.
- [ ] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- `hook.rs`'s unit tests: `lost` and `dirs` for an absolute and a
  relative `-C` after an unread `cd`, in both shells.
- `tests/hook.rs`: the denied commit.

## Completion notes

*(Filled in by the session that completes the ticket.)*
