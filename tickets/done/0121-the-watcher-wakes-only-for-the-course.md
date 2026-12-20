---
id: "0121"
title: "The watcher wakes the conductor only for conflicts that touch its course's runs, and a first pass over branches long merged journals no flood"
type: bug
milestone: "0.3.0"
model: opus-5.5 / gpt-6.1-sol
effort: medium
status: done
blocked_by: []
nick_input: none
completed: 2026-12-20
---

# 0121 — The watcher wakes only for the course

## Context

During the course "Finish 0.3.0" (2026-12-19), the conductor's
`shuyi-crew watch --until-event --after E134 --harness claude-code
--fetch` exited after one pass with 672 `conflict` events (E135 to
E806), 264 KB of output for the conductor to read. Nearly all were
between branches outside the course: another session's branch
(`claude/studio-as-mod-0d8806`) against old `t00NN-…` branches of
tickets long done, which `--fetch` takes in as other clones' runs
(`others.rs`, ticket 0020) because a claim ref or a branch is still on
origin. None needed the conductor. A conflict is one event per pair
state (`watch.rs`), so the first pass after a long gap journals every
pair at once.

It cost the conductor a wake turn and most of a context window, in the
middle of adding a ticket to the course (0120).

## Nick input

None.

## Scope

**Touches:** `crates/shuyi-crew/src/watch.rs`, `crates/shuyi-crew/src/others.rs`, `crates/shuyi-crew/src/claim.rs`, `docs/live-state.md`, `studio/skills/conduct/references/journal-events.md`

**In:**
- `watch --until-event` ends on a `conflict` or `cleared` only where
  one side is a run of the course (or, with no course, a run of this
  clone); others are still journaled, and wake nobody.
- An origin branch whose pull request is merged or closed, or whose
  item's ticket is in `tickets/done/` on `main`, is no live run: it is
  merged with nothing.
- The watcher's output to the conductor stays short: past a bound, a
  count per kind and the step's line.

**Out (do not do):**
- Deleting anyone's branches or claim refs.

## Implementation steps

1. Find which of the 672 pairs' sides are live by `others.rs`'s rule
   and why the old branches count.
2. Filter the wake, then bound the output.

## Acceptance criteria

- [x] A conflict between two branches outside the course is journaled
      and doesn't end `--until-event` (a test).
- [x] A branch whose pull request is merged isn't a live run under
      `--fetch` (a test).
- [x] The output past its bound is counts, not lines (a test).
- [x] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- As in the criteria, with temp repositories.

## Completion notes

`watch::after`, which both `watch --until-event` and the stop hook read,
counts a pair's event (`conflict`, `cleared`, and 0126's `overlap`) only
where one side is a branch a start of one of the course's items was on,
or, with no course, a branch a run of this clone has held. The others
stay in the journal and wake nobody. Past 40 events, `--until-event`
prints one line (a count per kind, the first and last id, and
`shuyi-crew journal`) and then the step's line. `others::discover` also
reads `gh pr list --state closed`: a branch whose pull request is merged
or closed at the tip `origin` has, with none open, is no other clone's
run (`Remote::ended`), and its pairs clear as `remote run gone`. A branch
pushed to after its pull request closed stays a run.

The tests are unit tests over journal events and over the discovery's
pure step (`ended`), not runs on temp repositories: a merged pull
request needs a forge, and a fake `gh` on `PATH` isn't found on Windows.

Not done: the Scope's "or whose item's ticket is in `tickets/done/` on
`main`". Shuyi Crew reads no ticket (rule 4) and `graph` lists open
items only, so an id it lacks may be a ticket new on another branch.
Moved to 0147. The merged-PR rule covers the incident's old branches.

The merge of `origin/main` into this branch was refused by the claim
hook (a merge stages main's paths as the branch's), and journaled a
false edge 0048 → 0121 (E1006); the branch was rebased instead. Written
as 0145 (written by 0048's run, which found the same bug), and as problem E1008.

Coordinated: told 0042 (`a321f459d7a54468f`), 0048 (`a0847be7f6d1c9481`), 0119 (`a9db088016537b004`) and 0120 (`aa4f80406250a2be0`) before its next edit, and again when a new worker took the run over; 0042 agreed (it adds a `Live::Handoff` arm in `live.rs`, not the Watch arm); 0120 agreed that 0121 lands first and it merges main second (`docs/live-state.md` and `CHANGELOG.md` additive on both sides, and its `course-added` keeps `course::now().items` whole, so `watch::ours` needs no change).

Follow-ups: 0147 (a done item's branch, through a project command), 0145 (a merge of main claims only the branch's own paths; 0048's run wrote it, and this run's evidence is folded into it).

Guard: `watch::tests::a_conflict_outside_the_course_is_journaled_and_wakes_nobody`, `watch::tests::past_its_bound_the_wake_is_counts_not_lines` and `others::tests::a_branch_whose_pull_request_is_merged_at_its_tip_is_no_run` fail if the wake, the bound or the merged-branch rule comes back.
