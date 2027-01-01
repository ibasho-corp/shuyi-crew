---
id: "0217"
title: "A worker's usage and its handle are journaled by the mod when the worker's turn ends, never typed by the conductor, and a step says how many ended sessions have no usage journaled"
type: bug
milestone: "0.4.2"
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: todo
blocked_by: ["0285"]
nick_input: none
completed:
---

# 0217 — A worker's usage is journaled by the mod

## Context

Split off 0134, whose Scope named it as the part that stands best alone.
On 2026-12-20 the conductor forgot to journal an ended worker's usage
(`shuyi-crew journal sessions --usage ...`) and remembered it only when
asked. 0134 takes every other part of a landing's bookkeeping out of the
conductor's hands; this one is still a call typed from numbers the harness
showed.

It was split because its proof needs a real worker's end heard by the
installed mod, which a worker's own session can't produce: the mod that
runs is the plugin's, not the branch's.

It matters beyond the numbers: `step` removes the worktree of a run Shuyi
Crew closed at its merge only once the journal has the session's end
(0215), and the usage is one of its two signs.

It holds no release: usage typed by hand still works (0.4.1, the patch
after 0.4.0).

It waits on 0285 (added 2026-12-31): a worker resumed for a second run, or
again on one run, can't have its later usage recorded today. "Once" below is
once for each stretch of work, as 0285 settles it.

**Ready on landing:** it needs nothing of 0134's code; it was only cut
from it.

## Nick input

None.

## Scope

**Touches:** `crates/shuyi-crew/harnesses.ron`, `crates/shuyi-crew/src/harness.rs`, `crates/shuyi-crew/src/step.rs`, `crates/shuyi-crew/schemas/step.v1.json`, `crates/shuyi-crew/tests/course.rs`, `studio/hooks/register.tsx`, `studio/tests/usage.test.tsx`, `studio/skills/conduct/SKILL.md`, `studio/skills/conduct/references/journal-events.md`, `xtask/tests/skills.rs`, `docs/live-state.md`, `changelog/0217.md`

**In:**
- **The mod journals it.** On Claude Code, Shuyi Studio's mod hears
  `turn.complete`, whose input carries `agentId` (absent on the main
  loop), `usage` (the turn's token counts) and `durationMs` (Claude Code
  2.1.353's types, read 2026-12-21; not yet seen in a real run). It runs
  `journal sessions --usage` for the start whose handle that `agentId` is.
  One end is one turn, and a worker that waits and goes on has several,
  while a session's usage is journaled once: the mod sums its turns and
  writes the sum once, when its run has a `finish`. The event has no count
  of tool calls: that number is left out unless the mod counts them.
- **The handle too**, where the mod's `agent.spawn` event names the launch
  (its prompt has the brief file `step` wrote), so `journal sessions
  --handle` isn't typed either.
- The mod fails open (`AGENTS.md` rule 6) and prints nothing into the
  session.
- **`harnesses.ron` gains the row `ReportsWorkerUsageToHook`**, `Known`
  with its date and source once a real worker's end was seen to carry the
  numbers.
- **Where nothing carries them** (the row is `No` or `ToVerify`, or the mod
  isn't running), `journal sessions --usage` by hand stays the way, and the
  step's answer counts the ended sessions with no usage journaled ("usage
  missing: 2") at every step until it is given.
- The conduct skill and `journal-events.md`: on a harness whose row is
  `Known`, the conductor never types a `--usage`.

**Out (do not do):**
- The rest of a landing's bookkeeping: 0134.

## Implementation steps

A suggested plan; say where order matters and why.

1. See a real worker's `turn.complete` first: what the row says and what
   the mod can sum both rest on it.
2. The row, then the mod's hook, then the step's count.
3. The skill's text last, naming the row as it shipped.

## Acceptance criteria

- [ ] The mod, given `turn.complete` for a sub-agent whose handle is on a
      start: the journal gains that session's usage on that start, once and
      summed over its turns, also when the `finish` came first; a main-loop
      turn and an unknown `agentId` journal nothing; the conductor's
      session gets no output; without a `shuyi-crew.ron` it does nothing (a
      test each). The completion notes give one real worker's numbers
      beside the harness's own.
- [ ] `harnesses.ron` has `ReportsWorkerUsageToHook` for each harness; on
      one whose cell isn't `Known`, a step after a session ended without
      usage says "usage missing: 1", and no longer once it is journaled (a
      test).
- [ ] The conduct skill says the conductor types no `--usage` where the
      row is `Known`, pinned by `xtask/tests/skills.rs`.
- [ ] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- `studio/tests/usage.test.tsx`: once, several turns, late or early,
  silent, failing open.
- `crates/shuyi-crew/tests/course.rs`: the missing-usage count.

**Estimated size:** about 300 lines, more than half of them tests.

## Completion notes

*(Filled in by the session that completes the ticket: what was done,
the choices a reader wouldn't expect (an interface or a format that
differs from what Scope names, a split), notes for Nick, and always a `Follow-ups:` line naming the
tickets it leaves, each already written and each item starting with its
id, or saying `Follow-ups: none`. A `bug` adds a `Guard:`
line: what now fails if the problem comes back, or `Guard: none, <why>`.
A criterion that wasn't done stays unticked, `- [ ] ~~…~~ (not done:
moved to NNNN)` or `(not done: dropped, <why>)`.)*
