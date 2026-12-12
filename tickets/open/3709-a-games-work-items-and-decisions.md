---
id: "3709"
title: "A new game has work items and decisions as one file per entry, and shuyi check lints them"
type: feature
milestone: "Engine: studio"
tier: 2
model: opus-5.5 / gpt-6.1-sol
effort: high
status: todo
blocked_by: ["3701", "3703", "engine#3758"]
nick_input: none
completed:
---

# 3709 — A game's work items and decisions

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

A game made with Shuyi gets no tickets, roadmap or ticket tools today
(`templates/shuyi-default/base` ships `AGENTS.md`, skills and hooks, not
the process). With no work items there is nothing to put in a graph.
The engine's ticket format is the model (the conductor, 3708, runs the engine's own tickets, which the game path doesn't wait for); one file
per entry so parallel work adds files instead of editing a list.

**Either order with 3733:** if 3733 is done, the item format has its
`agents:` field, checked by `shuyi check`; if not, nothing to do (3733
adds it).

## Nick input

None.

## Scope

**In:**
- `work/W-NNNN.md` (frontmatter: `id`, `title`, `blocked_by`, `touches`,
  `assumes`, `rank`, `model`, `effort`, and `done:`, which only the
  item's own landing writes; body: why, steps). No other status field:
  claimed, running, held and the rest are live state in the journal,
  the claims and the refs, never in a tracked file (ADR-0187 §1).
- `decisions/D-NNNN.ron` (the words verbatim, by whom, the rule, scope,
  `supersedes`, `standing`, `provisional`).
- `shuyi work new|list|ready` for a game, ids reserved as 3564 does
  (`refs/shuyi-crew/ids/<kind>/<n>` by compare-and-swap, with
  `git update-ref` when the game has no remote, ADR-0187 §1).
- `shuyi check` lints both: unique ids, cycles (`shuyi_work::check`),
  dangling `assumes`, a superseded decision still standing.
- The template ships empty folders with a README each; the code is in
  the engine (`cargo xtask template-lines --check`).

**Out (do not do):**
- Design, questions and the control level: 3710.

**Estimated size:** about 1,200 lines (code 550, tests 450, docs 200).

**Split:** past 1,000 lines, split off `decisions/` into a new ticket.

## Implementation steps

1. Formats and their schemas (ADR-0007: text is the source of truth).
2. The commands; the lint in `shuyi check`.
3. Template folders; skills; book.

## Acceptance criteria

- [ ] `shuyi new` makes a game with `work/` and `decisions/`.
- [ ] A cycle between two items fails `shuyi check`, naming both.
- [ ] `template-lines --check` passes.
- [ ] `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`,
      `cargo test --workspace` and `cargo deny check` pass.

*(On the move from the engine: its criteria for the engine's book, skill
pack and guides were dropped, as Shuyi Crew has none of them, and its
`run-gates` line became Shuyi Crew's checks.)*

## Tests required

- Unit: parsing and each lint; a format fixture row in the golden table.
- Integration: `shuyi new` then `shuyi check`.

## Completion notes
