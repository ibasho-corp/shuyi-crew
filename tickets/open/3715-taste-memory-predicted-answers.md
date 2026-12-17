---
id: "3715"
title: "Taste memory: the agent writes its predicted answer before each question, scores it, and stops asking a class it keeps predicting right"
type: feature
milestone: "Engine: studio"
tier: 2
model: opus-5.5 / gpt-6.1-sol
effort: medium
status: todo
blocked_by: ["3712", "engine#3758"]
nick_input: none
completed:
---

# 3715 — Taste memory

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

No product the study found learns a user's taste. Forced questions annoy
users (Cursor's forum). Recording each answer verbatim beside the
prediction made before asking makes "ask less" auditable data, not a
model's whim.

**Either order with 0028:** if 0028 is done, the writer of
`design/taste.ron` calls its credential check on each answer it keeps
verbatim; if not, 0028 adds the call.

## Nick input

None.

## Scope

**Touches:** `crates/shuyi-crew-plan/src/taste.rs`, `crates/shuyi-crew-plan/src/route.rs`, `crates/shuyi-crew-plan/src/lib.rs`, `crates/shuyi-crew/src/design.rs`, `crates/shuyi-crew/src/check.rs`, `.claude/skills/conduct/SKILL.md`, `docs/taste.md`

**In:**
- `design/taste.ron`: rules with the decisions they came from, a
  strength and a scope.
- Each question stores its predicted answer before it is shown; each
  answer is scored.
- A class whose last 10 predictions matched at least 8 moves from
  `AskBatched` to `AssumeAndTell`, and the user is told in one line how
  to undo it. An override moves it back. The switch never moves a
  `divergence: large` decision (asked at every level that asks its
  class, and at `director` for feel and look-and-sound, 3712) nor the
  floor: those stay asked however well they are predicted.
- Contradictions are asked, never resolved silently.

**Out (do not do):**
- Learning from anything but answers and the user's own edits.

## Implementation steps

1. The format and its lint.
2. The score and the class switch in `shuyi-crew-plan`, pure.
3. The wording in Shuyi Crew's own conductor skill (in its
   `.claude/skills/`; the engine's `shuyi-conduct` is not edited).

## Acceptance criteria

- [ ] After 8 matches of 10 in a class, the next question of it is
      assumed and told.
- [ ] One override sends the class back to asking.
- [ ] After 10 matches of 10 in feel at director, a feel decision with
      `divergence: large` is still asked.
- [ ] `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`,
      `cargo test --workspace` and `cargo deny check` pass.

*(On the move from the engine: its criteria for the engine's book, skill
pack and guides were dropped, as Shuyi Crew has none of them, and its
`run-gates` line became Shuyi Crew's checks.)*

## Tests required

- Unit: the score, the threshold's edge, the override.

## Completion notes
