---
id: "0167"
title: "status and the pane show each run's unread messages and open threads"
type: feature
milestone: "0.4.0"
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: done
blocked_by: ["3730"]
nick_input: none
completed: 2026-12-25
---

# 0167 — status and the pane show each run's unread messages and open threads

## Context

3730 (done) journals what runs say to each other (`intent`, `reply`,
`choice`, `agree`, `note`), addresses each event by computation
(`crates/shuyi-crew/src/address.rs`) and keeps each run's read marks
under `<git common dir>/shuyi-crew/inbox/`. Its two "either order"
paragraphs for 3705 and 0045, both done, asked for more than its
`Touches:` line named: `status` gains the reader's unread count and
its open threads, each a ref, and the pane snapshot's `threads` (each
pair of runs and its unread count, `shuyi_crew_plan::pane::Thread`,
always empty today) is filled from the read marks. Both live in
`status.rs` and its pane snapshot, which other runs were changing
while 3730 worked, so 3730 left them here.

**Ready on landing:** it needs only 3730's addressing and read marks,
which land with 3730.

## Nick input

None.

## Scope

**Touches:** `crates/shuyi-crew/src/status.rs`, `crates/shuyi-crew/src/work.rs`, `crates/shuyi-crew/src/address.rs`, `docs/status.md`, `docs/messages.md`, `crates/shuyi-crew/tests/work.rs`, `crates/shuyi-crew-plan/src/status.rs`, `crates/shuyi-crew-plan/src/pane.rs`, `crates/shuyi-crew-plan/src/lib.rs`, `crates/shuyi-crew/schemas/status.v1.json`, `crates/shuyi-crew/schemas/status-pane.v1.json`, `crates/shuyi-crew/src/kept.rs`, `crates/shuyi-crew/src/plan.rs`, `crates/shuyi-crew/tests/status.rs`, `changelog/0167.md`

**In:**
- `status` (text and `--json`) for the worktree's run: its unread
  count, its oldest unread ref, and each open thread it takes part in
  (the thread's ref and the other run), as `inbox` computes them.
- The pane snapshot's `threads`: each pair of live runs with a thread
  between them and the unread count of that thread for either side,
  from the read marks; the order by the pair's items.
- The read marks read through one function `inbox` and `status` share.

**Out (do not do):**
- Buttons or replies from the pane: the pane never replies for the user
  (3721's finding, 0046).
- Delivery through hooks: 3731.

## Implementation steps

1. Move the unread computation of `work.rs` into a function `status`
   can call without the work command's I/O around it.
2. `status`'s line and JSON field.
3. The pane snapshot's `threads`.

## Acceptance criteria

- [x] Two runs, one with two unread events from the other: `status` in
      its worktree names the count, the oldest ref and the thread; after
      `inbox`, none.
- [x] The pane snapshot's `threads` holds the pair and its unread count,
      and is empty when nothing is unread.
- [x] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- Integration: the two runs above, in `crates/shuyi-crew/tests/work.rs`.

## Completion notes

`status` has an `inbox` part for its worktree's run (the conductor's too):
the unread count, the oldest ref and each thread with the other run. The
pane's `threads` holds each pair of live runs with unread messages between
them, counted both ways. `inbox`, `status` and the pane count through one
function, `unread_of` in `work.rs`.

Choices a reader wouldn't expect:

- A thread is listed while a message in it is unread, never after: the
  acceptance's "after `inbox`, none".
- `inbox` is left out of the answer when nothing is unread, as `prs` is.
  Its threads are cut for the budget after the unworded items, its count
  never.
- The pane runs no project command, and addressing needs each run's
  footprint. So every command that reads one (`plan::footprint`) keeps it
  under the store's `inbox/footprints/`, and the pane reads that copy.
- `status` now reads its worktree's branch, one more git process. Its limit
  of 3 (0196) stands: `kept.rs` asks for the root only when it has a kept
  worktree to show.
- What the watcher and the claims write to a run (a conflict, a refusal, a
  first claim) counts as unread too, as in `inbox`.

Coordinated: told 0097, 0151 and 0220 before the first edit; 3752 (its
start in the journal has no session handle) unreachable.
Coordinated: 0220 (`status.v1.json`, `status-pane.v1.json`: different
lines, no shared piece, no order).
Coordinated: 0151 (`address.rs`, `work.rs`: one match arm each of its own,
no shared piece, no order).
Coordinated: 0097 (`docs/status.md`: the lines on a run's `session` are
its own, no shared piece, no order).

Follow-ups: none
