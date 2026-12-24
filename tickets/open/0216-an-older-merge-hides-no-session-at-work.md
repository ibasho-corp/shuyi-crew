---
id: "0216"
title: "A session at work on a branch whose earlier pull request merged is still told of overlaps, and its branch is still watched"
type: bug
change: fix
milestone: "0.3.2"
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: todo
blocked_by: ["0215"]
nick_input: none
completed:
---

# 0216 — An older merge hides no session at work

## Context

0215 found that a ticket is often worked on the branch that first carried
it, whose pull request merged before the work began, and that Shuyi Crew
took that merge for the work's own. It mended the run's `finish`, `fix
claim` and `wait-landed`. Two more readers of the same kind were found
while it was worked, neither in its Scope:

- `item` in `xtask/src/tickets/sessions.rs`, behind this repository's
  `sessions` command: a session whose branch has no open pull request and
  one that merged is `Done` ("its PR #171 is merged"), though its ticket is
  still in `tickets/open/` on `origin/main`. `announce` then leaves it out,
  so no other session tells it of an overlap until it opens its own pull
  request.
- `ended` in `crates/shuyi-crew/src/others.rs`: another clone's run on such
  a branch is no run while its branch on `origin` is still at the merged
  tip, though it holds a claim ref. Harmless until it pushes, but its claim
  is hidden.

Both were read in the code, not seen to fail.

**Ready on landing:** it reuses the reads 0215 adds, and waits on nothing
else.

## Nick input

`None.`

## Scope

**Touches:** `xtask/src/tickets/sessions.rs`, `xtask/src/tickets/sessions/tests.rs`, `crates/shuyi-crew/src/others.rs`, `docs/announce.md`, `docs/live-state.md`, `changelog/0216.md`

**In:**
- A session is `Done` by a merged pull request only when the merge took its
  ticket out of `tickets/open/`, as `settle` in `wait.rs` reads it
  (`left_open`, 0215); else it is open.
- Another clone's run with a claim ref newer than the merge of its branch's
  pull request (`merged_at`, 0215) is a run.

**Out (do not do):**
- `merged.rs`, `fix claim`, `wait-landed` and the removal of worktrees: 0215.

## Implementation steps

1. A test for each reader that fails on today's `main`.
2. The two rules, reusing 0215's reads.

## Acceptance criteria

- [ ] A session on a branch whose only pull request added its ticket's file
      is `open`, and `announce` lists it to tell; one whose pull request
      finished the ticket is `done`.
- [ ] A claim ref made after its branch's pull request merged, at the merged
      tip, names a run; one from before the merge names none.
- [ ] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- `xtask/src/tickets/sessions/tests.rs`, and `others.rs`'s own tests.

**Estimated size:** small.

## Completion notes

*(Filled in by the session that completes the ticket.)*
