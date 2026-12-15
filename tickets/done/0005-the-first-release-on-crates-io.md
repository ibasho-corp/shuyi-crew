---
id: "0005"
title: "The first release of shuyi-crew and shuyi-crew-plan on crates.io"
type: infra
milestone: First release
model: sonnet-5 / gpt-6.1-terra
effort: medium
status: done
blocked_by: ["0001", "0002", "0003", "0010", "0014", "3701", "3703", "3704", "3705", "3706", "3708", "engine#3513", "engine#3516", "engine#3758", "engine#3917"]
nick_input: setup
completed: 2026-12-15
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
   *(Done 2026-12-15.)*

## Acceptance criteria

- [x] Both crates are on crates.io at `0.1.0`, and `cargo install
      shuyi-crew` runs `shuyi-crew --version`.
- [x] The tag and the GitHub release exist.
- [x] `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` and `cargo deny check` pass.

## Tests required

- The dry runs, in the completion notes.

## Completion notes

Done in two PRs, `[0005] Prepare …` (#33) and this one.

- **#33** set `publish = true` on `shuyi-crew` and `shuyi-crew-plan`
  (`xtask` stays `publish = false` through the workspace), and gave each
  crate a `README.md`, `keywords`, `categories` and copies of
  `LICENSE-MIT` and `LICENSE-APACHE`, so the license texts ship in the
  packages. It also added `CHANGELOG.md`. The version was already
  `0.1.0`.
- **Dry runs** (`cargo publish -p shuyi-crew-plan -p shuyi-crew
  --dry-run`, planner first): `shuyi-crew-plan` packaged 21 files,
  246.7 KiB (60.7 KiB compressed); `shuyi-crew` packaged 49 files,
  919.7 KiB (218.7 KiB compressed). Both verified, and both uploads
  stopped at "aborting upload due to dry run".
- **Publish:** Nick published both crates from `main` at `e27ffc8`
  (#33's merge), with his own token. The `.cargo_vcs_info.json` in
  `shuyi-crew-0.1.0.crate` names that commit. `cargo install shuyi-crew
  --version 0.1.0 --locked` installed it, and `shuyi-crew --version`
  printed `shuyi-crew 0.1.0`.
- **Tag and release:** the annotated tag `v0.1.0` is on `e27ffc8`, and
  the GitHub release `v0.1.0` carries the changelog's 0.1.0 section.
- **Gates:** on #33, fmt, clippy, `cargo nextest run --workspace` (399
  passed), `cargo test --workspace --doc`, `cargo deny check` and
  `cargo xtask ticket-lint` passed.
- **Deviation:** the ticket stayed open while #33 merged. The tag had to
  name the published commit on `main`, which only exists once the
  preparing PR has merged.

Follow-ups: none
