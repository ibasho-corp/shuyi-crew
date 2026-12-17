---
id: "3720"
title: "An item whose blocker is doubted runs stacked on the blocker's branch, rebased when the blocker changes, instead of waiting"
type: feature
milestone: "Engine: studio"
tier: 2
model: opus-5.5 / gpt-6.1-sol
effort: high
status: todo
blocked_by: ["engine#3570", "3703", "3704", "engine#3758"]
nick_input: none
completed:
---

# 3720 — Stacking on a doubted blocker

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

3570 reports a blocker that may be false (the 2027 audit found 2 of
those, and 82 missing blockers). A report alone still makes the blocked
item wait. Where the user's level lets the agent decide technical
questions, the item can start on top of its blocker's branch instead:
if the blocker was right, nothing is lost; if it changes, the item is
rebased. The edge stays hard and is marked doubted (`Item::doubted`);
the planner never deletes it (ADR-0187 §2).

**From 3570 (done):** `cargo xtask tickets doubt [NNNN] [--json]`,
`crates/xtask/src/tickets/doubt.rs`. A doubted edge is a `Doubt` of
kind `BlockerMayBeFalse` (JSON `blocker-may-be-false`), `tickets`
`[blocked, blocker]`, its `evidence` the line to keep. On `main` the day
it landed it doubted one edge, 3325 on 3079, and that one was wrong: the
order is ADR-0136's. Shuyi Crew reads it only through the `doubts`
command a project's `shuyi-crew.ron` names (the engine's profile names
`cargo xtask tickets doubt --json`), never the engine's code.

## Nick input

None.

## Scope

**Touches:** `crates/shuyi-crew/src/stack.rs`, `crates/shuyi-crew/src/watch.rs`, `crates/shuyi-crew/src/land.rs`, `crates/shuyi-crew-plan/src/land.rs`, `crates/shuyi-crew/src/config.rs`, `crates/shuyi-crew/src/main.rs`, `crates/shuyi-crew/src/store.rs`, `crates/shuyi-crew/schemas/journal-event.v1.json`, `.claude/skills/conduct/SKILL.md`, `docs/stacking.md`, `docs/land.md`, `docs/shuyi-crew-ron.md`, `crates/shuyi-crew/tests/stack.rs`

**In:**
- `shuyi-crew stack <item> --on <blocker>`: a branch from the blocker's
  live branch, a `stacked` journal event, the edge kept hard and marked
  `doubted` with the evidence of the project's `doubts` command (3570's,
  for the engine). Both marks are live state, in the
  journal, never in the item's file (ADR-0187 §1); `stack` changes
  state, so it takes `--ack <digest>` (ADR-0187 §4).
- The watcher (3703) rebases a stacked item when its base moves; a
  conflicting rebase pauses the item with a journal event.
- `land` (3704) refuses a stacked item before its base lands.
- Routing: at engineer level, stacking is a question; at the other
  levels, the agent decides and logs it.

**Out (do not do):**
- Deleting or editing a doubted `blocked_by` line: a ticket-only change
  by a session that agrees.

**Estimated size:** about 800 lines (code 350, tests 350, docs 100).

## Implementation steps

1. `stack` and its event.
2. Rebase on base move, in the watcher.
3. The land refusal; the routing row; Shuyi Crew's conduct skill (3708).

## Acceptance criteria

- [ ] A stacked item's branch starts from its blocker's branch, and the
      journal records why.
- [ ] A new commit on the blocker rebases the stacked item within one
      watch interval.
- [ ] Landing a stacked item before its base is refused, naming the base.
- [ ] `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`,
      `cargo test --workspace` and `cargo deny check` pass.

*(On the move from the engine: its criteria for the engine's book, skill
pack and guides were dropped, as Shuyi Crew has none of them, and its
`run-gates` line became Shuyi Crew's checks.)*

## Tests required

- Integration: two worktrees of a temporary repository; each case above.

## Completion notes
