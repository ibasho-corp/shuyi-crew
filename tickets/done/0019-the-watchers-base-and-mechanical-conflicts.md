---
id: "0019"
title: "The watcher compares against the base `land` uses, fetched when asked, and marks a conflict in a regenerated resource as mechanical, so the conductor pauses only on real ones"
type: feature
milestone: First release
model: opus-5.5 / gpt-6.1-sol
effort: medium
status: done
blocked_by: []
nick_input: none
completed: 2026-12-15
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
- `watch` takes its base from the same setting `land` uses (3704's
  `land.to` and `land.main`: the local `main` for `LocalMain`, and
  `origin/<main>` for `PullRequest`). With `--fetch` it updates
  `origin`'s `<main>` (`land.main`, not always `main`) before each
  pass, into an explicit destination (`git fetch --no-recurse-submodules
  --no-write-fetch-head --no-tags origin
  +refs/heads/<main>:refs/remotes/origin/<main>`): a bare `git fetch
  origin <main>` moves `origin/<main>` only when the configured fetch
  refspec covers it, and succeeds without moving it when not, and
  without `--no-tags` git also creates the tags that point into what it
  fetched; without `--no-recurse-submodules`, a fetched commit that
  moves a populated submodule makes git fetch that submodule too, and
  an unreachable submodule remote fails the fetch though `origin/<main>`
  moved (all probed on Git 2.55). Nothing else is fetched, and nothing
  is pushed.
- `watch` maps each conflicting path through the project's `resources`
  command, and marks paths of a resource with a new optional
  `regenerated: true` flag in the resources answer as mechanical in the
  `conflict` event (journal schema minor version; `resources` answer
  minor version, additive): 3704's `regenerate` rewrites them at land.
  A pair's state is its paths with their marks, not its paths alone, so
  a path that stays conflicting but stops (or starts) being mechanical
  writes a new `conflict` event.
  A path of an `Append` resource isn't mechanical on that alone: git
  reports two appends at the same end of a file as a content conflict,
  the rebase stops on it, and `land` has no step that resolves it.
  Nor is a path that either side deleted, which `regenerate` need not
  rewrite (and the item's deletion fails the landing, below): `watch` reads `merge-tree`'s stage lines (dropping
  `--name-only`), and a path with no stage 2 or no stage 3 entry is a
  deletion, not mechanical. Nor is a path that a commit of an item's
  own range (from its fork with the base to its tip; for a conflict
  between two runs, either's) deletes, though a later commit adds it
  back: the tips' merge shows all three stages, but the rebase replays
  that commit and stops on the deletion (`git log --diff-filter=D
  --name-only <fork>..<tip>`; probed on Git 2.55).
- `land`'s rebase step exists: 3704 is done, and its rebase takes
  `main`'s side (`git checkout --ours`) of each conflicted path the
  project's `land.mechanical` command prints, and fails a stop with any
  other path (`docs/land.md`, step 2). This ticket adds no rebase step.
  The watcher's `regenerated` marking and `land.mechanical` must agree:
  `docs/land.md` and `docs/live-state.md` say a project's
  `land.mechanical` prints the paths of its `regenerated` resources,
  and the fixture's does. A path the item
  deleted, which that step restores from `main`, fails the landing
  once 0031 is done (0031's last rule).
- **Either order with 3708:** if 3708 is done, its journal-event table
  pauses a run only on a conflict with a non-mechanical path; if not,
  3708 does. The rebase step that lets the pause go is 3704's
  (above).
- `docs/live-state.md` says how stale the base may be with and without
  `--fetch`, and that a submodule both sides moved is judged with the
  submodule commits this clone has (below).

**Out (do not do):**
- Watching other clones' branches: 0020.
- Telling a submodule conflict that only missing commits cause from a
  real one. When both sides move a submodule, `merge-tree` fast-forwards
  it only if this clone has both commits, and otherwise reports a
  conflict (probed on Git 2.55), which `watch` journals as it reports
  it, not mechanical. `land`'s rebase, lacking the same commits, stops on
  it too, so the pause isn't needless there; `--fetch` stays non-recursive
  (above). Documented limit.

## Implementation steps

A suggested plan.

1. The base setting and `--fetch`.
2. The resources mapping and the `mechanical` field.
3. The fixture's `land.mechanical`, printing its `regenerated` paths.

## Acceptance criteria

- [x] A bare remote advanced by another clone: `watch --once --fetch`
      reports the new base conflict, and without `--fetch` the docs'
      staleness note holds.
- [x] A clone whose `remote.origin.fetch` doesn't cover `main`: `watch
      --once --fetch` still moves `origin/main` to the remote's `main`,
      and creates no tag the remote has.
- [x] A remote `main` that moves a populated submodule whose own remote
      is unreachable: `watch --once --fetch` moves `origin/main`, fetches
      nothing for the submodule, and doesn't fail.
- [x] A `PullRequest` project whose `land.main` is `trunk`: `watch
      --once --fetch` moves `origin/trunk` and compares against it.
- [x] A project without a remote is watched against local `main`.
- [x] Two branches that both change a lockfile-like fixture resource
      marked `regenerated` give a `conflict` with that path marked
      mechanical; a conductor fixture doesn't pause on it; and `land`
      lands the second one after the first: its rebase stops on that
      path, takes `main`'s side, continues, and the fixture's
      `regenerate` rewrites it to include both branches' entries.
- [x] A rebase stop with a regenerated path and another conflicting
      path fails the item, with `main` untouched.
- [x] A branch that deletes a `regenerated` fixture file which another
      branch modified gives a `conflict` with that path not mechanical;
      the conductor fixture pauses on it. (Landing the deleting item
      after the other: 0031's criterion.)
- [x] A branch that deletes a `regenerated` fixture file in one commit
      and adds it back changed in a later one, against a base that
      changed it, gives a `conflict` with that path not mechanical; the
      conductor fixture pauses on it. (Its landing: 0031's criterion.)
- [x] A pair already journaled with a `regenerated` path mechanical,
      whose branch then deletes that file and adds it back: the next
      pass writes a new `conflict` with the same path not mechanical,
      and the conductor fixture pauses on it.
- [x] Two branches that each append a different line to the end of an
      `Append` fixture resource not marked `regenerated` give a
      `conflict` with that path not mechanical; the conductor fixture
      pauses on it.
- [x] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- Unit: the mechanical marking from a fixture resources answer, an
  `Append` resource without `regenerated` included, and a
  `regenerated` path with only stages 1 and 2 (modify/delete) not
  marked, and one with all three stages that a commit of the range
  deleted not marked; the pair's state comparison seeing a change of
  mark alone.
- Integration: a bare remote and two clones for `--fetch`, one with a
  fetch refspec that doesn't cover `main`, one with a submodule whose
  remote is gone, and a `land.main` of `trunk`; two branches landed in turn
  over a conflicting `regenerated` fixture resource, and over it plus
  another conflicting path.

## Completion notes

Done on 2026-12-15.

- `watch`'s base is `report::target`, the `main` `land` rebases on
  (`live.rs`); `--base` still overrides it. `--fetch` runs the new
  `git::fetch_main` before each pass; a clone without `origin`, or a
  fetch that fails, is a note, and the pass compares with what was last
  fetched. Deviation: `land`'s own fetch now goes through the same
  `git::fetch_main`, so it too makes no tag, fetches no submodule and
  leaves `FETCH_HEAD`: one fetch of `main`, not two that drift.
- `watch` reads `merge-tree --write-tree -z` (stages, not
  `--name-only`); `claim::regenerated` reads the optional `regenerated`
  of the `resources` answer (v1.1); `watch::mechanical` keeps a path only
  with stages 2 and 3 and no deletion in a run's range (`git log -z
  --no-renames --diff-filter=D`). The `conflict` event's `mechanical`
  is optional and left out when empty, so `v` stays 1 and an older
  build passes over it (journal schema v1.1). A `resources` command
  that fails is a note, and no path is marked.
- The `resources` answer carries no merge kind, so "an `Append`
  resource" is a resource not marked `regenerated`; it is never
  mechanical on that alone.
- The conductor fixture is `shuyi_crew::conduct::pauses`, the
  journal-event table's rule as a pure function, which the integration
  tests apply to the journaled events; `tests/conduct.rs` holds the
  table to it. The conduct skill no longer passes `--base <main>` and
  passes `--fetch` for a pull-request project.
- Tests: unit tests in `watch.rs` (the marking, modify/delete, a range
  deletion, a change of mark alone) and `conduct.rs`; `tests/watch.rs`
  for every criterion, its fixture's `land.mechanical` printing the
  `regenerated` paths. Dropping `--no-tags` or
  `--no-recurse-submodules` from the fetch fails two of them.

Follow-ups: none.
