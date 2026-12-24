---
id: "0201"
title: "The watcher reads no overlap in the paths an unfinished merge brings in"
type: bug
milestone: "0.3.1"
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: done
blocked_by: ["0145"]
nick_input: none
completed: 2026-12-23
---

# 0201 — A merge in progress is no overlap

## Context

Found while working 0145, by reading the code, not seen in a course yet.
Each pass of the watcher reads the paths a live run changes now, its
staged ones among them (`changed` in `watch/overlap.rs`, 0126). While a
merge of `main` is stopped on a conflict, every path `main` changed is
staged in that worktree, so the pass can journal an `overlap` with each
run that changes one of them, and wake both for files the merging run
doesn't change. 0145 fixed the same reading in the commit's claim, with
`git::Merging`.

**Ready on landing:** it only waited for 0145's `git::Merging`, which this pull request
brings, and changes another part of the program.

## Nick input

None.

## Scope

**Touches:** `crates/shuyi-crew/src/watch/overlap.rs`, `crates/shuyi-crew/tests/watch.rs`, `docs/live-state.md`

**In:**
- During a merge, a path staged as the merged branch has it, and not
  changed since in the worktree, isn't one of the run's changes.
- `docs/live-state.md`, *Overlaps before a commit*, says so.

**Out (do not do):**
- The commit's claim (0145).
- A rebase or a cherry-pick in progress.

## Implementation steps

1. Use `git::Merging` where `changed` reads the status; test; doc.

## Acceptance criteria

- [x] A run stopped in a merge that brings in a path another run changes
      journals no `overlap` on it.
- [x] Its own uncommitted change to that path, on top of the merge, still
      does.
- [x] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- The watcher's tests: the two cases above, with a merge stopped on a
  conflict.

## Completion notes

`changed` in `watch/overlap.rs` leaves out each path `git status` shows
as staged only, with nothing in the worktree on top, whose staged entry
is the merged branch's own (`git::Merging::brings`). It leaves it out
even when the run had committed a change to it: a conflict resolved to
the merged branch's version leaves no change of the run's once the merge
is committed.

The two tests stop a real merge on a conflict: `main` changed, added and
deleted a path each, and another run changes all three. Both fail
without the fix. The changelog entry is in `changelog/0201.md`,
not `CHANGELOG.md`, so pull requests open side by side don't clash on it;
0206 collects these files at the release.

Local full runs, on a machine at 99% load, each failed one test, a
different one each time, that passes in another run: the usage window's
clock (0202) and a 10 s fetch deadline in `tests/hook.rs`.

Coordinated: told 0135, 0139, 0150, 0176, 0179, 0190, 0198 and 0199
before the first edit; no shared piece and no landing order.

The full checks passed on the commit before the last merge of `main`;
after it, the format check and the ticket lint ran here, and the rest in
CI.

Guard: `a_run_stopped_in_a_merge_overlaps_nobody_on_what_the_merge_brought`
and `a_runs_own_change_on_top_of_a_merge_still_overlaps` in
`crates/shuyi-crew/tests/watch.rs`.

Follow-ups: none
