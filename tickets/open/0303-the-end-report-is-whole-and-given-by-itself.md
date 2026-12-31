---
id: "0303"
title: "A course's end report comes by itself and is whole: what was denied, what is kept on the disk and what a worker declined are in it"
type: bug
milestone: "0.4.2"
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: todo
blocked_by: []
nick_input: none
completed:
---

# 0303 — A course's end report comes by itself and is whole

## Context

**Eighth of 0296 to 0304 by harm to Nick.** The end report is how he learns
what a course left, above all after hands-off. What isn't in it, he isn't
told.

**Why code.** Nick, 2026-12-31, on a step that lived only in a skill and was
forgotten three times that day: "stop adding this shit to memory add it as a
deterministic hook or mod". An audit of every such step that day found this one
(`AGENTS.md` rule 2, ticket 0135).

**What exists**, read at bb05fb26. `shuyi-crew course --report` has what
landed, what waits for him, open problems, promises and what nobody watched
(`endreport.rs`). The skill has the main chat add the rest by hand from the
journal:

- each `denied` call: what a worker wasn't allowed while he was away. These
  wake nobody, so nobody else tells him;
- each kept worktree, with its disk use;
- a scope change of his that a worker declined (`scope-declined`), if no
  ticket came of it.

Running the report at all is a line of the skill too.

**Beside 0245**, which says when a course is finished, in one function: use it
if it is there. 0274 frees build folders and reports nothing.

**Ready on landing:** nothing has to come before it.

## Nick input

None.

## Scope

**Touches:** `crates/shuyi-crew/src/endreport.rs`, `crates/shuyi-crew/src/step.rs`, `crates/shuyi-crew/src/stophook.rs`, `crates/shuyi-crew/src/prose.rs`, `crates/shuyi-crew/tests/course.rs`, `crates/shuyi-crew/tests/hook.rs`, `studio/skills/conduct/SKILL.md`, `studio/skills/conduct/references/course.md`, `studio/skills/conduct/references/journal-events.md`, `xtask/tests/skills.rs`, `docs/course.md`, `changelog/0303.md`

**In:**
- **The report has the three**, since the course began, in the user's words:
  the denied calls by item, equal ones counted; each kept worktree with its
  item's title, why it is kept and its size; each declined change with the
  worker's reason.
- **`step` ends on the report** when nothing is ready and nothing runs, and
  wakes the main chat with it: once, and again only if work came back.
- **The `Stop` hook sees that it was given.** While that report hasn't been
  given, and the main chat's last message lacks its first sentence, the turn
  is held once, with the report to give. Then the hook shows the user the
  report's first sentence itself.
- No credential in a denied call's line: the event's own rule (0142) stands.
- The skill's lines on running the report and on what to add go.

**Out (do not do):**
- Whether a declined change becomes a ticket: that is judgement.
- Ending a course by itself.
- Removing a kept worktree.

## Implementation steps

1. The three parts of `endreport.rs`; the size as `kept.rs` or `removal.rs`
   has it, never a new walk of the disk on each step.
2. The step's end, then the hook.

## Acceptance criteria

- [ ] The report names a denied call, a kept worktree with its size, and a
      declined change; with none of them it reads as today (a test each).
- [ ] **With a main chat that never asks for it**, the step after the last
      landing ends on the report, and a turn that ends without giving it is
      held once (a test).
- [ ] A course with a held item and nothing running gives it too; one with a
      worker at work doesn't.
- [ ] No line of it has an item id without its title, a branch or a hold code.
- [ ] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- Those named, in `tests/course.rs` and `tests/hook.rs`.

**Guard (planned):** the first two.

**Estimated size:** medium.

## Completion notes

*(Filled in by the session that completes the ticket: what was done,
the choices a reader wouldn't expect (an interface or a format that
differs from what Scope names, a split), notes for Nick, and always a `Follow-ups:` line naming the
tickets it leaves, each already written and each item starting with its
id, or saying `Follow-ups: none`. A `bug` adds a `Guard:`
line: what now fails if the problem comes back, or `Guard: none, <why>`.
A criterion that wasn't done stays unticked, `- [ ] ~~…~~ (not done:
moved to NNNN)` or `(not done: dropped, <why>)`.)*
