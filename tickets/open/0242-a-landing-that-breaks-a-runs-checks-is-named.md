---
id: "0242"
title: "When a run's checks fail right after it merges one landed item, Shuyi Crew proves in two scratch worktrees whether that landing broke them, and journals the rework as its fault"
type: feature
milestone: Later
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: todo
blocked_by: ["3752"]
nick_input: none
completed:
---

# 0242 — A landing that breaks a run's checks is named

## Context

Split off 3752, which journals `landed { item, pr, commit, base, … }`
once an item is on `main` and tells each run it reaches to merge `main`
and run the project's checks at once. A clean merge can still break
those checks (a semantic conflict). The run then fixes something that is
no defect of its own, and the journal doesn't say so. `rework { item,
caused_by }` (`shuyi-crew journal rework`) is the event for it; today a
session writes it by judgement.

It was split because it is a command of its own that runs a project's
whole checks twice, beside the event and the wakes other tickets (0052,
0053, 0055) wait for. Running them twice is heavy on Nick's machine, so
it runs only when a session asks, through `shuyi-crew run`'s share.

**Ready on landing:** 3752's `landed` event with its `base` is all it
needs.

## Nick input

None.

## Scope

**Touches:** `crates/shuyi-crew/src/landed.rs`, `crates/shuyi-crew/src/main.rs`, `crates/shuyi-crew/tests/landed.rs`, `docs/messages.md`, `studio/skills/conduct/references/worker-brief.md`

**In:**
- A command a run calls after its merge of `main` when a check fails
  (the name is the implementer's): it runs that check in two fresh
  scratch worktrees, one at the merge commit and one at its first
  parent, never in the run's own, so neither has the run's uncommitted
  or ignored files.
- It journals `rework { item: <the run's>, caused_by: <the landed item> }`
  only when the check fails at the merge, passes at the first parent, and
  the merge brought in exactly one landed item: the merged `main` is that
  item's `landed` commit and its `base` is an ancestor of the first
  parent.
- Any other case writes nothing and says the cause is undetermined, and
  why: several landed items, another commit of `main`, a check that
  passes in the scratch worktree, one that fails on both, a `landed`
  with no `commit` or `base`.
- Both scratch worktrees are removed, whatever happens.

**Out (do not do):**
- Running it by itself after every merge.
- Telling which of several landed items broke a check.

**Estimated size:** about 350 lines (code 150, tests 180, docs 20).

## Implementation steps

1. The range check on the `landed` event, pure, with unit tests.
2. The two scratch worktrees and the check in each.
3. The command, its line in the `landed` inbox text, and the docs.

## Acceptance criteria

- [ ] Two fixture items that merge cleanly and fail the check together:
      the command journals `rework` caused by the first, also when the
      first landed as several commits through `land`.
- [ ] Nothing is journaled when the check already failed before the
      merge, when the merge brings in two landed items or one and a commit
      with no done item, or when the check fails only through an
      uncommitted edit or an ignored file of the run's worktree.
- [ ] No scratch worktree is left after a pass, a failure or an error.
- [ ] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- Unit: the range check.
- Integration: the fixtures of the first two criteria.

## Completion notes

*(Filled in by the session that completes the ticket.)*
