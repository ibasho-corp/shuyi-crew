---
id: "0008"
title: "`shuyi-crew items` reads a project's \"none ready\" line as no item, so the engine's nightly job stays green on a day with none"
type: bug
milestone: First release
model: sonnet-5 / gpt-6.1-terra
effort: medium
status: done
blocked_by: ["0002"]
nick_input: none
completed: 2026-12-12
---

# 0008 — `shuyi-crew items` reads a project's "none ready" line as no item

## Context

Ticket 0002 reads an `items` command's output as one item a line, its
id the line's first word, up to the first blank line. Shuyi Engine's
`cargo xtask tickets ready` prints `No ticket is ready.` when no ticket
is ready, and Shuyi Crew reads that as an item whose id is `No`. On such
a day the nightly `engine-profile.yml` job runs `footprint No`, the
engine refuses it, and the job goes red although nothing changed in the
engine's commands. The job is meant to go red only when they do.

Shuyi Crew knows no project (`AGENTS.md`, rule 4), so it can't
recognise the engine's sentence on its own: the project's
`shuyi-crew.ron` says it. (0007, in PR 6, takes the id before this one.)

## Nick input

None.

## Scope

**In:**
- `shuyi-crew.ron` gains `commands.items_none: Option<String>`: the
  line an `items` command prints when no item is ready. An output whose
  only non-blank line is exactly that (trimmed) is read as no item, and
  `shuyi-crew items` prints nothing and exits 0. Left out, nothing
  changes.
- Shuyi Engine's profile (`docs/profiles/shuyi-engine.ron` and the docs
  page's example) sets it to `Some("No ticket is ready.")`.
- `engine-profile.yml`: no ready item is a notice, not an error; it
  then runs neither `footprint` nor `conflicts`.
- The docs page says so, and drops its note about the item `No`.

**Out (do not do):**
- Matching any other text, or guessing at "none" lines.
- Changing Shuyi Engine's output (its own tickets only).

## Implementation steps

1. The field in `config.rs`, checked not blank when given, with the
   reader's tests.
2. The none line in `run.rs`'s `items`, with unit tests.
3. The profile, the docs page and the workflow.

## Acceptance criteria

- [x] An `items` output that is the profile's `items_none` line gives no
      item and exit 0.
- [x] Without `items_none`, the output is read as today.
- [x] The nightly job, on an engine output of `No ticket is ready.`,
      ends green with a notice.
- [x] `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` and `cargo deny check` pass.

## Tests required

- Unit: the reader on `items_none` (given, left out, blank); `items` on
  the none line, on the none line among items (read as items), and
  without the field.
- Integration: `shuyi-crew items` on a fake project whose `items` echoes
  its `items_none` line.

## Completion notes

- `Commands.items_none: Option<String>` in `config.rs`, refused when
  blank (`commands.items_none: is blank`). `run::items` takes it: an
  output whose only non-blank line is that line, both trimmed, is no
  item; the line among items, after a blank line or in other words is
  read as before. `shuyi-crew items` then prints nothing and exits 0.
- The engine's profile and the docs page's example set it to
  `Some("No ticket is ready.")`; the docs page lists the field, its
  check and its reading, and drops the note about the item `No`.
- `engine-profile.yml`: no item is a `::notice::` and exit 0, before
  `footprint` and `conflicts`. Checked by running the step's script
  locally on a fake engine whose `items` echoes the line and whose
  `footprint` exits 9: it ended 0 with the notice.
- No deviation from the steps. The profile test also asserts the
  profile's `items_none`, so dropping it from the profile fails a test.

Guard: `run::tests::the_none_line_alone_is_no_item` and
`without_items_none_the_none_line_is_an_item_as_before`, the integration
test `items_prints_nothing_when_the_output_is_the_items_none_line`, and
`config::tests::the_engine_profile_is_the_docs_example_and_reads`, which
now fails if the engine's profile loses its `items_none`.

Follow-ups: none
