---
id: "0005"
title: "The first release of shuyi-crew and shuyi-crew-plan on crates.io"
type: infra
milestone: First release
model: sonnet-5 / gpt-6.1-terra
effort: medium
status: in-progress
blocked_by: ["0001", "0002", "0003", "0010", "0014", "3701", "3703", "3704", "3705", "3706", "3708", "engine#3513", "engine#3516", "engine#3758", "engine#3917"]
nick_input: setup
completed:
---

# 0005 — The first release on crates.io

## Context

The crate names `shuyi-crew` and `shuyi-crew-plan` are held on crates.io
by `0.0.0` placeholders (`engine#3757`). The first release is a version
that does something: Shuyi Crew reads a project's `shuyi-crew.ron` and
runs its commands (0002), with the agent cap (0003), its tickets linted
(0001), and the MVP the tickets moved from Shuyi Engine
(`engine#3758`) and 0010 make of it (*Nick input*).

## Nick input

**Setup:** publish the two crates with a crates.io token of your own,
scoped to them and short-lived, when the agent says they are ready
(the agent never handles the token).

**Decided** (Nick, 2026-12-12): the first release is the MVP, "minimally
useful", not the skeleton `main` is today: one chat runs several
tickets at once, each on its own branch, none on another's files, and
lands each that passes the project's checks. It waits for 0010 (`plan`),
3703 (done the same day), 3704 and 3708, none of them cut down, and everything they wait
on: 3705, 3706 and 0014 (3708's blockers), and the engine's
`engine#3513` and `engine#3917` (theirs). `blocked_by` names them all,
the done ones too (0014 added 2026-12-14, when 3708 came to wait on it).

0006 is no longer a blocker (the agent's call, 2026-12-12): its
acceptance needs the engine's `crew-watch.yml` (`engine#3772`), which
waits on `engine#3771`, so it could only hold the release on the
engine. It wires the releases after the first to the engine's watcher.

## Scope

**In:**
- `publish = true` and the versions (`0.1.0`), a `README.md` and
  `description`, `keywords` and `categories` for each crate.
- A `CHANGELOG.md` for the release.
- `cargo publish --dry-run` of both, in order (the planner first).
- A git tag `v0.1.0` on the released commit, and a GitHub release.

**Out (do not do):**
- A release workflow that publishes on its own: a later ticket, if the
  releases come often enough to need one.

## Implementation steps

1. *(Done 2026-12-12: Nick's answer is in* Nick input *and*
   `blocked_by`*.)*
2. When they're done, prepare the crates and dry-run them. *(Done
   2026-12-15, in the PR `[0005] Prepare …`: the ticket stays open, as
   `in-progress`, until step 3, because the crates are published from
   the merged commit on `main`, which the tag names.)*
3. Hand Nick the publish commands; tag and release after. A second PR
   fills in the completion notes and moves the ticket to `done/`.

## Acceptance criteria

- [ ] Both crates are on crates.io at `0.1.0`, and `cargo install
      shuyi-crew` runs `shuyi-crew --version`.
- [ ] The tag and the GitHub release exist.
- [ ] `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` and `cargo deny check` pass.

## Tests required

- The dry runs, in the completion notes.

## Completion notes

*(Filled in by the session that completes the ticket: what was done,
deviations, notes for Nick, and always a `Follow-ups:` line naming the
tickets it leaves or saying `Follow-ups: none`. A `bug` adds a `Guard:`
line: what now fails if the problem comes back, or `Guard: none, <why>`.
A criterion that wasn't done stays unticked, `- [ ] ~~…~~ (not done:
moved to NNNN)` or `(not done: dropped, <why>)`.)*
