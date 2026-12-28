---
id: "0226"
title: "Hands-off, a worker in a chat of its own has its permission prompt denied, not left waiting"
type: feature
milestone: "0.4.0"
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: in-progress
blocked_by: ["0097"]
nick_input: none
completed:
---

# 0226 — Hands-off denies a linked session's prompt

## Context

0142 has `shuyi-crew hook claude-code PermissionRequest` deny a
conductor's worker's permission request while the mode is hands-off,
journal it (`denied`) and tell the worker to go on without the call. It
knows the worker by the hook input's `agent_id`, which only a sub-agent's
hooks carry. 0097 makes a worker in the Claude desktop app a session of
its own: its hooks carry no `agent_id`, so the hook leaves its prompt to
the harness, where it would wait for an answer nobody gives. Until this
lands, 0097's conduct skill launches sub-agents while hands-off.

**Ready on landing:** 0097's pull request writes this ticket and
finishes its only blocker.

## Nick input

None.

## Scope

**Touches:** `crates/shuyi-crew/src/hook.rs`, `crates/shuyi-crew/tests/hook.rs`, `crates/shuyi-crew/tests/unattended.rs`, `studio/skills/conduct/SKILL.md`, `changelog/0226.md`

**In:**
- A `PermissionRequest` with no `agent_id`, from a session whose `cwd` is
  in the worktree of an open start that a conductor's `step` made, is
  denied while the mode is hands-off, as a sub-agent's is, and journaled.
- The conduct skill launches linked sessions while hands-off too.

**Out (do not do):**
- Denying the conductor's own request, or one of a session the user
  started (an `own-session` start): the user answers those.
- Allowing a call, or changing a permission rule.

## Implementation steps

1. Find the start by the `cwd`'s branch where there is no `agent_id`; keep
   the existing path for a sub-agent.
2. Take the hands-off line out of the skill's *Which kind of worker*.

## Acceptance criteria

- [ ] Hands-off, a linked session's request in its item's worktree is
      denied and one `denied` event is journaled.
- [ ] The conductor's request, a user-started session's and any request
      while the user attends are left to the harness.
- [ ] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- `crates/shuyi-crew/tests/hook.rs`: each case above.

## Completion notes

*(Filled in by the session that completes the ticket.)*
