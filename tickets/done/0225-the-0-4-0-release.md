---
id: "0225"
title: "Release 0.4.0 of shuyi-crew and shuyi-crew-plan, the next release after 0.3.1: the features planned for it, and an update button that works on Windows"
type: infra
milestone: "0.4.0"
release: "0.4.0"
model: sonnet-5.6 / gpt-6.1-terra
effort: medium
status: done
blocked_by: ["0097", "0130", "0131", "0132", "0136", "0147", "0151", "0152", "0158", "0166", "0167", "0168", "0189", "0212", "0220", "0223", "0224", "0226", "0227", "0229", "0230", "0238", "0244", "0248", "0252", "0254", "0255", "0256", "0257", "0258", "0259", "0260", "0261", "0262", "0263", "0265", "0276", "0279"]
nick_input: setup
completed: 2026-12-31
---

# 0225 — Release 0.4.0

## Context

0.3.1 (0210) was the first patch. Nick decided on 2026-12-24 to skip 0.3.2
and go straight to 0.4.0. The fixes that waited for 0.3.2 and don't hold
this release (0216, 0217, 0218) moved to 0.4.1, the patch after it: a minor
waits on no fix (`tickets/README.md`, *Releases*).

`blocked_by` holds every open ticket whose milestone is `"0.4.0"` on
2026-12-24. Three of them repair something the release can't ship without,
so they say `change: feature`: 0223 (the update button, by which people get
this very release), 0224 (the test that hung CI) and 0252 (a merged pull
request that never frees the land lock, so `land` merges nothing). A ticket that joins
the milestone later joins `blocked_by`; one that leaves it leaves both.

Three things to know when planning towards it:

- 0132 waits on 0055, whose milestone is `Engine: studio`, and 0055 on
  3752. So those two hold this release as well, though they aren't in its
  milestone.
- 0097 and 0166 need Nick's sign-off, and 0132 a setting of his.
- 0132 (this repository's own setting) changes neither a published crate
  nor Studio. `docs/releasing.md` lets a release go without such a ticket.
  0074 (a recorded course on the engine) was another, and left this release
  on 2026-12-30, as it waits on the engine.

No Codex or Grok Build work holds this release (Nick, 2026-12-23;
`AGENTS.md` rule 3). The engine moves its pin when it chooses
(`docs/releasing.md`, *Who pins whom*): nothing here waits on it.

## Nick input

**Setup:** publish the two crates with a crates.io token of your own,
scoped to them and short-lived, when the agent says they are ready, as
for 0.3.1 (the agent never handles the token):

1. `cargo publish -p shuyi-crew-plan`
2. `cargo publish -p shuyi-crew`

The agent gives both again with the commit to run them from.

## Scope

**Touches:** `Cargo.toml`, `crates/shuyi-crew/Cargo.toml`, `Cargo.lock`, `CHANGELOG.md`, `changelog/`, `.claude-plugin/marketplace.json`, `studio/plugin.json`, `studio/.claude-plugin/plugin.json`, `studio/.cursor-plugin/plugin.json`

**In:**
- The steps of `docs/releasing.md`, *The order of a release*, for
  0.4.0: the workspace version, `shuyi-crew`'s requirement on
  `shuyi-crew-plan` and Studio's three plugin manifests at `0.4.0`; the
  changelog's `0.4.0` section is collected from every file of
  `changelog/` with `cargo xtask changelog collect 0.4.0` (0206), and
  each ticket since 0.3.1 that changes a crate or Studio and landed
  without an entry gets its `changelog/<NNNN>.md` first.
- `cargo publish --dry-run` of both, in one command as 0060 found.
- `ci.yml` and `engine-profile.yml` (run by hand) green on the version
  PR's merge commit.
- The tag `v0.4.0` on the released commit, and a GitHub release
  carrying the changelog's section, whose publishing runs
  `notify-dependents.yml`.
- Studio's pointer in `.claude-plugin/marketplace.json` at `v0.4.0`,
  after the tag.

**Out (do not do):**
- The 0.4.1 fixes; one that lands before the version PR ships with it
  anyway, and its entry is collected.
- Moving the engine's pin: the engine's.
- A release workflow that publishes on its own (0005's *Out* holds).

## Implementation steps

The order is `docs/releasing.md`'s, and it matters: the crates are
published from a merged, green commit, and the pointer names a tag that
exists.

1. When `blocked_by` is done, bump the versions, run `cargo xtask
   changelog collect 0.4.0`, write that section's title and opening
   words, and dry-run both crates, in a PR that leaves this ticket open.
2. Once that PR merges, run `engine-profile.yml` on its merge commit
   (*Run workflow*) and wait for it and `ci.yml` to pass there. `git
   ls-tree -r --name-only <commit> changelog/` prints nothing.
3. Hand Nick the publish commands.
4. Tag the published commit and publish the GitHub release.
5. A second PR moves the marketplace's pointer to the tag, fills in the
   completion notes and moves this ticket to `done/`.

## Acceptance criteria

- [x] Both crates are on crates.io at `0.4.0`, and `cargo install
      shuyi-crew --version 0.4.0 --locked` into a scratch root installs a
      `shuyi-crew` whose `--version` prints `0.4.0`.
- [x] `CHANGELOG.md` has a `0.4.0` section naming its tickets.
- [x] `ci.yml` and `engine-profile.yml` passed on the released commit.
- [x] The tag `v0.4.0` and its GitHub release exist, and the release's
      `notify-dependents.yml` run passed.
- [x] The marketplace names Studio at `v0.4.0`.
- [x] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- The dry runs, in the completion notes.

## Completion notes

Done in two PRs, `[0225] Release 0.4.0: the versions and the changelog`
(#249) and the pointer's.

- **#249** set both crates, `shuyi-crew`'s requirement on the planner and
  Studio's three plugin manifests to `0.4.0`, and collected the
  changelog's `0.4.0` section. 0132 had landed without an entry and got
  one first.
- **Dry runs:** step 1's note, under *Progress*.
- **Green on the released commit, `e3104ac98a`** (#249's merge):
  `ci.yml` (run 53017399172) and `engine-profile.yml` run by hand (run
  53017419735). `changelog/` was empty there.
- **Publish:** both crates from `e3104ac98a` on 2026-12-31 UTC
  (`shuyi-crew-plan` 19:02, `shuyi-crew` 19:04); both packages'
  `.cargo_vcs_info.json` name that commit. `cargo install shuyi-crew
  --version 0.4.0 --locked` into a scratch root installed a program whose
  `--version` printed `shuyi-crew 0.4.0`.
- **Tag and release:** the annotated tag `v0.4.0` is on `e3104ac98a`, and
  the GitHub release *0.4.0: pull requests that merge themselves, and
  each worker in its own chat* carries the changelog's section. Its
  `notify-dependents.yml` run (53022650162) passed and started
  `crew-watch.yml` in `ibasho-corp/shuyi-engine` with that commit.
- **The pointer's PR** names Studio at `v0.4.0`.

Follow-ups: none

## Progress

- Step 1 done: versions at `0.4.0`, the changelog's `0.4.0` section
  collected (0132 had landed without an entry and got one first).
- Dry run (`cargo publish --dry-run -p shuyi-crew-plan -p shuyi-crew`):
  `shuyi-crew-plan` 26 files, 391.1 KiB (96.4 KiB compressed);
  `shuyi-crew` 156 files, 4.7 MiB (1.1 MiB compressed). Both verified
  and stopped at "aborting upload due to dry run".
- Steps 2 to 5 done: the completion notes.
