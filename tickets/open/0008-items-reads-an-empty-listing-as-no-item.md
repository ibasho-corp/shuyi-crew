---
id: "0008"
title: "`shuyi-crew items` reads a project's \"none ready\" line as no item, so the engine's nightly job stays green on a day with none"
type: bug
milestone: First release
model: sonnet-5 / gpt-6.1-terra
effort: medium
status: todo
blocked_by: ["0002"]
nick_input: none
completed:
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

- [ ] An `items` output that is the profile's `items_none` line gives no
      item and exit 0.
- [ ] Without `items_none`, the output is read as today.
- [ ] The nightly job, on an engine output of `No ticket is ready.`,
      ends green with a notice.
- [ ] `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` and `cargo deny check` pass.

## Tests required

- Unit: the reader on `items_none` (given, left out, blank); `items` on
  the none line, on the none line among items (read as items), and
  without the field.
- Integration: `shuyi-crew items` on a fake project whose `items` echoes
  its `items_none` line.

## Completion notes

*(Filled in by the session that completes the ticket: what was done,
deviations, notes for Nick, and always a `Follow-ups:` line naming the
tickets it leaves or saying `Follow-ups: none`. A `bug` adds a `Guard:`
line: what now fails if the problem comes back, or `Guard: none, <why>`.
A criterion that wasn't done stays unticked, `- [ ] ~~…~~ (not done:
moved to NNNN)` or `(not done: dropped, <why>)`.)*
