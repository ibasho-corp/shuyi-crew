---
id: "0010"
title: "shuyi-crew plan says what can run now: it reads the ready items, their footprints and the project's conflict verdicts through the project's commands, runs the planner, and prints the wave with a reason for each item it holds"
type: feature
milestone: First release
model: opus-5.5 / gpt-6.1-sol
effort: high
status: done
blocked_by: ["0002", "0003", "3701", "3703"]
nick_input: none
completed: 2026-12-12
---

# 0010 — `shuyi-crew plan` says what can run now

## Context

The pure planner (3701, `shuyi-crew-plan`) decides which items may run
together, but nothing hands it a graph: the README's *Status* says so.
The program (0002) already runs a project's `items`, `footprint` and
`conflicts` commands, and prints their output without reading the JSON
(`docs/shuyi-crew-ron.md`, *Running the commands*: "Shuyi Crew doesn't
interpret the JSON yet: the planner (3701 onward) does"). The run's cap
is 0003's and 0007's. The runs in flight are 3703's: each open `start`
event of the journal is a run's item and branch, and `claims.ron` holds
the resources each branch has claimed (`docs/live-state.md`). 3703's
completion notes leave loading a graph and handing it to `plan` to the
loop; this ticket is that loader.

This ticket joins them: `shuyi-crew plan` is the step the conductor's
loop calls between `status` and starting workers (3708's *Context*:
`status` → `plan` → one fresh worker per item → `land`), and the first
thing a user can run that says something about their own tickets.

Nick, 2026-12-12: the first release (0005) is the MVP, one chat runs
several tickets at once and lands what passes, and it waits for this
ticket, 3703, 3704, 3708 and what they wait on.

Shuyi Crew knows no project (`AGENTS.md`, rule 4), so the JSON it reads
is **its own contract**, versioned and written in its docs, not the
engine's. Its v1 takes the shape Shuyi Engine's ticket commands already
answer in (`engine#3770`, `tools/ticket-commands/footprint.v1.schema.json`
and `conflicts.v1.schema.json` on the engine's `main`), so the engine's
profile works unchanged; any project's command that prints the same
shape works the same.

## Nick input

None.

## Scope

**In:**
- **The footprint and conflicts JSON, v1, in
  `docs/shuyi-crew-ron.md`**: a footprint is `{ paths: [{ path,
  planned, reasons }], resources: [{ id, kind, reasons }] }` with
  `kind` `"Exclusive"`, `"Append"` or `{ "Ordinary": <permille> }`; a
  conflicts answer is rows of `{ a, b, together, score_permille,
  reasons, trusted }`. Unknown fields are ignored (a project may say
  more); a missing or mistyped field is an error naming the command, the
  item and the field's path (`serde_path_to_error`, as 0002's config
  errors). A JSON Schema of each under `docs/schemas/`, generated from
  the Rust types by a test that fails when they drift.
- **`shuyi-crew plan [--agents <n>] [--json]`**: runs `items`, then
  `footprint` for each item, then `conflicts` once for all of them; maps
  them to a `Graph` (each item's paths as `path:` resources, its
  resources with their mode from `kind`), the conflict rows to
  `Params::verdicts` (`together: false` and `trusted` a held pair), and
  the cap to 0003's `cap` with `--agents`; fills `Running` from 3703's
  live state (one per open `start`: its item, and the resources its
  branch holds in `claims.ron`), read through 3703's store and its lock,
  never by parsing the files apart from it; calls `plan` with the
  planner's default weights and thresholds; prints the items to run, then the speculative
  ones, then each held item with its `Why` line. `--json` prints the
  `Plan` as JSON, the form the conductor (3708) reads, with a
  `"schema": "shuyi-crew/plan/v1"` field and a schema under
  `docs/schemas/`.
- No ready item: prints `nothing is ready` and exits 0. A command that
  fails or answers badly: exit 1, naming it, as 0002's subcommands do.
  No `shuyi-crew.ron`: exit 0, doing nothing (`AGENTS.md`, rule 6's
  spirit, as every subcommand).
- The `check` of 3701 runs on the graph first; a problem (an unknown
  id, a dangling resource) is printed as a warning and the plan still
  runs on what is sound, unless the graph has none.
- The engine profile's nightly job (0002's) runs `shuyi-crew plan` on
  the engine's `main` after `items`, so a change to the engine's JSON
  shows here first, red in Shuyi Crew's CI only.
- `README.md`'s *Status* and `docs/shuyi-crew-ron.md`'s subcommand
  table gain `plan`.

**Out (do not do):**
- Learned weights (`Weights` from past runs): a later ticket; v1 uses
  the planner's defaults.
- Starting sessions: 3708.
- Reading `doubts` or `new_id`: 3720 and 3704.

**Estimated size:** about 900 lines (code 400, tests 350, docs and
schemas 150).

**Split:** past 1,000 lines, split off the `--json` output and its
schema into a new ticket.

## Implementation steps

1. The v1 types for footprint and conflicts in `crates/shuyi-crew`, their
   reading with field paths in the errors, and their schemas with the
   drift test.
2. The mapping to `Graph` and `Params`, as a pure function with unit
   tests.
3. `shuyi-crew plan`, its text and `--json` output, and the plan's
   schema.
4. The nightly job's step, the docs, the README.

## Acceptance criteria

- [x] On a fixture project whose commands are scripts in the test, `plan`
      runs two items that share no resource, holds a third that shares an
      `Exclusive` resource with one of them, and prints a `Why` line
      for the held one.
- [x] An item whose resource a live run (an open `start` with a claim)
      holds exclusively is held, its `Why` naming that run's item; an
      item that run has started isn't run again.
- [x] A conflicts row `together: false, trusted: true` holds the pair
      apart even when their footprints share nothing.
- [x] `--agents 1` runs one item and holds the rest for the cap.
- [x] A footprint missing `resources` fails with exit 1 and a message
      naming the command, the item and `resources`.
- [x] `--json` output validates against `docs/schemas/plan.v1.json`
      (test), and the schemas test fails when a type changes without its
      schema.
- [x] The nightly engine job runs `plan` (its run linked in the
      completion notes).
- [x] `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo nextest run --workspace`, `cargo test --workspace --doc`, `cargo deny check` and `cargo xtask ticket-lint` pass.

## Tests required

- Unit: the mapping (paths to `path:` resources, each `kind` to its
  mode, a conflict row to a verdict), and each error.
- Integration: `plan` on a fixture project with script commands (no
  network, no engine): the run, the cap, a held pair, a live run's
  claim (written with `shuyi-crew journal start` and `claim`, as
  `tests/live.rs` does), no item, a bad footprint.
- The schemas' drift test.

## Completion notes

`shuyi-crew plan [--agents <n>] [--json]` runs `items`, `footprint` for
each item and `conflicts` once (only with two items or more: the
engine's needs two), reads the live runs through 3703's store under its
lock, and calls the planner with its defaults and `cap`'s cap.

- `answers.rs`: the v1 types (`Footprint`, `Conflicts`), read with
  `serde_path_to_error`, so an error names the command, the item and the
  field's path (``at `pairs[0]`: missing field `together` ``). A rate
  over 1000 permille is refused at its field. Unknown fields are ignored.
- `wave.rs`, pure, unit-tested: paths to `path:` resources, each `kind`
  to its `Mode` (two kinds of one resource take the stricter), a live
  run's exclusive claim makes its resource `Exclusive`, rows to
  `Given` verdicts, the `check` filter, the text, and `PlanV1`, the
  `--json` form.
- `plan.rs`: the subcommand. `docs/schemas/{footprint,conflicts,plan}.v1.json`
  are generated by `schemars` from the types; `tests/schemas.rs` fails
  when one differs from its type (`SHUYI_CREW_BLESS=1` writes them).
  `tests/plan.rs` checks `--json` against `plan.v1.json` with the
  `jsonschema` crate (a dev-dependency, without its network features).

Deviations:

- **The conflicts answer is `{ "pairs": [rows] }`**, not bare rows: the
  engine's answer wraps its rows so, and the engine's profile has to
  work unchanged.
- **An untrusted `apart` runs together at its score** (so speculative
  from 300‰, landing after the other), rather than leaving the pair to
  the planner's own score: the planner's `pair` is 3568's score on the
  same footprints, so it would hold the pair anyway and `trusted` would
  mean nothing. A `together: true` row runs together; rows naming
  anything but two planned items (the engine's `#812` PR rows) are left
  out. All in `docs/shuyi-crew-ron.md`.
- **`--json` is the planner's `Plan` through its own types** (`PlanV1`),
  not the planner's types serialized: the planner crate is `no_std` with
  `serde` as its only dependency, so `schemars` can't derive on it. A
  unit test checks every planner `Code` and `EdgeKind` has its word.
- **Not split, at about 1,450 hand-written lines** (code 600, tests 730,
  docs 140) plus 380 lines of generated schemas. The split the ticket
  names (the `--json` output) would take off about 250 and still leave it
  past 1,000; the tests are what outgrew the estimate, and 3708 reads the
  JSON.
- `tests/cli.rs` used `plan` as its unknown argument; it uses
  `frobnicate` now.
- `plan` reads the live state and writes nothing to it: a run that is
  gone (its branch or worktree deleted) still counts until a `claim` or
  `watch` lets go of it.
- The engine job runs on a PR that touches `answers.rs` or `plan.rs`
  too.

- After review (CodeRabbit): a footprint resource whose id starts
  `path:` is refused at its field, since the planner would read it as a
  path and lose its kind; two branches that started one item are one
  running item with both branches' claims, the second taking a slot off
  the cap (the planner keeps one running entry an item); a branch that
  holds claims with no open start is a run of its own, `branch:<branch>`,
  that gives its slot back to the cap, so nothing a claim would refuse
  beside it is planned. The footprint schema refuses a `path:` resource
  id too (a test checks the schema and the reader agree), and so does
  `claim` when the project's `resources` command lists one
  (`claim.rs`, 3703's: the same rule where claims enter the store); an
  exclusive `path:` claim an older version stored stops `plan`, naming
  its branch and how to free it, and refuses every claim of another
  branch until it is let go (the project may name that resource
  otherwise by then, so no id would tie the two). The
  integration tests plan two sessions at most, and say so when a
  machine fits fewer.

The engine job ran `plan` on Shuyi Engine's `main` on this PR and passed:
https://github.com/ibasho-corp/shuyi-crew/actions/runs/49068144169 (two
tickets to run at the runner's cap of 2, the rest held for the cap).

Follow-ups: none.
