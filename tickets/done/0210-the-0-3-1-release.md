---
id: "0210"
title: "Release 0.3.1 of shuyi-crew and shuyi-crew-plan, the first patch: the fixes and polish found since 0.3.0, and no feature"
type: infra
change: fix
milestone: "0.3.1"
release: "0.3.1"
model: sonnet-5.6 / gpt-6.1-terra
effort: medium
status: done
blocked_by: ["0134", "0138", "0154", "0173", "0179", "0185", "0188", "0197", "0198", "0200", "0201", "0206", "0207", "0211", "0213", "0214", "0215"]
nick_input: setup
completed: 2026-12-25
---

# 0210 — Release 0.3.1

## Context

0.3.0 (0073) shipped the course and Shuyi Studio. This is the first
patch under Nick's versioning rule (2026-12-20; 0164): polish and fixes
in a patch, features in a minor. So it collects the fixes found since
0.3.0 and no feature, and the ticket lint refuses a feature in its
`blocked_by`. Features wait for 0.4.0.

`blocked_by` holds the open 0.3.1 tickets that change a published crate
or the Studio the release ships, and two that change how it is made:
0206, whose `changelog collect` writes its changelog section, and 0211.
Already landed for it: 0139, 0145, 0176, 0190 and 0191. A fix found later that this release must carry
joins `blocked_by` with the milestone `"0.3.1"`; any other takes the
patch after it.

No Codex or Grok Build work holds this release (Nick, 2026-12-23;
`AGENTS.md` rule 3): 0140, 0162 and 0172 are parked. The changelog
doesn't say that either program was checked for real.

The repository-process tickets of this milestone (0149, 0150, 0164,
0187, 0202) change neither a published crate nor Studio, so they land
whenever they are ready and don't hold the release.

The engine moves its pin when it chooses (`docs/releasing.md`, *Who pins
whom*): nothing here waits on it.

## Nick input

**Setup:** publish the two crates with a crates.io token of your own,
scoped to them and short-lived, when the agent says they are ready, as
for 0.3.0 (the agent never handles the token).

## Scope

**Touches:** `Cargo.toml`, `crates/shuyi-crew/Cargo.toml`, `Cargo.lock`, `CHANGELOG.md`, `changelog/`, `.claude-plugin/marketplace.json`, `studio/plugin.json`, `studio/.claude-plugin/plugin.json`, `studio/.cursor-plugin/plugin.json`

**In:**
- The steps of `docs/releasing.md`, *The order of a release*, for
  0.3.1: the workspace version, `shuyi-crew`'s requirement on
  `shuyi-crew-plan` and Studio's three plugin manifests at `0.3.1`; the
  changelog's `0.3.1` section is collected from every file of
  `changelog/` with `cargo xtask changelog collect 0.3.1` (0206), and
  each ticket since 0.3.0 that changes a crate or Studio and landed
  without an entry gets its `changelog/<NNNN>.md` first.
- `cargo publish --dry-run` of both, in one command as 0060 found.
- `ci.yml` and `engine-profile.yml` (run by hand) green on the version
  PR's merge commit.
- The tag `v0.3.1` on the released commit, and a GitHub release
  carrying the changelog's section, whose publishing runs
  `notify-dependents.yml`.
- Studio's pointer in `.claude-plugin/marketplace.json` at `v0.3.1`,
  after the tag.

**Out (do not do):**
- Any feature: 0.4.0's.
- Moving the engine's pin: the engine's.
- Waiting on the process tickets.
- A release workflow that publishes on its own (0005's *Out* holds).

## Implementation steps

The order is `docs/releasing.md`'s, and it matters: the crates are
published from a merged, green commit, and the pointer names a tag that
exists.

1. When `blocked_by` is done, bump the versions, run `cargo xtask
   changelog collect 0.3.1`, write that section's title and opening
   words, and dry-run both crates, in a PR that leaves this ticket open.
2. Once that PR merges, run `engine-profile.yml` on its merge commit
   (*Run workflow*) and wait for it and `ci.yml` to pass there.
3. Hand Nick the publish commands.
4. Tag the published commit and publish the GitHub release.
5. A second PR moves the marketplace's pointer to the tag, fills in the
   completion notes and moves this ticket to `done/`.

## Acceptance criteria

- [x] Both crates are on crates.io at `0.3.1`, and `cargo install
      shuyi-crew --version 0.3.1 --locked` installs a `shuyi-crew` whose
      `--version` prints `0.3.1`.
- [x] `CHANGELOG.md` has a `0.3.1` section naming its tickets, none of
      them a feature.
- [x] `ci.yml` and `engine-profile.yml` passed on the released commit.
- [x] The tag `v0.3.1` and its GitHub release exist, and the release's
      `notify-dependents.yml` run passed.
- [x] The marketplace names Studio at `v0.3.1`.
- [x] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- The dry runs, in the completion notes.

## Progress

- Step 1 done: versions at `0.3.1`, the changelog's `0.3.1` section
  collected (0135 had landed without an entry and got one first).
- Dry run (`cargo publish --dry-run -p shuyi-crew-plan -p shuyi-crew`):
  `shuyi-crew-plan` 26 files, 355.4 KiB (87.8 KiB compressed);
  `shuyi-crew` 126 files, 3.4 MiB (859.4 KiB compressed). Both verified
  and stopped at "aborting upload due to dry run".
- Steps 2 to 5 done: the completion notes.

## Completion notes

Done in two PRs, `[0210] Release 0.3.1: the versions and the changelog`
(#190) and the pointer's.

- **#190** set both crates, `shuyi-crew`'s requirement on the planner and
  Studio's three plugin manifests to `0.3.1`, and collected the
  changelog's `0.3.1` section.
- **Dry runs:** step 1's note, under *Progress*.
- **Green on the released commit, `83ef67441a`** (#190's merge):
  `ci.yml` (run 51674124628) and `engine-profile.yml` run by hand (run
  51674272687).
- **Publish:** both crates from `83ef67441a` on 2026-12-25 UTC
  (`shuyi-crew-plan` 02:12, `shuyi-crew` 02:13); both packages'
  `.cargo_vcs_info.json` name that commit. `cargo install shuyi-crew
  --version 0.3.1 --locked` into a scratch root installed a program whose
  `--version` printed `shuyi-crew 0.3.1`.
- **Tag and release:** the annotated tag `v0.3.1` is on `83ef67441a`, and
  the GitHub release *0.3.1: merges heard by themselves, and a studio
  that says when it is out of date* carries the changelog's section. Its
  `notify-dependents.yml` run (51707739914) passed and started
  `crew-watch.yml` in `ibasho-corp/shuyi-engine` with that commit.
- **No feature in the section:** each ticket it names is a `fix` by its
  `change` or its `type`, but 0135. That one is `type: feature` with no
  `change`, as it landed before 0164 added the field, so it would read as
  a feature. What it shipped is wording in Studio's `conduct` skill,
  which 0164's rule calls a fix.
- **The pointer's PR** names Studio at `v0.3.1`. Run on it here: fmt,
  `cargo nextest run -p xtask`, the marketplace's test in
  `crates/shuyi-crew/tests/hook.rs` and the ticket lint. The rest of rule
  9 is its CI's: the PR changes no Rust.

Follow-ups: none
