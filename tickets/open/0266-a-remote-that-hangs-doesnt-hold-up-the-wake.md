---
id: "0266"
title: "The main chat hears what happened at once even while the remote hangs: the watcher's step before it has a bound"
type: bug
change: fix
milestone: "0.4.2"
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: todo
blocked_by: ["0255"]
nick_input: none
completed:
---

# 0266 — A remote that hangs doesn't hold up the wake

## Context

`shuyi-crew watch --until-event` runs the step (ticket 0102) before it says
the events it waited for, so the chat wakes with the next launches ready.
0255 bounds everything the watcher asks up to then: one deadline shared by
every call (`deadline::share`). The step comes after, with each call's own
60 s, one after the other.

Seen on 2026-12-30 in a test of 0255 whose stand-in for the remote hung on
every call: a failed check journaled at once was said after 108 s and, in a
second run, about 150 s.

The step claims and releases on the remote, so its calls can't simply be cut
short: a claim half made is worse than a late line.

**Ready on landing:** it changes only the order or the bound of what `tell`
does, and nothing has to come before it but 0255.

## Nick input

None.

## Scope

**Touches:** `crates/shuyi-crew/src/live.rs`, `crates/shuyi-crew/src/step.rs`, `crates/shuyi-crew/tests/hosted.rs`, `crates/shuyi-crew/tests/on_github/mod.rs`, `docs/live-state.md`, `changelog/0266.md`

**In:**
- With a remote that answers nothing, the events are said within 30 s of the
  first one being journaled, with a line that says the step didn't finish and
  what to run (`shuyi-crew step`).
- No claim, release or landing is left half done by it.

**Out (do not do):**
- What the step does when the remote answers.
- The deadlines a project sets.

## Implementation steps

1. Ask the remote one bounded question before the step; with no answer, say
   the events without it.
2. Or start no further claim once a bound has passed, and finish the one
   begun. Choose by which leaves less to undo.

## Acceptance criteria

- [ ] A remote that hangs on every call delays the events by 30 s at most (a
      test with a stand-in).
- [ ] After it no claim of an item not launched is left, here or on the
      remote (the same test, the remote back).
- [ ] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- The two named, in `tests/hosted.rs`.

**Estimated size:** small.

## Completion notes

*(Filled in by the session that completes the ticket.)*
