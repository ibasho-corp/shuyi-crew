---
id: "0308"
title: "A wake that says a pull request is ready never says too that its checks have finished, whichever part read the verdict"
type: bug
change: fix
milestone: "0.4.2"
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: todo
blocked_by: []
nick_input: none
completed:
---

# 0308 — Finished checks are said once when the step has the verdict

## Context

Found while 0291 was worked, and the same on `main` before it. On a loaded
computer `all_checks_finished_wakes_once_and_never_while_one_runs`
(`crates/shuyi-crew/tests/hosted.rs`) failed once: its wake said "Every
check has finished on 0001's pull request" beside "0001 #7: ready", which
says it all.

The cause, seen with `VERDICTS` in `live.rs` set to 0, where the test fails
the same way each time:

- After news, the watcher reads the verdicts for 15 s at most
  (`VERDICTS`). Cut short, no `pull-requests` event is written.
- The step that runs next reads them itself, without that bound, and its
  answer has the ready line.
- `is_ready` in `watch.rs` leaves the "Every check" line out only where an
  *event* has the verdict, so here both are said.

Nothing is lost or wrong in it, only said twice, and the test hangs on
15 s being enough.

## Nick input

None.

## Scope

**Touches:** `crates/shuyi-crew/src/live.rs`, `crates/shuyi-crew/src/watch.rs`, `crates/shuyi-crew/tests/hosted.rs`, `changelog/0308.md`

**In:**
- A `checks-finished` event of an item that the step's answer calls ready is
  not said beside it, in prose and in journal lines alike.

**Out (do not do):**
- A change of the watcher's times.

## Implementation steps

1. `say` in `live.rs` already gives `told`, the ids of the events the step
   says itself: add these to it.

## Acceptance criteria

- [ ] With no verdict event and a step whose answer calls the item ready,
      the wake has the ready line alone (a test with no waiting).
- [ ] A step that calls it anything else leaves the "Every check" line (a
      test).
- [ ] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- Those named.

**Guard (planned):** the first test.

**Estimated size:** small.

## Completion notes

*(Filled in by the session that completes the ticket.)*
