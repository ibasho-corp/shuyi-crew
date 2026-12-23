---
id: "0073"
title: "Release 0.3.0 of shuyi-crew and shuyi-crew-plan: one session conducts a course on the engine, with Shuyi Studio beside the chat"
type: infra
milestone: "0.3.0"
model: sonnet-5.6 / gpt-6.1-terra
effort: medium
status: done
blocked_by: ["3732", "0042", "0044", "0045", "0046", "0048", "0049", "0115", "0117", "0142", "0143", "0180", "0181", "0137", "0175", "0182", "0183", "0186", "0192", "0127", "0196", "0193", "0195"]
nick_input: setup
completed: 2026-12-23
---

# 0073 — Release 0.3.0

## Context

0.2.0 (0060) shipped the 0.1.0 loop fixed and hardened, and the engine
pins it. What Nick wants next (2026-12-16) is to conduct a track on the
engine from a single session that runs Crew: set a course, and one chat
runs its tickets and their blockers in waves until nothing is ready,
stopping only for what needs him.

On Crew's side that needs:

- **The course (3732)**: a goal unfolds into its tickets and their
  blockers, and the loop runs until nothing is ready, with the hands-off
  mode. It moves here from `Engine: studio` (the agent's call,
  2026-12-16): both its blockers (3708, `engine#3758`) are done, and
  without it the conductor runs whatever is ready, not a track.
- **The `conduct` skill in another project's session (0044, 0045,
  then 0046)**: the skill lives only in this repository today. 0046's
  Claude Code plugin carries it, with the claim rail and the pane, to
  any project, the engine included. 0046 waits on Nick's sign-off.
- **A long run that survives (0042, 0142, 0143)**: the compaction hooks, fresh
  workers after a compaction, detached long calls, and the recorded run
  on the engine, a cap of 3 over at least six tickets.
- **What the recorded run found (0143)**: its first run on the engine
  (2026-12-20 to 21) met six problem groups that make this release's
  promise false, and Nick decided on 2026-12-21: "All six block".
  `step` can't start an engine ticket (0180); `land`'s push is refused
  by the engine's pre-push hook (0181); `land` refuses the worker's
  report the brief puts in its worktree (0137); the brief journals a
  false `landed` on a pull-request project (0175); a landed item is
  offered again and called ready to run (0182); merged runs of other
  sessions hold the cap (0183). 0143 is run again once they land.
- **The other harnesses (0048, 0049)**: Codex and Grok Build get the
  same rails.
- **A one-step install (0115)**: Studio installs from our own marketplace
  in one step, gets its `shuyi-crew` by itself and updates through that
  channel, and every page says the same (Nick, 2026-12-19: "not a
  multi-prompt setup").
- **Released only (0117)**: teammates get Studio from the newest
  release's tag, never from `main` between releases (Nick, 2026-12-19).
  The release moves that pointer to `v0.3.0` after the tag (step 4;
  `docs/releasing.md`, step 5).

On the engine's side, `engine#3777` (hard rule 1 holds per worker) is
the engine's to do, and its pin moves to 0.3.0 as the engine moves its
pins; neither is a blocker here, since a `crew#` release never waits on
the engine (`AGENTS.md`, rule 8).

A course on the engine also needs the engine's `shuyi-crew.ron` to name
a `graph` command (graph v1, from 3732), and the engine to take up
`shuyi-crew announce` (0066). Moving the pin doesn't do either: both
are engine tickets, not yet written (2026-12-17), and 0074 waits on the
first. Neither holds this release.

3737 (a goal becomes tickets) stays in `Engine: studio`: a course over
tickets that already exist needs only 3732.

The repository-process tickets in this milestone (0022, 0023, 0025,
0027, 0030, 0056, 0067, 0068, 0070, 0071) change neither published
crate, so they land whenever they are ready and don't hold the release.

## Nick input

**Setup:** publish the two crates with a crates.io token of your own,
scoped to them and short-lived, when the agent says they are ready, as
for 0.2.0 (the agent never handles the token). **Sign-off** for 0046 is
that ticket's, not this one's.

## Scope

**Touches:** `Cargo.toml`, `crates/shuyi-crew/Cargo.toml`, `Cargo.lock`, `CHANGELOG.md`, `.claude-plugin/marketplace.json`, `studio/plugin.json`, `studio/.claude-plugin/plugin.json`, `studio/.cursor-plugin/plugin.json`

**In:**
- The steps of `docs/releasing.md`, *The order of a release*, for
  0.3.0: the workspace version and `shuyi-crew`'s requirement on
  `shuyi-crew-plan` at `0.3.0`; the changelog's `Unreleased` section
  becomes `0.3.0`, and each ticket since 0.2.0 that changes either
  crate and landed without a line gets one.
- `cargo publish --dry-run` of both, in one command as 0060 found.
- `ci.yml` and `engine-profile.yml` (run by hand) green on the version
  PR's merge commit.
- The tag `v0.3.0` on the released commit, and a GitHub release
  carrying the changelog's section, whose publishing runs
  `notify-dependents.yml`.

**Out (do not do):**
- Moving the engine's pin, or `engine#3777`: the engine's.
- Waiting on the process tickets or on 3737.
- A release workflow that publishes on its own (0005's *Out* holds).

## Implementation steps

1. When `blocked_by` is done, bump the versions, write the changelog
   entry and dry-run both crates. *(Done 2026-12-22, in the PR
   `[0073] Prepare …`: `cargo publish --dry-run -p shuyi-crew-plan -p
   shuyi-crew`, in one command as 0060 found, packaged the planner in 26
   files, 352.0 KiB (87.0 KiB compressed), and `shuyi-crew` in 119 files,
   3.0 MiB (749.6 KiB compressed); both verified and stopped at
   "aborting upload due to dry run". Each package holds its README and
   both licenses, and `shuyi-crew`'s holds `harnesses.ron` and its six
   schemas. `cargo install --path crates/shuyi-crew --locked --root
   <scratch>` gave a program whose `--version` printed `shuyi-crew
   0.3.0`.)*
2. Once that PR merges, run `engine-profile.yml` on its merge commit
   (*Run workflow*) and wait for it and `ci.yml` to pass there.
3. Hand Nick the publish commands. As for 0.2.0, the ticket stays open
   while that PR merges; the crates are published from its merged commit
   on `main`, which the tag names.
4. A second PR fills in the completion notes, moves the marketplace's
   pointer to the tag (0117, `docs/releasing.md`) and moves the ticket
   to `done/` once the publish, the tag and the release exist.

## Acceptance criteria

- [x] Both crates are on crates.io at `0.3.0`, and `cargo install
      shuyi-crew --version 0.3.0 --locked` installs a `shuyi-crew` whose
      `--version` prints `0.3.0`.
- [x] `CHANGELOG.md` has a `0.3.0` section naming its tickets.
- [x] `ci.yml` and `engine-profile.yml` passed on the released commit.
- [x] The tag `v0.3.0` and its GitHub release exist, and the release's
      `notify-dependents.yml` run passed.
- [x] `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo nextest run --workspace`, `cargo test --workspace --doc` and `cargo deny check` pass.

## Tests required

- The dry runs, in the completion notes.

## Completion notes

Done in two PRs, `[0073] Release 0.3.0 …` (#153) and the pointer's.

- **#153** set both crates, `shuyi-crew`'s requirement on the planner and
  Studio's three plugin manifests to `0.3.0`, and turned the changelog's
  `Unreleased` into `0.3.0`, with a line for each ticket since 0.2.0 that
  changes either crate or Studio, and what was tried for real and what
  wasn't.
- **Dry runs:** step 1's note.
- **Green on the released commit, `393d626271`** (#153's merge):
  `ci.yml` (run 51219354786) and `engine-profile.yml` run by hand (run
  51219375853).
- **Publish:** both crates from `393d626271` on 2026-12-23 UTC
  (`shuyi-crew-plan` 02:13, `shuyi-crew` 02:14); both crates'
  `.cargo_vcs_info.json` name that commit, and `cargo install shuyi-crew
  --version 0.3.0 --locked` into a scratch root printed 0.3.0.
- **Tag and release:** the annotated tag `v0.3.0` is on `393d626271`, and
  the GitHub release *0.3.0: one chat conducts a course, with Shuyi
  Studio beside it* carries the changelog's section. Its
  `notify-dependents.yml` run (51228768683) passed and started
  `crew-watch.yml` in `ibasho-corp/shuyi-engine` with that commit.
- **The pointer's PR** names Studio at `v0.3.0` as a `git-subdir` source.
  `docs/releasing.md` now lists Studio's manifests in step 1 and no
  longer speaks of a time before the first release, and
  `crates/shuyi-crew/tests/hook.rs` asks for a `git-subdir` source in
  place of `./studio`. CI's `test` job now fetches the release tags:
  without them `this_repository_s_marketplace_passes` asked for
  `./studio` and failed on the pointer's first push.
- **The new source, tried:** with a scratch `CLAUDE_CONFIG_DIR`, Claude
  Code 2.1.353 added the marketplace from this branch and installed
  `shuyi-studio` 0.3.0 from commit `393d626271`. Codex and Grok Build
  read the same manifest and neither is installed here, so whether each
  takes a `git-subdir` source is unseen (0140, 0162).

Follow-ups: 0140, 0162 (each also installs Studio from the marketplace as
it now is, in a real Codex and Grok Build).
