---
id: "0307"
title: "A run whose branch here is only behind what its pull request merged is closed as landed, not offered again: it is warned of only for a commit the merge lacks"
type: bug
change: fix
milestone: "0.4.1"
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: done
blocked_by: []
nick_input: none
completed: 2027-01-01
---

# 0307 — A merge of more than the local branch lands its run

## Context

Seen on Shuyi Engine on 2026-12-31, on 0.4.0. `gh pr update-branch` on four
open pull requests had GitHub add a merge of `main` to each branch, which the
worktrees' branches didn't get. Nick merged all four, and for each run (4130,
3853, 3386, 3253) the watcher said:

> waits for a merge that won't come: its pull request merged without the
> branch's tip; it is offered again

Nothing was missing. Checked in that clone: each merged head (`90d82b1c`,
`51c730cd`, `cbd2654f`, `32dfce9f`) is a merge commit whose first parent is
the local branch's tip of then. GitHub's *Update branch* button makes the same
commit. An item offered again may get a second worker for work that is in.

**The cause**, in `crates/shuyi-crew/src/merged.rs`: the merged head proves a
run only where it *is* the local tip.

- `at_tip` compares the two ids. `merged_at_tip`, `elsewhere` and `undated`
  rest on it.
- `unmerged` (GitHub read by Crew itself) has the same comparison, and calls
  any other merge one "without the branch's tip".
- `unproved` (the engine's way, by `land.pr_state`) gets there when git
  doesn't prove the tip either. The engine squashes, so the tip is not on its
  `main`. With merge commits the tip is, and `brought_in` closes the run;
  read by Crew itself, a merge commit fails too.
- `unproved` says the same where no list named a merged head at all: a guess.
- `unmerged` has the mirror case: a pull request updated on GitHub and then
  closed unmerged isn't at the local tip, so its run waits for good.

`hosted.rs`, `step`, `course`, `status` and `plan` all take their answer from
here (`merged::close`), so there is one place to fix.

**The fix that didn't hold:** 0183, which set the rule "the merged head is the
local tip"; 0195 built the warning on it. 0252 fixed the same mistake for the
land lock: `brought` in `land.rs` asks whether the merged head descends from
the push, fetches a head this clone lacks by its id, and has an answer for
"can't be read". Its fix didn't reach the runs.

**What stays as it is**, read in the code:

- *The branch is gone here:* `merged::runs` leaves the run out, and the sweep
  has it.
- *Uncommitted changes in the worktree:* the run is closed, as at an equal tip
  today, and `step` keeps the worktree and says why (`remove_landed`).
- *The landed branch:* `drop_branch` takes the tip the `finish` names, so a
  branch that is behind goes as any other.
- *`others.rs`* compares the merged head with `origin`'s branch, both
  GitHub's, so it has no such case.

**Until it ships:** fetch `refs/pull/<n>/head` and fast-forward the local
branch to it. By the code the next pass then closes the run: the tip is the
merged head, and the merge is later than the start. When this was written the
engine's journal had no pass since, so it isn't seen yet.

## Nick input

`None.`

## Scope

**Touches:** `crates/shuyi-crew/src/merged.rs`, `crates/shuyi-crew/src/land.rs`, `crates/shuyi-crew/tests/course.rs`, `crates/shuyi-crew/tests/hosted.rs`, `docs/live-state.md`, `studio/skills/conduct/references/journal-events.md`, `changelog/0307.md`

**Overlap:** 0294 (pull request 259) changes `merged.rs`, `tests/hosted.rs`
and the same part of `docs/live-state.md`, and `github.rs`, `hosted.rs` and
`ready.rs`, which this ticket leaves alone; start from a `main` that has it.
0291 and 0295 share `docs/live-state.md`, and 0291 `tests/hosted.rs`. 0236
reuses this proof for branches with no start: whoever is second uses the
other's.

**In:**
- **One answer to "did this merge have the run's work"**, used by every
  comparison above: the merged head is the local tip or descends from it
  (yes), the local branch has a commit it lacks (no), or it can't be read,
  with why. `land.rs`'s `brought` is that answer: shared, not written twice.
- **Yes:** closed as landed, by both reads, for a squash and for a merge
  commit. The other rules hold: merged into `land.main`, not before the run
  started (0215), at a time that is known.
- **A tip that is only an ancestor counts** for a run that made a commit
  (`Run::made`) or waits for its merge. A run that has just started is behind
  nearly any merge of its branch, and has done nothing yet. An equal tip
  counts as today.
- **No:** the warning and the offer of today.
- **Can't be read** (the head isn't here and can't be fetched, or nothing
  names it): the run stays one that waits, isn't offered, and a note says what
  couldn't be read and the `journal finish … landed --start` that closes it by
  hand. Never "landed", never "without the branch's tip".
- **A missing head is fetched** by its id, no ref written, only for a run the
  answer hangs on, and within the time the read has. A fetch that fails keeps
  no other run from its answer.
- **Closed unmerged** counts at a head that descends from the tip too.
- `docs/live-state.md` (*Who writes a `finish landed`*, and the end of a wait)
  and the conduct skill's row on a merge say the new rule.

**Out (do not do):**
- A branch GitHub updated by *rebase*: its commits are new ones, so the local
  ones do read as missing, and the warning stays.
- Moving the local branch to the merged head.
- A branch pushed under another name and then updated on GitHub: it is found
  by its tip alone (0255), and isn't found then.
- Claims of a branch with no start (0236).

## Implementation steps

1. The two tests below, failing on today's `main` with the report's words.
2. `brought` shared. `merged.rs` asks it once for each run and ended pull
   request of its branch before it sorts them, so the sorting stays free of
   git and its unit tests give the answer as data.
3. The case that can't be read, with its own words: `untold`'s are about the
   merge's time.
4. The docs, the skill's row, the changelog entry.

## Acceptance criteria

- [x] A run that waits, its local branch one merge of `main` behind the merged
      head, is closed as landed at the next `step`, and isn't in `resume`:
      by `land.pr_state` and by GitHub's answer, squashed and with a merge
      commit.
- [x] The same run with one commit of its own that the merged head lacks stays
      open, and is offered again with today's warning.
- [x] With the merged head only on `origin`, it is fetched and the run closed;
      where it can't be fetched, the run still waits, isn't offered, and the
      note names why and the call that closes it.
- [x] A run that made no commit, behind a merge of its branch, isn't closed.
- [x] An updated pull request closed unmerged ends its run's wait.
- [x] A worktree with uncommitted changes is kept when its run is closed so.
- [x] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- In `tests/course.rs`, by both reads: `a_run_behind_what_merged_is_landed`
  and `a_run_with_a_commit_the_merge_lacks_is_offered_again`. They are the
  `Guard:`.
- The merged head not in the clone: fetched, and not to be had.
- The watcher closes a run that is behind (`tests/hosted.rs`).
- Unit tests of the sorting in `merged.rs`: each answer, for a merge, a merge
  into another branch, a merge at no known time and a close.

## Completion notes

- `land.rs`'s `brought` is the one answer, now public. `merged.rs` asks it
  (`Hads::read`) before it sorts the runs, and only for a run that made a
  commit or waits and whose own tip isn't what merged. Heads this clone has
  are compared first, then the missing ones are fetched, all within the time
  of the read of GitHub, so a fetch that hangs costs no other its answer.
- A merge commit by `land.pr_state` closed a run that had made nothing and
  whose tip was only in the merge's history. It no longer does, unless the tip
  is a parent of that merge.
- Where `land.pr_state` says merged and nothing names the merged commit (no
  GitHub answer), a run that waits is no longer offered again on that guess:
  it waits on, with the note.
- A pull request closed unmerged at a head that can't be read leaves its run
  waiting too. Its note names no `journal finish … landed`, as nothing landed.
- An idle run that said nothing of a wait would have been offered while its
  merged head can't be read. Shuyi Crew journals its wait once, a `finish
  ended-unfinished` that waits for the merge, so the stop hook's plan, which
  reads no pull request, leaves it alone too. A later read ends that wait as
  any. Where `land.pr_state` alone says merged and nothing names the commit,
  such a run is offered as before: it is no proof that there was a merge of
  this work.
- The watcher's line on a closed pull request names it where it closed at a
  head past the local tip (`ended_at`).
- `step` in the first of the `Guard:` tests keeps a worktree with a change
  that isn't committed, and removes a clean one.

Guard: `a_run_behind_what_merged_is_landed` and `a_run_with_a_commit_the_merge_lacks_is_offered_again` in `tests/course.rs`, by both reads, for a squash and a merge commit; `each_answer_sorts_a_merge_past_the_tip` in `merged.rs`.

Follow-ups: none
