---
id: "0017"
title: "The watcher keeps watching: a pair it can't merge is a note, not the end of the loop, and a run the sweep lets go of has its conflicts cleared"
type: bug
milestone: First release
model: opus-5.5 / gpt-6.1-sol
effort: medium
status: todo
blocked_by: []
nick_input: none
completed:
---

# 0017 — The watcher survives a bad pair and clears gone runs

## Context

Found by the harness-audit doc of "Unhobbling agent harnesses"
(claude.dev blog, 2026-12-08), second pass of 2026-12-13: H4, a failure
that looks like success, and stale state with no note.

- `watch::pass` calls `conflicts(root, &a, &b)?`. When a branch is
  deleted between `runs()` and the merge, `conflicts` falls back to its
  raw name, `git merge-tree` fails, and the `?` ends the pass; the `?`
  in `live.rs`'s watch loop then ends the watcher with exit 1. A
  long-running watcher stops on one bad pair, and the conductor sees no
  new `conflict` events, which looks like "no conflicts" while nobody
  is watching.
- The sweep closes a gone run's starts with `outcome-unknown` "so the
  history never ends on an open start", but leaves its `conflict`
  pairs. `last_states` keeps a pair in conflict until a `cleared`
  event, and a gone branch is never merged again. A conductor that
  pauses on conflicts (3708) keeps the surviving run paused with
  nothing saying why.

## Nick input

None.

## Scope

**In:**
- A pair whose merge fails becomes a note naming the pair and git's
  reason, and the pass goes on. `watch` exits non-zero only on store
  errors.
- When the sweep lets go of a run, it writes `cleared` for each pair
  naming that branch whose last state is a conflict, with an optional
  `why: "branch gone"` (journal schema minor version).
- **Either order with 3705:** if 3705 is done, `status` shows the age of
  the watcher's last pass, so a dead watcher is visible; if not, 3705
  adds it.

**Out (do not do):**
- The watcher's base and mechanical paths: 0019.

## Implementation steps

A suggested plan.

1. The per-pair note in `watch::pass`.
2. `cleared` from the sweep.

## Acceptance criteria

- [ ] A pass with one pair whose branch was deleted after `runs()` notes
      that pair and still reports the other pairs; `watch` keeps
      running.
- [ ] `conflict(a, b)`, then `b` deleted and swept: the pair's last state
      is `cleared`, with `why`.
- [ ] Every error path of `watch::pass` other than the store's is a
      note: a test per path. (Guard for the class.)
- [ ] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- Unit: `last_states` after a sweep's `cleared`.
- Integration: a pass with a branch deleted mid-pass.

## Completion notes
