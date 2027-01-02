---
id: "0312"
title: "A landed run's worktree that holds the worktree of another run or clone, in a folder git ignores, is kept and says why, as its removal would delete that one's work for good"
type: bug
milestone: "0.4.2"
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: todo
blocked_by: ["0274"]
nick_input: none
completed:
---

# 0312 — A landed worktree with another's worktree in it stays

## Context

Found in the review of 0274, by reading the code; nobody has lost work to
it. 0274 keeps a finished run's build folder when a worktree is in it, this
clone's or another's (`Trees::fit` and `no_ones_worktree` in `output.rs`).
Once the run lands, its whole worktree goes another way: `removal::remove`
(0215) asks `git status` for changes, which doesn't name what git ignores,
then deletes all of it. A worktree nested in an ignored folder goes with it,
its uncommitted files too. `git worktree remove` does the same.

It is rare: somebody must have put a worktree inside another one's ignored
folder. The loss is for good.

**Ready on landing:** it needs only 0274's look, which lands with it, and it
is a loss of files for good.

## Nick input

None.

## Scope

**Touches:** `crates/shuyi-crew/src/removal.rs`, `crates/shuyi-crew/src/output.rs`, `docs/live-state.md`, `changelog/0312.md`

**In:**
- `removal::remove` refuses, before its move, a worktree that holds the
  worktree of a repository outside it, whether this clone's or another's;
  `step` names it in `kept`, with why. One whose repository is in the
  worktree too, as a test makes them, goes with it, as 0274 has it.
- The look is the one 0274 wrote, moved where both can call it. It reads
  only listings and `.git` files: 2.2 seconds for 72,000 files.

**Out (do not do):**
- An ordinary clone in an ignored folder: it can't be told from one a build
  tool made.
- A removal that was cut off and is being ended (`begun`).

## Implementation steps

1. The test, which fails today: a landed worktree with another clone's
   worktree in an ignored folder.
2. The look in `remove`, after `clean`.

## Acceptance criteria

- [ ] A landed worktree with another clone's worktree in an ignored folder
      stays whole, and so does that one; `step`'s `kept` says why.
- [ ] The same with a worktree of this clone.
- [ ] One whose ignored folder holds a repository and its worktree, both
      made by a test, is removed as before.
- [ ] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- `removal.rs`: the three cases above, in scratch repositories.

## Completion notes

*(Filled in by the session that completes the ticket.)*
