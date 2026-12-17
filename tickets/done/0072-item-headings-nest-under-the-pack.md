---
id: "0072"
title: "An item's own headings nest under its section in a context pack, so they can't read as the pack's sections"
type: feature
milestone: "0.3.0"
model: sonnet-5 / gpt-6.1-terra
effort: low
status: done
blocked_by: []
nick_input: none
completed: 2026-12-16
---

# 0072 — An item's own headings nest under its section in a pack

## Context

Found by 0041, packing Shuyi Engine's ready tickets through its profile
on 2026-12-16. The engine's `tickets show --json` (`engine#4046`) gives
a ticket's text with its own headings (`## Context`, `## Scope`,
`## Implementation steps`, `## Tests required`), and
`shuyi-crew context` prints that text as given
(`crates/shuyi-crew/src/context.rs`, `item_text`). So the pack of
engine ticket 3284 reads:

```text
## The item and its acceptance (sha256:…; whole: …)
…
## Context
…
## Scope
…
## Standing rules (sha256:…; whole: `shuyi-crew charter`)
```

The item's headings sit at the level of the pack's own sections, so a
reader (or a `grep '^## '`, as the nightly job's checks are written)
sees `Context` and `Scope` as sections of the pack, with no digest and
no ref, instead of parts of the item. Any project whose `context.item`
text has Markdown headings does the same.

## Nick input

None.

## Scope

**In:**
- In the item section, each ATX heading line of the item's `text`
  (`#` to `######` then a space, outside a fenced code block) is pushed
  down two levels, capped at `######`: `## Context` prints as
  `#### Context`. The text is otherwise printed as given.
- The section's digest stays the digest of the item as gathered
  (`docs/context.md`, *`--since`*): the change is in printing only.
- `docs/context.md`, *The project's commands*: one sentence saying so.

**Out (do not do):**
- Any change to what `context.item` prints, or to Shuyi Engine.
- The other sections (outlines, docs): their commands print no pack
  headings today; a ticket of their own if one does.

## Implementation steps

1. In `context.rs`, a function that nests a text's headings, fence-aware
   (a line opening with three or more backticks or tildes toggles a
   fence), used by `item_text` on the text.
2. The docs sentence.

## Acceptance criteria

- [x] An item whose text has `## Context` and a fenced block holding `## not a heading` prints `#### Context` and leaves the fenced line as it is; its section's digest is the same as before.
- [x] `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo nextest run --workspace`, `cargo test --workspace --doc` and `cargo deny check` pass.

## Tests required

- Unit: the nesting on a text with `#` to `######` headings (the last
  capped), a fenced block with a heading-like line, and `#hashtag` (no
  space: not a heading).
- The context pack tests: the item section of a fixture item with
  headings.

## Completion notes

`context.rs` gains `nest_headings`: each ATX heading line of the item's
text (`#` to `######` then a space, outside a fence) prints two levels
down, capped at `######`; a line opening with three or more backticks or
tildes opens a fence, and one of the same character closes it. The item
section is built twice: as gathered (its digest, and so `--since` and
the pack's digest, unchanged) and as printed (headings nested), which
both the pack and `--section item` print. One deviation, small: the
nesting is in `context.rs` around the planner's `item_text`, not inside
it, as `item_text` is the planner's and is also what the digest is of.
Tests: a unit test (levels 1 to 6 and a seventh `#`, `#hashtag`, a bare
`#`, backtick and tilde fences, a mismatched fence character inside a
fence) and a pack test whose item has `## Context`, a fenced
`## not a heading` and `### Steps`, checking no `## ` line of the pack
is the item's and the item's digest is the SHA-256 of the section as
gathered. `docs/context.md`, *The project's commands*, says so.

Follow-ups: none.
