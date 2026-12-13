---
id: "3708"
title: "The conductor: one chat runs waves of tickets with fresh workers, reloads itself from status after a compaction, and lands what passes"
type: feature
milestone: First release
tier: 2
model: opus-5.5 / gpt-6.1-sol
effort: high
status: todo
blocked_by: ["0010", "3704", "3706", "engine#3758"]
nick_input: none
completed:
---

# 3708 — The conductor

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

This is the first real test of the north star, on Nick's own tickets.
The user's chat is the orchestrator: it loops `status` → `plan` → one
fresh worker per item through the harness's own sub-agents → structured
reports → `land`. In Claude Code the loop can be a workflow script, so
waves run as code and the chat sees only summaries. Hooks re-inject
`status` after a compaction; where a harness has no hooks, the charter
refusal (3705) does the same job.

**Either order with 3730:** if 3730 is done, the skill's journal-event
table handles its events: an `overlap` with no `agree` pauses the later
run, as a conflict does; an `agree` adds its `Discovered` edge; the
conductor hands each worker its unread lines at its next step; if not,
nothing to do (3730 adds those rows).

**Either order with 3731:** if 3731 is done, `harnesses.ron` gets the
row "message a running session" from its hooks and each harness's push;
if not, nothing to do (3731 adds the row).

**Either order with `engine#3733`:** the conduct skill starts each
worker with the ticket's `agents` (1 while `engine#3733` hasn't added
that frontmatter key, or for a project without it), model and effort.

## Nick input

None. Nick answered on 2026-11-28 (`docs/decisions.md`, *the north
star*): rule 1 holds per worker, so one chat conducts several tickets
and each worker still works one ticket, one branch and one PR. Nick's
agent count is a hard cap; the conductor takes it as `Params::cap`
(ADR-0187 §2).

## Scope

**In:**
- A skill Shuyi Crew ships, `.claude/skills/conduct/`: the loop, the
  worker's instructions (its pack, its worktree, its report), what to
  do on each journal event (a
  conflict pauses the later run; a `blocked_on` adds a discovered edge),
  and the questions channel at the engine's fixed level (Nick: product
  classes and the floor; the agent: technical).
- A worker report schema (`work-report/v1`): changed resources,
  acceptance results with refs, new questions, proposed items, the
  actual footprint. At most 4,096 bytes.
- An example Claude Code workflow script under the skill, and hooks for
  `PreCompact` (`shuyi-crew journal --handoff`) and `SessionStart` on
  compaction (`shuyi-crew journal --compacted`, then `shuyi-crew status`)
  in Shuyi Studio's mod (`studio/`, failing open: `AGENTS.md`, rule 6),
  never in a project's tracked `.claude/settings.json`; Codex gets the
  same `SessionStart` hook on `compact` (ADR-0187 §6's matrix), checked
  against its docs on the day. These hooks only re-inject state and add
  no rule of their own: claims, the charter refusal, done and landing
  are checked by `shuyi-crew` whatever the harness (ADR-0187 §6).
- **Fresh workers instead of long ones.** A worker writes its ticket's
  `## Progress` (3573) after each step. A worker that reports a
  compaction, or passes a tool-call or byte budget in `harnesses.ron`, is
  stopped at its next step and a fresh worker continues from the progress
  note and its branch. The user never compacts a worker.
- The conduct skill says how a conducted run keeps "one ticket = one
  branch = one PR", in the words of the engine's `docs/decisions.md`
  rule "Rule 1 holds per worker". *(Cut on the move: the edit of the
  engine's `AGENTS.md` hard rule 1 and its `work-ticket` skill.)*
- ADR-0187 §6's capability matrix as data in the skill
  (`harnesses.ron`); a missing capability degrades to the CLI's check,
  never to no check.
- One run on the engine with a cap of 3 over at least six tickets,
  recorded in the completion notes: tickets landed, conflicts, renumbers,
  compactions and their refusals.
- **From 2925** (`docs/research/2925-skills-as-glue.md`, rows 28, 34 and 38):
  - a worker's prompt starts with the typed skill command
    (`/work-ticket NNNN`): in gstack's evals an unattended agent whose
    prompt only mentioned a skill loaded it in 0 of 60 sessions;
  - the worker report compares the actual footprint with the
    predicted one (the project's `footprint` command; the engine's is
    `cargo xtask tickets footprint`, 3567): it gives the count of paths
    outside it and the first few, and the whole list as a ref to a file
    in Shuyi Crew's store (as `engine#3707`'s `out/<sha256>` is in the
    engine's), so a long list
    never passes the report's 4,096 bytes;
  - the report opens with what failed or was skipped, what is
    unverified, and what changed outside the ticket's Scope.

**Out (do not do):**
- Launching workers itself: the harness does.
- Games: 3719 (on 3709 to 3714).

**Estimated size:** about 1,200 lines (skills 500, schema and code 350,
tests 250, docs 100).

**Split:** past 1,000 lines, split off the hooks, the workflow script and
the worker replacement into a new ticket.

## Implementation steps

1. The report schema and its check in `shuyi-crew`.
2. The conduct skill.
3. The mod's hooks and the script.
4. The recorded run.

## Acceptance criteria

- [ ] A worker report over 4,096 bytes is refused by `shuyi-crew report`.
- [ ] After a forced `/compact` in the recorded run, the next
      state-changing call is refused once, then succeeds after the
      charter is read.
- [ ] The recorded run lands at least six tickets with no renumber commit.
- [ ] In the recorded run, a worker replaced mid-ticket finishes from its
      progress note with no step done twice (the journal shows it).
- [ ] The recorded run's notes give its wall-clock time and the same
      tickets' summed worker time, so the speed-up is known.
- [ ] The user typed no `/compact` or `/clear` in the recorded run.
- [ ] `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`,
      `cargo test --workspace` and `cargo deny check` pass.

*(On the move from the engine: its criteria for the engine's book, skill
pack and guides were dropped, as Shuyi Crew has none of them, and its
`run-gates` line became Shuyi Crew's checks.)*

## Tests required

- Unit: the report schema.
- Integration: the skill's example workflow script and `harnesses.ron`
  read by a test of `shuyi-crew`, in Shuyi Crew's CI (the engine's
  `cargo xtask` skill-example checks aren't Shuyi Crew's).

## Completion notes
