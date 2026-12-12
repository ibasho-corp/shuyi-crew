---
id: "3710"
title: "A game has a design brief, a validation contract tied to engine checks, a question queue and a control level in shuyi.ron"
type: feature
milestone: "Engine: studio"
tier: 2
model: opus-5.5 / gpt-6.1-sol
effort: high
status: todo
blocked_by: ["3709", "engine#3758"]
nick_input: none
completed:
---

# 3710 — Design, acceptance, questions and the control level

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

Kiro and Spec Kit keep intent in files; Factory writes a validation
contract before any feature. For a game, acceptance can be the engine's
own checks: scene checks, playtest bands, perf budgets, target fit. What
can't be checked is a `Human` check, owned by the user. The control
level is one setting named by role: Replit's numbered Low-to-Max dial
left users unsure what it changed, and Replit has since removed it (the
study's control report, from Replit's changelog and forum).

## Nick input

None. Nick chose four levels on 2026-11-28 (`docs/decisions.md`, *the
north star*): `engineer`, `designer`, `director` and `one-shot`.

## Scope

**In:**
- `design/brief.ron` (pitch, audience, pillars with ids, out of scope).
- `design/accept/<owner>.ron`, one file per item or pillar, so parallel
  items add files instead of editing one list (ADR-0187 §1); an item's
  own branch writes only its own file. Each entry is `(id, says, check)`,
  `check` one of `Scene`, `Playtest(bot, band)`, `Perf(target, budget)`,
  `Target`, `Replay`, `Human(clip, by)`.
- `design/questions/Q-NNNN.ron`: class, options with costs, the
  recommendation, the predicted answer, the assumption in force, what
  waits on it.
- `design/assumptions/A-NNNN.ron`: what the agent assumed without asking,
  its class, the items built on it, and how much would change if the user
  disagreed (`small`, `some`, `large`); the one-shot end list and the
  designer's milestone list are read from here.
- `direction:` in `shuyi.ron`: `control` (the levels Nick chose),
  `overrides` per area, `batch`, `default_after`, `floor`, and the
  planner's `hold_at`, `hold_lift` and `speculate_from` (ADR-0187 §2;
  defaults 500, 3000 of the base rate, and 300, in permille).
- `shuyi new` asks the control level first, with `director` as the
  recommended answer: most users check in on heavy design work only,
  never on technical choices (`docs/decisions.md`, 2026-12-02). A run
  with no answer (`--yes`) takes `director`. **Either order with 3437:**
  if 3437 is done, ask it by elicitation with the other questions; if
  not, ask it in `--questions --json`, and 3437 asks it with the rest.
- `shuyi check` validates all five.
- **Either order with 3738:** if 3738 is done, add an
  `Invariant(name, bound)` check that calls its `check_invariant` on a
  predicate the game's rules crate exports (`pub fn
  invariant_<name>(state: &State) -> bool`). If not, nothing to do
  (3738 adds it).

**Out (do not do):**
- Routing and asking: 3712. The done veto: 3714.

**Estimated size:** about 1,450 lines (code 670, tests 560, docs 220).

**Split:** past 1,000 lines, split off `questions/` and `assumptions/`
into a new ticket.

## Implementation steps

1. The four formats, their schemas and golden rows.
2. `shuyi new`'s question and `shuyi.ron`'s field.
3. `shuyi check`; skills; book.

## Acceptance criteria

- [ ] A `design/accept/` entry with an unknown check kind fails, naming it.
- [ ] A question with no recommendation fails.
- [ ] An assumption naming an item that doesn't exist fails.
- [ ] `shuyi new --questions --json` lists the control level first.
- [ ] `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`,
      `cargo test --workspace` and `cargo deny check` pass.

*(On the move from the engine: its criteria for the engine's book, skill
pack and guides were dropped, as Shuyi Crew has none of them, and its
`run-gates` line became Shuyi Crew's checks.)*

## Tests required

- Unit: each format's errors; golden rows.
- Integration: `shuyi new` with each level, then `shuyi check`.

## Completion notes
