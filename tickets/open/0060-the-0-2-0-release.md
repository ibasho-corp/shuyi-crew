---
id: "0060"
title: "Release 0.2.0 of shuyi-crew and shuyi-crew-plan: the 0.1.0 MVP with its bugs fixed and its watcher, claims, land and help hardened"
type: infra
milestone: "0.2.0"
model: sonnet-5 / gpt-6.1-terra
effort: medium
status: todo
blocked_by: ["0016", "0017", "0019", "0020", "0024", "0026", "0028", "0029", "0031", "0041", "0061"]
nick_input: setup
completed:
---

# 0060 — Release 0.2.0

## Context

0.1.0 (0005) shipped the MVP: one chat runs several tickets at once and
lands each that passes. The MVP was defined by what it needed (0010,
3703, 3704, 3708 and their blockers), so about thirty tickets filed
under the old "First release" milestone were still open when it shipped.
Some are bugs in what is now on crates.io (0013, 0015, 0018, landed
since; 0017 and 0024, open), and the rest harden the loop 0.1.0 shipped:
claims, the watcher, `plan`, `land`, the help, the store's handling of
project output.

This ticket re-cuts the milestones (the agent's call, 2026-12-15):

- **`0.2.0`**: the 0.1.0 loop, fixed and hardened. Its crate-shipping
  tickets are this ticket's `blocked_by`. The repository-process tickets
  in it (0022, 0023, 0025, 0027, 0030, 0056) change neither published
  crate, so they land whenever they are ready and don't hold the
  release. 0006 (a release reaches the engine) lands before 0.2.0 if
  `engine#3772` is ready, so 0.2.0 is the first release the engine's
  watcher sees; it doesn't hold the release either.
- **`0.3.0`**: Shuyi Studio for Claude Code (0044, 0045, 0046, 0042),
  then Codex (0048) and Grok Build (0049). 0046 waits on Nick's
  sign-off, which should not hold the fixes above.
- **`Engine: studio`**: 0039, 0047 and 0051 move there, since each
  waits on a ticket of that milestone (3710, 3714, 3751).

0016, 0019 and 0024 have pull requests open (#39, #45, #46) and keep
their `First release` milestone in this change, to leave those branches
alone; they ship in 0.2.0 all the same, and are in `blocked_by`.

0052 notes that its change to `shuyi-crew-plan`'s API makes the
planner's next release 0.2.0. 0052 is in `Engine: studio` and is not in
this release; if it lands after 0.2.0, the release that carries it is
the next minor version.

## Nick input

**Setup:** publish the two crates with a crates.io token of your own,
scoped to them and short-lived, when the agent says they are ready, as
for 0.1.0 (the agent never handles the token).

## Scope

**In:**
- The version `0.2.0` for both crates, and `shuyi-crew`'s dependency on
  `shuyi-crew-plan` at `0.2.0`.
- A `0.2.0` entry in `CHANGELOG.md`, naming the tickets behind it (those
  in `tickets/done/` since 0.1.0 that change either crate): its
  `Unreleased` section becomes `0.2.0`, and a ticket that landed without
  a line there gets one.
- `cargo publish --dry-run` of both, in order (the planner first).
- A git tag `v0.2.0` on the released commit, and a GitHub release.

**Out (do not do):**
- A release workflow that publishes on its own (0005's *Out* still
  holds).
- Waiting on 0006, the process tickets, or any `0.3.0` ticket.

## Implementation steps

1. When `blocked_by` is done, bump the versions, write the changelog
   entry and dry-run both crates.
2. Hand Nick the publish commands. As for 0.1.0, the ticket stays open
   while that PR merges; the crates are published from its merged commit
   on `main`, which the tag names.
3. A second PR fills in the completion notes and moves the ticket to
   `done/` once the publish, the tag and the release exist.

## Acceptance criteria

- [ ] Both crates are on crates.io at `0.2.0`, and `cargo install
      shuyi-crew` runs `shuyi-crew --version` and prints `0.2.0`.
- [ ] `CHANGELOG.md` has a `0.2.0` entry naming its tickets.
- [ ] The tag `v0.2.0` and its GitHub release exist.
- [ ] `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo nextest run --workspace`, `cargo test --workspace --doc` and `cargo deny check` pass.

## Tests required

- The dry runs, in the completion notes.

## Completion notes

*(Filled in by the session that completes the ticket: what was done,
deviations, notes for Nick, and always a `Follow-ups:` line naming the
tickets it leaves or saying `Follow-ups: none`. A `bug` adds a `Guard:`
line: what now fails if the problem comes back, or `Guard: none, <why>`.
A criterion that wasn't done stays unticked, `- [ ] ~~…~~ (not done:
moved to NNNN)` or `(not done: dropped, <why>)`.)*
