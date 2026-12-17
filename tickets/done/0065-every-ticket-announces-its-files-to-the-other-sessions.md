---
id: "0065"
title: "Every ticket's session tells the other sessions which files it starts on, as the engine's work-ticket does: a `Tell the other sessions` step and `cargo xtask tickets peers` (the interim copy 0066 replaces)"
type: feature
milestone: First release
model: opus-5.5 / gpt-6.1-sol
effort: high
status: done
blocked_by: []
nick_input: none
completed: 2026-12-17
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
- **The `Touches:` line** is already in the template and `write-ticket`
  (0022): it is what a session announces. A ticket with none announces
  its title and says so.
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
2. Port `peers` into `xtask` with its tests.
3. The two `work-ticket` sections and the PR-body line.

## Acceptance criteria

- [x] `cargo xtask tickets peers --json` on a session-list fixture prints the `tell` list and the reasons for the left-out ones.
- [x] `work-ticket` has both steps, for every ticket, and marks them interim.
- [x] A session working a ticket in this repository messages the other live sessions before its first edit (shown on the PR that closes this ticket).
- [x] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- Unit: `peers` eligibility, one case per left-out reason.
- Integration: a fixture session list and ticket folder.

## Completion notes

`cargo xtask tickets peers [--me <session>] [--json] [--all-repositories]`
(`xtask/src/tickets/peers.rs`) is Shuyi Engine's rule ported whole: the
pure `eligible`, the reading of the worktrees, `origin/main`'s tickets
and the PRs through a `Runner`, and its 35 tests with the engine's
32-session fixture (`xtask/src/tickets/peers/`). `xtask/tests/peers.rs`
runs it on this repository's shape (`xtask/tests/fixtures/peers/`: a
session list, one session a reason, and a ticket folder) and checks that
`work-ticket` keeps both steps. `work-ticket` tells the other sessions
in step 2, after the claiming push and before the first edit, keeps them
told in step 3, and puts the `Coordinated:` lines in step 6's PR body;
each says it is the interim copy 0066 replaces.

- The git config key that adds another repository's sessions is
  `shuyi-crew.peers.repository`, not the engine's `shuyi.peers.repository`
  (`AGENTS.md` rule 5). `--all-repositories` came with the rule, though
  Scope names only `--me` and `--json`.
- This session told 0064, 3732 and 0071 by hand before its first edit,
  as the command didn't exist yet; the command, run afterwards on the
  same session list, picked those three and no other.

Coordinated: told 0064 (`local_a573b248…`), 3732 (`local_eeca8297…`,
queued while it was busy) and 0071 (`local_a7a41e8d…`) before the first
edit.
Coordinated: 0064 (me too on `xtask/src/main.rs`: both appended HELP
lines after `tickets overlaps`; this ticket moved its `tickets peers`
lines up, after `tickets resources`, so the two merge in either order;
0064's skill paragraph is above step 1, apart from steps 2, 3 and 6).
Coordinated: 0071 (me too on `xtask/src/main.rs` and `work-ticket`: its
lines are in `ticket_lint()`, the `ticket-lint` help and step 5, apart
from this ticket's; whoever lands second rebases).
Coordinated: 3732 (no overlap: it touches no xtask file and only the
`conduct` skill).

Follow-ups: 0066 replaces this copy. At this ticket's claim, five
`land.rs` tests (`a_holder_that_fails_lets_go…`,
`a_commit_made_while_waiting…`, `a_second_lander_in_one_clone…`,
`a_lander_in_another_clone…`, `a_run_queued_in_another_clone…`) failed in
the full suite on a loaded machine and passed alone, with 0070's
stalled-sweep and watcher tests: the class 0070 holds.
