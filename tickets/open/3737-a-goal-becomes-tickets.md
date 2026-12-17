---
id: "3737"
title: "A goal with no tickets becomes tickets: the course runs the question pass over the goal, writes a plan and thin slices with their blockers, checks them against past work, reads each cold, and runs them only after the user signs off the batch"
type: feature
milestone: "Engine: studio"
tier: 2
model: opus-5.5 / gpt-6.1-sol
effort: high
status: todo
blocked_by: ["3732", "engine#3735", "engine#3758"]
nick_input: none
completed:
---

# 3737 — A goal becomes tickets

> Moved from Shuyi Engine on 2026-12-12 (engine ticket 3758). `shuyi work`
> reads `shuyi-crew`; `crates/work` reads `crates/shuyi-crew-plan`; an
> engine ticket is `engine#NNNN`. In the text below, a bare id that is
> neither a moved 37xx ticket nor one of this repository's is the
> engine's, and so is an `ADR-NNNN`.

## Context

Nick, 2026-12-02 (`docs/decisions.md`, *the studio's layers serve the
engine too*): a course the user sets, "priority 0 is now getting 3D
support on the engine", unfolded "as a track into a DAG". 3732 runs a
course over the tickets a goal names. Its *Out* leaves to this ticket a
goal that names none: the course lists what it found, and the plan step
here writes the tickets.

The habits come from ticket 2925's report
(`docs/research/2925-skills-as-glue.md`, rows 9–13), seen in Matt
Pocock's planning skills and in Everything Claude Code's blueprint and
pipeline skills (both MIT), in our own words:

- question first, then a plan written from the same answers;
- thin slices that each land green, and a wide change done as add,
  move the callers, remove;
- planning tickets typed, and areas still unclear kept loose until
  answers arrive;
- a search for what exists and what was refused before;
- research questions run in parallel while planning goes on.

Nick chose it on 2026-12-03 (*which of others' agent habits the
studio's loop takes*).

**From 3721 (done)** (`docs/research/3721-harness-plugins.md`, §10
item 1, §6 item 10): a goal whose tickets exist no longer comes here
whole. 3732's conductor reads the open tickets and judges what they
cover; no code matches a goal to tickets. When it finds no open ticket
for a goal, or for part of one, that part comes to this plan step, with
the ids it did find. Those ids guide the step's search and its
context; they are not blockers by themselves. A new ticket takes a
`blocked_by` edge only on a ticket that truly must land first
(`tickets/README.md`, *Blockers*), and a slice that stands alone stays
unblocked. A goal no ticket covers comes whole, as before. The
signed-off batch joins the course 3732 recorded under its title.

## Nick input

None. He signs off each batch of tickets it writes, which is the
ticket's own flow, not a decision here.

## Scope

**Touches:** `crates/shuyi-crew/src/course.rs`, `crates/shuyi-crew/src/store.rs`, `crates/shuyi-crew/schemas/journal-event.v1.json`, `.claude/skills/conduct/SKILL.md`, `.claude/skills/conduct/references/course.md`, `docs/course.md`, `crates/shuyi-crew/tests/course.rs`

**In:**
- **`shuyi work course <goal>` on a goal that names no tickets** (a
  milestone with none, or a phrase) starts a plan step in the conductor
  instead of refusing. Its goal is a signed-off batch of tickets for the
  goal. The step searches, asks, slices and searches again in whatever
  order the goal needs. It is done when:
  - (a) **the question pass over the goal** (`engine#3735`) is answered:
    facts are looked up, technical choices are the agent's, and product
    questions went to the user through `ask-nick`. A question only
    research can settle goes to the plan step's own read-only
    sub-agents (0003's cap), which write notes into the plan and change
    nothing else, while the pass goes on with the questions that don't
    depend on it;
  - (b) **each piece was searched for**: done and open tickets, ADRs,
    decisions.md and the code, with where it looked recorded. A piece
    Nick has already refused (a "no" in decisions.md) is dropped and
    cited. The search may come before and during the question pass, so
    a question Nick already answered is cited, not asked;
  - (c) **a plan** is in `docs/research/` or the course's own note: the
    goal, what was settled and by whom, the pieces, and what stays
    loose;
  - (d) **thin slices** are written with `write-ticket`: each lands green
    and can be shown alone. A wide change becomes add-new, move the
    callers in batches, remove-old, each a ticket with `blocked_by`
    edges. Each is typed (`research`, `feature`, `infra`, a prototype
    as `research`), and `nick_input` says whether it needs the user.
    An area too unclear to ticket stays in the plan as loose, and is
    passed again when an answer lands. Every new ticket has had the
    cold read (`engine#3735`); one with open product lines carries
    `nick_input: decision`;
  - (e) **one ticket-only PR** holds the batch (`write-ticket`, *A
    ticket-only PR*), held as a `SignOff` (3732) until the user signs
    it off. Then the course takes the new tickets.

  Two orders are fixed, and only these. The plan is written from the
  question pass's answers (questions before the plan), which is the
  habit Nick chose on 2026-12-03. No item, research included, enters
  the course before the batch PR is signed off and merged, which keeps
  the user's sign-off a real gate. Fixing the rest of the order would
  be the fixed step order "Unhobbling agent harnesses" (claude.dev
  blog, 2026-12-08) warns about for exploratory work.
- Hands-off: the plan step runs to the PR and holds there.
- The `conduct` skill (Shuyi Crew's own). The engine's pack skills are
  the engine's, and this ticket changes none.

**Out (do not do):**
- Question trees as data and the planner's `unready` hold: 3736.
- A game's brief becoming items: 3719 already does it.

**Estimated size:** about 900 lines (code 300, tests 300, skills and
docs 300).

## Implementation steps

1. `course` tells a goal with tickets from one without; the second
   starts the plan step (a journal event).
2. The plan step's criteria (a) to (e) and its two fixed orders in the
   `conduct` skill; the search's record; the plan's format.
3. The batch PR held as a `SignOff`; the course takes the tickets after
   it merges.
4. A recorded run: one goal with no tickets, through to the signed-off
   batch, in the completion notes.

## Acceptance criteria

- [ ] `course` on a goal that names no ticket starts the plan step and
      refuses nothing.
- [ ] A piece that decisions.md refused is not ticketed, and the plan
      cites the decision.
- [ ] Every ticket the step writes passes the ticket lint, carries a
      `blocked_by` edge only on a ticket that must land first (a slice
      that stands alone has none), and has had the cold read.
- [ ] The course runs none of the new tickets before the batch PR is
      signed off and merged.
- [ ] On a fixture goal one of whose questions decisions.md already
      answers, the step cites that decision and doesn't ask it.
- [ ] The `conduct` skill's plan step states the goal, criteria (a) to
      (e) and the two fixed orders, and no other order. Where 3717 (or
      0012's candidate arm) can run it, a before/after round records
      score and cost.
- [ ] The recorded run is in the completion notes: questions asked of
      the user, tickets written, and the time to the signed-off batch.
- [ ] `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`,
      `cargo test --workspace` and `cargo deny check` pass.

*(On the move from the engine: its criteria for the engine's book, skill
pack and guides were dropped, as Shuyi Crew has none of them, and its
`run-gates` line became Shuyi Crew's checks.)*

## Tests required

- Unit: `course` on a goal with and without tickets.
- Integration: in a temporary repository, a goal with no tickets ends
  in a held batch, and its tickets join the course only after the
  sign-off.

## Completion notes
