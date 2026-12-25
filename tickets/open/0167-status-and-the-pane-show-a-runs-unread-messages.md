---
id: "0167"
title: "status and the pane show each run's unread messages and open threads"
type: feature
milestone: "0.4.0"
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: in-progress
blocked_by: ["3730"]
nick_input: none
completed:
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

**Touches:** `crates/shuyi-crew/src/status.rs`, `crates/shuyi-crew/src/work.rs`, `crates/shuyi-crew/src/address.rs`, `docs/status.md`, `docs/messages.md`, `crates/shuyi-crew/tests/work.rs`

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

- [ ] Two runs, one with two unread events from the other: `status` in
      its worktree names the count, the oldest ref and the thread; after
      `inbox`, none.
- [ ] The pane snapshot's `threads` holds the pair and its unread count,
      and is empty when nothing is unread.
- [ ] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- Integration: the two runs above, in `crates/shuyi-crew/tests/work.rs`.

## Completion notes
