---
id: "0005"
title: "The first release of shuyi-crew and shuyi-crew-plan on crates.io"
type: infra
milestone: First release
model: sonnet-5 / gpt-6.1-terra
effort: medium
status: todo
blocked_by: ["0001", "0002", "0003", "0006"]
nick_input: setup
completed:
---

# 0005 — The first release on crates.io

## Context

The crate names `shuyi-crew` and `shuyi-crew-plan` are held on crates.io
by `0.0.0` placeholders (`engine#3757`). The first release is a version
that does something: Shuyi Crew reads a project's `shuyi-crew.ron` and
runs its commands (0002), with the agent cap (0003), its tickets linted
(0001), and whichever of the tickets moved from Shuyi Engine
(`engine#3758`) Nick wants in it.

## Nick input

**Setup:** publish the two crates with a crates.io token of your own,
scoped to them and short-lived, when the agent says they are ready
(the agent never handles the token). Before that, a product decision:
which of the moved tickets the first release waits for (`blocked_by`
here then names them).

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

1. Ask Nick which moved tickets the release waits for; write them into
   `blocked_by`.
2. When they're done, prepare the crates and dry-run them.
3. Hand Nick the publish commands; tag and release after.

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
