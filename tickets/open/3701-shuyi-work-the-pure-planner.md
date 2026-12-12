---
id: "3701"
title: "shuyi-work, a pure crate that holds the work graph, its resources and edges, scores pairs in fixed point and plans waves with a reason for each item held"
type: feature
milestone: "Engine: studio"
tier: 2
model: opus-5.5 / gpt-6.1-sol
effort: high
status: todo
blocked_by: ["engine#2923", "engine#3758"]
nick_input: none
completed:
---

# 3701 — shuyi-work, the pure planner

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

3568 and 3569 put the conflict score and the wave pick in `xtask`,
for the engine's tickets only, as pure functions; this crate takes them
over unchanged and adds the rest. A game needs the same logic, and the
north star's rule is that the scheduler is a program, not a prompt: a
model cannot hold a 40-node graph with claims across a compaction; a
tested function can. ADR-0187 §2 fixes its types. ADR-0002's core
rules apply: no I/O, no clock, no floats, the same plan byte for byte
from the same inputs, which also keeps a chat's prompt cache warm.

**Either order with 3733:** if 3733 is done, build `Item::agents` and
`Params::sessions`, and make `plan` count each item's agents against
`cap` and each running item against `sessions`; if not, nothing to do
(3733 adds them).

## Nick input

None.

## Scope

**In:**
- A new crate `crates/work` (`shuyi-work`), pure, with its line in
  `tools/layers.ron` as ADR-0187 §2 writes it (`engine: []`,
  `outside: Only(["serde"])`, no devices, no floats).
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
  `hold_at` and `hold_lift`), 3568's score moved here, in
  ADR-0187 §2's fixed point, 3568's own: `1000 − Π(1000 − p)` folded
  from `acc = 1000` in ascending `p` (then id) with `acc = acc × (1000 −
  p) / 1000`, floored after each step; an `Exclusive` resource or a word at or over `hold_lift`
  holds the pair apart unscored.
- `check(graph) -> Vec<Problem>`: cycles, unknown ids, dangling
  resources and `assumes`.
- Golden tables: `crates/work/tests/golden/plans.ron`, a graph and
  running set in, the plan and its whys out, checked on wasm32 too by the
  determinism job (2116's pattern).

**Out (do not do):**
- Moving `xtask`'s commands onto it: 3702.
- I/O, git, claims storage: 3703.
- Routing questions: 3712.

**Estimated size:** about 1,400 lines (code 650, tests 600, docs 150).

**Split:** past 1,000 lines, split off speculation and the critical path
into a new ticket; this PR keeps ready, the cap, exclusive clashes, the
score and the whys.

## Implementation steps

1. The crate, its `Cargo.toml`, its `tools/layers.ron` line.
2. Types and constructors; `tools/exhaustive.ron` only if one stays
   exhaustive.
3. `check`, `pair`, `plan`.
4. The golden table and its test; the determinism job's row.
5. Rustdoc on every public item; `docs/README.md` row.

## Acceptance criteria

- [ ] `cargo xtask check-layers` passes with the new crate as pure.
- [ ] The golden table holds at least 12 cases: an exclusive clash, a
      shared high-lift word, a soft hold, a speculative pick, the cap, a
      cycle, a blocking question, rank order, critical-path order, a done
      blocker that releases its item and an open one that holds it among
      them.
- [ ] 3568's and 3569's unit cases pass against `pair` and `plan`
      unchanged.
- [ ] The same inputs in a shuffled order give the same plan.
- [ ] Every held item has a `why`.
- [ ] `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`,
      `cargo test --workspace` and `cargo deny check` pass.

*(On the move from the engine: its criteria for the engine's book, skill
pack and guides were dropped, as Shuyi Crew has none of them, and its
`run-gates` line became Shuyi Crew's checks.)*

## Tests required

- Unit: each function's edge cases.
- Property: `plan` never runs two items sharing an exclusive resource,
  never exceeds the cap, and is invariant under input order.
- Snapshot: the golden table, on x64 and wasm32.
- Exhaustive (from 2925, `docs/research/2925-skills-as-glue.md` §5): every labelled graph of
  up to four items, each with at most one exclusive and one ordinary
  resource, every valid running set (within the cap, no two items on
  one exclusive resource), caps 1 to 3. No item runs with an
  unmet hard edge; never more than the cap; never two running items
  on one exclusive resource; every open item appears once across run,
  speculative and held, each held item with one `why`; `check` reports
  every cycle. The `Permille` fold over every pair in 0..=1000.

## Completion notes
