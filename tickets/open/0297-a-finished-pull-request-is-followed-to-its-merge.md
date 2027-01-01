---
id: "0297"
title: "A finished item's pull request is followed to its merge by step: green, it is landed; with a failed check or an open comment, its item is offered again until it is fixed"
type: bug
milestone: "0.4.2"
model: opus-5.6 / gpt-6.1-sol
effort: high
status: todo
blocked_by: []
nick_input: none
completed:
---

# 0297 — A finished item's pull request is followed to its merge by step

## Context

**Second of 0296 to 0304 by harm to Nick:** finished work sits, and he finds
out by asking.

**Why code.** Nick, 2026-12-31, on a step that lived only in a skill and was
forgotten three times that day: "stop adding this shit to memory add it as a
deterministic hook or mod". An audit of every such step that day found this one
(`AGENTS.md` rule 2, ticket 0135).

**What exists**, read at bb05fb26. A worker ends with `finish … --waits merge`
once its checks are green, and then:

- **Green, nobody lands it.** Where the project names `land.merge`, the pull
  request merges only when somebody runs `land` once more. The worker's brief
  asks for that. If it ended first, the plan treats the run as waiting and
  offers it to nobody; the main chat hears `ready` once.
- **Red, nobody fixes it.** `pull_requests` in `step.rs` gives work again only
  to a run whose line has `again`: a conflict, or the base to take in (0212).
  A failed check, an open review thread, an unanswered comment or a review
  not asked for yet wakes the main chat once, which has to pass it on.
- After Nick's yes to a sign-off, the skill has the main chat tell the worker
  to land.

**Beside others:** 0053 marks a draft ready once what it waits for landed, and
0298 holds features while a patch is on its way. What they let go is landed by
this ticket. Neither blocks it. 0296 has the worker's end journaled, which
this reads.

**Ready on landing:** nothing has to come before it.

`effort: high`: it merges with no agent in between.

## Nick input

None.

## Scope

**Touches:** `crates/shuyi-crew/src/step.rs`, `crates/shuyi-crew/src/ready.rs`, `crates/shuyi-crew/src/waiting.rs`, `crates/shuyi-crew/src/detach.rs`, `crates/shuyi-crew/src/land.rs`, `crates/shuyi-crew/src/conduct.rs`, `crates/shuyi-crew/tests/followed.rs`, `studio/skills/conduct/SKILL.md`, `studio/skills/conduct/references/course.md`, `studio/skills/conduct/references/journal-events.md`, `studio/skills/conduct/references/worker-brief.md`, `xtask/tests/skills.rs`, `docs/land.md`, `docs/course.md`, `changelog/0297.md`

**In:**
- **`step` lands it.** For a run of the course that waits for its merge, whose
  verdict is `ready`, on a project with `land.merge`, `step` starts the
  detached landing itself (`land --detach`, 0142), in the item's worktree. An
  item Nick signed off is landed the same way.
- **It is `land`, with every hold it has:** a draft, a paused run, a change of
  `shuyi-crew.ron`, a sign-off not given. No second way to merge.
- **No read id** is asked of Crew's own call; the journal says that a step
  started it.
- **Once for each commit:** a landing that was held or failed isn't started
  again until the branch's head, the verdict or the hold changed.
- **`step` offers the fix.** Any run that waits for its merge and whose verdict
  is `needs a fix` has work again and comes under `resume`, its verdict's line
  as the reason, at each step until a worker is on it. Its worker's own
  session is asked first, as for any `resume`.
- **Bounded:** a worker that ended again with the same head and the same
  verdict counts as a failed attempt; past `retry.bound` the item is held with
  code `failed`, which the end report names.
- **A verdict that couldn't be read** starts nothing.
- The lines that have the main chat pass on a failed check, and the worker or
  the main chat run `land` a second time, go from the skill, its references
  and the brief, with their phrases in `skills.rs`.

**Out (do not do):**
- A pull request with no item: its merge is Nick's (0295).
- What a verdict is (`land.pr_ready`).
- GitHub's auto-merge.

## Implementation steps

1. The `resume` half: the reason beside `again` in `PrLine`, and the bound.
2. The landing, by the entry the detached supervisor uses, so that no read id
   is made up.
3. The texts.

## Acceptance criteria

- [ ] **With a worker that ended after its push and a main chat that does
      nothing**, a pull request that turns green merges, by the watcher's own
      step (a test on the stand-in host).
- [ ] A failed check on such a run is offered under `resume` at every step
      until a handle is on it (a test); so is an open review thread.
- [ ] A draft, a paused run, a change of `shuyi-crew.ron` and a sign-off not
      given are never merged by it; a signed-off item is (a test each).
- [ ] Two steps at once start one landing; a held one isn't started again at
      the same head and verdict.
- [ ] Past the bound the item is held and in the end report.
- [ ] No skill or brief asks for what `step` now does (`skills.rs`).
- [ ] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- Those named, in `crates/shuyi-crew/tests/followed.rs`.

**Guard (planned):** the first two.

**Estimated size:** medium to large.

## Completion notes

*(Filled in by the session that completes the ticket: what was done,
the choices a reader wouldn't expect (an interface or a format that
differs from what Scope names, a split), notes for Nick, and always a `Follow-ups:` line naming the
tickets it leaves, each already written and each item starting with its
id, or saying `Follow-ups: none`. A `bug` adds a `Guard:`
line: what now fails if the problem comes back, or `Guard: none, <why>`.
A criterion that wasn't done stays unticked, `- [ ] ~~…~~ (not done:
moved to NNNN)` or `(not done: dropped, <why>)`.)*
