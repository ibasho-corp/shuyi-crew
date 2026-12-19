---
id: "0111"
title: "shuyi-crew init writes a game's shuyi-crew.ron, so Shuyi Crew plans a game's work items with no file written by hand"
type: feature
milestone: "Engine: studio"
model: opus-5.5 / gpt-6.1-sol
effort: medium
status: in-progress
blocked_by: []
nick_input: none
completed:
---

# 0111 — shuyi-crew init writes a game's shuyi-crew.ron

## Context

3709 gave a game its work items (`work/W-NNNN.md`) and decisions
(`decisions/D-NNNN.ron`), and `shuyi-crew new`, `list`, `ready` and
`check` for them (`docs/game-items.md`). Its step 4 asked Shuyi Engine
for `shuyi new` to write these folders and a `shuyi-crew.ron`. The
engine's ADR-0214 (Shuyi Crew is required to develop the engine, and
optional to use it) forbids that: `cargo xtask check-siblings` fails a
template `shuyi new` writes that names Shuyi Crew. So engine#4049 gives
a new game only the two folders and their READMEs, and a game's
`shuyi-crew.ron` is Shuyi Crew's to write. Without one, every
`shuyi-crew` command in a game says "nothing to do" and exits 0, so
today a game's user writes the file by hand.

A game's `shuyi-crew.ron` needs every command version 1 requires
(`docs/shuyi-crew-ron.md`): `items` is `shuyi-crew ready` (3709), and
`items_none` its line. `footprint` and `conflicts` have no game command
yet: an item's `touches` is its footprint, and two items conflict when
their `touches` overlap (engine#3711's `shuyi footprint --json` maps a
game's work to its asset graph later; it is not needed here).

## Nick input

None.

## Scope

**Touches:** `crates/shuyi-crew/src/main.rs`, `crates/shuyi-crew/src/game.rs`, `crates/shuyi-crew/src/game_cmd.rs`, `docs/game-items.md`, `docs/shuyi-crew-ron.md`, `crates/shuyi-crew/tests/game.rs`

**In:**
- `shuyi-crew init game`: in a folder with no `shuyi-crew.ron`, writes
  one whose commands are Shuyi Crew's own game commands, and the
  `work/` and `decisions/` folders when they aren't there; refuses (exit
  1, writing nothing) when a `shuyi-crew.ron` is there. It is the one
  subcommand that runs without a `shuyi-crew.ron`.
- The game commands that file names for `footprint` and `conflicts`: an
  item's footprint from its `touches` (`work/W-NNNN.md` itself
  included), as the JSON `footprint` reads; two items' conflicts by
  overlapping `touches` (the planner's glob match), as the JSON
  `conflicts` reads.
- `checks`: left `[]` with a comment saying a game names its own (its
  build and tests), since Shuyi Crew knows no game's commands.

**Out (do not do):**
- Anything in Shuyi Engine (engine#4049 has the folders' READMEs).
- `direction:` and the control level: 3710.
- An asset-graph footprint: engine#3711.

## Implementation steps

1. Read the JSON `footprint` and `conflicts` take
   (`docs/shuyi-crew-ron.md`, `crates/shuyi-crew/src/plan.rs`) and add
   the two game commands under names that don't clash with
   `footprint`/`conflicts`, which run the project's.
2. `init game`, dispatched before the `shuyi-crew.ron` is read.
3. `docs/game-items.md`'s last section names `init game` in place of the
   hand-written example.

## Acceptance criteria

- [ ] In a temporary repository with no `shuyi-crew.ron`, `shuyi-crew
      init game`, then `new work` twice with overlapping `touches`, then
      `plan` holds the second item off the first's wave on a conflict.
- [ ] A second `init game` refuses and leaves the file as it was.
- [ ] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- Unit: the footprint of an item, two items' conflicts.
- Integration: the first two acceptance criteria.

## Completion notes
