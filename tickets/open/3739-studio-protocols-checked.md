---
id: "3739"
title: "The studio's protocols are checked over every order of events: a model harness runs each protocol's real decision function under every interleaving, crash and restart, each outside-world assumption is tested once against real git, and an ADR records the method"
type: infra
milestone: "Engine: studio"
tier: 2
model: opus-5.5 / gpt-6.1-sol
effort: high
status: todo
blocked_by: ["engine#3758"]
nick_input: none
completed:
---

# 3739 — The studio's protocols, checked over every order of events

> Moved from Shuyi Engine on 2026-12-12 (engine ticket 3758). `shuyi work`
> reads `shuyi-crew`; `crates/work` reads `crates/shuyi-crew-plan`; an
> engine ticket is `engine#NNNN`. In the text below, a bare id that is
> neither a moved 37xx ticket nor one of this repository's is the
> engine's, and so is an `ADR-NNNN`.

## Context

Nick's second pick in ticket 2925 (`docs/decisions.md`, 2026-12-03):
Lauren Tan's formal verification, applied to the studio itself. The
report (`docs/research/2925-skills-as-glue.md` §5) finds the studio's
costliest, least-tested promises in its concurrent protocols. Their
tickets plan only example tests, two clones or two threads:

- claims by compare-and-swap refs (3703's, under `refs/shuyi-crew/`);
- the journal's append under a file lock (3703);
- the land lock (3704);
- read ids and the charter refusal (3705);
- ownership and concerns between sessions (3730).

Her method checks a hand-written TLA+ model and needs a skill to keep
the model in step with the code. Here, the model's steps call the real
pure decision function, so a counterexample is a real event order. The
only thing left to keep in step is each assumption about the outside
world, such as "a push git reports as up to date was lost". That gets
one case against real git. The harness is its own explorer: it
searches every order of each worker's next step, plus crash, restart
and network loss, itself, in its own crate. (The engine's search,
`engine#3738`'s `check_invariant` over a `TurnRules` game, is in
`shuyi-core`, an engine crate Shuyi Crew may not depend on: its
`AGENTS.md`, rule 4.)

## Nick input

None.

## Scope

**Touches:** `crates/shuyi-crew-models/`, `Cargo.toml`, `tools/models.ron`, `xtask/tests/models.rs`, `docs/models.md`

**In:**
- **The harness**, a dev-only crate or module of Shuyi Crew (the
  worker's choice, recorded in the design page), depending on no engine
  crate and no outside crate for the search:
  - it takes a protocol (workers, their phases, the shared state, the
    steps) as a state machine whose moves are each worker's next step,
    crash, restart and network loss;
  - it searches the interleavings itself, every order of those moves up
    to a bound, and checks the invariants in each reached state;
  - a recovery pass checks that a quiet state (every claim released or
    handed over, the lock free) can be reached from every reached state;
  - it prints a counterexample as numbered steps in the protocol's own
    words.
- **`tools/models.ron`**: each model's covered paths and the names of
  its real-git cases. A check in Shuyi Crew's CI (in its ticket lint,
  0001, or a test of its own) fails a PR that removes a listed case
  without replacing it.
- **A design page in Shuyi Crew's `docs/`** (it has no ADRs; no engine
  ADR is edited): verify the real pure code, never a model in
  another language. Keep an impure protocol's decisions in a pure
  function. Test each outside-world assumption once against real git.
  A bound is always reported, and a limit is never a pass. It includes
  the report's tools table (licenses, Windows GNU), and says why TLA+,
  Kani, Verus, Creusot and Prusti are not used.
- **The protocols, each where it is built:**
  - **Claims:** the claim model (two or three workers, one or two
    items; claim, push won, lost, up to date or network down, release,
    crash, restart) is written for 3703's claims, with its models below.
    Its invariants: at most one worker holds a claim; up-to-date counts
    as lost; a release never deletes another's ref. The engine's own
    claims (`engine#3572`) are the engine's code, which this harness
    can't call, and are checked there.
  - **Either order with 3703:** if 3703 is done, write the resource-claim
    and journal models here (two writers, crash at any step: ids unique
    and rising, no half line read, every acknowledged event in the
    file). If not, nothing to do (3703 writes them).
  - 3704 is done: write the land-lock model here (one lander between
    rebase and push; the lock released only by its holder or by a
    transition the stale-lock rule allows another lander, its pull
    request seen merged or closed or its holder seen gone, or by
    `land --break`, and no such release ever deleting a lock taken after the releaser looked; a
    crashed lander's lock recoverable; a stacked item never before its
    base), from its stale-lock rule (`docs/land.md`) and the planner's
    `verdict`.
  - **Either order with 3705:** if 3705 is done, check read ids
    exhaustively here over every journal of up to six events for two
    workers. A read id is refused when it was issued to another worker,
    before a later compaction of the same worker, before a charter
    change, or as the 26th state-changing call. If not, nothing to do
    (3705 writes it).
  - **Either order with 3730:** if 3730 is done, write the ownership
    model here (one owner per overlapping pair at a time; in every
    delivery order, a commit that writes a resource is held exactly
    when, at the hook's check, a concern on that resource addressed to
    the run has no `ack` or `agree` from it; a hand-over leaves exactly
    one owner). If not, nothing to do (3730 writes it).
- **A seeded bug for the harness's own test:** a claim rule that counts
  "up to date" as won.

**Out (do not do):**
- The protocols themselves: their own tickets.
- In-process thread checkers (loom, shuttle): later, for `shuyi-server`
  if it needs one.
- The planner's and the router's properties, which need no harness:
  3701 and 3712 list them in their own tests.

**Estimated size:** about 700 lines (harness 250, check 150, tests 200,
the design page and docs 100).

## Implementation steps

1. The harness and its own search over the interleavings; the step
   printer; the recovery pass.
2. Its own test: the seeded double-claim bug found in at most six steps,
   and the correct rule holding at three workers and two resources
   within the test's time budget.
3. `tools/models.ron` and its check.
4. The design page.
5. The models of whichever protocols are done, as the clauses say.

## Acceptance criteria

- [ ] The harness finds the seeded double-claim bug with a
      counterexample of at most six steps, printed as steps.
- [ ] The correct rule holds at three workers and two resources, and
      the test asserts its own time budget.
- [ ] The recovery pass flags a fixture lock with no stale-lock rule.
- [ ] Removing a real-git case that `tools/models.ron` lists fails the
      check.
- [ ] The design page is merged, and says where engine ADR-0187's §3
      and §4 rely on it (no engine ADR is edited).
- [ ] `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`,
      `cargo test --workspace` and `cargo deny check` pass.

*(On the move from the engine: its criteria for the engine's book, skill
pack and guides were dropped, as Shuyi Crew has none of them, and its
`run-gates` line became Shuyi Crew's checks.)*

## Tests required

- Unit: the step printer, the recovery pass, the check over
  `tools/models.ron`.
- Integration: the seeded bug; the correct rule's bound.

## Completion notes
