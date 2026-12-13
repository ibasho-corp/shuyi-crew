---
id: "0019"
title: "The watcher compares against the base `land` uses, fetched when asked, and marks a conflict in a regenerated resource as mechanical, so the conductor pauses only on real ones"
type: feature
milestone: First release
model: opus-5.5 / gpt-6.1-sol
effort: medium
status: todo
blocked_by: []
nick_input: none
completed:
---

# 0019 — The watcher's base and mechanical conflicts

## Context

Found by the coordination lens of the second unhobbling pass
(2026-12-13), after "Unhobbling agent harnesses" (claude.dev blog,
2026-12-08). Both gaps hide or drown the implicit concurrency the
watcher exists to show.

- **A stale or wrong base.** `watch`'s base defaults to `origin/main`
  (`live.rs`), and nothing in `src` fetches it except `refs.rs`'s
  claim-ref fetch. `pass()` merges against whatever was last fetched,
  so a landing made from another clone or on GitHub doesn't show up as
  a conflict for in-flight runs. A game lands on local `main` (3704), so
  for it the default base is the wrong ref, and the base comparison
  drops out with only a note.
- **Mechanical conflicts look like real ones.** The watcher journals
  every path `git merge-tree --name-only` reports. Lockfiles conflict
  whenever two items add dependencies, and generated files conflict
  though 3704's `regenerate` rewrites them at land. 3708's conductor
  pauses the later run on each, which costs slots and wall-clock time
  and teaches agents to ignore conflict events.

## Nick input

None.

## Scope

**In:**
- `watch` takes its base from the same setting `land` uses (local
  `main` for a project without a remote; 3704's, or `origin/main` until
  3704 is done). With `--fetch` it updates `origin`'s `main` before each
  pass, into an explicit destination (`git fetch --no-write-fetch-head
  origin +refs/heads/main:refs/remotes/origin/main`): a bare `git fetch
  origin main` moves `origin/main` only when the configured fetch
  refspec covers it, and succeeds without moving it when not. Nothing
  else is fetched, and nothing is pushed.
- `watch` maps each conflicting path through the project's `resources`
  command, and marks paths of a resource with a new optional
  `regenerated: true` flag in the resources answer as mechanical in the
  `conflict` event (journal schema minor version; `resources` answer
  minor version, additive): 3704's `regenerate` rewrites them at land.
  A path of an `Append` resource isn't mechanical on that alone: git
  reports two appends at the same end of a file as a content conflict,
  the rebase stops on it, and `land` has no step that resolves it.
  Nor is a path that either side deleted, since `land` fails that stop
  (below): `watch` reads `merge-tree`'s stage lines (dropping
  `--name-only`), and a path with no stage 2 or no stage 3 entry is a
  deletion, not mechanical.
- `land`'s rebase runs before `regenerate`, so it would stop on a
  mechanical path first. When a rebase stop's every conflicted path is
  of a `regenerated` resource, `land` takes `main`'s side of them (`git
  checkout --ours`, which in a rebase is the side rebased onto), adds
  them and continues, at each such stop; `regenerate` then rewrites
  them. A stop with any other path, or a conflict in which either side
  deleted the path (git's `UD`, `DU` or `DD`: taking `main`'s side
  would restore a file the item deleted, and `regenerate` need not
  remove it), fails the item as before; only both-modified or
  both-added paths (`UU`, `AA`) take `main`'s side. **Either order
  with 3704:** whichever of the two is done second adds the step to
  `land`'s rebase, with the two landing criteria below.
- **Either order with 3708:** if 3708 is done, its journal-event table
  pauses a run only on a conflict with a non-mechanical path; if not,
  3708 does. The pause is dropped only once the rebase step above
  exists.
- `docs/live-state.md` says how stale the base may be with and without
  `--fetch`.

**Out (do not do):**
- Watching other clones' branches: 0020.

## Implementation steps

A suggested plan.

1. The base setting and `--fetch`.
2. The resources mapping and the `mechanical` field.
3. The rebase step for mechanical paths, in 3704's `land` or here.

## Acceptance criteria

- [ ] A bare remote advanced by another clone: `watch --once --fetch`
      reports the new base conflict, and without `--fetch` the docs'
      staleness note holds.
- [ ] A clone whose `remote.origin.fetch` doesn't cover `main`: `watch
      --once --fetch` still moves `origin/main` to the remote's `main`.
- [ ] A project without a remote is watched against local `main`.
- [ ] Two branches that both change a lockfile-like fixture resource
      marked `regenerated` give a `conflict` with that path marked
      mechanical; a conductor fixture doesn't pause on it; and (with
      the rebase step) `land` lands the second one after the first: its
      rebase stops on that
      path, takes `main`'s side, continues, and the fixture's
      `regenerate` rewrites it to include both branches' entries.
- [ ] With the rebase step, a rebase stop with a regenerated path and
      another conflicting path fails the item, with `main` untouched.
- [ ] A branch that deletes a `regenerated` fixture file which another
      branch modified gives a `conflict` with that path not mechanical;
      the conductor fixture pauses on it. With the rebase step, landing
      the deleting item after the other fails at the rebase stop, with
      `main` untouched and the file not restored on the item.
- [ ] Two branches that each append a different line to the end of an
      `Append` fixture resource not marked `regenerated` give a
      `conflict` with that path not mechanical; the conductor fixture
      pauses on it.
- [ ] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- Unit: the mechanical marking from a fixture resources answer, an
  `Append` resource without `regenerated` included, and a
  `regenerated` path with only stages 1 and 2 (modify/delete) not
  marked.
- Integration: a bare remote and two clones for `--fetch`, one with a
  fetch refspec that doesn't cover `main`; two branches landed in turn
  over a conflicting `regenerated` fixture resource, and over it plus
  another conflicting path.

## Completion notes
