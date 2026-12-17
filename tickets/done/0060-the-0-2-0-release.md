---
id: "0060"
title: "Release 0.2.0 of shuyi-crew and shuyi-crew-plan: the 0.1.0 MVP with its bugs fixed and its watcher, claims, land and help hardened"
type: infra
milestone: "0.2.0"
model: sonnet-5 / gpt-6.1-terra
effort: medium
status: done
blocked_by: ["0016", "0017", "0019", "0020", "0024", "0026", "0028", "0029", "0031", "0041", "0061"]
nick_input: setup
completed: 2026-12-16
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
  release. 0006 (a release reaches the engine) landed on 2026-12-16
  (#56), so 0.2.0 is the first release that wakes the engine's watcher.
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

The release follows `docs/releasing.md` (0006), *The order of a
release*: this ticket is its steps for 0.2.0.

## Nick input

**Setup:** publish the two crates with a crates.io token of your own,
scoped to them and short-lived, when the agent says they are ready, as
for 0.1.0 (the agent never handles the token). Before the release, the
one-time setup in `docs/releasing.md`, *The setup* (the
`DEPENDENTS_DISPATCH_TOKEN` secret in the `dependents` environment, the
`v*` tag ruleset and `DEPENDENT_WORKFLOWS`), if it isn't done yet:
without it the release still passes, but the engine's watcher isn't
woken.

## Scope

**In:**
- The version `0.2.0` for both crates, and `shuyi-crew`'s dependency on
  `shuyi-crew-plan` at `0.2.0`.
- A `0.2.0` entry in `CHANGELOG.md`, naming the tickets behind it (those
  in `tickets/done/` since 0.1.0 that change either crate): its
  `Unreleased` section becomes `0.2.0`, and a ticket that landed without
  a line there gets one.
- `cargo publish --dry-run` of both, in order (the planner first).
- `engine-profile.yml` run by hand on the version PR's merge commit, as
  `docs/releasing.md` step 2 asks, and green there with `ci.yml`.
- A git tag `v0.2.0` on the released commit, and a GitHub release
  carrying the changelog's section, whose publishing runs
  `notify-dependents.yml`.

**Out (do not do):**
- A release workflow that publishes on its own (0005's *Out* still
  holds).
- Waiting on the process tickets or any `0.3.0` ticket.

## Implementation steps

1. When `blocked_by` is done, bump the versions, write the changelog
   entry and dry-run both crates. *(Done 2026-12-16, in the PR
   `[0060] Prepare …`: `cargo publish --dry-run -p shuyi-crew-plan -p
   shuyi-crew` packaged the planner in 23 files, 264.1 KiB (66.2 KiB
   compressed), and `shuyi-crew` in 65 files, 1.4 MiB (342.7 KiB
   compressed); both verified and stopped at "aborting upload due to dry
   run". `shuyi-crew` alone can't be dry-run before the planner's 0.2.0
   is on crates.io: its requirement `^0.2.0` finds only 0.1.0 there.)*
2. Once it merges, run `engine-profile.yml` on its merge commit
   (*Run workflow*) and wait for it and `ci.yml` to pass there.
   *(Done 2026-12-16.)*
3. Hand Nick the publish commands. As for 0.1.0, the ticket stays open
   while that PR merges; the crates are published from its merged commit
   on `main`, which the tag names. *(Done 2026-12-16.)*
4. A second PR fills in the completion notes and moves the ticket to
   `done/` once the publish, the tag and the release exist. *(This
   PR.)*

## Acceptance criteria

- [x] Both crates are on crates.io at `0.2.0`, and `cargo install
      shuyi-crew` runs `shuyi-crew --version` and prints `0.2.0`.
- [x] `CHANGELOG.md` has a `0.2.0` entry naming its tickets.
- [x] `ci.yml` and `engine-profile.yml` passed on the released commit.
- [x] The tag `v0.2.0` and its GitHub release exist, and the release's
      `notify-dependents.yml` run passed (a missing token is its notice,
      named in the completion notes).
- [x] `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo nextest run --workspace`, `cargo test --workspace --doc` and `cargo deny check` pass.

## Tests required

- The dry runs, in the completion notes.

## Completion notes

Done in two PRs, `[0060] Prepare …` (#62) and this one.

- **#62** set the workspace version to `0.2.0` and `shuyi-crew`'s
  requirement on `shuyi-crew-plan` to `0.2.0`, and turned the
  changelog's `Unreleased` into `0.2.0`, naming the nineteen tickets
  since 0.1.0 that change either crate (0006, 0013, 0015, 0016, 0017,
  0018, 0019, 0020, 0021, 0024, 0026, 0028, 0029, 0031, 0050, 0059,
  0061, 0062, 0072; only 0019 and 0024 had a line before). 0041, 0057
  and 0069 changed no published code (docs, a workflow, tests) and have
  no line.
- **Dry runs:** step 1's note. The deviation: `cargo publish --dry-run
  -p shuyi-crew` alone fails before the planner's 0.2.0 is on crates.io,
  so both were dry-run in one command, as 0005 did; the real publish
  went one after the other, the planner first, as `docs/releasing.md`
  says.
- **Green on the released commit:** `ci.yml` (run 49945956668) and
  `engine-profile.yml` run by hand (run 49946011823) passed on
  `d789533`, #62's merge.
- **Publish:** Nick published both crates from `main` at `d789533`,
  with his own token. Both crates' `.cargo_vcs_info.json` name that
  commit. `cargo install shuyi-crew --version 0.2.0 --locked` installed
  it, and `shuyi-crew --version` printed `shuyi-crew 0.2.0`.
- **Tag and release:** the annotated tag `v0.2.0` is on `d789533`, and
  the GitHub release `v0.2.0` carries the changelog's 0.2.0 section.
  Its `notify-dependents.yml` run (49948454576) passed and started
  `crew-watch.yml` in `ibasho-corp/shuyi-engine` with
  `crew_sha=d789533…`: the setup was done, so there was no notice.
- **Gates:** on #62, fmt, clippy, `cargo nextest run --workspace` (565
  passed), `cargo test --workspace --doc`, `cargo deny check` and
  `cargo xtask ticket-lint` passed, locally and in CI.
- **Note for Nick:** `cargo install` needs Rust 1.100 or newer (the
  crates' `rust-version`); an older default toolchain refuses it.

Follow-ups: none
