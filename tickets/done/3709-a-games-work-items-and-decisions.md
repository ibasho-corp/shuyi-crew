---
id: "3709"
title: "A game has work items and decisions as one file per entry, and shuyi-crew check lints them"
type: feature
milestone: "Engine: studio"
tier: 2
model: opus-5.5 / gpt-6.1-sol
effort: high
status: done
blocked_by: ["3701", "3703", "engine#3758"]
nick_input: none
completed: 2026-12-19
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

**Either order with `engine#3733`:** the item format has an `agents:`
field, the key `engine#3733` gives the engine's tickets (the cap it feeds
is this repository's 0003), checked by `shuyi-crew check`; `engine#3733`
no longer edits this format, so this ticket adds it whichever lands
first.

## Nick input

None.

## Scope

**Touches:** `crates/shuyi-crew/src/game.rs`, `crates/shuyi-crew/src/check.rs`, `crates/shuyi-crew/src/ids.rs`, `crates/shuyi-crew/src/main.rs`, `docs/game-items.md`, `crates/shuyi-crew/tests/game.rs`

**In:**
- `work/W-NNNN.md` (frontmatter: `id`, `title`, `blocked_by`, `touches`,
  `assumes`, `rank`, `model`, `effort`, and `done:`, which only the
  item's own landing writes; body: why, steps). No other status field:
  claimed, running, held and the rest are live state in the journal,
  the claims and the refs, never in a tracked file (ADR-0187 §1).
- `decisions/D-NNNN.ron` (the words verbatim, by whom, the rule, scope,
  `supersedes`, `standing`, `provisional`).
- `shuyi-crew new|list|ready` for a game, ids reserved as 3564 does
  (`refs/shuyi-crew/ids/<kind>/<n>` by compare-and-swap, with
  `git update-ref` when the game has no remote, ADR-0187 §1).
- `shuyi-crew check` lints both: unique ids, cycles
  (`shuyi_crew_plan::check`), dangling `assumes`, a superseded decision
  still standing.

**Out (do not do):**
- Design, questions and the control level: 3710.
- The engine's half: `shuyi new` writing the folders, the template's
  READMEs and `shuyi check` linting them are the engine's, asked of it
  as a request (step 4); this ticket edits no engine file.

**Estimated size:** about 1,200 lines (code 550, tests 450, docs 200).

## Implementation steps

1. Formats and their schemas (ADR-0007: text is the source of truth).
2. The commands; the lint, `shuyi-crew check`.
3. A page for each format in Shuyi Crew's `docs/` (the engine's
   template folders, skill pack and book are not Shuyi Crew's).
4. File the engine's half as a request (Shuyi Engine's `AGENTS.md`, *Sibling
   repositories*) once the `work/` and `decisions/` formats are
   settled: `shuyi new` writes these folders and `shuyi-crew.ron` when
   asked, and `shuyi check` lints them.

## Acceptance criteria

- [x] A cycle between two items fails `shuyi-crew check`, naming both.
- [x] `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`,
      `cargo test --workspace` and `cargo deny check` pass.

*(On the move from the engine: its criteria for the engine's book, skill
pack and guides were dropped, as Shuyi Crew has none of them, and its
`run-gates` line became Shuyi Crew's checks.)*

## Tests required

- Unit: parsing and each lint (the engine's format golden table is the
  engine's, not Shuyi Crew's).
- Integration: `shuyi-crew new` then `shuyi-crew check`, in a temporary
  repository.

## Completion notes

- **Done.** `crates/shuyi-crew/src/game.rs` holds both formats, their
  parsers and writers, the lint and `ready`; `game_cmd.rs` the commands
  `new work <title>`, `new decision <rule> --by <who> --words <said>`,
  `list`, `ready` and `check`. A new entry's id is reserved by the ids
  library (0034) as kind `work` or `decision`, four digits, its paths
  read by `game::id_of` (`id.rs`'s `game_origin`): local refs in a game
  with no remote. The lint is `shuyi_crew_plan::check` (cycles, unknown
  blockers, dangling `assumes`, `agents: 0`) plus this module's: a file
  that doesn't read or is misnamed, an id that isn't its file's, two
  entries with one id, an empty title, rule, `words` or `by`, a dangling
  `supersedes`, a superseded decision still standing. Each code is in
  `docs/game-items.md`; README and CHANGELOG name them.
- **Choices a reader wouldn't expect.** The commands live in
  `game_cmd.rs`, not a new `check.rs` (the binary's modules are named
  by command group, as `id.rs` and `fix_cmd.rs` are), and `ids.rs` is
  unchanged: its `ByPath` and `GitOrigin` took the game's kinds as they
  were. The item format adds `agents:` (the field `engine#3733` gives the
  engine's tickets), as Context says. `blocked_by` takes `W-NNNN` ids
  only. The game's commands need a `shuyi-crew.ron`, as every subcommand
  does.
- **Step 4, the engine's half**, is filed as engine#4049
  (ibasho-corp/shuyi-engine#1069), narrower than this ticket asked: the
  engine's ADR-0214 (2026-12-12) has `check-siblings` fail a template
  `shuyi new` writes that names Shuyi Crew, so `shuyi new` gives a game
  only `work/` and `decisions/` with READMEs saying the formats, and
  `shuyi check` lints nothing of them (`shuyi-crew check` does). Writing
  a game's `shuyi-crew.ron` moved to this repository, ticket 0111.
- Coordinated: told 0109 (`local_a52a14e0-c898-4a55-94d4-ee30d014f3e0`)
  before the first edit.

Follow-ups: 0111 (`shuyi-crew init game` writes a game's
`shuyi-crew.ron`, with game commands for `footprint` and `conflicts`);
engine#4049 (the folders and READMEs in `shuyi new`).
