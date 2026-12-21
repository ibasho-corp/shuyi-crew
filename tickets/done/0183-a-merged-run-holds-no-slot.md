---
id: "0183"
title: "A run whose pull request merged holds no slot: `course`, `step` and `status` close it as landed, whichever session started it"
type: bug
milestone: "0.3.0"
model: opus-5.5 / gpt-6.1-sol
effort: high
status: done
blocked_by: []
nick_input: none
completed: 2026-12-21
---

# 0183 — A merged run holds no slot

## Context

At the start of the recorded run on Shuyi Engine (0143, 2026-12-20;
record `D:\shuyi-engine\.worktrees\crew-0143-record.md`, *0.3.0
blockers*), `status` listed four `running` runs of other sessions,
t2337, t4063, t2340 and t4062, none ever given a `finish landed`. t2337
and t4063 were already merged on the engine's `main` (#1095, #1099).
They counted toward the cap: `course --agents 3` answered "cap: 7 of 7
running", so a course could be left nothing to start. The same stale
runs raised false `conflict` and `overlap` events against the course's
fresh runs all night (E126, E151, E167, E169).

What covers part of it, and what doesn't:
- 0121 (done) has `watch --fetch` treat another *clone's* branch whose
  pull request merged at its tip as no run (`others.rs`). It doesn't
  touch this clone's journal, so this clone's open starts still count.
- 0147 has `watch --fetch` drop a claim ref whose item a project
  command names done: other clones' claims, not this clone's starts.
- 0134 has the course's watcher hear a merge of a *course* item and
  write its `finish landed`. A run started off the course, by another
  session, before the course, isn't one of its items.

Nick, 2026-12-21, of the six problem groups the run found: "All six
block". This is the sixth; it blocks 0.3.0 (0073). It is a fix (0164's
`fix` kind), made a 0.3.0 blocker by Nick's word.

The class (`AGENTS.md` rule 14): every open start of this clone whose
pull request merged with no `finish landed` written, on the course or
off it, whoever started it. And every count that reads open starts as
running: the cap, `status`'s runs, the conflict pairs.

`effort: high`: it writes `finish` lines for runs this session didn't
start, under the store's lock.

## Nick input

None.

## Scope

**Touches:** `crates/shuyi-crew/src/plan.rs`, `crates/shuyi-crew/src/others.rs`, `crates/shuyi-crew/src/step.rs`, `crates/shuyi-crew/src/course.rs`, `crates/shuyi-crew/src/status.rs`, `crates/shuyi-crew/tests/course.rs`, `docs/live-state.md`, `CHANGELOG.md`

**In:**
- **One read of the merged pull requests per call.** Before `course`,
  `step` and `status` count what runs, they read which of this clone's
  open starts' branches has a pull request merged at the branch's local
  tip: the project's `land.pr_state` for each where it names one, else
  the one `gh pr list --state closed` read `others.rs` already makes
  (0121), within the network deadline. A read that fails or times out
  is one note, and the count is today's.
- **A merged run is closed, once.** For each such start, `finish <item>
  landed --start E<n>` is journaled under the store's lock only to
  write, with a `why` naming the pull request and that the merge was
  seen at the branch's tip; a second caller finds the `finish` and
  writes nothing. A branch with commits past the merged tip is still
  work, and stays a run (0121's rule).
- **The cap and the counts read it.** The closed run holds no slot,
  isn't in `status`'s running runs, and pairs with no new run for
  `conflict` or `overlap`.

**Out (do not do):**
- A run whose branch has no pull request at all (pushed, landed another
  way): 0147's done-items command.
- Its claims, worktree and local branch after the `finish landed`
  (0134), and the land lock.
- `--agents` shown as the cap in `status` and the pane: a display fix
  for 0.3.1.

## Implementation steps

1. The guard's test, failing on today's `main`: the record's four
   stale runs in small, with a fake `gh`.
2. The merged read and the `finish`, shared by `course`, `step` and
   `status`.
3. The docs: `docs/live-state.md`, who writes a `finish landed`.

## Acceptance criteria

- [x] A temp project with `--agents 3`, two open starts of another
      session whose pull requests the fake `gh` lists merged at their
      branches' tips, and one whose branch has a commit past its merged
      tip: `course` reports the cap with one running, not three; each
      merged start gets one `finish landed` naming its pull request,
      also when `step` and `status` run right after; the third stays
      running (`tests/course.rs`). On today's `main` all three count.
      This is the regression test named on the completion notes'
      `Guard:` line.
- [x] A new run whose files touch a closed merged run's gets no
      `conflict` or `overlap` with it (a test).
- [x] A `gh` that fails gives one note and today's count (a test).
- [x] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- `tests/course.rs`: the stale merged runs closed and out of the cap;
  the run past its merged tip; a second call writes nothing; the
  failing `gh`; no conflict with a closed run.

**Estimated size:** medium, about 250 lines, most of them tests.

## Completion notes

A new module, `merged.rs`, holds the read and the `finish`: `close`
runs before `course` (without `--harness`; with one, the step does),
`step`, `status` and `plan` count what runs, for a project that lands
by pull request. Outside the store's lock it reads which open start of
this clone (not a sub-agent's) has a pull request merged at its
branch's local tip: `land.pr_state` per branch where the project names
one, else the one `gh pr list --state closed` of `others.rs`, which now
also asks for `state` so a merged pull request is told from a closed
one. Under the lock, held only to write, it journals `finish <item>
landed --start E<n>` where the start is still open and the branch still
at the tip that was read.

Choices a reader wouldn't expect:
- `land.pr_state` answers one word, not a commit, so its `merged` alone
  closes nothing: the tip must be on the main it lands on, or be the
  merged head in `gh`'s list (a squash). A squash on a project that
  names `land.pr_state` and isn't on GitHub stays a run, today's count.
- A closed run keeps its claims (Out: 0134), and a branch with claims
  counts as live in `status` and `watch`. So both now leave out a branch
  whose last run landed and that did nothing since
  (`store::landed_branches`), whoever wrote the `finish`; `plan` still
  plans nothing onto what it holds.
- `step`'s cleanup (0102) removes the clean worktree a step made for a
  run closed this way, as after any `finish landed`.
- The integration tests fake the host with `land.pr_state` (git reading
  a config file): a fake `gh` on `PATH` isn't found on Windows (0121's
  notes). The `gh` path's decision is unit-tested; the read itself isn't
  run by a test.
- `status --pane`, the stop hook and `watch` don't read: they see the
  `finish` the next `course`, `step`, `status` or `plan` writes.

CodeRabbit's review of the pull request found that a commit pushed after
the merge, or made during the read, was closed as landed, that one
failed `finish` hid the others, that kept claims still showed and paired,
and that the looks ran under the commands' deadline: all fixed here.

Coordinated: told 0175 (`ac4f1febbf8f770cb`) and 0180 (`a0d7d873752e2f76b`) before the first edit, and again for each further file (0181, `ac183544287310b92`, for the last ones); 0143 (its start in the journal has no session handle) unreachable. 0180, 0175 and 0181 share no piece with this (`CHANGELOG.md`, `step.rs` and `main.rs` are line merges, no order); 0184 (`a76d2414162bd5dea`) lands after this one and keeps both `CHANGELOG.md` entries.

Follow-ups: none.

Guard: `a_run_whose_pull_request_merged_at_its_tip_holds_no_slot`, `a_closed_merged_run_pairs_with_no_new_run`, `a_run_that_commits_during_the_look_stays_a_run` and `a_pull_request_read_that_fails_is_one_note_and_the_count_stands` in `crates/shuyi-crew/tests/course.rs`, with the unit tests of `merged::tests` and `store::tests::a_landed_branch_is_one_whose_last_run_landed_and_did_nothing_since`.
