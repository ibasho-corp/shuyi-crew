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

Amended on 2026-12-13 after "Unhobbling agent harnesses" (claude.dev
blog, 2026-12-08): one completion check of the final result earns its
cost, and a model reviewer after every step costs much more for no gain.
The validator is that one completion check of an item, not a reviewer
per step, so it still runs on each item before it lands (the keep list
of the harness-audit doc, item 5: a completion check against written
criteria). On an engine item it is the only check that ties each box to
evidence. What the first pass added and this keeps: each run's defects
are recorded, so 3717 can say what the check earns. Running it on a
sample of items instead is a separate change, made only when a 3717
round shows no defect escapes at the sampled rate. (Nick's call of 2026-12-03
that 3742 cites is about retros; this ticket kept the per-item run
after it, so it is not cited here as covering the validator.)
A third pass the same day, against Anthropic's shared skills
(`anthropics/skills`, commit c82f95b), found two more. `done` reads
`shuyi-crew.ron` from the current folder, the item's own worktree, so
the item it judges can rewrite its checks
(`claude-api/shared/harness-audit.md` H3's last row,
`claude-api/shared/evals/eval-audit.md` §4); 0031 has the same fix for
`land`. And the validator applies its bar while it searches: a
suspicion it couldn't reproduce leaves no record, so the `validated`
event can't show what the bar threw away, and no later step can try to
prove it (the code-review notes of `claude-api/shared/model-migration.md`:
report every finding with its confidence and severity and filter in a
later step; `claude-api/shared/managed-agents-quickstarts/bug-hunter.md`,
find, then prove).

**From 3732 (done):** the retry bound counts a refused `done` as a
failure: `done`, when it refuses, writes the journal kind 3732 reserved
for it, `done-refused { item, why }` (`journal-event.v1.json`), and a
blocking finding of the `validated` event this ticket adds joins
`course::failure_of` beside it, with a test that one execution's
findings count once (`docs/course.md`, *The retry bound*).

## Nick input

None.

## Scope

**Touches:** `crates/shuyi-crew/src/done.rs`, `crates/shuyi-crew/src/main.rs`, `crates/shuyi-crew/src/config.rs`, `crates/shuyi-crew/src/store.rs`, `crates/shuyi-crew/schemas/journal-event.v1.json`, `.claude/skills/conduct/SKILL.md`, `.claude/skills/validate-ticket/SKILL.md`, `docs/done.md`, `docs/shuyi-crew-ron.md`, `crates/shuyi-crew/tests/done.rs`

**In:**
- `shuyi-crew done <item>`: runs the item's acceptance lines (its files
  in `design/accept/`, one per item or pillar, ADR-0187 §1) in its
  worktree, each check through the command the project's
  `shuyi-crew.ron` names for its kind; refuses without passing evidence
  for each; records each result's ref in the journal. `Human` lines go
  to the question queue. `done` reads `shuyi-crew.ron` from the commit
  the item lands onto (`git show <target>:shuyi-crew.ron`), never from
  the item's branch, and says so in its output. A check whose program
  is a file in the repository (as `./check.sh`) still runs from the
  item's worktree, where the item may have changed it: `done` names
  each such file the item's diff changes, in its output and its
  journal record, without refusing (a check may change for good
  reason), and the validator's brief lists those changes for it to
  judge before the item lands.
- A validator role in Shuyi Crew's own conductor skill (in its
  `.claude/skills/`; the engine's `shuyi-conduct` is not edited): after
  a milestone, a fresh worker gets the brief and `design/accept/` only,
  never the builders' transcripts, plays through `playtest` and `replay`, and files fix
  items with the replay and tick.
- Failures reported per level: the engineer gets the error; the designer
  gets "I can't make X work as described; here are two cheaper
  versions"; one-shot gets the end list.
- **The engine's validator** (`docs/decisions.md`, 2026-12-02: the
  studio's layers serve the engine too): a skill Shuyi Crew ships,
  `validate-ticket` in its own `.claude/skills/`, which reads an engine
  ticket and its PR through the engine's existing commands and `gh`
  (the ticket file, `gh pr diff`, `gh pr checks`); nothing is added to
  the engine. A fresh worker gets
  the ticket, its PR's diff and its CI results, never the builder's
  chat. For each acceptance box it names the evidence (a test by name, a
  CI job, a line of the diff) or says there is none. A box ticked with
  no evidence becomes one PR comment naming it; a defect found becomes a
  fix ticket in the PR's own repository (its `write-ticket`). A person
  runs it on any PR; a conductor runs it on an item before landing it.
- **Each validator run is recorded** as a typed `validated` journal
  event on the item, with the defects it found, blocking and backlog,
  so 3717 can say what the per-item check earns. It is the record in
  either order with 3708, which has no other store for it, so nothing
  is moved later. Only a run on a Crew item writes it: a person's run on
  a PR with no item writes no journal event, and its PR comments and
  fix tickets are its whole record, outside 3717's count.
- **From 2925** (`docs/research/2925-skills-as-glue.md`, rows 51 and 53–56;
  `docs/decisions.md`, 2026-12-03), the validator's habits:
  - a defect counts only when the validator ran something that
    shows it (a failing test, a reproduction, a contradicting
    output); its report splits into blocking, with that run and a
    brief a retry worker can act on, and backlog;
  - every suspicion is reported with a confidence and a severity; one
    it reproduced is a defect as above, and one it couldn't goes only
    into the `validated` event as `unconfirmed` (the claim alone,
    never blocking, never filed as an item), so 3742 and a later
    validator can count or re-test it; a run on a PR with no Crew item,
    which writes no event, puts it in its PR comments instead, marked
    unconfirmed and non-blocking;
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
  - the milestone validator walks a game's feature list where the
    game has one, each feature saying how to reach, drive and prove it
    through the MCP; writing one for the engine's example games
    (`hello-grid` first) is the engine's half, filed as a request in
    the engine (Shuyi Engine's `AGENTS.md`, *Sibling repositories*) when this ticket
    needs it.
- **Either order with `engine#3740`:** if `engine#3740` is done,
  `validate-ticket` runs the engine's `cargo xtask tickets bites` (named
  in the engine's `shuyi-crew.ron`) on each box whose evidence is a test,
  and comments that the evidence doesn't bite on one that passes at
  the base. If not, nothing to do (`engine#3740` adds it).

**Out (do not do):**
- `Invariant` lines (`engine#3738`'s `check_invariant`, in `shuyi-core`,
  an engine crate Shuyi Crew may not depend on, `AGENTS.md` rule 4;
  3710 has no such check kind).
- Judging fun by a model.
- A record of a person's `validate-ticket` run on a PR with no Crew
  item: such runs are not counted by 3717 (a documented limit).
- Tracing the files a check's own script reads or calls: `done` names
  only a changed file that a check command runs directly (a documented
  limit).
- A gate that fails a PR on the validator's word: its comments are
  advice, as CodeRabbit's are (Shuyi Engine's `AGENTS.md`, rule 6).

**Estimated size:** about 1,250 lines (code 450, skills 400, tests 400).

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
- [ ] A validator report on a fixture PR with a planted defect puts
      it under blocking with the run that shows it, and a
      tautological test under backlog.
- [ ] A conducted item gets a validator run before it lands.
- [ ] A fixture branch that sets its checks to always pass and breaks a
      test is refused by `done`, which names the target's checks as the
      ones that ran.
- [ ] A fixture branch that rewrites the `./check.sh` its target's
      checks run so that it exits 0 has `done` name that file as
      changed by the item, and the validator's brief lists the change.
- [ ] A planted suspicion the validator can't reproduce is in the
      `validated` event as `unconfirmed`, blocks nothing and files no
      item.
- [ ] Each validator run on an item records its defects in a `validated`
      journal event on the item, blocking and backlog apart.
- [ ] `validate-ticket` on a fixture PR with no Crew item writes no
      journal event and still comments on the PR, its unconfirmed
      suspicions among the comments marked unconfirmed and
      non-blocking.
- [ ] `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`,
      `cargo test --workspace` and `cargo deny check` pass.

*(On the move from the engine: its criteria for the engine's book, skill
pack and guides were dropped, as Shuyi Crew has none of them, and its
`run-gates` line became Shuyi Crew's checks. Its
`sync-agent-skills.ps1 -Check` line was dropped too: that script is the
engine's, and Shuyi Crew's skills have no loaders to sync.)*

## Tests required

- Integration: a fixture project whose `shuyi-crew.ron` names stub
  commands, with one passing and one failing line (no engine template
  game: Shuyi Crew builds nothing of the engine's).

## Completion notes
