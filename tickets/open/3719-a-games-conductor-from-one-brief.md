---
id: "3719"
title: "A game's conductor: one brief becomes work items, waves run at the user's control level within a spend cap, and the end report lists what was assumed"
type: feature
milestone: "Engine: studio"
tier: 2
model: opus-5.5 / gpt-6.1-sol
effort: high
status: todo
blocked_by: ["3708", "3710", "engine#3711", "3712", "engine#3713", "3714", "engine#3741", "engine#3758", "0044", "0046"]
nick_input: none
completed:
---

# 3719 — A game's conductor, and the one-shot path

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

3708 conducts the engine's own tickets. A game's user has no tickets
to start from: a one-shot user gives a brief and nothing more, and a
designer gives a brief and answers questions. Nothing turns a brief into
work items, runs them at the user's level, or ends with the list of what
was assumed. This ticket is the one-shot path of the north star, and the
designer's and engineer's paths in a game. It also gives a game the
hooks it needs, which the engine's template doesn't have (no `.claude/`
folder in `templates/shuyi-default/base`): Shuyi Crew's own hooks ship in
Shuyi Studio's mod, never in the engine's template (as 3731's do).

**Either order with 3731:** if 3731 is done, the mod carries its
message hooks beside 3708's; if not, nothing to do (3731 adds them
beside this ticket's).

**3712 is a blocker** (`blocked_by`), so it is done before this
ticket starts, and the mod's push hook below accepts only a floor
answer whose `via` is a user surface (3712's list, from Nick's answer).
Until Nick names one, none counts (3712), so the hook refuses every
push that needs a floor answer, and the user pushes by hand. 3712's
clause for the other order doesn't arise here.

**From 3721 (done)** (`docs/research/3721-harness-plugins.md`, §5 and
§7; `docs/studio-plugins.md`): "the mod" below is Shuyi Studio's plugin,
`studio/`, and its hooks are settings hooks, not the mod's, which the
mods guard can turn off. 0044 (a blocker) gives the one command every
hook calls, `shuyi-crew hook <harness> <event>`, which already tells a
`git push` from other commands; the push hook here is its floor query
on that event, one line in each harness's hooks file: Claude Code's
(0046, a blocker), Codex's (0048) and Grok Build's
(`beforeShellExecution`, 0049). A hooks file 0048 or 0049 hasn't named
in a manifest yet is written all the same, and that ticket names it.
The `PreCompact` and `SessionStart` hooks are 0042's, for every project,
a game included: this ticket adds none.

Amended on 2026-12-13 against Anthropic's shared skills
(`anthropics/skills`, commit c82f95b:
`claude-api/shared/cost-optimization.md` on sizing from evidence,
`claude-api/shared/latency-optimization/measuring.md` on sizing). `plan`
admits a wave against "the wave's estimate", which named no source, and
`status` didn't say which figures are measured and which projected. With
no measured history (a new project, or a harness that reports no
usage), any figure is a guess that reads as a measurement and gates
waves.

## Nick input

None. Nick's answers of 2026-11-28 (above, and `docs/decisions.md`,
*the north star*) settle the scope (every game), the levels and the floor.

## Scope

**Touches:** `.claude/skills/conduct/SKILL.md`, `.claude/skills/conduct/references/course.md`, `crates/shuyi-crew/src/config.rs`, `crates/shuyi-crew/src/status.rs`, `crates/shuyi-crew-plan/src/status.rs`, `crates/shuyi-crew-plan/src/plan.rs`, `crates/shuyi-crew-plan/src/model.rs`, `docs/schemas/plan.v1.json`, `crates/shuyi-crew/src/wave.rs`, `crates/shuyi-crew/src/hook.rs`, `studio/hooks/claude-code.json`, `studio/hooks/codex.json`, `docs/shuyi-crew-ron.md`, `docs/status.md`

**In:**
- In Shuyi Crew's own conductor skill (its `.claude/skills/`; the
  engine's `shuyi-conduct` pack skill is not edited), a **plan from the
  brief** step:
  `design/brief.ron` → milestones → work items (`work/W-NNNN.md`) with
  `touches` and `blocked_by`, and acceptance lines in
  `design/accept/<owner>.ron`, one file per item or pillar (ADR-0187
  §1), checked by `shuyi-crew check` (3709)
  and `shuyi_crew_plan::check` before any worker starts. At engineer level the
  plan is shown and approved; at designer, each milestone's plan in
  player words; at one-shot, none.
- The loop of 3708 over a game's items: waves from `shuyi_crew_plan::plan`
  with `engine#3711`'s footprints (through the `footprint` command the
  game's `shuyi-crew.ron` names), questions through 3712's routing,
  `done` through 3714's veto, landing through 3704 (a local merge
  when the game has no remote).
- **A spend cap** in `shuyi-crew.ron`'s `direction:` (3710:
  `max_workers`, and a token or time budget per item and per run when
  the harness reports them); `status` shows spend against the cap; raising it is a floor
  question at every level.
- **The end report** at one-shot, and the milestone report at designer:
  the build, a clip (`engine#3713`),
  the change list in player words, and `design/assumptions/` ranked by
  how much would change.
- Shuyi Studio's mod (with 3731) carries, for a game, the `PreCompact`
  and `SessionStart` hooks of 3708 and a hook that refuses a push with
  no floor answer for it in the journal (ADR-0187 §6, 3704, the floor),
  and gives Codex the session ritual. The engine's template, its
  `.claude/settings.json`, `scripts/` and `AGENTS.md`, is not edited
  (3703's claim hook was cut on the move, as it would make the engine
  run Shuyi Crew).
- **From 2925** (`docs/research/2925-skills-as-glue.md`, row 37): `plan` admits a wave only
  when the spend so far, plus what running items hold, plus the wave's
  estimate stays under the cap; otherwise it holds the wave's items
  with a typed reason. The wave's estimate is the per-item budget in
  `direction:` times the item count, or, once 3708's `usage` events
  exist for the project, the median measured per-item cost times the
  item count, with its sample size; both reach the planner as integers.
  With an even sample count the median is the mean of the two middle
  samples, so the estimate is their sum times the item count, halved
  and rounded up, in integers (samples 1, 1, 2, 2 and three items: 4.5,
  estimated at 5).
  The cap's fields are in whole units: tokens (an item's sessions'
  counts summed over billing classes) and wall-clock milliseconds. An
  item is a sample for a field only when each of its sessions' `usage`
  events carries that field (3708 leaves an unreported field absent,
  not 0), and with fewer than three samples for the cap's field the
  estimate is the budget. `status` and the
  hold reason label it `estimate (n=…)` or `budget`, apart from the
  measured spend.
- **The floor's guards in every game** (`engine#3741`, a blocker) are
  the engine's half, filed as a request in the engine (step 6), as
  follows. Per harness as `engine#3741` lists them: the template's
  `.claude/settings.json` carries `engine#3741`'s command guard hook for
  Claude Code, and Codex's and Cursor's files carry theirs where 3731's matrix shows a pre-tool hook; the
  template's `AGENTS.md` names any harness the command guard doesn't
  cover, where `git reset --hard` and `git clean -f` are not refused.
  Each hook runs `shuyi-guard` from the path, and blocks the call when
  the guard is missing or fails, with the harness's blocking exit code
  and the install line, never only an error the harness may ignore.
  The template's pre-push hook carries the ancestry check (no forced
  update of any branch).
  **From `engine#3741` (done):** the engine's pieces to copy are
  `scripts/guard-hook.sh` (a game runs `sh scripts/guard-hook.sh
  shuyi-guard`), the three hook entries (`.claude/settings.json`,
  `.codex/config.toml`, `.cursor/hooks.json`, checked against the
  vendors' docs on 2026-12-04, as 3731's matrix doesn't exist), and
  `scripts/git-hooks/forced-updates`, which the pre-push hook pipes its
  lines through. `doctor` and `new` giving the install line is 3765,
  either order: `new` names it when the game it writes has
  `scripts/guard-hook.sh`, so the request's template hook needs nothing
  more of it.

**Out (do not do):**
- A pane of Shuyi's own: 3718.
- Taste memory: 3715.

**Estimated size:** about 1,400 lines (skills 550, code 450, tests 300,
docs 100).

## Implementation steps

1. The plan-from-brief step and its checks.
2. The loop over a game's items, reusing 3708's skill sections.
3. `direction:`'s cap fields and their `status` line.
4. The end and milestone reports.
5. The mod's hooks and Shuyi Crew's conductor skill (the engine's
   template, `template-lines` gate, pack skills and book are the
   engine's).
6. File the engine's half as a request (Shuyi Engine's `AGENTS.md`, *Sibling
   repositories*) once this ticket's hooks are settled: the template's
   floor guards above, and `shuyi new` writing a game Shuyi Crew can
   conduct.

## Acceptance criteria

- [ ] From a fixed brief, the plan step writes items that pass
      `shuyi-crew check` with no cycle, each with at least one acceptance
      line in its `design/accept/<owner>.ron`.
- [ ] At one-shot, a scripted run on a fixture game asks no question
      but the floor, and ends with an assumptions list ranked largest
      first.
- [ ] At designer, no question names a file, a crate or a problem code
      (checked on the run's question files).
- [ ] A run whose next wave would pass the cap asks a floor question and
      waits for it, while running nothing new.
- [ ] Two planned items that both add images never run in one wave.
- [ ] The mod carries 3708's two hooks for a game, and each exits 0
      in a repository without `shuyi-crew.ron`.
- [ ] In a fixture game, the mod's push hook refuses a push with no
      floor answer for it in the journal, one whose floor answer's
      `via` is not a user surface, and, while Nick has named no user
      surface, one with any floor answer.
- [ ] With no `usage` events, `status` and a cap hold label the wave's
      estimate `budget`; with fixture `usage` events, `estimate (n=…)`
      with the sample size; measured spend is shown apart. With fixture
      `usage` events that lack the cap's field, or carry it for fewer
      than three items, the label is `budget`.
- [ ] With a cap of 100, no spend and fixture `usage` events whose
      median per-item cost is 40, a three-item wave is estimated at 120
      and held. Per-item samples 1, 1, 2 and 2 estimate a three-item
      wave at 5.
- [ ] `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`,
      `cargo test --workspace` and `cargo deny check` pass.

*(On the move from the engine: its criteria for the engine's book, skill
pack and guides were dropped, as Shuyi Crew has none of them, and its
`run-gates` line became Shuyi Crew's checks.)*

## Tests required

- Unit: the plan check; the cap's floor question; the report's ranking.
- Integration: a scripted run on a fixture game (its `shuyi-crew.ron`
  naming stub commands, no engine build) at each level, with a
  fake worker that applies fixed diffs.

## Completion notes
