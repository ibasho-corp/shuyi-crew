---
id: "0018"
title: "`plan` says when its inputs look wrong: an empty items output isn't silently \"none ready\", a conflicts answer with missing pairs warns, dead runs are named, and \"all running\" is said"
type: bug
milestone: First release
model: opus-5.5 / gpt-6.1-sol
effort: medium
status: done
blocked_by: ["0013"]
nick_input: none
completed: 2026-12-15
---

# 0018 — `plan` says when its inputs look wrong

## Context

Found by the harness-audit doc of "Unhobbling agent harnesses"
(claude.dev blog, 2026-12-08), second pass of 2026-12-13: H4, failures
that look like success, and empty output with no note. 3732's loop runs
a course "until nothing is ready", so each of these can end an autopilot
with a clean end report.

- **An empty items output.** 0008 made the project's `items_none` line
  the explicit "none ready" answer, and scoped out guessing at none
  lines. But `run::items` still returns `Ok([])` for an empty output,
  and a test locks that in (`items("", Some(NONE)) == Ok(Vec::new())`).
  `plan` then prints "nothing is ready" and exits 0. A project that set
  `items_none` has said what "none" looks like, so an empty output from
  it (a command that now writes to stderr, a wrapper that drops output)
  is not a "none" answer. Without `items_none`, the empty case gets no
  note at all. This is a new bug, not 0008's fix failing: 0008 fixed the
  none line read as an item.
- **A partial conflicts answer.** `docs/shuyi-crew-ron.md` says a
  conflicts answer has "a row for each pair of the items given", and
  `wave::verdicts` keeps the rows it finds, silently. A pair with no row
  is planned on footprints alone, and `{"pairs": []}` reads as valid.
- **Dead runs counted as running.** `plan` reads open starts and claims
  under the lock with no liveness check; the sweep runs only in `claim`
  and `watch`. Without a watcher, a crashed worker whose worktree was
  removed keeps its item running, its slot and its resources in every
  plan, with no note.
- **"All running" prints nothing.** The planner drops ready items that
  are already running, so when every ready item runs, `wave::text`
  returns an empty string and exits 0, while an empty listing prints
  "nothing is ready".

A third pass of 2026-12-13, against Anthropic's shared skills
(`anthropics/skills`, commit c82f95b:
`claude-api/shared/managed-agents-multiagent.md` on keeping one failed
item of a fan-out from failing the batch, and `skills/pdf/REFERENCE.md`'s
batch with per-item error handling), added one more:

- **One bad item aborts the plan.** `plan` applies `?` to each item's
  `footprint` command and its answer, and `run::items` to each line's
  `check_id`, so one item whose footprint command fails or prints a
  non-v1 answer, or one malformed items line, leaves every other ready
  item unplanned. Under 3732's autopilot one ticket with a broken
  footprint stops every wave. 0017 fixes this class for the watcher
  only.

## Nick input

None.

## Scope

**In:**
- With `items_none` set, an empty items output is an error naming the
  command and the expected none line. Without it, `items` and `plan`
  print a stderr note that an empty output was read as no item.
- After reading the conflicts answer, `plan` warns on stderr naming the
  command, the count and the first few planned pairs with no row.
  `docs/shuyi-crew-ron.md` says a missing row means footprints alone.
  It becomes an error only after the engine's profile is checked to
  answer every pair (a ticket of its own then).
- `plan` checks each live run's branch and worktree read-only (with
  0013's probes) and, for a gone run, warns naming the run and what is
  gone, with "`shuyi-crew watch --once` lets go of it". It doesn't
  sweep: `plan` stays a reader. `docs/shuyi-crew-ron.md`'s "How plan
  reads them" says so.
- In text mode, `plan` prints "nothing to start: N running (ids)" when
  every ready item runs. `plan/v1` JSON is unchanged.
- **One bad item is held, not fatal.** When one item's `footprint`
  command fails or its answer isn't footprint v1, that item is held
  with a new hold code `no-footprint` (pure data in
  `shuyi-crew-plan`), whose why names the command and the error; the
  other items are planned. An item whose footprint is unknown is never
  started. When every ready item's footprint fails, `plan` exits
  non-zero naming the command, so a broken command never reads as a
  quiet "nothing to start". An items line that fails `check_id` becomes
  a stderr note naming the line, and the other lines are still read;
  when no line of a non-empty output is a valid item, `plan` exits
  non-zero naming the command and the first bad line, as before.
  `plan` still fails when the items command itself fails or the
  conflicts answer can't be read. **Either order with 0024:** if 0024
  is done, a `footprint` command that times out is a failing one here,
  held with `no-footprint` and the timeout error as its why; if not,
  0024 holds it so.

**Out (do not do):**
- Guessing at a project's none lines (0008's Out still holds).

## Implementation steps

A suggested plan.

1. `run::items`'s empty case and its test.
2. The conflicts warning.
3. The liveness warning.
4. The "nothing to start" line.
5. The `no-footprint` hold and the per-line items note.

## Acceptance criteria

- [x] An empty items output with `items_none` set is an error naming the
      command and the none line; without it, a stderr note; the old
      assertion is changed.
- [x] Two ids and an empty pairs list give the conflicts warning.
- [x] A fixture run whose worktree is gone is named in a `plan` warning,
      and the journal is unchanged.
- [x] With every ready item running, text `plan` prints the "nothing to
      start" line; JSON is unchanged.
- [x] With three ready items and one whose footprint command fails,
      `plan` holds that one with `no-footprint`, naming the command and
      the error, and plans the other two; with one whose answer isn't
      footprint v1, the same.
- [x] When every ready item's footprint command fails, `plan` exits
      non-zero naming the command.
- [x] An items output with one line that fails `check_id` gives a
      stderr note naming the line, and the other items are planned; an
      output whose every line fails it makes `plan` exit non-zero
      naming the command, never "nothing is ready".
- [x] A failing items command, and an unreadable conflicts answer,
      still fail `plan`.
- [x] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- Unit: `items` on empty output, with and without `items_none`; the
  missing-pair warning; the text line; the `no-footprint` hold code in
  the planner.
- Integration: `plan` with a removed worktree; `plan` on an empty items
  command; `plan` with one failing footprint, with all failing, with a
  bad items line, with every items line bad, with a failing items
  command and with an unreadable conflicts answer.

## Completion notes

`run::items` returns a `Listing` (items and notes). An empty output is
an error naming the `items_none` line when one is set, and no item with
a note otherwise; a line failing `check_id` is left out with a note, and
an output with no valid line is an error naming the first. The notes go
to stderr naming the command, for `items` and `plan` alike.

`plan` reads each footprint on its own: a failing command or a non-v1
answer holds the item with the new `Code::NoFootprint`
(`"no-footprint"`), built by the pure `shuyi_crew_plan::no_footprint`.
The item is never handed to the planner, and the hold is added after
planning, unless a live run works the item. When no ready item has a
footprint, `plan` fails naming the command. `conflicts` is asked only
about the items that have a footprint, and `wave::missing_pairs` names
the pairs it gives no row (a warning, not an error). `plan` probes each
run with `claim::gone` (0013's probes, now `pub`) under the store's lock
and warns on a gone or unreadable run, writing nothing. Text `plan`
prints `nothing to start: N running (ids)` when the plan is empty and
ready items are running.

Deviation: plan/v1's code enum gains `no-footprint`, an addition like
`Semantic` in footprint 1.1. Old answers still read, and the schema is
regenerated. The JSON for "all running" is unchanged, as the ticket
asks. 0024 isn't done yet, so a footprint timeout is 0024's to hold this
way (the ticket's "either order"); the docs don't claim it yet.

Guard: `run::tests::an_empty_output_is_an_error_with_items_none_and_a_note_without`,
`run::tests::a_line_whose_id_needs_quoting_is_left_out_and_all_bad_is_refused`,
`wave::tests::a_pair_with_no_row_is_named_in_a_warning`,
`wave::tests::every_ready_item_running_is_nothing_to_start`,
`plan::tests::an_item_with_no_footprint_is_held_with_its_code_and_the_error`,
and the `plan` integration tests
`one_item_with_no_footprint_is_held_and_the_others_planned`,
`every_footprint_failing_fails_naming_the_command`,
`an_empty_items_output_is_an_error_with_items_none_and_a_note_without`,
`a_bad_items_line_is_a_note_and_all_bad_is_an_error`,
`a_failing_items_command_fails_plan`,
`a_conflicts_answer_missing_a_pair_warns`,
`a_run_whose_worktree_is_gone_is_named_and_the_journal_unchanged`,
`every_ready_item_running_is_nothing_to_start`,
`a_conflicts_answer_that_isnt_v1_fails_naming_its_field`.
Follow-ups: none.
