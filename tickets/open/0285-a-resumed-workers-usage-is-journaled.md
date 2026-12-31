---
id: "0285"
title: "The usage of a worker resumed for a second run, or again on the same run, is journaled, so its finished worktree is removed"
type: bug
milestone: "0.4.1"
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: todo
blocked_by: []
nick_input: none
completed:
---

# 0285 — A resumed worker's usage is journaled

## Context

Found while running the 0.4.0 course. After 0225's second pull request
merged, `step` kept its worktree: "no end of its worker's session is
journaled". `journal sessions --usage` then answered "journaled before" and
wrote nothing, so the worktree stayed.

**Why**, read in `crates/shuyi-crew/src/step.rs` at 17417bac:
1. **One handle on two runs.** The worker `a1323e2fd3cdf9375` worked 0225's
   first run (E6018, usage E6039) and was resumed for its second (E6040, its
   handle E6048). `checked` takes the *first* start that has the handle, so
   the second usage was keyed to E6018 and found there already.
2. **One handle resumed on one run.** `record` skips a usage when its start
   has one of that session with numbers, whatever happened since. 0279's
   worker gave its usage (E5915), was resumed, claimed again (E5957) and
   landed (E6012): `session_ended` rightly wants an end after the claim, and
   no later usage could be written. 0260's second stretch (E5883, then
   E5973) lost its numbers the same way.

A second thing hid behind the first: E6040 was started by hand, so it names
no harness and no effort, and `checked` refuses such a start.

By hand, `shuyi-crew journal usage <item> --start E<n> --effort <e>` with a
file still works; the answer "journaled before" doesn't say so.

0217 has the mod journal the usage instead, summed over a worker's turns and
written once. It rests on the same rule of "once", so it waits for this.
0274 removes a landed worktree six hours after its last sign even with no
end journaled: a net under this, which doesn't bring the numbers back.

## Nick input

None.

## Scope

**Touches:** `crates/shuyi-crew/src/step.rs`, `crates/shuyi-crew/tests/course.rs`, `docs/live-state.md`, `studio/skills/conduct/references/journal-events.md`, `changelog/0285.md`

**In:**
- **A usage goes to the latest start its handle is on**, by the journal's
  order, a handle given in the same call counted as the latest.
- **Once per stretch of work, not once per session:** a usage with numbers
  stands until a sign of the session after it, by `session_ended`'s own rule
  (a handle, a question or its answer, a claim) or a later `finish` of the
  run by its worker. After one, the next usage is a new event. The same call
  repeated with nothing in between still answers "journaled before".
- **No number is counted twice.** Whether the harness reports a resumed
  sub-agent's numbers as a total or for the last stretch is looked up in a
  real run first and written in `docs/live-state.md`. The event carries what
  this stretch used, as `kept.rs` adds up a run's `tool_calls`.
- **A start with no harness or effort of its own** takes them from the
  handle's earlier start; with none, the refusal of today, which names
  `journal usage`.

**Out (do not do):**
- The mod journaling it: 0217.
- Removing a worktree with no end journaled: 0274.
- Changing what `session_ended` takes for an end.

## Implementation steps

A suggested plan.

1. What the harness reports for a resumed sub-agent.
2. `checked`'s choice of the start, then `record`'s rule of "once", which
   should share its reading of signs with `session_ended`.

## Acceptance criteria

- [ ] One handle on two starts of one ticket: the second usage is on the
      second start, and the next `step` removes the worktree.
- [ ] One handle resumed on one run, with a claim after its first usage: the
      second usage is journaled, and the worktree goes after the landing.
- [ ] The same usage given twice in a row is journaled once.
- [ ] A second start with no effort takes the first one's.
- [ ] A run's `tool_calls` over two stretches is what the worker made, not
      more.
- [ ] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- `crates/shuyi-crew/tests/course.rs`: one test per criterion.

## Completion notes

*(Filled in by the session that completes the ticket: what was done,
the choices a reader wouldn't expect (an interface or a format that
differs from what Scope names, a split), notes for Nick, and always a `Follow-ups:` line naming the
tickets it leaves, each already written and each item starting with its
id, or saying `Follow-ups: none`. A `bug` adds a `Guard:`
line: what now fails if the problem comes back, or `Guard: none, <why>`.
A criterion that wasn't done stays unticked, `- [ ] ~~…~~ (not done:
moved to NNNN)` or `(not done: dropped, <why>)`.)*
