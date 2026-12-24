---
id: "0215"
title: "A pull request that merged before a run started never closes that run as landed, and `step` never removes a worktree whose worker may still be at work"
type: bug
change: fix
milestone: "0.3.1"
model: opus-5.6 / gpt-6.1-sol
effort: high
status: done
blocked_by: []
nick_input: none
completed: 2026-12-24
---

# 0215 — A merge before the start closes no run

## Context

In the 0.3.1 course on 2026-12-24 (this clone's journal, E3802 to E3808):

1. The course took 0211 on its ticket branch,
   `t0211-finished-items-run-their-ci-side-by-side` (E3802). That
   branch's only pull request, #171, had held just the tickets and merged
   at 03:50 UTC.
2. At 07:43 UTC `step` started 0211 there (E3803), at the branch's tip
   f4f9e3a3, which is also #171's merged head.
3. Ten seconds later Crew wrote `finish 0211 landed` (E3806, "pull
   request #171 merged, seen at the branch's tip").
4. A `step` then removed the worktree under the running worker. By the
   conductor's account (not checked again here), git had dropped the
   worktree's `.git` and left the folder, so the worker's git and cargo
   commands ran in the parent checkout without a word.

0211 had to be started again on a new branch (E3813). A ticket worked on
the branch that first carried it is an ordinary case here
(`write-ticket`, step 7), so this comes back.

**Fault 1: the proof doesn't ask when.** `merged.rs` (0183) closes an
open start when a merged pull request of its branch has the branch's
local tip as its head. A run that has just started on an already merged
branch passes that at once. `EndedPr` carries no merge time, and `Run`
not the start's. The `land.pr_state` path has the same hole: `merged`,
with the tip on main.

**Fault 2: the removal asks only for a `finish landed`.**
`remove_landed` in `step.rs` skips a worktree an open start uses, then
runs `git worktree remove` for any landed one. Where Crew itself wrote
the `finish`, no worker said it was done. Without `--force` git keeps a
worktree with changes, but not a clean one with a worker in it.

**The test chosen: when it merged, not where the ticket is.** Whether
the merge left the ticket in `tickets/open/` can't decide it in Crew:
Crew knows no ticket file (`AGENTS.md` rule 4), and the project's list
may be read from a checkout behind `main`, which 0182 had to allow for.

**The class** (`AGENTS.md` rule 14): every place that takes "a pull
request of this branch merged" to mean "this run's work is in". Beside
`merged.rs`, two more were read:
- `fix claim` refuses a branch as landed when any of its pull requests
  ever merged (`gh_states` in `fix_cmd.rs`), an open one beside it or not;
- `settle` in `xtask/src/tickets/wait.rs`, behind `watch-own` and
  `wait-landed`, answers `landed` on any merged pull request of the
  ticket.

**A bug fixed before:** 0183 wrote this rule. Its aim holds and stays: a
run whose own pull request merged holds no slot.

**With 0134** (open, 0.3.1). It doesn't rewrite this code: it reuses
`merged.rs`'s proof and its one `finish`, "never a second rule", and
calls them from the watcher at each merge and once when the watcher
starts. It then releases the claims, removes the worktree, also one
`step` didn't make, and deletes the local branch. On today's proof that
would do more harm in this same case, so this ticket is better landed
first; 0134 then takes both rules as they are. If 0134 lands first, its
new paths are held to them here. Both change `merged.rs`, `step.rs`,
`wait.rs` and `docs/live-state.md`. 0134's hook that journals each
worker's usage also makes a session's end known sooner.

**Other work near it:** 0209 (a landing and its own running program) is
another fault. 0214 changes the same `blocked_by` line of 0210, on its
own branch: the conflict is trivial, keep both ids.

`effort: high`: it decides which runs are closed and which folders are
removed, and a mistake loses work or holds a slot for good.

## Nick input

`None.`

## Scope

**Touches:** `crates/shuyi-crew/src/merged.rs`, `crates/shuyi-crew/src/others.rs`, `crates/shuyi-crew/src/step.rs`, `crates/shuyi-crew/src/process.rs`, `crates/shuyi-crew/src/fix_cmd.rs`, `crates/shuyi-crew/tests/course.rs`, `crates/shuyi-crew/tests/unattended.rs`, `crates/shuyi-crew/tests/fix.rs`, `xtask/src/tickets/wait.rs`, `xtask/src/tickets/wait/tests.rs`, `docs/live-state.md`, `docs/fix.md`, `changelog/0215.md`

**In:**
- **A run is closed as landed only by a merge made after it started**,
  beside today's proof of the tip, on both paths:
  - `gh`'s list: the pull request's merge time against the start's;
  - `land.pr_state`, which gives no time: when the tip came into the
    main it lands on, read from git. A branch fast-forwarded onto a newer
    main by its worker proves nothing either: that tip is main's own.
  Where the time can't be told, the run stays a run, with one note that
  says so and names the command that closes it by hand.
- **`step` removes a landed worktree only when its worker's session is
  known to have ended**, whoever wrote the `finish`:
  - the journal says so: the run's worker or conductor wrote its
    `finish`, or, where Crew wrote it, the session's end was journaled
    (an `ended-unfinished`, or its usage) with no resume after it;
  - and no process runs in the worktree. That alone isn't enough: a
    worker between two commands has none.
  Otherwise the worktree is in `kept`, with why, and the next step looks
  again.
- **A removal is whole or not at all.** One that fails leaves the
  worktree usable, never a folder without its `.git`.
- **The two other readers of the class:** `fix claim` refuses a branch
  only for a merge that isn't older than the branch's open start; and
  `settle` doesn't answer `landed` for a pull request whose merge commit
  still has the ticket in `tickets/open/` (this repository's own tool, so
  it may read ticket files).

**Out (do not do):**
- The watcher's hearing of a merge, the claims and the branch: 0134.
- A ticket worked in several pull requests whose first merges while its
  run is open: it is still closed as landed, as today.
- A new field in the journal or in `step`'s answer, unless the merge
  time can't be had without one.

## Implementation steps

1. The replay below, failing on today's `main`.
2. The merge time in `gh`'s read (`mergedAt`) and `EndedPr`, the start's
   `at` in `Run`, and the rule for both paths. The journal's times are
   whole seconds: a merge in the start's own second counts as after it.
   Keep `unmerged` right too: an old merge doesn't end the wait of a run
   whose own pull request is open.
3. The removal: the journal's test, then `process.rs`'s look (0188's
   `held` finds a worktree's processes). For a whole removal, moving the
   folder aside first may do: check on Windows that a folder in use
   refuses the move and stays intact.
4. `fix claim` and `settle`.
5. `docs/live-state.md` (*Who writes a `finish landed`*), `docs/fix.md`
   and the changelog entry.

## Acceptance criteria

- [x] The replay: a branch whose only pull request merged earlier, at its
      tip; `step` starts the item on it; the next `step`, `course`,
      `status` and `plan` write no `finish landed`, the run still holds
      its slot, and its worktree is whole. It holds with a fake `gh` and
      with `land.pr_state`.
- [x] The same run, once it has committed and its new pull request has
      merged at its tip, is closed as landed, once. 0183's tests pass
      with their assertions unchanged.
- [x] A run whose worker merged a newer main into its already merged
      branch, a fast-forward, isn't closed.
- [x] A clean worktree of a run Crew closed, its session's end not
      journaled, is in `kept` with why, and is removed by the step after
      the end is journaled. One with a process running in it is kept.
- [x] A removal that fails leaves the worktree's `.git` in place, and
      `git rev-parse --show-toplevel` there still names it.
- [x] `fix claim` works from a run on such a branch, and still refuses
      one whose own pull request merged; `settle` answers `waiting` for a
      ticket whose merged pull request only added its file.
- [x] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- `tests/course.rs`: the replay on both paths, the later real merge, and
  the fast-forward.
- `tests/unattended.rs`: the kept worktree, then its removal; the running
  process; the failed removal.
- `tests/fix.rs` and `wait/tests.rs`: the two other readers.

**Estimated size:** medium, about 400 lines, most of them tests.

## Completion notes

A run is closed as landed only by a merge made since its start: `gh`'s
`mergedAt` against the start's time, and for `land.pr_state` the time of
the merge commit that brought the tip into main. A tip on main's own line
has no such time (a fast-forward), so the run stays one, with a note naming
the `journal finish` that closes it. A project that lands by fast-forward
and has no GitHub list therefore closes its runs by hand.

`step` keeps a landed worktree until its session is known to have ended:
the run's own `finish`, or, after one Crew wrote (told by its `why`, so the
journal has no new field), an `ended-unfinished` or the worker's usage, with
no new handle, question, answer or claim of the branch after it. After such
a close the journal takes no `ended-unfinished` any more, so `kept` names
`journal usage`. A process in the worktree keeps it too.

The removal is in a file of its own, `removal.rs`: the folder is renamed
aside (which Windows refuses while it is in use), emptied with its `.git`
last, and moved back with its tracked files when that fails. On Unix a
read-only folder in it is refused before anything is deleted.

`fix who` and `fix wait` needed the rule beside `fix claim`: a claim made
on such a branch read as landed at once.

With this branch's tests on `main`'s sources, the six new tests that run the
program fail. Only the tests near the change ran here, as the machine is
shared: the whole suite is GitHub's to run.

Guard: `a_merge_from_before_the_start_closes_no_run_and_its_own_does` and
`a_run_fast_forwarded_to_a_newer_main_is_not_closed` (`tests/course.rs`);
`a_worktree_stays_until_its_workers_end_is_known`,
`a_worktree_a_process_runs_in_stays` and
`a_removal_that_fails_leaves_the_worktree_whole` (`tests/unattended.rs`);
`a_run_on_a_branch_merged_before_it_started_claims_until_its_own_merge`
(`tests/fix.rs`); `a_merge_that_left_the_ticket_open_has_not_landed_it`
(`wait/tests.rs`).

Follow-ups: 0216 (two more readers that take an older merge for the work:
which sessions `announce` tells, and another clone's run).
