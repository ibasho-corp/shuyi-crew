---
id: "3706"
title: "shuyi-crew context builds a budgeted pack for one item, and an item whose pack can't fit must be split"
type: feature
milestone: "Engine: studio"
tier: 2
model: opus-5.5 / gpt-6.1-sol
effort: high
status: todo
blocked_by: ["3705", "engine#3513", "engine#3758"]
nick_input: none
completed:
---

# 3706 — Context packs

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

An engine ticket starts with about 50k tokens of reading
(`engine#3513`). A worker given a pack instead gets what its item needs
and the decisions that bind it (Cognition's point: sub-agents need the
decisions, not only the task). If the pack can't fit its budget, the item is too big; that
rule is what keeps a worker from ever needing compaction.

## Nick input

None.

## Scope

**In:**
- `shuyi-crew context <item> --budget BYTES [--since DIGEST]` (24,576
  bytes by default, ADR-0187 §4), in this fixed section order: the item
  and its acceptance; standing rules (3705's charter); the decisions
  governing its paths; the footprint's files as outlines (items and line
  ranges); docs hits at the pinned revision; the last journal events on
  its resources; a closing block restating the goal, the acceptance and
  the standing rules. Each section has a digest and a ref to its whole.
  A section of the project's own comes from a command its
  `shuyi-crew.ron` names, its output taken as given, never from parsing
  the project's files (`AGENTS.md`, rule 4): for the engine, `shuyi
  docs` for the docs hits, and engine commands over `engine#3516`'s
  `Governs:` lines and its rustdoc index for the decisions and the
  outlines. A project that names no command for a section gets the
  section's paths only.
- The engine's half: the commands it lacks for those sections are asked
  of the engine as a request (Shuyi Engine's `AGENTS.md`, *Sibling repositories*) when
  this ticket needs them.
- Over budget: an error naming each section's size and "split the item".
- The pack prints the standing rules verbatim, so it issues the worker's
  charter read id (`--as <worker>`, 3705, ADR-0187 §4) in its closing
  block. A `--since` pack that leaves the rules out issues no id.
- *(Cut on the move: the change to the engine's `work-ticket` skill, §0
  and §1. A worker Shuyi Crew starts gets the pack in place of the
  reading list (3708); `engine#3513`'s budget caps the pack's fixed
  part.)*

**Out (do not do):**
- Running workers: 3708.

**Estimated size:** about 1,200 lines (code 550, tests 450, docs 200).

**Split:** past 1,000 lines, split off the outlines into a new ticket and
list footprint paths only.

## Implementation steps

1. The pack as a pure function of gathered inputs, with a fixed section
   order and a cut order.
2. The gatherers in `shuyi-crew`, each running the project's command.
3. Docs.

## Acceptance criteria

- [ ] A pack for an open engine ticket, through the engine's profile,
      fits 24,576 bytes and holds its standing rules and governing
      decisions.
- [ ] A pack whose fixed sections exceed the budget fails, naming each
      section's size.
- [ ] `--since` returns only changed sections, and issues no read id
      when it leaves the standing rules out.
- [ ] `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`,
      `cargo test --workspace` and `cargo deny check` pass.

*(On the move from the engine: its criteria for the engine's book, skill
pack and guides were dropped, as Shuyi Crew has none of them, and its
`run-gates` line became Shuyi Crew's checks.)*

## Tests required

- Unit: the cut order; the over-budget error; `--since`.
- Snapshot: a pack for a fixed item.

## Completion notes
