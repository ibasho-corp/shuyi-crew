---
id: "0201"
title: "The watcher reads no overlap in the paths an unfinished merge brings in"
type: bug
milestone: "0.3.1"
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: in-progress
blocked_by: ["0145"]
nick_input: none
completed:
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

- [ ] A run stopped in a merge that brings in a path another run changes
      journals no `overlap` on it.
- [ ] Its own uncommitted change to that path, on top of the merge, still
      does.
- [ ] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- The watcher's tests: the two cases above, with a merge stopped on a
  conflict.

## Completion notes

*(Filled in by the session that completes the ticket: what was done,
the choices a reader wouldn't expect, notes for Nick, and always a
`Follow-ups:` line naming the tickets it leaves or saying `Follow-ups:
none`. A `bug` adds a `Guard:` line: what now fails if the problem comes
back, or `Guard: none, <why>`.)*
