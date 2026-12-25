---
id: "0228"
title: "The pane's snapshot says which of two runs hasn't read the messages and the newest one's first words, and a worker's mark on the map counts only its own"
type: feature
milestone: "Engine: studio"
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: todo
blocked_by: ["0227"]
nick_input: none
completed:
---

# 0228 — Whose messages are unread, and what the newest says

## Context

0227 put a worker's unread messages at its own desk as one mark. The
snapshot's `threads` (0167) gives each pair one `unread`, the messages of
both that the other hasn't read. So Studio can't tell whose they are: both
workers of a pair get a mark with the pair's whole count, one of them
perhaps with nothing to read, and the hover says "3 unread messages with",
not who wrote. Nor does it say what the message is about.

`talks` in `crates/shuyi-crew/src/work.rs` counts each run's own unread
events (`unread_of`) before it adds the two sides up, so the side is known
there and dropped.

## Nick input

`None.`

## Scope

**Touches:** `crates/shuyi-crew/src/work.rs`, `crates/shuyi-crew-plan/src/pane.rs`, `crates/shuyi-crew/schemas/status-pane.v1.json`, `crates/shuyi-crew/tests/work.rs`, `docs/status.md`, `studio/types/index.d.ts`, `studio/hooks/map.ts`, `studio/tests/map.test.ts`, `studio/tests/fixtures.ts`, `changelog/0228.md`

**In:**
- Each thread says how many messages each of its two runs has unread, and
  the newest unread one's first words, cut short, with who wrote it. New
  fields: a Studio that doesn't know them keeps working.
- The map marks only a worker that has something to read, with its own
  count; the hover says who wrote and the first words. Without the fields
  (an older CLI) it stays as 0227 made it.
- The words pass the pane's guard: no id, branch, path or hold code is
  drawn. A message that would leak one is left out, and who wrote it kept.

**Out (do not do):**
- Reading or answering a message from the pane (3721's finding, 0046).

## Implementation steps

1. The two sides and the words in `talks` and the snapshot's schema.
2. The mark and its hover from them.

## Acceptance criteria

- [ ] Of two runs, one with two unread messages from the other: only that
      one has a mark, with 2, and its hover names the other and the newest
      message's first words.
- [ ] A snapshot without the new fields draws as before.
- [ ] No text the map draws names an id, a branch or a path.
- [ ] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- Integration, in `crates/shuyi-crew/tests/work.rs`: the two runs above.
- `studio/tests/map.test.ts`: the mark, its count and its words, with and
  without the fields.

## Completion notes

*(Filled in by the session that completes the ticket.)*
