---
id: "0218"
title: "A landing loses nothing when two things fail at once: a claim's ref whose push was never acknowledged is deleted again until it is gone, and a step whose file can't be written still prints its launches past the prose limit"
type: bug
milestone: "0.3.2"
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: todo
blocked_by: []
nick_input: none
completed:
---

# 0218 — A landing loses nothing when two things fail at once

## Context

Found by the review of 0134's pull request (#187). Each needs two failures
at once, so neither held it.

1. **A ref whose push was never acknowledged.** A claim's ref is recorded
   as `pushed: false` when `origin` didn't answer its push, though `origin`
   may have it. 0134's release of a landed run keeps a claim while `origin`
   still has its ref, but only for a ref recorded as pushed: for the other,
   a deletion that fails without timing out is let go of silently, the
   claim is removed here, and the ref stays on `origin`, refusing other
   clones' claims until somebody runs `release --holder`.
2. **Launches past the prose limit with no file.** When the step's answer
   can't be written to its file (`rows_file`), 0134 prints its lines after
   the error. Past the prose limit those lines are counts that point at the
   file, which isn't there: the launches it just started are then printed
   nowhere. The next step lists them as `unlaunched`, so they are late, not
   lost.

**Ready on landing:** it only builds on 0134, whose pull request writes it.

## Nick input

None.

## Scope

**Touches:** `crates/shuyi-crew/src/claim.rs`, `crates/shuyi-crew/src/step.rs`, `crates/shuyi-crew/src/prose.rs`, `crates/shuyi-crew/tests/hosted.rs`, `docs/live-state.md`, `changelog/0218.md`

**In:**
- A landed run's claim is kept, and tried again at the next step, while
  `origin` has its ref at our commit or can't be read, whatever the claim
  says of its push. A ref that isn't there ends it as today.
- A step whose file can't be written prints its launch and resume lines
  whole, past the limit too.

**Out (do not do):**
- The release of a run that is gone, or the user's `--force`: they let go
  as today.

## Implementation steps

A suggested plan; say where order matters and why.

1. `delete_landed` in `claim.rs` reads each ref again after a failed
   deletion, not only the pushed ones.
2. `said` in `step.rs` passes the bound over for the lines nothing else
   says.

## Acceptance criteria

- [ ] A landed run's claim recorded as not pushed, its ref on `origin`,
      whose deletion is refused: kept, and released by the first step after
      `origin` allows it (a test).
- [ ] A step past the prose limit whose file can't be written prints every
      launch's prompt (a test).
- [ ] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- `crates/shuyi-crew/tests/hosted.rs`: both, beside
  `a_ref_origin_refuses_to_delete_is_tried_again`.

**Estimated size:** about 100 lines, most of them tests.

## Completion notes

*(Filled in by the session that completes the ticket: what was done,
the choices a reader wouldn't expect (an interface or a format that
differs from what Scope names, a split), notes for Nick, and always a `Follow-ups:` line naming the
tickets it leaves, each already written and each item starting with its
id, or saying `Follow-ups: none`. A `bug` adds a `Guard:`
line: what now fails if the problem comes back, or `Guard: none, <why>`.
A criterion that wasn't done stays unticked, `- [ ] ~~…~~ (not done:
moved to NNNN)` or `(not done: dropped, <why>)`.)*
