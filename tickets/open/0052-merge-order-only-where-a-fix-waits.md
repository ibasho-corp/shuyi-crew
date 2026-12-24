---
id: "0052"
title: "Merge order is kept only where one item fixes another's failure: a wait says fixes or builds-on, only a fixes wait that names a recorded failure (beside blocked_by and a refused claim) holds a landing, and green features land in either order with no message between them"
type: feature
milestone: "Engine: studio"
model: opus-5.6 / gpt-6.1-sol
effort: high
status: todo
blocked_by: ["3752", "3730"]
nick_input: none
completed:
---

# 0052 — Merge order only where a fix waits

## Context

Nick, 2026-12-15: "sometimes our agents message each other about merge
order when sometimes it doesn't matter i.e. resolving errors --> this
matters for merge order, features --> why should this matter? if the CI
is green, I merge what I want."

So an order between two items is kept only when one resolves the
other's error. Today Shuyi Crew writes or plans order in more places
than that:

- 3730's `agree` writes a `Discovered` edge from the non-owner to the
  owner, so the non-owner lands after the owner whether or not anything
  of it fails without the owner's work, and an `overlap` with no `agree`
  pauses the later run (3730's rows for the conduct skill).
- 3752's `waits { run, on, why, reason }` (said through `wait-for` or
  `reply --kind waits`, or implied) carries `fixes` or `builds-on`
  (3752's amendment of 2026-12-15), but only to word its `landed` line:
  a `fixes` wait names no failure Crew can check, and nothing holds a
  landing by it.
- A `Soft` edge (a pair score in `[speculate_from, hold_at)`,
  `crates/shuyi-crew-plan/src/model.rs`) makes the later item
  speculative and, by the planner's docs and the conduct skill's step 2,
  "lands after its edges' items": an order between two items neither of
  which fails.

What stays an order, and why: a `blocked_by` (the ticket's author said
the item can't be done before its blocker; 3720 stacks a run on a
doubted one), a refused claim on an exclusive resource (0016: one
writer at a time, or the resource breaks), the land lock's serial queue
(0031's `land-queued`), and a watcher `conflict` (the two branches don't
merge: an error of the merge itself, so 3708's pause row stays).

`land` reads no plan edge today (`crates/shuyi-crew/src/land.rs`): the
order is the conductor's, from `plan` and the skill. And `shuyi-crew
checks` (`main.rs`, `checks`) prints its results and journals nothing,
so a failure can't be named by a ref.

The amendments of 2026-12-15 make 3730 write no edge for an `agree` and
no pause for an `overlap`, and make 0016's edge carry its resource as
its cause; this ticket adds the rest. 0053 (blocked by this ticket)
opens a builds-on waiter's PR as a draft and marks it ready once its
wait closes; 0054 decides which green PRs land without a human.

**From 3752 (a blocker):** its `waits` event carries `reason`
(`fixes|builds-on`, `builds-on` when left out) and its `landed` line is
worded by it; this ticket adds `failure` for a `fixes` wait, its
refusal without one, each implied wait's reason, and the hold.

**Either order with 0016:** if 0016 is done, its `refused` edge is
given the cause `resource` here (its holder's resource) and kept; if
not, 0016 builds its edge with that cause.

**Either order with 0031:** if 0031 is done, the hold below returns
exit 3 before the lock and writes no `land-queued`, as its other holds
do; if not, it exits 1 with the same message, and 0031 makes it exit 3
among its holds.

**Either order with 0125:** 0125 (Nick's sev0 blocker of 2026-12-19,
which keeps this ticket's rule for a `Soft` edge) also rewords the
planner's docs, `docs/shuyi-crew-ron.md` and the conduct skill's step 2
to say a speculative item lands when it passes. If 0125 is done, this
ticket keeps that wording and adds the rest of its `Soft` bullet; if
not, this ticket writes it and 0125 keeps it.

**Either order with 0056:** if 0056 is done, the `work-ticket` and
`conduct` skills already say merge order is kept only for a fix; this
ticket points that text, where the project has a `shuyi-crew.ron`, at
`shuyi work wait-for <item|PR> --reason fixes --failure E<n>` (or
`reply --kind waits`), `agree --fixes E<n>` and the `checks` event,
keeps the `gh` steps for a repository without one, adds the command to
the phrase table of 0056's guard (`xtask/tests/skills.rs`), and drops
the conduct skill's "which lands after its edges' items"; if not, 0056
writes the rule and points it at these commands.

## Nick input

None. (His rule, quoted above, is the input.)

## Scope

**Touches:** `crates/shuyi-crew-plan/src/model.rs`, `docs/schemas/plan.v1.json`, `crates/shuyi-crew-plan/src/plan.rs`, `crates/shuyi-crew-plan/src/check.rs`, `crates/shuyi-crew/src/store.rs`, `crates/shuyi-crew/schemas/journal-event.v1.json`, `crates/shuyi-crew/src/wave.rs`, `crates/shuyi-crew/src/land.rs`, `crates/shuyi-crew/src/main.rs`, `crates/shuyi-crew/src/work.rs`, `changelog/0052.md`, `docs/live-state.md`, `docs/land.md`, `docs/shuyi-crew-ron.md`, `docs/status.md`, `studio/skills/conduct/SKILL.md`, `studio/skills/conduct/references/journal-events.md`, `crates/shuyi-crew/tests/land.rs`

**In:**
- **A failure is a journal fact.** `shuyi-crew checks`, run in a run's
  worktree or at a commit of `main`, writes `checks { run, commit,
  failed }` when a check fails (`failed`: each failing command's index
  and line; `run` is the worktree's run, or `main` when `HEAD` is on
  `origin/<main>`'s first-parent history), and again with `failed: []`
  at the first pass after a fail on the same run, which closes it.
  A run of all passes after a pass writes nothing. A failed `land-step`
  of the item's own landing (3704's) is a failure too. Nothing else is:
  a check only the host's CI shows is reproduced locally (CI runs the
  same checks, rule 9) or is not a failure Crew can name. No host API
  is called for it (rule 4): a red PR is its branch's own `checks`
  fail, and a red `main` is a `checks` fail at `main`.
- **A `fixes` wait names its failure.** 3752's `waits` carries
  `reason: fixes | builds-on`; this ticket adds, for `fixes`, `failure:
  E<n>`. `shuyi work wait-for <item|PR> --reason fixes --failure E<n>
  --why <text>` and `shuyi work reply E<n> --kind waits --reason fixes
  --failure E<n>` take it; `--reason` left out is `builds-on` (3752), so
  a wait that names nothing holds nothing.
  `--reason fixes` is refused, naming what it takes, when `--failure`
  is missing or names an event that is not an open failure of the
  waiter's run or of `main` (a `checks` fail not yet closed, or a failed
  `land-step` of the waiter's item), or when `on` is the waiter itself.
- **Each implied wait's reason**: a live `blocked_by` item holds as a
  `Hard` edge does today, and a refused claim as 0016's edge; neither
  is a `waits` reason, and their `landed` line is the one 3752 gives a
  `fixes` wait (merge `main`, run the checks). An open `land-queued` is
  the lock's queue (unchanged, 0031's line). An `agree` (3730) is
  `builds-on` on the owner unless it was written with `--fixes E<n>`
  (below). A PR's `Waits on: #N` line (3752) is `builds-on`, whatever
  words follow it: a PR body can't carry a recorded failure (0056's
  `(fixes: <check>)` suffix is for the people reading it). An engine session's
  `waits` reply (`engine#3769`) has no reason and is read as
  `builds-on`; asking the engine's skill to carry the reason is filed as
  a request in the engine (its `AGENTS.md`, *Sibling repositories*),
  never as an edit of an engine file.
- **`agree --fixes E<n>`**: an `agree` whose non-owner's run has an
  open failure that the owner's piece resolves (its branch doesn't pass
  without it) names that failure, under the same rule as `wait-for`; it
  writes a `fixes` wait from the non-owner on the owner. Without it, an
  `agree` records who builds the shared piece and nothing more. 3730's
  hand-over moves a `fixes` wait to the new owner as it moves the
  agreement.
- **Only a cause holds.** `shuyi_crew_plan::Discovered` gains `cause:
  Cause`, `Cause::Fixes { failure }` or `Cause::Resource { resource }`,
  with no default and no `None`: an order edge without a cause can't be
  built, and a graph whose discovered edge has none fails to read.
  The loader builds a `Fixes` edge from each open `fixes` wait whose
  `on` item is not done on `main`, and a `Resource` edge from each open
  `refused` (0016). A `fixes` edge's why is `<item> waits: fixes
  <failure> (needs <on>)`, code `fixes` (new in `Code`, the plan schema
  v1 gaining the value, additive); a resource edge keeps `discovered`.
  Two `fixes` waits on each other are a cycle, reported as one.
  `Discovered::new` takes the cause: a breaking change of
  `shuyi-crew-plan`'s API, so its next release is 0.2.0, named in
  `changelog/0052.md`.
- **`land` holds an item with an open `fixes` wait**, before the lock:
  it names the item waited on and the failure, and says the item lands
  once that one is on `main` and its own checks pass after merging it.
  A `builds-on` wait, an `agree` without `--fixes`, an `overlap`, a
  `Soft` edge and a `tell_me` never hold `land`. What a `builds-on`
  wait does to the waiter's own PR (a draft until its wait closes) is
  0053's, on the waiter's PR only, by the waiter's own choice.
- **A `Soft` edge orders nothing at landing.** It still decides which
  item starts as speculative; a speculative item lands when it passes,
  before or after its edge's item. The planner's docs of `Plan` and
  `EdgeKind::Soft`, `docs/shuyi-crew-ron.md` (*How `plan` reads them*),
  `docs/status.md` (`after`, now "scored against", the field kept) and
  the conduct skill's step 2 say so.
- **The conductor sends no ordering message for green features.** The
  conduct skill's `references/journal-events.md` gains rows: a `waits`
  with `builds-on`, an `overlap` and an `agree` without `--fixes` are
  delivered as 3730's one-line pointer and change no order and no
  pause; a `fixes` wait is a hold `plan` and `land` already show, so
  the conductor lands what isn't held in any order, and lands the
  waiter after its fixer's `landed`. The `conflict` row stays (a merge
  that fails is an error).
- `docs/live-state.md` and the journal schema (a minor version,
  additive) gain `checks`, `reason`, `failure` and `agree`'s `fixes`;
  `docs/land.md` gains the hold.

**Out (do not do):**
- Opening a builds-on waiter's PR as a draft and marking it ready: 0053.
- Which green PRs need a human: 0054.
- The watcher's `conflict` pause (3708's row): kept; a merge that fails
  is an error of the pair.
- `blocked_by` and 3720's stacking: unchanged.
- Reading a host's CI state, or any failure only the host shows, as a
  failure: Crew calls no host API, and a project's checks run locally
  as in CI. A documented limit: a waiter whose PR is red only on the
  host waits as `builds-on`, and its own red PR keeps it from merging.
- Checking that the item waited on really fixes the failure before it
  lands: the waiter's checks after merging `main` (3752's landed line)
  say it; a fail then writes a new `checks` event.
- The engine's skill text and its `waits` reply: `engine#3760`'s and
  `engine#3769`'s (rule 4 and the move from the engine).

**Estimated size:** about 750 lines (code 330, tests 300, docs and
skills 120).

## Implementation steps

A suggested plan.

1. `Cause` and `Discovered::cause` in `shuyi-crew-plan`, `Code::Fixes`,
   the why line, the cycle; unit tests; `changelog/0052.md`.
2. The `checks` event from `shuyi-crew checks`, closed by the next pass.
3. `failure` on a `fixes` wait, through `wait-for`, `reply --kind
   waits` and `agree --fixes`, with the refusals; the implied waits'
   reasons.
4. The loader's `Fixes` and `Resource` edges; `land`'s hold.
5. The `Soft` docs, the conduct rows, the docs and the schema.

## Acceptance criteria

- [ ] Two fixture items A and B in two worktrees of one clone, both
      green, sharing a resource, with a typed `overlap`, an `agree`
      naming A the owner without `--fixes`, and B's `wait-for A` with no
      `--reason`: `plan --json` has no edge between them that holds, and
      `land` lands A then B in one fixture and B then A in another, each
      exit 0. The journal has no `choice`, pause or order line between
      the runs, and the conductor's template filled from that journal
      (3730's test) produces no pause and no order message.
- [ ] B's `checks` fails, writing a `checks` event `E<n>`; `wait-for A
      --reason fixes --failure E<n>` makes `plan --json` show the edge
      A to B with code `fixes`, and `land B` is held before the lock,
      naming A and `E<n>`; after A lands and B's `checks` passes, `land
      B` lands it.
- [ ] `wait-for A --reason fixes` with no `--failure`, with an `E<n>`
      that is no failure, with a closed `checks` fail, or with another
      run's failure, is refused, naming what it takes; nothing reaches
      the journal.
- [ ] `agree --fixes E<n>` with B's open fail holds B's landing after the
      owner; when the owner's claim goes stale (3730's hand-over), the
      hold moves to the new owner.
- [ ] A `checks` fail at a commit of `main` (`run: main`) is a failure
      any run's `fixes` wait may name.
- [ ] A speculative item whose `Soft` edge's item is still running lands
      when it passes; `status`'s `after` still lists the edge.
- [ ] A graph JSON with a discovered edge and no `cause` fails to read,
      naming the edge; 0016's `refused` edge (where 0016 is done) reads
      with cause `resource`.
- [ ] Two `fixes` waits on each other: `plan` reports the cycle.
- [ ] `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo nextest run --workspace`, `cargo test --workspace --doc` and `cargo deny check` pass.

## Tests required

- Unit (`shuyi-crew-plan`, `no_std`): `Cause` on each edge, the `fixes`
  why and code, a discovered edge without a cause refused, the cycle,
  and a test that every edge of a plan that keeps an item from landing
  is `Hard`, `InferredExclusive` or a `Discovered` with a cause, never
  `Soft` (the guard that order comes back only with a failure behind
  it).
- Unit (`shuyi-crew`): the `checks` event and its closing; the
  `--failure` refusals; each implied wait's reason.
- Integration: the green pair landing in both orders with no message
  (the guard of Nick's rule); the `fixes` hold and its release; `main`'s
  fail; `agree --fixes` through a hand-over.

## Completion notes

*(Filled in by the session that completes the ticket: what was done,
deviations, notes for Nick, and always a `Follow-ups:` line naming the
tickets it leaves or saying `Follow-ups: none`.)*
