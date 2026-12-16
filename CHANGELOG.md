# Changelog

The releases of `shuyi-crew` and `shuyi-crew-plan`, which share a
version. Each entry names the tickets it comes from (`tickets/done/`).

## Unreleased

### `shuyi-crew`

- A call that never returns times out: network git calls and project
  commands run under deadlines set in `shuyi-crew.ron`'s `deadlines`,
  a claim that times out refuses its commit, and the store's lock waits
  up to a bound, then names its holder (0024).
- The watcher compares against the `main` `land` lands on, fetched
  with `--fetch`, and marks a conflict in a `regenerated` resource
  mechanical, on which the conductor pauses nothing (0019).

## 0.1.0 — the first release

The MVP: one chat runs several tickets at once, each on its own branch,
none on another's files, and lands each that passes the project's
checks.

### `shuyi-crew`

- Reads a project's `shuyi-crew.ron` and runs the commands it names;
  `checks` runs the project's checks (0002, 0007, 0008).
- `cap`: a run's agent cap, the lower of the agents asked for and what
  the machine can build at once (0003).
- Live state shared by every worktree of a clone, under
  `<git common dir>/shuyi-crew/`: a journal, claims that grow on first
  write, and a watcher that merges the live branches against each other
  (3703). `journal start` is safe to repeat (0014).
- `plan`: what can run now, from the ready items, their footprints, the
  project's conflict verdicts and the runs in flight, with a reason for
  each item held (0010).
- `land`: a local merge queue. One item at a time, rebased, renumbered,
  regenerated, re-blessed and checked through the project's commands,
  then pushed for its pull request or merged into the local `main`
  (3704, 0011, 0036, 0037, 0038, 0043).
- `id new`: a project's next id, reserved under `refs/shuyi-crew/ids/`,
  so parallel sessions never take the same one; `land` refuses an id not
  reserved for its branch (0034).
- `status` rebuilds a chat's working memory in one budgeted answer, and
  a state-changing call without a fresh `charter` read is refused
  (3705, 0040).
- `context <item>`: a budgeted pack for one item, saying what it cut
  (3706).
- The conductor: one chat runs waves of tickets with fresh workers,
  reloads itself from `status` after a compaction, and lands what passes
  (3708).

### `shuyi-crew-plan`

- The pure planner: `no_std`, no I/O, no clock, no floats. The work
  graph, the pairwise conflict score in fixed point, and waves with a
  reason for each item held (3701).
- The steps a landing takes, and the state and context packs' budgets
  (3704, 3705, 3706).
