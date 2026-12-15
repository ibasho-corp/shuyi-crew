---
id: "3706"
title: "shuyi-crew context builds a budgeted pack for one item, says what it cut, and warns when the item's fixed part is over budget"
type: feature
milestone: First release
tier: 2
model: opus-5.5 / gpt-6.1-sol
effort: high
status: done
blocked_by: ["3705", "engine#3513", "engine#3758"]
nick_input: none
completed: 2026-12-14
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
decisions, not only the task).

Amended on 2026-12-13 after "Unhobbling agent harnesses" (claude.dev
blog, 2026-12-08). A pack doesn't bound a session's context: the worker
still reads files and runs builds, and their output dwarfs the pack. A
fixed refusal that forces a split makes items smaller than the work
needs, on a number nobody has measured. So an over-budget fixed part is
a warning, and the pack tells the worker what it cut and to read
further as it needs.
A second pass the same day, against the post's prompt-audit and
harness-audit docs, corrected three things. The prompt-audit keep list
allows one end-of-prompt recap of key constraints (only scattered
duplication is cruft), so the closing block that restates the goal,
the acceptance and the standing rules stays, and removing it is a 3717
arm, changed only on its result. Showing the worker "N of B bytes"
reads as a context budget it should respect, when B bounds only the
generator (H3, a budget shown to the agent), so the byte count goes to
the conductor and the evals instead. And no current 3717 arm measures
over-budget items: its third arm compares packs with the full reading
list. A refusal therefore needs an arm of its own.

## Nick input

None.

## Scope

**In:**
- `shuyi-crew context <item> --budget BYTES [--since DIGEST]` (24,576
  bytes by default, ADR-0187 §4), in this fixed section order: the item
  and its acceptance; standing rules (3705's charter); the decisions
  governing its paths; the footprint's files as outlines (items and line
  ranges); docs hits at the pinned revision; the last journal events on
  its resources; a closing block restating the goal, the acceptance
  and the standing rules once, with the charter read id and "cut:
  <sections, with refs>; read further as you need". Each section has a
  digest and a ref to its whole. The pack's byte count against its
  budget goes in `--json` and on stderr, for the conductor, 3717 and
  3742's prompt-size measure, never in the pack the worker reads.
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
- Over budget: the cut order drops the outlines, docs and journal
  sections first. A fixed part (the item, its acceptance and the
  standing rules) that is still over is a warning naming each section's
  size, and the pack is still printed. No current 3717 arm measures
  over-budget items (its third arm compares packs with the full reading
  list), so a refusal ("split the item") needs a new arm, split against
  unsplit over-budget items, in a ticket of its own, and is built only
  on its result.
- The pack prints the standing rules verbatim, so it issues the worker's
  charter read id (`--as <worker>`, 3705, ADR-0187 §4) in its closing
  block. The rules always print, whatever is cut. A `--since` pack that leaves the rules out issues no id.
- *(Cut on the move: the change to the engine's `work-ticket` skill, §0
  and §1. A worker Shuyi Crew starts gets the pack in place of the
  reading list (3708); `engine#3513`'s budget is the target the
  over-budget warning reports against, not a cap.)*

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

- [ ] ~~A pack for an open engine ticket, through the engine's profile,
      fits 24,576 bytes and holds its standing rules and governing
      decisions.~~ (not done in full: moved to 0041. It fits and holds
      its governing decisions, from the engine's `adrs-for`, and the
      nightly job checks both; the engine has no standing-rules command
      short enough to print, so its profile names no charter)
- [x] A pack whose fixed sections exceed the budget prints, exits 0, and
      warns naming each section's size.
- [x] A pack that cut sections names each one with its ref in the
      closing block; the pack's byte count against the budget is in
      `--json` and on stderr, and not in the pack's text.
- [x] The closing block restates the goal, the acceptance and the
      standing rules once. Removing it is an arm of 3717 (score and
      cost), changed only on that round's result; the completion notes
      say whether one ran.
- [x] `--since` returns only changed sections, and issues no read id
      when it leaves the standing rules out.
- [x] `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`,
      `cargo test --workspace` and `cargo deny check` pass.

*(On the move from the engine: its criteria for the engine's book, skill
pack and guides were dropped, as Shuyi Crew has none of them, and its
`run-gates` line became Shuyi Crew's checks.)*

## Tests required

- Unit: the cut order; the over-budget warning; the closing block's
  restatement and cut list; the byte count only in `--json`;
  `--since`.
- Snapshot: a pack for a fixed item.

## Completion notes

Done. `shuyi-crew context <item> [--budget] [--since] [--as] [--json]`
and `context <item> --section <name>` (`docs/context.md`).

- **The pure part is the planner's.** `shuyi-crew-plan` gains `pack`:
  the fixed section order (item, rules, decisions, outlines, docs,
  journal, then the closing block), the cut order (outlines, docs,
  journal, decisions, each from its end a line at a time; a section cut
  to no line is left out), the over-budget warning naming each section's
  size, and the closing block. `pack_digest` and `read_since` make the
  pack's digest (`pack:` and each section's short digest), so `--since`
  needs no stored state. No clock, no float; it still builds without
  `std`.
- **The program's part.** `shuyi-crew.ron` gains an optional `context`
  block: `item` (JSON, `docs/schemas/item.v1.json`, `{id}` required),
  `decisions`, `outlines` and `docs` (text, taken as given; the paths on
  standard input and double-quoted in `{paths}`). A section without its
  command gets the paths only. The journal section is the store's: the
  last 20 events on the item, its branches and its resources, newest
  first. The pack issues a read id through `charter::issue` (split out
  of `charter`), never when `--since` leaves the rules out. The byte
  count goes on standard error and in `--json`
  (`crates/shuyi-crew/schemas/context.v1.json`), never in the text.
- **The engine.** Its profile names `context.decisions` as `cargo
  xtask adrs-for {paths}`. On engine ticket 3967 (its `main` of
  2026-12-14, in a local clone) the pack was 12,396 of 24,576 bytes,
  with ten ADRs and their changes; with the 94 KB standing-rules page as
  its charter, 102,247 bytes and the warning, which `docs/context.md`
  quotes. The nightly job now packs the first ready engine ticket and
  fails when it is over the budget or has no decisions from `adrs-for`.
  The item, a short standing-rules command, the outlines and the docs
  are the engine's half, left to 0041 (filing the request, then naming
  them in the profile).
- **Deviations.** The closing block restates the standing rules by
  their ids, not their lines: the rules are printed whole above and
  never cut, and a second copy of the engine's 557 rules cost 60 KB.
  The goal and the acceptance are restated whole. No 3717 round ran:
  whether the closing block earns its bytes is still that arm's.
  `--section <name>` was added so each section's ref prints its whole.
  `--since` takes the pack's digest, its six section digests in one
  token, rather than a digest the store would have to keep. The *Split*
  line (past 1,000 lines, split off the outlines) wasn't applied: the
  outlines cost one field and one match arm here, since the engine
  builds them; the size is the tests, the JSON schema and the snapshot.
- **Tests.** Unit (the planner): the cut order, the over-budget warning,
  the closing block's restatement and cut list, the byte count never in
  the text, a `--since` pack without the rules, the digest. Fixture
  projects (`tests/context.rs`): the pack fits and its read id is
  accepted by `claim`, a fixed part over the budget exits 0 and warns,
  cuts are named with refs and the count is only in `--json` and on
  standard error, `--since`, paths only, `{paths}` and standard input,
  and the snapshot `tests/golden/context-0001.txt`.

Follow-ups: 0041 (the engine's packs get its ticket, its standing
rules, outlines and docs, through commands the engine is asked for).
