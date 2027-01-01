---
id: "0292"
title: "Release 0.4.1 of shuyi-crew and shuyi-crew-plan: the five fixes of what the watcher hears, as soon as they are done"
type: infra
change: fix
milestone: "0.4.1"
release: "0.4.1"
model: sonnet-5.6 / gpt-6.1-terra
effort: medium
status: done
blocked_by: ["0264", "0291", "0294", "0295", "0307"]
nick_input: setup
completed: 2027-01-01
---

# 0292 — Release 0.4.1

## Context

On a course of about 50 open runs, 0.4.0's watcher takes 13 minutes before
it first looks at GitHub, and is called stopped meanwhile. 0264 makes its
pass short, and 0291 has it hear a merge while the pass runs. Asked on
2026-12-31 whether to release those two as 0.4.1 as soon as they are done,
without waiting for 0.5.0 (0289), Nick said: "Yes, release 0.4.1".

0294 joined them the same day, from the second report of Nick's Shuyi Engine
chat: with 53 open pull requests the one request that reads them all fails,
so none is heard. It is read in batches instead. And 0295, by Nick's word
("add to 0.4.1 it is high fking prio"): a pull request the main chat's agents
open joins the course by itself.

0307 joined them too, from a later report of that chat the same day: a run
whose branch is only behind what its pull request merged is offered again,
though its work is in, so a second worker could start on it.

**Those five alone hold it.** Unlike 0225 and 0289, `blocked_by` is not every
open ticket of the milestone, and a ticket that joins the milestone later
doesn't join it. The ticket lint asks only that each blocker is a fix of this
milestone, not that each fix of the milestone is a blocker. Another 0.4.1
fix that lands before the version PR ships with it; those still open once
0.4.1 is out move to 0.4.2 (step 7).

**No feature lands on `main` until 0.4.1 is out**, as the release is cut from
`main` and a patch takes only fixes (`docs/releasing.md`). The feature pull
requests #253 (0271) and #255 (0281) are for 0.5.0 and wait as drafts until
then; step 6 lifts the hold. A feature finished meanwhile waits the same way.

**A patch's steps are a minor's**: `docs/releasing.md` has one order for
both, and `cargo xtask changelog collect` and the lint's check of the
marketplace take any version. What differs is only the hold above.

No Codex or Grok Build work holds this release (Nick, 2026-12-23;
`AGENTS.md` rule 3). The engine moves its pin when it chooses
(`docs/releasing.md`, *Who pins whom*): nothing here waits on it.

**A cheaper model**, as for 0225: the steps are written down.

## Nick input

**Setup:** publish the two crates with a crates.io token of your own,
scoped to them and short-lived, when the agent says they are ready, as
for 0.4.0 (the agent never handles the token):

1. `cargo publish -p shuyi-crew-plan`
2. `cargo publish -p shuyi-crew`

The agent gives both again with the commit to run them from.

## Scope

**Touches:** `Cargo.toml`, `crates/shuyi-crew/Cargo.toml`, `Cargo.lock`, `CHANGELOG.md`, `changelog/`, `.claude-plugin/marketplace.json`, `studio/plugin.json`, `studio/.claude-plugin/plugin.json`, `studio/.cursor-plugin/plugin.json`

**In:**
- The steps of `docs/releasing.md`, *The order of a release*, for
  0.4.1: the workspace version, `shuyi-crew`'s requirement on
  `shuyi-crew-plan` and Studio's three plugin manifests at `0.4.1`; the
  changelog's `0.4.1` section is collected from every file of
  `changelog/` with `cargo xtask changelog collect 0.4.1` (0206), and
  each ticket since 0.4.0 that changes a crate or Studio and landed
  without an entry gets its `changelog/<NNNN>.md` first.
- `cargo publish --dry-run` of both, in one command as 0060 found.
- `ci.yml` and `engine-profile.yml` (run by hand) green on the version
  PR's merge commit.
- The tag `v0.4.1` on the released commit, and a GitHub release
  carrying the changelog's section, whose publishing runs
  `notify-dependents.yml`.
- Studio's pointer in `.claude-plugin/marketplace.json` at `v0.4.1`,
  after the tag.
- After the pointer's merge: Nick's own Studio, the held pull requests and
  the milestones of what is left (steps 6 and 7).

**Out (do not do):**
- Waiting for any other 0.4.1 ticket, or for 0.5.0.
- Moving the engine's pin: the engine's.
- A release workflow that publishes on its own (0005's *Out* holds).

## Implementation steps

The order is `docs/releasing.md`'s, and it matters: the crates are
published from a merged, green commit, and the pointer names a tag that
exists.

1. When `blocked_by` is done, read `git log v0.4.0..origin/main`: every
   ticket that landed is a fix. Then bump the versions, run `cargo xtask
   changelog collect 0.4.1`, write that section's title and opening
   words, and dry-run both crates, in a PR that leaves this ticket open.
2. Once that PR merges, run `engine-profile.yml` on its merge commit
   (*Run workflow*) and wait for it and `ci.yml` to pass there. `git
   ls-tree -r --name-only <commit> changelog/` prints nothing.
3. Hand Nick the publish commands.
4. Tag the published commit and publish the GitHub release.
5. A second PR, right after the tag, moves the marketplace's pointer to it,
   fills in the completion notes and moves this ticket to `done/`. Until it
   merges the ticket lint fails on every branch.
6. Once the pointer's PR has merged:
   - **Lift the hold:** tell the sessions of #253 and #255 that 0.4.1 is
     out. Each merges `origin/main` into its branch, runs its checks,
     pushes, marks its pull request ready (`gh pr ready <n>`) and lands it
     with `shuyi-crew land`.
   - **Nick's own Studio:** the marketplace on his machine is the folder
     `D:\crew`, so it offers 0.4.1 only once that checkout has the pointer:
     `git -C D:/crew pull --ff-only` (if it has changes or isn't on `main`,
     leave it and say so), then `claude plugin update
     shuyi-studio@shuyi-crew`. He restarts the app to use it.
   - **His installed `shuyi-crew`** updates by the button in Studio's band:
     tell him to press it.
7. A pull request of tickets only moves each ticket still open with
   milestone `0.4.1` to `0.4.2`. One whose own branch is in flight is
   changed on that branch.

## Acceptance criteria

- [x] Both crates are on crates.io at `0.4.1`, and `cargo install
      shuyi-crew --version 0.4.1 --locked` into a scratch root installs a
      `shuyi-crew` whose `--version` prints `0.4.1`.
- [x] `CHANGELOG.md` has a `0.4.1` section naming its tickets.
- [x] `ci.yml` and `engine-profile.yml` passed on the released commit.
- [x] The tag `v0.4.1` and its GitHub release exist, and the release's
      `notify-dependents.yml` run passed.
- [x] The marketplace names Studio at `v0.4.1`.
- [x] No feature is in the released commit since `v0.4.0`.
- [x] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- The dry runs, in the completion notes.

## Completion notes

Done in two pull requests, `[0292] Release 0.4.1: the versions and the
changelog` (#265) and the pointer's.

- **#265** set both crates, `shuyi-crew`'s requirement on the planner and
  Studio's three plugin manifests to `0.4.1`, and collected the
  changelog's `0.4.1` section (0264, 0291, 0294, 0295, 0307). Each ticket
  since `v0.4.0` is a fix and had its entry.
- **Dry runs** (`cargo publish --dry-run -p shuyi-crew-plan -p
  shuyi-crew`): `shuyi-crew-plan` 26 files, 391.1 KiB (96.4 KiB
  compressed); `shuyi-crew` 160 files, 4.8 MiB (1.2 MiB compressed). Both
  verified and stopped at "aborting upload due to dry run".
- **Green on the released commit, `b67697ee7d`** (#265's merge):
  `ci.yml` (run 53180066413) and `engine-profile.yml` run by hand (run
  53180093427) passed. `changelog/` was empty there.
- **Publish:** Nick published both crates. `cargo install shuyi-crew
  --version 0.4.1 --locked` into a scratch root installed a program whose
  `--version` printed `shuyi-crew 0.4.1`.
- **Tag and release:** the annotated tag `v0.4.1` is on `b67697ee7d`, and
  the GitHub release *0.4.1: a big course is watched again* is published.
  Its `notify-dependents.yml` run (53185406857) passed.
- **The pointer's pull request** names Studio at `v0.4.1` and moves the
  tickets still open at milestone `0.4.1` to `0.4.2` (step 7).
- **After that merge** (step 6): the hold on #253 and #255 is lifted,
  Nick's Studio is updated from `D:\crew`, and he presses the update button
  for his installed `shuyi-crew`.

Follow-ups: none

## Progress

- Coordinated: 0271 only waits, not told
- Step 1: versions at `0.4.1`, the changelog's `0.4.1` section collected.
  The five tickets since `v0.4.0` (0264, 0291, 0294, 0295, 0307) are
  fixes, each with its entry.
- Dry run (`cargo publish --dry-run -p shuyi-crew-plan -p shuyi-crew`):
  `shuyi-crew-plan` 26 files, 391.1 KiB (96.4 KiB compressed);
  `shuyi-crew` 160 files, 4.8 MiB (1.2 MiB compressed). Both verified
  and stopped at "aborting upload due to dry run".
- This pull request is merged by Nick and the ticket stays open: steps 2
  to 7 follow the merge.
- Steps 2 to 5 done: the completion notes.
