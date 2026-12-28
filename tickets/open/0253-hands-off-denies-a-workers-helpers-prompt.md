---
id: "0253"
title: "Hands-off, a helper that a worker started has its permission prompt denied, not left waiting"
type: bug
milestone: "0.4.1"
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: todo
blocked_by: ["0226"]
nick_input: none
completed:
---

# 0253 — Hands-off denies a worker's helper's prompt

## Context

Hands-off, `shuyi-crew hook claude-code PermissionRequest` denies the
request of a conductor's worker: a sub-agent whose `agent_id` is an open
start's handle (0142), or a chat in an open start's worktree with no
`agent_id` (0226). A sub-agent that the worker itself started (its item
reserves more than one slot, 0042) has an `agent_id` that is nobody's
handle, so its request is left to the harness and waits for an answer
nobody gives, and its worker waits on it. Found by reading the hook while
working 0226; not seen in a course yet.

**Ready on landing:** 0226's pull request writes this ticket and
finishes its only blocker.

## Nick input

`None.`

## Scope

**Touches:** `crates/shuyi-crew/src/hook.rs`, `crates/shuyi-crew/src/rehydrate.rs`, `crates/shuyi-crew/tests/unattended.rs`, `docs/studio-hooks.md`, `changelog/0253.md`

**In:**
- Hands-off, a request whose `agent_id` is a live sub-agent recorded under
  an open start of a conductor's (`hooks/subagents/<start>/`, bound at
  `SubagentStart`) is denied and journaled as that item's.

**Out (do not do):**
- Denying a sub-agent of the conductor's that works no item, or one of a
  session the user started: the user answers those.
- Allowing a call, or changing a permission rule.

## Implementation steps

1. Look the `agent_id` up in the sub-agent records where no open start has
   it as its handle.
2. Leave a run its own session started to the harness, as 0226 does.

## Acceptance criteria

- [ ] Hands-off, a worker's helper's request is denied and one `denied`
      event names the worker's item, for a sub-agent worker and for a
      chat.
- [ ] A helper of the conductor's or of a user-started session, and any
      request while the user attends, is left to the harness.
- [ ] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- `crates/shuyi-crew/tests/unattended.rs`: each case above.

## Completion notes

*(Filled in by the session that completes the ticket.)*
