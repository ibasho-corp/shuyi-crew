---
id: "0003"
title: "A run's agent cap is the lower of the user's agent count and what the machine can build at once"
type: feature
milestone: First release
model: opus-5.5 / gpt-6.1-sol
effort: medium
status: done
blocked_by: []
nick_input: none
completed: 2026-12-12
---

# 0003 — A run's agent cap

## Context

The cap half of Shuyi Engine's `engine#3733`. Nick, 2026-12-02: a run
goes "up to a hardware limited cap (i.e on a powerful machine like mine,
maybe 10 sessions can run at once)", and the user's agent count is a
hard cap over a whole run, follow-ups included. Two limits, counted
apart:

- **Agents:** the count the user gives.
- **Sessions that build:** each worker has its own worktree and
  `target/` and runs the project's build, which the machine bounds
  (cores, memory, the free disk under the worktrees); a read-only agent
  builds nothing.

**Either order with 3705:** if 3705 is done, add both caps and what
bound each to `status`; if not, nothing to do (3705 shows them).

## Nick input

None.

## Scope

**In:**
- A function of `shuyi-crew` (not the planner: it reads the machine)
  that measures the machine (logical cores, free memory, free disk on
  the worktrees' volume) and returns how many building sessions fit,
  from a per-session need the project may set in `shuyi-crew.ron` (a
  default when it doesn't).
- The run's cap: the lower of the user's agent count and that number,
  as plain integers handed to the planner (no float crosses into
  `shuyi-crew-plan`).
- `shuyi-crew cap [--agents <n>]` printing both limits and the cap, and
  why the lower one is lower.
- Each worker's build gets its share of the cores: with more than one
  building session, the build command `shuyi-crew.ron` names is given
  the cores divided among the running sessions (cargo's `--jobs` for a
  Rust project), so ten builds don't each claim every core.
- One table of roles (planner, worker, validator, retro), each mapped to
  a member of the item's model pair and an effort, the validator taking
  the other family when both are available, and otherwise the available
  member or an override the user chose (from engine 3733 as it was
  planned, and the engine's research report 2925, rows 39 and 41).

**Out (do not do):**
- How many agents a ticket's own session uses: the `agents:` key of
  `engine#3733`, which stays the engine's; the planner reads it (3701).
- Starting sessions.

## Implementation steps

1. The machine's measures, behind a trait so tests give fixed ones.
2. The cap's arithmetic in integers, with tests at each limit's edge.
3. The subcommand.

## Acceptance criteria

- [x] With fixed measures, each of the three resources can be the one
      that binds, and the user's count binds when it is lower (tested).
- [x] The cap is never 0 on a machine that can build one session.
- [x] `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` and `cargo deny check` pass.

## Tests required

- Unit: the arithmetic at each edge.

## Completion notes

`shuyi-crew` is now a library and a binary. `machine` measures the
machine behind the `Machine` trait (`ThisMachine`: `available_parallelism`
for the cores, `sysinfo` (MIT) for free memory and the free disk of the
volume holding the worktrees). `cap` does the integer arithmetic:
`building_sessions` divides each resource by a `SessionNeed` (default 2
cores, 4 GiB, 10 GiB) and keeps the lowest, `run_cap` takes the lower of
that and the user's count, `jobs_per_session` splits the cores among the
building sessions (at least 1 each) and `with_jobs` fills a command's
`{jobs}` placeholder. `roles` holds the table of roles (planner, worker,
validator, retro), each with a member of the item's model pair and an
effort; the validator takes the other member, or with one member
available that member or the user's chosen model. No nesting depth is set
anywhere (report 2925, row 41). `shuyi-crew cap [--agents <n>]` prints
the three shares, both limits, the cap, which one binds and why, and the
jobs per session at the cap. It exits 1 when the machine fits no session.
On Nick's machine it reports 10 sessions, bound by memory.

Deviations:
- Nothing reads `shuyi-crew.ron` yet; that is 0002, worked at the same
  time. The docs page now has the `session` need and the `{jobs}`
  placeholder in `checks`; reading them is 0007, after 0002. Until then
  `cap` uses the default need.
- `cap` measures the disk of the current directory. Nothing places
  worktrees yet, so that stands in for the worktrees' volume.
- The planner gets the cap as a plain `u32`. The planner has no input
  type yet (3701), so nothing is added to `shuyi-crew-plan`.
- 3705 isn't done, so `status` shows nothing here (3705 shows the caps).

Follow-ups: 0007 (`cap` reads `session` from `shuyi-crew.ron`, `checks` get `{jobs}`)
