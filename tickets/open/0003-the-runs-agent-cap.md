---
id: "0003"
title: "A run's agent cap is the lower of the user's agent count and what the machine can build at once"
type: feature
milestone: First release
model: opus-5.5 / gpt-6.1-sol
effort: medium
status: todo
blocked_by: []
nick_input: none
completed:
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

- [ ] With fixed measures, each of the three resources can be the one
      that binds, and the user's count binds when it is lower (tested).
- [ ] The cap is never 0 on a machine that can build one session.
- [ ] `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` and `cargo deny check` pass.

## Tests required

- Unit: the arithmetic at each edge.

## Completion notes

*(Filled in by the session that completes the ticket: what was done,
deviations, notes for Nick, and always a `Follow-ups:` line naming the
tickets it leaves or saying `Follow-ups: none`. A `bug` adds a `Guard:`
line: what now fails if the problem comes back, or `Guard: none, <why>`.
A criterion that wasn't done stays unticked, `- [ ] ~~…~~ (not done:
moved to NNNN)` or `(not done: dropped, <why>)`.)*
