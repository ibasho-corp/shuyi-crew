---
id: "0125"
title: "A speculative item's worker is told which items it was scored against and on which files, keeps its changes there small, and merges main early when one of them lands first"
type: bug
milestone: "0.3.0"
model: opus-5.5 / gpt-6.1-sol
effort: medium
status: done
blocked_by: []
nick_input: none
completed: 2026-12-20
---

# 0125 — A speculative item lands after its edges

## Context

**The sev0 blocker: the course's priority, at Nick's request (2026-12-19).** Nick calls this ticket, with the other two of 0124, 0125 and 0126, the sev0 blocker. One of the
three core faults the eval of the course "Finish 0.3.0" found, with
0124 (peers) and 0126 (overlaps before a commit). Every other worker of
the course is paused until the three land, then resumes on the fixed
behaviour. So this ticket waits on nothing, 0042 included.

**The bug.** The plan admitted 0048, 0120 and 0121 as speculative: each
scored against a running item on shared files (0048 against 0042 on
`hook.rs`, among others). Nothing told their workers:

- `step.rs` puts `speculative: bool` only in the launch row (step.rs
  296, 435–438); the plan's edges, which name the items and the shared
  resources, go no further. The five briefs of the course are the same
  but for the id (diffed in the eval, §3): none says "speculative,
  scored against 0042 on `hook.rs`", and `context` doesn't say it
  either.
- So a speculative worker edits the shared files as freely as a clean
  one, and learns of its peer's change only at `land`, when the clash
  is biggest.
- The conduct skill (step 2: "`speculative`, which lands after its
  edges' items"), `docs/shuyi-crew-ron.md` ("landing after the other")
  and the planner's docs of `Plan`, `Edge` and `plan` promise an order
  nothing keeps.

**Nick's decision on the order (2026-12-19).** Asked whether a
speculative item should wait for the items it overlaps, or whoever
finishes first lands first, he said: "tbh idrc as long as the merge is
clean, efficient, safe, and doesn't require vast reworking..... if the
faster one is fine on all these axes go for it but if the slower one is
the only guarantee we go for that". The faster one meets all four:
`land` already merges the new main into the later branch and reruns
every check before it merges (safe, clean), nothing sits idle
(efficient), and the rework comes only from clashes nobody saw coming,
which 0124 (peers find each other), 0126 (overlaps seen before a
commit) and this ticket's brief line and early merge remove. So 0052's
rule (Nick, 2026-12-15) stands: **a `Soft` edge orders nothing at
landing; whoever finishes first lands first.** This ticket adds no
landing hold, no draft pull request and no `land` refusal; it fixes
the promise instead of keeping it.

**Either order with 0052:** 0052 (blocked on 3752 and 3730) also says
a `Soft` edge orders nothing and rewords the same docs. If 0052 is
done, this ticket keeps its wording and adds only the brief, `context`
and the early merge; if not, this ticket corrects the planner's docs,
`docs/shuyi-crew-ron.md` and the conduct skill's step 2, and 0052 keeps
them.

## Nick input

None. (His rule, quoted above, is the input.)

## Scope

**Touches:** `crates/shuyi-crew/src/step.rs`, `crates/shuyi-crew/src/conduct.rs`, `crates/shuyi-crew/src/context.rs`, `crates/shuyi-crew/src/store.rs`, `crates/shuyi-crew/schemas/journal-event.v1.json`, `crates/shuyi-crew-plan/src/model.rs`, `crates/shuyi-crew-plan/src/plan.rs`, `docs/live-state.md`, `docs/context.md`, `docs/shuyi-crew-ron.md`, `studio/skills/conduct/SKILL.md`, `studio/skills/conduct/references/worker-brief.md`, `studio/skills/conduct/references/journal-events.md`

**In:**
- **The start records what it was scored against.** `step` journals a
  speculative item's start with `scored_against`: each item of its
  `Soft` edges in the plan, with the resources the pair shares (from
  the footprints `step` already read). An additive field of `start`,
  in the journal schema and `docs/live-state.md`; a clean item's start
  has none.
- **The brief says it.** A speculative item's brief (`worker_brief`,
  `references/worker-brief.md`) gets one line: it was scored against
  `<item>` on `<resources>`; that item may land first; keep its changes
  to those files small and in few places; when told one of them
  landed, merge main then and rerun the checks. A clean item's brief
  is unchanged.
- **`context` says it.** `shuyi-crew context <item>` of a speculative
  item prints the same, from its start, in the item section (kept
  within the budget, never cut), so a resumed or compacted worker sees
  it again.
- **Told when a peer lands first.** When `finish … landed` of an item
  is journaled, each open speculative start that names it in
  `scored_against` is that item's peer: the conduct skill's
  journal-event table gains the row (tell that worker, by 0124's
  address where it exists, the item that landed and the shared files
  it changed, from the landed item's `report` paths, and to merge main
  now), and `context` of the peer names the landed item and its files
  until the peer's branch contains it.
- **The promise fixed.** The conduct skill's step 2,
  `docs/shuyi-crew-ron.md` (*How `plan` reads them*) and the planner's
  docs of `Plan::speculative`, `Edge` and `plan` say a speculative item
  lands when it passes, before or after the items it was scored
  against, and that `land` merges the new main and reruns the checks
  either way.
- **Resuming the paused workers.** The conduct skill's line for
  resuming a paused speculative run tells it what it was scored
  against (its `context` now prints it) and to merge main first if one
  of those items has landed. It no longer needs a draft pull request
  or to wait for 0042: it lands when it passes.

**Out (do not do):**
- A landing hold, a forced draft pull request or a `land` refusal for a
  speculative item: Nick's rule above.
- `status`'s `after` field renamed "scored against", and the guard that
  no `Soft` edge holds a landing: 0052.
- Finding peers and sending between them: 0124. Seeing overlaps before
  a commit: 0126.

**Estimated size:** about 350 lines (code 150, tests 130, docs and
skills 70).

## Implementation steps

1. `scored_against` on `start`, from `step`'s plan edges, with the
   schema note.
2. The brief's line and `context`'s; then the landed row and the docs.

## Acceptance criteria

- [x] A speculative item's start carries `scored_against` with each
      `Soft` edge's item and the shared resources; its brief and its
      `context` name them and say to keep changes there small and merge
      main when told; a clean item's start, brief and `context` have
      none of it (a test).
- [x] After `finish … landed` of an item a running speculative item was
      scored against, that item's `context` names the landed item and
      its shared files, until its branch contains it (a test with a
      temp repository).
- [x] A speculative item whose edge's item is still running lands with
      `land` when it passes (exit 0); no draft and no hold (a test).
- [x] The conduct skill, `docs/shuyi-crew-ron.md` and the planner's docs
      no longer say a speculative item lands after its edges' items.
- [x] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- `step`'s start and brief for a speculative and a clean item;
  `context` before and after the peer lands; `land` of a speculative
  item before its edge's item.

## Completion notes

`plan::wave` now returns, for each speculative item, the items of its
`Soft` edges with the resources the pair shares (its own footprint
resources that can name one of the other's, a running item's claims
included; `paths_overlap` for `path:` ones). `step` journals them on the
start as `scored_against` (an additive field; `ScoredAgainst` lives in
`conduct.rs`, the library, so `worker_brief` can take it). The brief
writes one `Speculative:` line from the start itself, so a resumed or
unlaunched run's brief says it too, and its launch row is `speculative`
when its start says so. `context` appends the same line to the item
section (never cut), and a `Landed first:` line per scored-against item
journaled `finish … landed` after the start: the shared files from that
item's last report's paths, until the run's branch contains the
landing's `merge` commit (else the finish's head). `land` is unchanged:
no hold, no draft, no refusal, as Nick ruled.

After review: the `Landed first:` line takes the item's last `finish …
landed` from the whole journal (a landing between the branch's creation
and its start counts), and its report by the start the finish names,
else the item's last before it. It is dropped once the run's branch
contains the landed commit, or its merge base with the `main` it lands
on was committed after the finish (a pull request squashed on the host
leaves the branch's commit out of `main`). An unreadable list of
changed files is said as unknown. The brief and `context` name the
`main` to merge (`report::target`: `origin/main` by pull request). A
`finish landed` written after a push is not proof of the merge; the
conductor's planned merge-hearing ticket (0134, not yet on `main`) covers
that.

Not expected: the planner's `Soft` edge line reads `<item> scored
against <other>: …` instead of `… lands after …`, and `plan.v1.json`'s
descriptions (from `wave.rs`) were reworded and re-blessed with the
planner's docs, as the same promise. The plan's text row
`speculative 2 (lands after 1)` and `status`'s `after` lines are left
to 0052, which renames them.

Coordinated: no peers (this run's announce from the journal on
2026-12-20, before its next edit: no other open start of its course).

Guard: `a_speculative_item_is_told_what_it_was_scored_against_and_lands_when_it_passes`
in `crates/shuyi-crew/tests/course.rs` (start, brief, `context` before
and after the peer lands, `land` before its edge's item, exit 0), and
`a_speculative_items_brief_names_what_it_was_scored_against` with the
clean brief's check in `conduct.rs`.

Follow-ups: 0052 (the plan's text row and `status`'s `after` still say
"lands after").
