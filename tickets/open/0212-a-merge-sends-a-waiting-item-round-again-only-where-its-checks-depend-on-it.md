---
id: "0212"
title: "After a merge, a waiting pull request takes in the base and runs its CI again only on a conflict or where the merge changed a file its checks depend on, and otherwise its old checks count and its line says so; and landings that run project commands at the same time on one clone are limited"
type: feature
milestone: "0.4.0"
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: in-progress
blocked_by: ["0185", "0211"]
nick_input: none
completed:
---

# 0212 — A merge sends a waiting item round again only where its checks depend on it

## Context

Split off 0211 (finished items run their CI side by side; Nick's words
are there). Once several pull requests are green at once, each merge
makes the others' checks older than `main`. Running them all again at
every merge would bring back the queue's cost; never running any again
lets through an item whose checks no longer say anything.

0185 decided the normal case: checks from before the base moved count,
the verdict is `ready`, and its note says `no conflict; its checks ran
before #161 merged and did not run again`. A conflict is `needs a fix`.
This ticket keeps both, and adds the one exception and who acts on it.

**Also here, moved out of 0211** when Nick put that one in 0.3.1, to keep
the patch small: a limit on landings that run project commands at the
same time. 0211 ends the queue, which also kept a machine from building
for every item at once, and landings here failed on git's timeouts at
100% CPU. The limit is per clone, as Shuyi Crew's state is (`AGENTS.md`
rule 5): two projects on one machine each have their own.

**Decided: the test is on paths, with git alone.** What merged is the
change from the merge base of the item's pushed tip and the base, to the
base's tip. The item's checks depend on it when either holds:

1. **a path both changed**, even where git merges it cleanly: neither
   side's checks saw the file as it will be;
2. **a path the project names** in `land.rerun_on`, a list of globs:
   what every check rests on, such as the toolchain or the lockfile.

Shuyi Crew knows no project's files (`AGENTS.md` rule 4), so it can't
follow what a test reads. A merge can still break an item that shares no
path with it: 0185's note says the checks are old, and the checks on
`main` catch it. That is the price of the faster way.

`blocked_by`: 0185 has the verdict, its line and the wake on a merge;
0211 has the landing that lets several items wait.

**Ready on landing:** if 0185 is done first, 0211's pull request makes
this ready, and it is meant to be: nothing else is needed.

## Nick input

None.

## Scope

**Touches:** `crates/shuyi-crew/src/land.rs`, `crates/shuyi-crew/src/store.rs`, `crates/shuyi-crew/tests/land.rs`, `tickets/open/0166-a-sign-off-item-is-shown-live-not-listed.md`, `crates/shuyi-crew/src/ready.rs`, `crates/shuyi-crew/src/config.rs`, `crates/shuyi-crew/src/waiting.rs`, `crates/shuyi-crew/src/plan.rs`, `crates/shuyi-crew/src/step.rs`, `crates/shuyi-crew/tests/ready.rs`, `crates/shuyi-crew/tests/conduct.rs`, `shuyi-crew.ron`, `docs/land.md`, `docs/shuyi-crew-ron.md`, `docs/status.md`, `studio/skills/conduct/SKILL.md`, `studio/skills/conduct/references/journal-events.md`, `xtask/tests/skills.rs`, `changelog/0212.md`

**In:**
- **`land.rerun_on`**, a list of globs, empty by default; `shuyi-crew
  check` refuses it without `land.host_checks`.
- **The test,** read from git's objects with no worktree touched, on
  each verdict 0185 takes of a pull request the project's command calls
  `ready`. When it holds, the verdict is `needs a fix: take in the base:
  #161 changed <path>, which its checks depend on` (the first path, and
  how many more), within 0185's 300 bytes. When it doesn't, 0185's
  `ready` and its note, word for word. A test that can't be read (a
  commit not fetched) is `waiting`, saying why, never `ready`.
- **It ends by itself:** once the branch has the base in it, the merged
  change is empty, and the new CI decides.
- **Someone acts on it.** A run that waits for its merge and whose
  verdict is `needs a fix` for this or for a conflict has work again:
  `step` offers it under `resume`, with that line as its reason. Its
  worker runs `shuyi-crew land <item>`, which takes the base in and
  pushes (0211), and waits for the CI. Several go side by side.
- **The slot for local work,** with `land.host_checks`. The project's
  steps, `land.checks` and a push that runs the project's pre-push hook
  run under a slot, a file in the store's folder locked by the system,
  so a crash frees it. `land.local_at_once` (default 1, `check` refuses
  0) says how many there are. Fetches, merges and the ids guard hold
  none. A `land` that finds every slot taken waits, naming on standard
  error whose they are; past `--wait` (480 s by default here) it exits
  3, its last line naming `land --detach`, which waits until its turn.
- **A queued `land` by pull request names the field:** without
  `land.host_checks`, it says that the field lets finished items run
  their CI side by side, if the host runs the project's checks.
- 0166, if still open, names "the item holding the land lock"; it says
  any green sign-off item for a project with `land.host_checks`.
- **This repository's list:** `Cargo.toml`, `Cargo.lock`,
  `rust-toolchain.toml`, `deny.toml`, `.github/workflows/*` and
  `shuyi-crew.ron`.
- The conduct skill says that a merge sends an item round again only on
  that verdict, never by the conductor's own reading: a guarded phrase.

**Out (do not do):**
- 0185's verdict, note, wake and settling, but for the exception.
- Following what a check reads, or a map of tests to files.
- Running anything again on a project without `land.host_checks`.

**Estimated size:** about 500 lines (code 220, tests 210, the rest text).

## Implementation steps

1. The field and the test, on its own with unit tests.
2. The verdict's line, then `step`'s offer.
3. The slot, which stands alone: it may be split off (`tickets/README.md`,
   *Splitting*).
4. The profile and the words.

## Acceptance criteria

- [ ] Of three green pull requests, one merges; one of the others
      changed a file it changed (a clean merge), the last shares none:
      the one that shares a file is `needs a fix: take in the base`, naming the file, and
      offered by `step`; the last is `ready` with 0185's note, and no
      command is run for it.
- [ ] A merge that changed a `rerun_on` path sends each waiting item
      round again; an empty list, none by that rule.
- [ ] A conflict is offered the same way.
- [ ] After the item's `land`, its verdict no longer names that merge.
- [ ] A commit that isn't there gives `waiting`, never `ready`.
- [ ] `check` refuses `rerun_on` without `host_checks`.
- [ ] Two `land`s started together never run the project's commands at
      the same time with one slot, and do with two; both push. A killed
      holder frees its slot.
- [ ] A `land` past `--wait` for a slot exits 3, changes nothing and
      names `--detach`; a detached one waits and pushes.
- [ ] Without `host_checks`, a queued `land` by pull request names the
      field, and nothing else of the queue changes.
- [ ] `xtask/tests/skills.rs` fails, naming the file and 0212, when the
      conduct skill's sentence is taken out.
- [ ] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- `crates/shuyi-crew/tests/ready.rs`: the test's cases and the lines.
- `crates/shuyi-crew/tests/conduct.rs`: the offer, and what isn't
  offered.
- `crates/shuyi-crew/tests/land.rs`: the slot, and the queued message.
- `xtask/tests/skills.rs`: the phrase.

## Completion notes

*(Filled in by the session that completes the ticket: what was done,
the choices a reader wouldn't expect, notes for Nick, and always a
`Follow-ups:` line naming the tickets it leaves or saying `Follow-ups:
none`.)*
