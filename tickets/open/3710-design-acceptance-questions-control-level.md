---
id: "3710"
title: "A game has a design brief, a validation contract tied to engine checks, a question queue and a control level in shuyi-crew.ron"
type: feature
milestone: "Engine: studio"
tier: 2
model: opus-5.6 / gpt-6.1-sol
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

**From 3721 (done)** (`docs/research/3721-harness-plugins.md`, §10
item 5): Shuyi Studio's pane shows the level in force. **Either order
with 0045:** if 0045 is done, fill its pane snapshot's `level` from
`direction:`'s `control` (`director` when it has none); if not, nothing
to do (0045 reads it).

**Amended on 2026-12-15** after Nick's merge-order note ("if the CI is
green, I merge what I want", Nick, 2026-12-15): the levels also say
which green pull requests land without the user. 0054 adds that as
`direction:`'s `review`, which takes `control`'s value when left out,
and is blocked by this ticket. This ticket adds no `review` field; its
page on `direction:` says the level also sets the default review, and
points at 0054.

## Nick input

None. Nick chose four levels on 2026-11-28 (`docs/decisions.md`, *the
north star*): `engineer`, `designer`, `director` and `one-shot`.

## Scope

**Touches:** `crates/shuyi-crew/src/design.rs`, `crates/shuyi-crew/src/check.rs`, `crates/shuyi-crew/src/config.rs`, `docs/shuyi-crew-ron.md`, `docs/design-files.md`, `crates/shuyi-crew/tests/design.rs`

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
- `direction:` in `shuyi-crew.ron`: `control` (the levels Nick chose),
  `overrides` per area, `batch`, `default_after`, `floor`, and the
  planner's `hold_at`, `hold_lift` and `speculate_from` (ADR-0187 §2;
  defaults 500, 3000 of the base rate, and 300, in permille).
- `director` is the recommended control level: most users check in on
  heavy design work only, never on technical choices
  (`docs/decisions.md`, 2026-12-02). A `shuyi-crew.ron` with no
  `control` takes `director`. Asking the level in `shuyi new` is the
  engine's half (step 4).
- `shuyi-crew check` (3709) validates all five.

**Out (do not do):**
- Routing and asking: 3712. The done veto: 3714. Which green pull
  requests land without the user (`direction:`'s `review`): 0054.
- An `Invariant(name, bound)` check calling `engine#3738`'s
  `check_invariant` on a game's rules crate: it lives in `shuyi-core`,
  an engine crate Shuyi Crew may not depend on (`AGENTS.md`, rule 4).
- The engine's half: `shuyi new` asking the control level and writing
  the folders, and `shuyi check` validating them, asked of the engine
  as a request (step 4); this ticket edits no engine file.

**Estimated size:** about 1,450 lines (code 670, tests 560, docs 220).

## Implementation steps

1. The four formats and their schemas (the engine's format golden
   table is the engine's, not Shuyi Crew's).
2. `shuyi-crew.ron`'s `direction:` field.
3. `shuyi-crew check`; a page for each format in Shuyi Crew's `docs/`
   (the engine's skill pack and book are not Shuyi Crew's). The page
   on `direction:` says the control level is also the default review
   level (0054).
4. File the engine's half as a request (Shuyi Engine's `AGENTS.md`, *Sibling
   repositories*) once the `design/` formats and the `direction:` field
   are settled: `shuyi new` writes these folders and `shuyi-crew.ron`
   when asked, and `shuyi check` lints them.

## Acceptance criteria

- [ ] A `design/accept/` entry with an unknown check kind fails, naming it.
- [ ] A question with no recommendation fails.
- [ ] An assumption naming an item that doesn't exist fails.
- [ ] A `shuyi-crew.ron` with no `control` reads as `director`.
- [ ] `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`,
      `cargo test --workspace` and `cargo deny check` pass.

*(On the move from the engine: its criteria for the engine's book, skill
pack and guides were dropped, as Shuyi Crew has none of them, and its
`run-gates` line became Shuyi Crew's checks.)*

## Tests required

- Unit: each format's errors.
- Integration: a temporary repository's `shuyi-crew.ron` with each
  level, then `shuyi-crew check`.

## Completion notes
