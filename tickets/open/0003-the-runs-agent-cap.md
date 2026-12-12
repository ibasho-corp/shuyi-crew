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

**Out (do not do):**
- How many agents a ticket's own session uses: the rest of
  `engine#3733`, which moves here with the studio's tickets
  (`engine#3758`).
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
