---
id: "3704"
title: "shuyi work land is a local merge queue: rebase, renumber what was taken, regenerate indexes, re-bless mechanical goldens, run the item's checks, then merge"
type: feature
milestone: "Engine: studio"
tier: 2
model: opus-5.5 / gpt-6.1-sol
effort: high
status: todo
blocked_by: ["3703", "engine#3758"]
nick_input: none
completed:
---

# 3704 — The local merge queue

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

Today each PR goes green against its own snapshot of `main`; pinned
goldens and versions are re-blessed by hand after each merge of `main`
(158 of 478 PRs had one). A queue that lands one item at a time, tests
the result and does the mechanical fixes itself removes that work. The
core's determinism makes the fixes mechanical when the only conflict is
a pinned value. Golden replays are the semantic-conflict check: two items
that pass alone but move a replay together have interacted.

**Either order with 3752:** if 3752 is done, `land` writes its
`landed { item, pr, commit, title }` event when it merges, and no event
of its own for the same fact; if not, nothing to do (3752 adds that
event to `land`).

## Nick input

None.

## Scope

**In:**
- `shuyi work land <item>`: one lander at a time (the engine: the shared
  ref `refs/shuyi-crew/land`, taken by compare-and-swap with 3564's
  `shuyi_cli::refs`, so landers in two clones exclude each other; a
  game: `land.lock` in the store, since it lands on its local `main`;
  ADR-0187 §1), the lock held until the item is on `main` (the
  engine: its PR merged; a game: its local merge), so the next item
  rebases on a `main` that has it. Before the engine's push, a failed
  step or a stop releases it at once (a retry takes it again). After
  the push, nothing releases it but the PR's merge or close, so a late
  merge never bypasses the queue;
  rebase on `origin/main` (the engine) or on local `main` (a game, with
  or without a remote); renumber an id or ADR number that `main` took
  without a reservation; **assign** the contract and pack versions: an
  item whose schemas break a client gets `main`'s `VERSION` plus one and
  its `versions.json` line, as ADR-0150's gate requires, and an item that
  doesn't keeps `main`'s (the steps the `work-ticket` skill does by hand:
  the constant, the `versions.json` entry, an ADR file and its links);
  leave the text the adr-index bot writes on `main` after a merge (the
  ADR index, the ADRs' changed-by blocks, the roadmap's marks and list:
  ADR-0182, ADR-0205) to it, as `check-docs` fails an item that writes
  it; re-bless `Ordinary` golden sets marked
  `mechanical: true` (in `tools/resources.ron` for the engine) with
  their `regenerate` command; re-run the check of each `Semantic` set
  the item touches (ADR-0187 §3); run the item's checks (the engine:
  `cargo xtask gates --fast` plus the touched crates' tests; a game:
  `shuyi check` and its golden replays); then push for the PR (the
  engine, whose profile counts a PR's push as approved, ADR-0187 §6),
  a game merges into its local `main` and releases the lock. Pushing a
  game's `main` to its remote is a separate step, only with a floor
  answer recorded in the journal; a push that fails leaves local `main`
  as it is, and the queue goes on from it. A replay or scene
  golden is `Semantic`: one that moves is never re-blessed, and the
  item fails with the diff.
- A `mechanical` flag and a `regenerate` command per `Ordinary` golden
  resource.
- Journal events for each step.
- **Either order with 3739:** if 3739 is done, write the land lock's
  model in its harness and list its invariants in *Tests required*:
  one lander between rebase and push, the lock released only by its
  holder, a crashed lander's lock recoverable, a stacked item never
  before its base. If not, nothing to do (3739 writes it). Either way,
  state the stale-lock rule: when a crashed holder's lock may be taken,
  and by whom (ticket 2925's report, §5, found it unstated).

**Out (do not do):**
- GitHub's merge queue (a repository setting: Nick's call, not this
  ticket's).
- Testing two items together before either lands: a follow-up once
  single landing holds.

**Estimated size:** about 1,400 lines (code 650, tests 550, docs 200).

**Split:** past 1,000 lines, split off the renumbering into a new ticket.

## Implementation steps

1. The lock and the step list as a pure function in `shuyi-work`
   (`land_steps(item, main, resources) -> Vec<Step>`), run by the CLI.
2. Renumbering, from the rules in the `work-ticket` skill.
3. Regenerate and re-bless.
4. Checks and the push or merge.
5. Docs; the `work-ticket` skill's renumber step points here.

## Acceptance criteria

- [ ] Two items that each break the contract, landed one after the other,
      get `main`'s version plus one and plus two, each with its
      `versions.json` line, and `cargo xtask contract` passes after each.
- [ ] An item that doesn't break the contract lands with `VERSION`
      unchanged.
- [ ] A mechanical golden that conflicts is regenerated and committed
      with a journal event.
- [ ] A moved golden replay fails the landing with the replay diff.
- [ ] Two landers at once, in one clone or in two: the second waits for
      the lock, and starts only after the first item is on `main`.
- [ ] A landing that fails (a moved replay) releases the lock, and the
      next item lands.
- [ ] A game lands on local `main`, remote or not; its push waits for a
      floor answer, and a failed push doesn't stop the next landing,
      which rebases on local `main`.
- [ ] An engine landing that fails or is stopped after its push keeps
      the lock until its PR merges or closes.
- [ ] `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`,
      `cargo test --workspace` and `cargo deny check` pass.

*(On the move from the engine: its criteria for the engine's book, skill
pack and guides were dropped, as Shuyi Crew has none of them, and its
`run-gates` line became Shuyi Crew's checks.)*

## Tests required

- Unit: `land_steps` for each case.
- Integration: a temporary repository with a golden and a version
  constant; each acceptance case.

## Completion notes
