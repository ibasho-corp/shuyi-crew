---
id: "0183"
title: "A run whose pull request merged holds no slot: `course`, `step` and `status` close it as landed, whichever session started it"
type: bug
milestone: "0.3.0"
model: opus-5.5 / gpt-6.1-sol
effort: high
status: in-progress
blocked_by: []
nick_input: none
completed:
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

- [ ] A temp project with `--agents 3`, two open starts of another
      session whose pull requests the fake `gh` lists merged at their
      branches' tips, and one whose branch has a commit past its merged
      tip: `course` reports the cap with one running, not three; each
      merged start gets one `finish landed` naming its pull request,
      also when `step` and `status` run right after; the third stays
      running (`tests/course.rs`). On today's `main` all three count.
      This is the regression test named on the completion notes'
      `Guard:` line.
- [ ] A new run whose files touch a closed merged run's gets no
      `conflict` or `overlap` with it (a test).
- [ ] A `gh` that fails gives one note and today's count (a test).
- [ ] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- `tests/course.rs`: the stale merged runs closed and out of the cap;
  the run past its merged tip; a second call writes nothing; the
  failing `gh`; no conflict with a closed run.

**Estimated size:** medium, about 250 lines, most of them tests.

## Completion notes

*(Filled in by the session that completes the ticket: what was done,
the choices a reader wouldn't expect (an interface or a format that
differs from what Scope names, a split), notes for Nick, and always a `Follow-ups:` line naming the
tickets it leaves, each item starting with its id or a placeholder
(`engine#?<slug>`), or saying `Follow-ups: none`. A `bug` adds a `Guard:`
line: what now fails if the problem comes back, or `Guard: none, <why>`.
A criterion that wasn't done stays unticked, `- [ ] ~~…~~ (not done:
moved to NNNN)` or `(not done: dropped, <why>)`.)*
