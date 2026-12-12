---
id: "3714"
title: "An item is done only with evidence for each acceptance line, a fresh validator plays each milestone and files fix items, and an engine ticket's boxes get the same check"
type: feature
milestone: "Engine: studio"
tier: 2
model: opus-5.5 / gpt-6.1-sol
effort: high
status: todo
blocked_by: ["3710", "3704", "engine#3758"]
nick_input: none
completed:
---

# 3714 — The done veto and the validator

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

The strongest pattern in the study is a verifier separate from the
builder: Factory's fresh validators, Roblox's playtester. Factory still
spent 34% of its work on fixes, found that way. Shuyi can do it
reproducibly: a playtest band over fixed seeds gives the same answer
every time, and a failure is a replay id and a tick, not a screenshot.

## Nick input

None.

## Scope

**In:**
- `shuyi work done <item>`: runs the item's acceptance lines (its files
  in `design/accept/`, one per item or pillar, ADR-0187 §1) in its
  worktree; refuses without passing evidence for each; records each
  result's ref in the journal. `Human` lines go to the question queue.
- A validator role in `shuyi-conduct`: after a milestone, a fresh worker
  gets the brief and `design/accept/` only, never the builders'
  transcripts, plays through `playtest` and `replay`, and files fix
  items with the replay and tick.
- Failures reported per level: the engineer gets the error; the designer
  gets "I can't make X work as described; here are two cheaper
  versions"; one-shot gets the end list.
- **The engine's validator** (`docs/decisions.md`, 2026-12-02: the
  studio's layers serve the engine too): an engine skill
  `.claude/skills/validate-ticket/` with its loader. A fresh worker gets
  the ticket, its PR's diff and its CI results, never the builder's
  chat. For each acceptance box it names the evidence (a test by name, a
  CI job, a line of the diff) or says there is none. A box ticked with
  no evidence becomes one PR comment naming it; a defect found becomes a
  fix ticket (`write-ticket`). A person runs it on any PR; a conductor
  runs it on an item before landing it.
- **From 2925** (`docs/research/2925-skills-as-glue.md`, rows 51 and 53–56;
  `docs/decisions.md`, 2026-12-03), the validator's habits:
  - a defect counts only when the validator ran something that
    shows it (a failing test, a reproduction, a contradicting
    output); its report splits into blocking, with that run and a
    brief a retry worker can act on, and backlog;
  - it flags a test that reaches into internals, mocks the
    repository's own modules, or computes its expected value the
    way the code does;
  - a box with a performance number is checked against fixed
    questions answered from real runs: what limits it, repeated
    runs with the median and range, and whether the measured work
    ran;
  - at a milestone, a validator of the ticket's other model family
    follows the release notes on the exact build and finishes one
    real task with them;
  - a feature list per example game (`hello-grid` first), each
    feature saying how to reach, drive and prove it through the MCP,
    which the milestone validator walks.
- **Either order with 3738:** if 3738 is done, `done` runs an item's
  `Invariant` lines and refuses on a break, naming the line as a
  replay, and the milestone validator runs them again with
  `SHUYI_SEARCH_SCALE=10`. If not, nothing to do (3738 adds it).
- **Either order with 3740:** if 3740 is done, `validate-ticket` runs
  `cargo xtask tickets bites` on each box whose evidence is a test,
  and comments that the evidence doesn't bite on one that passes at
  the base. If not, nothing to do (3740 adds it).

**Out (do not do):**
- Judging fun by a model.
- A gate that fails a PR on the validator's word: its comments are
  advice, as CodeRabbit's are (`AGENTS.md`, rule 6).

**Estimated size:** about 1,250 lines (code 450, skills 400, tests 400).

**Split:** past 1,000 lines, split off the engine's validator into a new
ticket.

## Implementation steps

1. `done` over the acceptance runner.
2. The validator's skill section and fix-item writer.
3. The per-level wording.

## Acceptance criteria

- [ ] `done` on an item whose playtest band fails is refused, with the
      band and the replay ref.
- [ ] A fix item names a replay and a tick that reproduce the failure.
- [ ] On a fixture engine PR whose ticket ticks a box with no test or
      diff behind it, `validate-ticket` names that box and no other.
- [ ] `sync-agent-skills.ps1 -Check` passes.
- [ ] `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`,
      `cargo test --workspace` and `cargo deny check` pass.

*(On the move from the engine: its criteria for the engine's book, skill
pack and guides were dropped, as Shuyi Crew has none of them, and its
`run-gates` line became Shuyi Crew's checks.)*
- [ ] A validator report on a fixture PR with a planted defect puts
      it under blocking with the run that shows it, and a
      tautological test under backlog.

## Tests required

- Integration: a template game with one passing and one failing line.

## Completion notes
