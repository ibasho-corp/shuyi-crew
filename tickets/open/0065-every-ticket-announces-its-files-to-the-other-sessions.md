---
id: "0065"
title: "Every ticket's session tells the other sessions which files it starts on, as the engine's work-ticket does: a `Tell the other sessions` step, `cargo xtask tickets peers`, and a `Touches:` line in the template and in `write-ticket` (the interim copy 0066 replaces)"
type: feature
milestone: First release
model: opus-5.5 / gpt-6.1-sol
effort: high
status: todo
blocked_by: ["0030"]
nick_input: none
completed:
---

# 0065 — Every ticket announces its files

## Context

Nick, 2026-12-15 (`docs/decisions.md`): every ticket's session
announces its work, and until the real mechanism lands Crew copies the
engine's message-based step; the copy goes when 0066 vends the
mechanism. The gap: a session here (0062's) changed files and told no
one; the one signal it left was its `next-id` reservation.

The engine's step is `work-ticket` §2 *Tell the other sessions* and §3
*Keep the other sessions told* (engine tickets 3729 and 3754), with
`cargo xtask tickets peers` (`crates/xtask/src/tickets/peers.rs`,
`peers::eligible`). It lists the sessions (the desktop app's
`list_sessions`), pipes the JSON to `peers --me <sessionId> --json`,
and messages each `tell` address one `[shuyi-intent] <id> on <branch>
/ starting on: <files> / will add: <files>` line before the first edit;
the PR body records `Coordinated: …`. 3730 already says its messages
keep those shapes, so this copy and the later journal channel read each
other.

## Nick input

None.

## Scope

**In:**
- **`Touches:` line** in `tickets/TEMPLATE.md`'s Scope (the files the
  ticket expects to change, globs allowed) and in `write-ticket`, with
  its reason: it is what a session announces and what the planner
  reads. 0022 builds on it (it drops its own copy of this line).
- **`work-ticket`**: *Tell the other sessions* before the first edit,
  and *Keep them told* (a file the opening message didn't name; a
  `tell me` answer; answering an incoming `[shuyi-intent]` on overlap),
  with Claude Code's `list_sessions` + `SendMessage` and Codex's `codex
  queue` as the engine's text has them, and the `Coordinated:` line in
  the PR body. It says the step is the interim copy and names 0066.
- **`cargo xtask tickets peers [--me <session>] [--json]`** in `xtask`:
  the engine's eligibility rules (another repository's sessions, a
  session on no ticket, a ticket in `tickets/done/` on `origin/main`
  or a merged/closed PR, and the session itself, are left out), ported
  with its tests. It is this repository's `xtask`, so it may read
  `tickets/` (`AGENTS.md` rule 4 binds `shuyi-crew`, not `xtask`).
- It applies to every ticket, not only conductor runs.

**Out (do not do):**
- Any dependency on the engine: the engine's code is read as a model
  and ported, never depended on.
- A `shuyi-crew` command or hook (0066, 3730, 3731).
- Changing the engine repository.

## Implementation steps

A suggested plan.

1. Read the engine's `work-ticket` §2/§3 and `peers.rs` and tests.
2. Template and `write-ticket`.
3. Port `peers` into `xtask` with its tests.
4. The two `work-ticket` sections and the PR-body line.

## Acceptance criteria

- [ ] `TEMPLATE.md` and `write-ticket` have the `Touches:` line.
- [ ] `cargo xtask tickets peers --json` on a session-list fixture prints the `tell` list and the reasons for the left-out ones.
- [ ] `work-ticket` has both steps, for every ticket, and marks them interim.
- [ ] A session working a ticket in this repository messages the other live sessions before its first edit (shown on the PR that closes this ticket).
- [ ] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- Unit: `peers` eligibility, one case per left-out reason.
- Integration: a fixture session list and ticket folder.

## Completion notes
