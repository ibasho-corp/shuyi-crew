---
id: "0045"
title: "`status --pane --json` gives Shuyi Studio's pane everything it draws in one store-only answer, counting the course's work in the groups the conductor named and carrying the conductor's lines for them"
type: feature
milestone: "0.3.0"
model: opus-5.5 / gpt-6.1-sol
effort: high
status: done
blocked_by: []
nick_input: none
completed: 2026-12-17
---

# 0045 — The pane's snapshot and its groups

## Context

Research: `docs/research/3721-harness-plugins.md` (§6 items 2 and 12,
§10 items 2 and 4). The pane Nick signed off on 2026-12-15
(`docs/research/3721-pane-sketches/pane-v4.html`, drawn in
`docs/studio-plugins.md`) refreshes every few seconds and on each turn.
`status --since` can't feed it: it re-runs every project command, about
205 ms with `echo` commands, and in the engine each is a `cargo xtask`.

The pane also counts the next work in groups ("2 shadow pieces · after
your answer"). Which work goes in which group is judgment, and judgment
is the conductor model's (Nick, 2026-12-15, §10 item 1): when it starts
a course it names a few groups ("lighting", "shadows", "materials",
"tests"), puts each of the course's items in one, may revise them, and
writes a short plain line for a group or a waiting item ("after your
answer", "after lighting"). Shuyi Crew records those choices, so the
pane and a compacted chat read them back, and counts per group. It
infers no group, parses no ticket file (`AGENTS.md`, rule 4) and asks
the project for none; the conductor never keeps in its chat what the
store can hold.

**Either order with 3732:** if 3732 is done, `goal` is its course's
title in the user's words, the landed window is its course, and the
groups its `course` event recorded are the first set `groups` revises;
if not, `goal` is `null`, and 3732 fills both and has `course` take
`--group` in this ticket's form. **Either order
with 3730:** if 3730 is done, `threads` reads its unread marks; if not,
`threads` is `[]`, and 3730 fills it. **Either order with 3751:** if
3751 is done, `questions` counts its posted waiting items and those runs
are `needs-you`; if not, it counts 0, and 3751 adds them. **Either
order with 0039:** if 0039 is done, `questions` also counts the blocking
questions `status` shows; if not, 0039 adds them here too. **Either
order with 0050:** if 0050 is done, `cap` carries its `usage` and `why`;
if not, `cap` has the machine's bound only, and 0050 adds them.
**Either order with 3710:** if 3710 is done, `level` reads its
`direction:`'s `control`; if not, `level` is `null`, and 3710 fills it.

**Amended on 2026-12-15** after Nick's merge-order note ("if the CI is
green, I merge what I want", Nick, 2026-12-15): the pane also shows the
pull requests waiting for the user's review, which 0054's review level
decides. **Either order with 0054:** if 0054 is done, `reviews` counts
the items its last `review` event holds for a sign-off and the course's
landed items in its end review, and each run's `review` reads that
event; if not, `reviews` is `{waiting: 0, batch: 0}` and each run's
`review` is `null`, and 0054 fills them.

## Nick input

None. Nick signed off the pane's look; what feeds it is technical.

## Scope

**Touches:** `crates/shuyi-crew-plan/src/pane.rs`, `crates/shuyi-crew-plan/src/plain.rs`, `crates/shuyi-crew-plan/src/lib.rs`, `crates/shuyi-crew/src/status.rs`, `crates/shuyi-crew/src/plan.rs`, `crates/shuyi-crew/src/groups.rs`, `crates/shuyi-crew/src/main.rs`, `crates/shuyi-crew/src/charter.rs`, `crates/shuyi-crew/src/store.rs`, `crates/shuyi-crew/schemas/journal-event.v1.json`, `crates/shuyi-crew/schemas/status-pane.v1.json`, `.claude/skills/conduct/SKILL.md`, `docs/status.md`, `docs/live-state.md`, `crates/shuyi-crew/tests/status.rs`

**In:**
- `shuyi-crew status --pane --json`, schema `status-pane` v1
  (`crates/shuyi-crew/schemas/status-pane.v1.json`). It reads the store
  (journal, local claim refs, problems, read marks, the last plan
  written, below), `shuyi-crew.ron` and the machine for the cap. It runs
  no project command and fetches nothing. `--pane` without `--json` is
  bad usage (exit 2). In a repository without `shuyi-crew.ron` it prints
  nothing on stdout and exits 0, as every subcommand does (its one line
  goes to stderr).
- The answer: `cap` and what bound it; `goal`; `level`; `runs`, each
  with its item, title, group, state (`working`, `needs-you`,
  `waiting`, `snag`, `landed`, `queued`), `reason`, the conductor's
  line for the item, else its group's, else `null`, and `review`
  (`sign-off`, `batch` or `null`, 0054's); `threads`, each a
  pair of runs and its unread count; `questions`, a count; `reviews`,
  `{waiting, batch}`: the pull requests waiting for the user's review
  and the landed changes in the course's end review (0054); `groups`;
  `plan_age` in journal events; `digest`. No clock: ages are event
  counts, as in `status`. `--since <digest>` answers
  `{"unchanged":"<digest>"}` when nothing changed.
- `groups`: one per group the conductor named, in its order, `{name,
  ready, running, waiting, landed, line}`. The counts are the course's
  items in that group: `ready` queued in the last plan, `running` with
  a run open, `waiting` held in the last plan, `landed` landed in this
  window. `line` is the conductor's line for the group, or `null`.
  Items in no group count under `name: null`. The CLI counts and copies;
  it adds no word of its own to the snapshot, and a hold code reaches no
  user string:
  a user reads the conductor's line or nothing.
- **The conductor's groups and lines:** `shuyi-crew groups [--group
  "<name>=<id>,<id>"]... [--line "<name or id>=<words>"]... --ack
  R<n>`, live state (one journal event, `groups`), so it takes a fresh
  charter read like every state-changing call (3705). A call names only
  what it changes: a group given replaces that group's items (an item
  is in one group, so naming it in another moves it), a group given with
  no ids is removed, a line replaces that group's or item's line, and
  `<target>=` clears it. It refuses, naming the string, a name or a line
  that fails `plain::check`. `status` prints the groups and lines in
  force, and each held item that has no line, so a compacted chat reads
  them back and sees what it hasn't worded.
- The `conduct` skill: at a course's start, name its groups and put
  each item in one; when a hold appears or changes, write its line in
  the user's words; revise groups when the work shows they're wrong.
- **The last plan written.** `plan` and `status` write what they
  planned, each item's id, title and plan row, to `<git common
  dir>/shuyi-crew/pane/plan.json` (temporary file and rename), with the
  journal's length then. A plan written when no run is open and nothing
  was queued starts a new landed window, so `landed` rows are this
  stretch of work's, not the repository's.
- **Pure parts in `shuyi-crew-plan`**, with golden tables: a run's state
  from its events (needs-you before snag before waiting before working
  before queued); the merge of `groups` events into the groups and lines
  in force; the per-group counts; the new-window rule; and
  `plain::check`, which refuses a string holding an item id, a branch, a
  path or a hold code. A title that fails it is dropped (`title:
  null`), and the pane names that run by its group.
- `docs/status.md`: a section on the pane's snapshot;
  `docs/live-state.md`: the `groups` event.

**Out (do not do):**
- The pane, the band and their test that the pane draws no id: 0046.
- Which items a goal takes, the course's title, its groups and every
  line: the conductor's. No phrase matcher, lookup table, tag or area
  field, items-contract change or request to the engine for one.
- The whole graph past the ready items, and a goal becoming a course:
  3732. A cap that reads the usage window: 0050.
- Any network call: the answer is local and the plugin sends nothing.

## Implementation steps

1. `shuyi-crew-plan`: the state rule, `plain::check`, the merge of
   `groups` events, the counts and the window rule, each with a golden
   table.
2. `groups`: its event, its refusals, its lines in `status`; the
   `conduct` skill's lines.
3. `plan` and `status` write `pane/plan.json`.
4. `status --pane --json`, `--since`, the schema, the docs.
5. The fixtures and tests below.

## Acceptance criteria

- [x] On a fixture whose every `shuyi-crew.ron` command writes a marker
      file and exits 1, `status --pane --json` exits 0, validates
      against its schema, and the marker file doesn't exist.
- [x] The fixture's runs cover all six states; a run held by a blocker,
      a claim, a problem, a failing check and a waiting question each
      gets the right state, and its `reason` is the conductor's line
      where the fixture wrote one and `null` where it didn't.
- [x] Every user string in the answer (reasons, group names and lines,
      titles) passes `plain::check` on a fixture whose titles, branches
      and holds name ids, paths and every hold code; `groups` refuses a
      name or a line holding an id, a branch, a path or a hold code.
- [x] After `groups` names three groups and moves one item between
      them, the snapshot counts each group's ready, running, waiting and
      landed items, the moved item in its new group, and an item in no
      group under `null`; a later call changing one line leaves the
      other groups and lines as they were; `groups` without a fresh
      `--ack` is refused.
- [x] Without 0054's `review` events, `reviews` is `{waiting: 0,
      batch: 0}` and every run's `review` is `null`, and the schema
      requires both fields.
- [x] Two calls on one store give the same bytes; `--since` with that
      digest answers `unchanged`, and after one more journal event it
      doesn't.
- [x] A plan written from idle starts a new landed window; one written
      while a run is open keeps the old one.
- [x] `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo nextest run --workspace`, `cargo test --workspace --doc`, `cargo deny check` and `cargo xtask ticket-lint` pass.

## Tests required

- Unit (golden tables, `shuyi-crew-plan`): the state rule,
  `plain::check`, the merge of `groups` events, the counts, the window
  rule; the planner still builds without `std` and its `no_floats` test
  passes.
- Integration: `status --pane --json` on the failing-commands fixture
  (the guard that it runs no project command); `groups`, its refusals
  and its lines in `status`; the digest and `--since`; the schema.

## Completion notes

What was done:

- **`shuyi-crew-plan`** gains `plain` (`plain::check` and the list of
  every hold code) and `pane` (the run-state rule, the merge of `groups`
  events, the per-group counts, the landed-window rule and the snapshot
  itself), each with a golden table; it still builds without `std`, and
  `no_floats` passes. Its `status` gives back the groups and lines in
  force and the held items no line words (`unworded`, cut after the
  rule ids).
- **`shuyi-crew groups`** writes one `groups` event under a fresh read
  id; `plan` and `status` write `<git common dir>/shuyi-crew/pane/plan.json`;
  `status --pane --json` (schema `status-pane` v1) reads the journal,
  that file, `shuyi-crew.ron` and the machine, and nothing else.
- Docs: `docs/status.md` (*The pane's snapshot*), `docs/live-state.md`
  (*The conductor's groups and lines*); the `conduct` skill names the
  groups at a course's start, words each hold, and revises groups.
- 3732 and 0050 were done, so `goal` is the course's title, a course is
  the landed window, the course's groups are the first set `groups`
  revises, and `cap` carries 0050's `usage` and `why` (outside the
  digest, as in `status`). 3730, 3751, 0039, 3710 and 0054 weren't:
  `threads` is `[]`, `questions` 0, `level` `null`, `reviews` `{0, 0}`
  and every run's `review` `null`.

Choices a reader wouldn't expect:

- **`status`'s JSON moved the groups.** `course.groups` is gone; the
  groups in force are top-level `groups` (each with its `line`), beside
  `lines` and `unworded`, since groups stand without a course too (the
  conduct skill runs "the ready tickets" with none). 3732's
  `course.groups` was never released. This touched
  `crates/shuyi-crew/schemas/status.v1.json`, outside Scope's list.
- **`course` holds its `--title` and `--group` names to
  `plain::check`** too (`crates/shuyi-crew/src/course.rs`, outside
  Scope's list): the title is the pane's goal.
- **`plain::check` is a rule of tokens, without a dictionary.** A
  one-word hold code (`blocked`, `cap`, `question`, …) is refused only
  where it reads as a code (the whole string, in backticks or brackets,
  before a `:`, after `code:`), so "after your question" passes; a code
  with a `-` and the planner's `<item> waits:` line are refused anywhere.
  A known id or branch counts only when it holds a digit or a mark (a
  one-word branch reads as a word); four digits in a row read as an id,
  so a year does too.
- **The landed window** starts at the first plan written, and anew only
  at a plan written from idle (no run open, the last plan queued nothing)
  that itself queues work. A plan from idle that queues nothing keeps
  it, so a stretch's landings stay counted while it ends instead of
  dropping to none at its last plan.
- **The plan file keeps every title the plan saw**, not only its rows'
  titles: a running item is in no plan row, and the pane names it by its
  title.
- **"A waiting question"** in the fixture is an item held for the user's
  decision (code `human`): the program feeds the plan no blocking
  question yet; 3751's posted items set the snapshot's `question`.

Coordinated: told 0076, 0066, 0071, 0075, 0044 and 0070 of the files
at the start and of `status.v1.json` and `course.rs` later.
Coordinated: 0044 (0044's PR is further along: 0045 rebases on it if
0044 lands first, keeping both sides in `main.rs`; `charter.rs` and
`docs/live-state.md` touch separate lines)
Coordinated: 0066 (no shared piece in `main.rs` or `plan.rs`; whichever
lands second rebases)
Coordinated: 0071, 0075 and 0070 report no overlap; 0076 hadn't
answered.

Follow-ups: 0077 (status v1's held rows refuse the codes 3732 and 0018
added: `status --json` on a course with a `human` hold fails its own
schema).
