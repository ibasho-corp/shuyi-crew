---
id: "3701"
title: "shuyi-crew-plan, a pure crate that holds the work graph, its resources and edges, scores pairs in fixed point and plans waves with a reason for each item held"
type: feature
milestone: "Engine: studio"
tier: 2
model: opus-5.5 / gpt-6.1-sol
effort: high
status: done
blocked_by: ["engine#2923", "engine#3758"]
nick_input: none
completed: 2026-12-12
---

# 3701 — shuyi-crew-plan, the pure planner

> Moved from Shuyi Engine on 2026-12-12 (engine ticket 3758). `shuyi work`
> reads `shuyi-crew`; `crates/work` reads `crates/shuyi-crew-plan`; an
> engine ticket is `engine#NNNN`. In the text below, a bare id that is
> neither a moved 37xx ticket nor one of this repository's is the
> engine's, and so is an `ADR-NNNN`.

## Context

Nick's answers of 2026-11-28 (`docs/decisions.md`, *the north star*),
as amended on 2026-12-02 (*the studio's layers serve the engine too,
and sessions talk while they work*), shape this ticket, and where its
text below says otherwise they win:

- **The studio is for games first, and its layers serve the engine
  too** (amended 2026-12-02). It is for every game made with Shuyi, and
  Nick tries it first on Visions of Shuyi's work; where a game's need and
  the engine's pull apart, the game's wins. The decision lists which
  layers serve the engine's own tickets.
- **Harnesses first, at tier 2.** It rides on the agent tools people
  already use (Claude Code, Codex, Cursor), through skills, MCP, and
  plugins and mods that change the harness's own UI and behaviour
  (3721). A Shuyi app of our own, Shuyi Studio (a working name), is the
  tier 3 north star (3718).
- **Four control levels:** `engineer`, `designer`, `director` (approves
  the vision at milestones, not each feel choice) and `one-shot`.
- **The floor**, at every level: money, accounts, publishing, licenses,
  and anything that leaves the machine (an upload, a push, a message).
- **Rule 1 holds per worker:** each worker works one ticket or item, one
  branch, one PR; one chat may conduct several at once, up to the
  user's agent count.
- **No token budget to ask about:** the runs use Nick's subscription.

**From 3568 (done):** the score is `tickets::conflicts::pair(a, b,
resources) -> Verdict { together, score_permille, reasons }` in
`crates/xtask/src/tickets/conflicts.rs`, over two
`footprint::Footprint`s, with its file-kind priors as constants there
and its holds in `tools/resources.ron`; `pr_footprint` makes an open
PR's footprint from its diff. It folds in ascending `p`, as ADR-0187 §2
says.

3568 put the conflict score in the engine's `xtask`, for the engine's
tickets only, as a pure function (`engine#3569` adds a wave pick there).
This crate may not depend on it (`AGENTS.md`, rule 4): it copies 3568's
score unchanged, with a line saying where from, and adds the rest. For a
project whose `shuyi-crew.ron` names a `conflicts` command (the engine's
`cargo xtask tickets conflicts`), the program runs it and hands its
verdicts to `plan`, which uses them in place of its own `pair`. A game
needs the same logic, and the north star's rule is that the scheduler
is a program, not a prompt: a
model cannot hold a 40-node graph with claims across a compaction; a
tested function can. ADR-0187 §2 fixes its types. ADR-0002's core
rules apply: no I/O, no clock, no floats, the same plan byte for byte
from the same inputs, which also keeps a chat's prompt cache warm.

**Either order with `engine#3733` and 0003:** a ticket's `agents:` key
is `engine#3733`'s, and the cap of building sessions is this
repository's 0003, which hands it to the planner as an integer. Neither
touches this crate, so build `Item::agents` (1 for an item without the
key) and `Params::sessions` here, and make `plan` count each item's
agents against `cap` and each running item against `sessions`.

## Nick input

None.

## Scope

**In:**
- The seed's crate `crates/shuyi-crew-plan` (`shuyi-crew-plan`), pure
  as ADR-0187 §2 asks (`AGENTS.md`, rule 7): `#![no_std]`, its only
  outside crate `serde`, no floats (clippy's `float_arithmetic` and
  `disallowed-types`, its `no_floats` test, CI's no-std build).
- Types, each `#[non_exhaustive]` with a constructor (ADR-0039,
  ADR-0151), as ADR-0187 §2 lists them: `Graph { items, resources,
  done }`,
  `Item { id, blocked_by, resources, words, rank, assumes, doubted }`,
  `Resource { id, mode: Exclusive | Append | Semantic(Permille) |
  Ordinary(Permille), words }`, `Edge { from, to, kind: Hard |
  InferredExclusive | Soft | Discovered, why }`, `Running { item,
  claimed, stacked_on }`, `Params { cap, hold_at, hold_lift,
  speculate_from, weights, open_blocking }`, `Plan { run, speculative,
  held: Vec<Held { item, why }>, edges }`, `Permille(u16)` (a probability, 0..=1000), `Lift(u32)` (permille of the
  base rate, unbounded above, so `hold_lift` can be 3000).
- `plan(graph: &Graph, running: &[Running], params: &Params) -> Plan`:
  ready = hard edges met (a blocker is met when it is in `Graph::done`;
  the loader lists done items and never drops an edge) and no open
  `AskBlocking` question (the floor's
  or another class's, ADR-0187 §5) holds it; sort by
  (rank, critical-path length descending, id); take while under the
  cap, no exclusive clash and pair score under `hold_at`; between
  `speculate_from` and `hold_at` with slots left, speculative. A doubted
  blocker stays a hard edge, marked. Every held item has one `why` line
  in ADR-0187 §2's form (at most 160 bytes; its JSON carries the code:
  `blocked`, `exclusive`, `lift`, `score`, `cap`, `question`, `discovered`
  or `cycle`).
- `pair(a, b, graph, params) -> Verdict` (`params` for `weights`,
  `hold_at` and `hold_lift`), 3568's score copied here (from the
  engine's `crates/xtask/src/tickets/conflicts.rs`, with a line saying
  so), in
  ADR-0187 §2's fixed point, 3568's own: `1000 − Π(1000 − p)` folded
  from `acc = 1000` in ascending `p` (then id) with `acc = acc × (1000 −
  p) / 1000`, floored after each step; an `Exclusive` resource or a word at or over `hold_lift`
  holds the pair apart unscored.
- Given verdicts: `plan` takes the verdicts of a project's own
  `conflicts` command, when the program has them, as input, and uses
  each in place of `pair` for its pair; it never runs the command
  itself.
- `check(graph) -> Vec<Problem>`: cycles, unknown ids, dangling
  resources and `assumes`.
- Golden tables: `crates/shuyi-crew-plan/tests/golden/plans.ron`, a
  graph and running set in, the plan and its whys out.

**Out (do not do):**
- Moving the engine's `xtask` commands onto it: never (3702 was retired;
  Shuyi Crew reads the engine through the engine's own commands, named
  in its `shuyi-crew.ron`).
- I/O, git, claims storage: 3703.
- Routing questions: 3712.

**Estimated size:** about 1,400 lines (code 650, tests 600, docs 150).

**Split:** past 1,000 lines, split off speculation and the critical path
into a new ticket; this PR keeps ready, the cap, exclusive clashes, the
score and the whys.

## Implementation steps

1. The crate's `Cargo.toml` (`serde`, without `std`).
2. Types and constructors (the engine's `tools/exhaustive.ron` has no
   counterpart here: a type that stays exhaustive says why in its
   rustdoc).
3. `check`, `pair`, `plan`, and the given verdicts.
4. The golden table and its test (the engine's wasm32 determinism job
   isn't Shuyi Crew's: CI's no-std build and the purity checks hold the
   same bytes from the same inputs).
5. Rustdoc on every public item (Shuyi Crew has no docs map).

## Acceptance criteria

- [x] The crate stays pure: CI's no-std build, clippy's
      `float_arithmetic` and `disallowed-types`, and its `no_floats`
      test pass with `serde` its only dependency.
- [x] The golden table holds at least 12 cases: an exclusive clash, a
      shared high-lift word, a soft hold, a speculative pick, the cap, a
      cycle, a blocking question, rank order, critical-path order, a done
      blocker that releases its item and an open one that holds it among
      them.
- [x] 3568's unit cases, copied from the engine with a line saying where
      from, pass against `pair` unchanged (`engine#3569`'s wave pick is
      the engine's and isn't done: none of its cases is copied).
- [x] With given verdicts, `plan` holds a pair apart exactly as the
      verdict says, whatever `pair` would score.
- [x] The same inputs in a shuffled order give the same plan.
- [x] Every held item has a `why`.
- [x] `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`,
      `cargo test --workspace` and `cargo deny check` pass.

*(On the move from the engine: its criteria for the engine's book, skill
pack and guides were dropped, as Shuyi Crew has none of them, and its
`run-gates` line became Shuyi Crew's checks.)*

## Tests required

- Unit: each function's edge cases.
- Property: `plan` never runs two items sharing an exclusive resource,
  never exceeds the cap, and is invariant under input order.
- Snapshot: the golden table.
- Exhaustive (from 2925, `docs/research/2925-skills-as-glue.md` §5): every labelled graph of
  up to four items, each with at most one exclusive and one ordinary
  resource, every valid running set (within the cap, no two items on
  one exclusive resource), caps 1 to 3. No item runs with an
  unmet hard edge; never more than the cap; never two running items
  on one exclusive resource; every open item appears once across run,
  speculative and held, each held item with one `why`; `check` reports
  every cycle. The `Permille` fold over every pair in 0..=1000.

## Completion notes

`shuyi-crew-plan` is now the planner: `no_std`, `serde` (without `std`)
its only dependency, no float. `model` holds ADR-0187 §2's types, each
`#[non_exhaustive]` with `new` and `with_<field>` setters; the ids,
`Permille` (private field, `0..=1000`, checked when deserialized) and
`Lift` are plain values and say why they stay exhaustive. `score` is
3568's `pair`, `score`, `holds_of` and lift words, copied from the
engine's `conflicts.rs` with a header saying from where and what changed
(paths are `path:` resource ids, the kinds and globs come from
`Graph::resources`, the weights from `Params::weights`, a duplicate reads
the same in any order). `glob` is the engine's `docs_rules::matches`,
copied. `check` reports cycles (each strongly connected set), unknown
blockers and discovered ids, a doubted id that isn't a blocker, dangling
resources and `assumes`, duplicate ids and an item with no agent. `plan`
normalizes its inputs (so a shuffled input gives the same plan, byte for
byte), holds what isn't ready (cycle, blocker, discovered blocker,
blocking question), sorts the ready by (rank, critical path descending,
id), takes while `cap` agents and `sessions` sessions allow, no
`Exclusive` resource is shared with a running or taken item (claims
included) and the verdict (given, else `pair`'s) is together; an item
scoring in `[speculate_from, hold_at)` waits for a second pass and runs
as speculative with a `Soft` edge. Each held item has one why in
ADR-0187 §2's form, cut to 160 bytes, its JSON carrying the code.

Tests: 3568's pair cases (`src/score/tests.rs`, from the engine's
`conflicts/tests.rs`, each ticket text written out as its footprint);
the `Permille` fold over every pair in `0..=1000`; the golden table
(`tests/golden/plans.ron`, 18 cases); the exhaustive sweep, shuffle
invariance, random-graph cap and exclusive checks and the given-verdict
test (`tests/properties.rs`). The shuffle test caught a bug before the
PR: two given verdicts on one pair, written in opposite orders, picked
different winners. The fix sorts them after normalizing the pair.

Deviations:
- Fields beyond ADR-0187 §2's list, all needed by the ticket's own text:
  `Item::agents` and `Params::sessions` (as the ticket says), `u32` like
  0003's cap rather than the ADR's `u8`; `Params::verdicts` (the given
  verdicts); `Graph::decisions` (what `assumes` must name, for `check`);
  `Graph::discovered` (the `Discovered` edges and `discovered` code);
  `Resource::globs` (3568 counts a file both name as its resource, so
  the score needs the globs); `Weights` is the engine's learned paths,
  resources and words plus its seeded lift words, and `lift_words_in_use`
  merges them as 3568 does. `Verdict` keeps 3568's JSON shape
  (`together`, `score_permille`, `reasons`), so a project's `conflicts`
  output reads straight into it. `Edge` has a `doubted` mark.
- A learned rate is read whenever the weights list it, as 3568's code
  does, not only at a support of 10 as ADR-0187 §2's text says: the copy
  is unchanged, and the loader (3703) chooses what it lists.
- 3568's cases of the report, its rendering, open PRs, the precision
  file and the command are the engine's and aren't copied. The holds
  part of its trust case is (`an_apart_is_held_by_its_rule_or_its_score`).
- The four-item exhaustive sweep is about 27 million plans: a minute
  even optimized, and far more unoptimized. `cargo test` sweeps every
  graph of up to three items, and the four-item test is `#[ignore]`d with
  its reason. A new CI job, `exhaustive`, runs it in release on every
  pull request.
- Not split, though past 1,000 lines: the split would move speculation
  and the critical path (about 100 lines) to a new ticket while this
  ticket's criteria ask for their golden cases. The size is mostly the
  types' constructors and docs (ADR-0039, ADR-0151) and the copied score.

Follow-ups: none (3703 loads a graph and hands it to `plan`; 3720 runs
an item stacked on a doubted blocker).
