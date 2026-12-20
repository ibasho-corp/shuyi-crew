---
id: "0126"
title: "The watcher sees two runs of this clone on the same file before either commits, from their worktrees' own changes, an add/add included, and journals it so both runs and the conductor hear of it"
type: feature
milestone: "0.3.0"
model: opus-5.5 / gpt-6.1-sol
effort: high
status: done
blocked_by: []
nick_input: none
completed: 2026-12-20
---

# 0126 — The watcher sees overlaps before a commit

## Context

**The sev0 blocker: the course's priority, at Nick's request (2026-12-19).** Nick calls this ticket, with the other two of 0124, 0125 and 0126, the sev0 blocker. One of the
three core faults the eval of the course "Finish 0.3.0" found, with
0124 (peers) and 0125 (landing order). Every other worker of the course
is paused until the three land, then resumes on the fixed behaviour. So
this ticket waits on nothing, 0042 included.

**What is missed.** Claims are taken only at a commit (`claim
--staged`, the PreToolUse hook on `git commit`), and `watch` merges
committed branch tips (`watch.rs`, `git merge-tree --write-tree`). A
whole session of uncommitted work is invisible to the claims, the
watcher and the pane. Twenty minutes into the course (the eval's §4),
with nothing committed but start commits:

- `studio/hooks/codex.json`: **add/add** by 0042 and 0048, with
  different contents;
- `crates/shuyi-crew/src/hook.rs`, `crates/shuyi-crew/tests/hook.rs`,
  `crates/shuyi-crew/src/main.rs`, `docs/studio-hooks.md`: 0042 and
  0048;
- `crates/shuyi-crew/src/live.rs`: 0042 and 0121.

No agent and no journal event knew of any. `docs/live-state.md` says a
run claims a resource when it first writes it, which today means when
it stages it.

The course's runs are worktrees of the conductor's clone
(`.worktrees/<id>`), so the watcher there can read their working trees.
3731 decided that a hook never claims on an edit (a claim is pushed and
refuses, which an exploratory edit must not do), so this ticket claims
nothing either: it journals what it sees. 0121 filters which conflicts
wake the conductor; this ticket's events are of the course's runs, so
they wake it. Neither 0121 nor 0127 (the store's
lock during a pass) blocks it: whichever lands second keeps the worktree reads
outside the lock and the wake filter over the new events.

## Nick input

None.

## Scope

**Touches:** `crates/shuyi-crew/src/watch.rs`, `crates/shuyi-crew/src/live.rs`, `crates/shuyi-crew/src/store.rs`, `crates/shuyi-crew/src/conduct.rs`, `docs/live-state.md`, `studio/skills/conduct/SKILL.md`, `studio/skills/conduct/references/journal-events.md`, `studio/skills/conduct/references/worker-brief.md`

**In:**
- **Each run's own changes.** Each watcher pass reads, for each open
  run with a worktree in this clone, the paths it changes: committed
  since its fork from the base, staged, unstaged and untracked (not
  ignored), as resources through the project's `resources` command as
  the claims do.
- **A pair on one resource is journaled.** Two runs changing one
  resource is one event per pair state (as `conflict` is), naming the
  resources and marking which are uncommitted and which are add/add.
  Whether it is a field on `conflict` or a kind of its own is the
  worker's choice; the journal schema gains it additively. It clears
  when the pair no longer shares a resource. A resource only
  `regenerated` is marked mechanical, as today.
- **Who hears it.** It ends `watch --until-event` for the conductor;
  the conduct skill's journal-event table says what the conductor does
  (tell both runs, by 0124's address where it exists); the worker's
  brief says a worker told of one announces to that peer and agrees an
  owner before committing the shared file (the announce step's *me
  too*).
- **Resuming the paused workers.** The conduct skill's line for
  resuming paused runs says the conductor runs one watcher pass first,
  and tells each run of the overlaps it journals before it resumes.

**Out (do not do):**
- Claiming on an edit, or a hook that refuses one: 3731's decision.
- Reading another clone's working trees (only its pushed branches, as
  today).
- Which conflicts wake the conductor otherwise: 0121.

## Implementation steps

1. Each run's changed paths from its worktree (`git status
   --porcelain -z` and the fork's diff), mapped to resources, outside
   the store's lock.
2. The pair state, its event and its clearing; the conductor's row and
   the brief's line.

## Acceptance criteria

- [x] Two runs in a temp repository's worktrees, each with an
      uncommitted edit of one file: one watcher pass journals one event
      naming the file as uncommitted; a second pass writes nothing new
      (a test).
- [x] Two runs each adding the same untracked file: the event marks it
      add/add (a test).
- [x] When one run drops its edit, the next pass clears the pair (a
      test).
- [x] The event ends `watch --until-event`, and the conduct skill's
      table has its row (a test reads the row).
- [x] The conduct skill tells resumed workers of the overlaps the first
      pass found, and the brief tells a worker what to do with one.
- [x] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- Temp repositories with two worktrees: an edit/edit, an add/add, a
  clearing, and a file only one side touches (no event).

## Completion notes

The event is a kind of its own, `overlap` (`a`, `b`, `resources`, and
`uncommitted`, `add_add`, `mechanical` each left out when empty), cleared
by `overlap-cleared` (`why` when a side is no longer a live run), both
additive in the journal schema; a field on `conflict` would have mixed
two pair states that clear apart. The reading is in
`crates/shuyi-crew/src/watch/overlap.rs`, called from `watch::pass`
before the store's lock is taken (the lock is held only to read the
runs, then to journal). `uncommitted` marks a resource one side changes
only uncommitted; `add_add` one holding a path absent at both forks and
present in both worktrees.

Not expected: `overlap` ends `watch --until-event` but `overlap-cleared`
doesn't (it needs nothing of the conductor, which 0122 keeps lean). A
listed resource counts for a run only when one of its `paths` is one of
the run's, since a `resources` command may list a resource whatever it is
given (the watch tests' fixture does). Each run's `work-report.json` at
its worktree's root, which every brief has it write, is never an overlap.
Two tests of `tests/live.rs` now also see the overlap their committed
edits make, and their watcher cursors follow the journal rather than a
fixed id.

After review: a run whose `resources` command fails, or whose fork git
can't read, is left unread (its pairs keep their state) rather than
mapped to its files alone (a test tells unrelated histories, no fork,
from a git failure); the paths are those changed now (the net diff and
the status), and `committed` means touched by any commit of the range
(`git log`); a tracked file deleted from the
index and written again is not added, and a resource one side deletes
is never mechanical. A pair another pass journaled after this pass read
the worktrees is left to it, and a state journaled before a side's open
start is journaled anew for the new run. A resumed run is told of every
overlap still open in the journal, not only the pass's new ones. The
test fixtures keep the watch tests' own named folders, as each test
runs once in its own process.

Coordinated: no peers (this run's announce from the journal on
2026-12-20, before the first edit: no other open start of its course).

Follow-ups: none.
