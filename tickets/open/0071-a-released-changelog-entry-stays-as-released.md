---
id: "0071"
title: "A released changelog entry stays as it was released: the ticket lint refuses a line added under a version that is already tagged"
type: bug
milestone: "0.3.0"
model: sonnet-5 / gpt-6.1-terra
effort: low
status: in-progress
blocked_by: []
nick_input: none
completed:
---

# 0071 — A released changelog entry stays as released

## Context

0.1.0 is published and tagged `v0.1.0` (0005). After that, two tickets
added their `CHANGELOG.md` lines under `## 0.1.0`: 0024 (#46) and 0019
(#45). That claims the published crates hold changes they don't. Both
lines were moved to an `## Unreleased` section by hand, in the PR for
0060. Nothing stops the next ticket from doing the same: the section
that reads as current is the last released one, and no check reads the
changelog.

## Nick input

None.

## Scope

**Touches:** `xtask/src/ticket_lint.rs`, `xtask/tests/ticket_lint.rs`, `CHANGELOG.md`, `.claude/skills/work-ticket/SKILL.md`

**In:**
- A check in `cargo xtask ticket-lint` (or a check of its own run in the
  same CI job): a section `## X.Y.Z` of `CHANGELOG.md` whose tag `vX.Y.Z`
  exists must read exactly as it did at that tag. A change fails, naming
  the section and the tag, and says that new lines go under
  `## Unreleased`.
- An `## Unreleased` section at the top is required while the newest
  section is tagged, so a ticket has a place for its line.
- The `work-ticket` skill's step that writes the changelog line names
  `## Unreleased`.

**Out (do not do):**
- Checking that every done ticket has a changelog line (0060 does that by
  hand at the release).
- Any change to a released section's wording: the check freezes them.

## Implementation steps

1. Read the tags with `git tag --list 'v*'`, and each tagged section's
   text at its tag with `git show vX.Y.Z:CHANGELOG.md`.
2. Compare it with the working copy's section; fail on a difference.
3. When a tag can't be read (a shallow clone without tags), the check
   says so and fails, as the ticket lint's other git reads do.

## Acceptance criteria

- [ ] Adding a line under `## 0.1.0` fails the lint, naming `0.1.0`,
      `v0.1.0` and `## Unreleased`.
- [ ] A line under `## Unreleased` passes.
- [ ] Removing `## Unreleased` while the newest section is tagged fails.
- [ ] `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo nextest run --workspace`, `cargo test --workspace --doc` and `cargo deny check` pass.

## Tests required

- One test for each acceptance line above, in a scratch repository with a
  tag.

## Completion notes

*(Filled in by the session that completes the ticket: what was done,
deviations, notes for Nick, and always a `Follow-ups:` line naming the
tickets it leaves or saying `Follow-ups: none`. A `bug` adds a `Guard:`
line: what now fails if the problem comes back, or `Guard: none, <why>`.
A criterion that wasn't done stays unticked, `- [ ] ~~…~~ (not done:
moved to NNNN)` or `(not done: dropped, <why>)`.)*
