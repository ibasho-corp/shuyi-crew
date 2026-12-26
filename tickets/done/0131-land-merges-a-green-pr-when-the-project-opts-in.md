---
id: "0131"
title: "A project that opts in with land.merge in its shuyi-crew.ron has land check that an item's pull request is green and mergeable and then merge it with a plain merge command, never GitHub's auto-merge toggle, never a draft, a sign-off item or a change to shuyi-crew.ron, and a project without the field keeps today's behaviour, where the user merges"
type: feature
milestone: "0.4.0"
model: opus-5.6 / gpt-6.1-sol
effort: high
status: done
blocked_by: []
nick_input: none
completed: 2026-12-26
---

# 0131 — Land merges a green PR when the project opts in

## Context

Nick, 2026-12-19, told that "This repo is set to land through pull
requests, so land doesn't merge into main itself. Each PR still needs
you to merge it on GitHub":

> this shouldn't be necessary anymore, as long as follow ups are
> automatically added to the course I want this to change to the agent
> will merge (though this should be an opt-in setting on our
> distributable, default off)

Today `land` with `land.to: PullRequest` pushes the branch and its lock
in one atomic push and ends there (`docs/land.md`, step 5); the lock is
held until the pull request merges or closes, and the user merges it on
the host. This ticket adds the opt-in: a project that names `land.merge`
has `land` merge the pull request itself once it is green. Every other
project, Shuyi Engine's profile included, keeps today's behaviour. This
repository's own opt-in is 0132, which waits for 0055 (follow-ups join
the course), the condition Nick set.

**The agent decides and merges; GitHub's auto-merge is not this.** The
first draft of this ticket used `gh pr merge {branch} --squash --auto`.
That is GitHub's auto-merge toggle: it hands the decision to the host,
which merges later, on its own, when its required checks pass. Nick,
2026-12-20:

> I didn't ask for auto-merge (a toggle in GH to merge after green CI)
> I asked for the agent to decide it's mergeable, and issue a command
> to merge, it's not the same

So `land` itself finds out that the pull request is mergeable (open,
not a draft, its checks passed, its review handled, no sign-off
waiting) and only then issues the plain merge command (`gh pr merge
{branch} --squash`, no `--auto`). The merge happens in that call or
not at all; nothing is left armed on the host.

**Only for items run through Shuyi Crew.** Nick, the same day: "I only
want this on for the tickets run thru shuyi crew not ALL my projects".
The merge is issued only by `shuyi-crew land`, only for an item of a
journaled run (an item with a start in the journal, whose branch
`land` is landing), and only in a project whose `shuyi-crew.ron` opts
in. Nothing is set on the user's account, on the host's repository
settings or in any other project, and no skill or brief tells an agent
to run `gh pr merge` itself.

**Why the merge is the agent's own action here.** The conduct skill's
floor names "a push" among what leaves the machine, and merging into
the host's `main` publishes there. The opt-in is the user's standing
approval for that one action, set once in the project file: `land`
reads it from the target's `shuyi-crew.ron` (`origin/<main>`'s, ticket
0031), never the item's, so a branch can't opt itself in, and a pull
request that changes `shuyi-crew.ron` is never merged by `land` (In),
so turning it on, or changing what it runs, is always a merge the user
makes. No `--ack` or floor question is asked per merge: the user
already said yes in the file. That yes is Shuyi Crew's own. A
harness's permission check on the command `land` runs is the user's
too, and no ticket has an agent change it (0132 says what this
repository needs).

**Merge order.** Nick merges green pull requests in any order
("if the CI is green, I merge what I want", 2026-12-15, in 0052):
`land` adds no order gate beyond the one it already has (its lock, held
until the pull request merges or closes, so the next item rebases on a
`main` with this one). An agreed order is a draft with a `Waits on:`
line (ticket 0114), and a draft is never merged by `land`, so the draft
stays the enforcement.

**Either order with 0211:** 0211 lets finished items run their CI side by
side on a project with `land.host_checks`, where a push takes no land
lock. There the merge step takes the lock right before `land.pr_ready`
and lets go of it once the merge is settled, held or refused, so where
this ticket says the lock stays pushed, it is let go of instead. If 0211
is done, this ticket builds that; if not, 0211 moves it. Without the
field, the lock is as this ticket says.

**0185 shares `land.pr_ready`** (2026-12-21): its `shuyi-crew pr
<item>` gives the one-line verdict on a run's pull request, from this
command and the run's worker. This ticket doesn't wait for it.
Whichever lands first adds the field; once both are in, the merge step
merges only when that verdict is `ready`.

**0054 builds on this.** 0054's review level decides which green pull
requests need the user; it was to add `land.merge` itself, behind a
floor question. This ticket takes `land.merge`, its events and the
standing-approval rule; 0054 (amended 2026-12-19, blocked by this
ticket) adds only which items the level keeps from this merge.

Shuyi Crew calls no host API (`AGENTS.md` rule 4): the merge and the
pull request's state are the project's commands, as `land.pr_state` is
today, and so is whether its checks passed and its review is handled
(`land.pr_ready`, In). `effort: high` because the merge writes the host's `main` and
releases the land lock, where a bug corrupts state (`AGENTS.md` rule
10's list).

## Nick input

None. Nick decided it on 2026-12-19 (Context): opt-in, default off.

## Scope

**Touches:** `crates/shuyi-crew/src/land.rs`, `crates/shuyi-crew/src/config.rs`, `crates/shuyi-crew/src/store.rs`, `crates/shuyi-crew/schemas/journal-event.v1.json`, `crates/shuyi-crew/tests/land.rs`, `docs/land.md`, `docs/shuyi-crew-ron.md`, `docs/live-state.md`, `studio/skills/conduct/SKILL.md`, `studio/skills/conduct/references/worker-brief.md`, `.claude/skills/work-ticket/SKILL.md`, `xtask/tests/skills.rs`

**In:**
- **`land.merge: Option<String>`** in `shuyi-crew.ron`, left out by
  default: the opt-in. A command with `{branch}` (and `{item}` if it
  wants it) that merges the pull request now or fails, for example `gh
  pr merge {branch} --squash`. `shuyi-crew check` refuses it under
  `LocalMain`, without `{branch}`, without `land.pr_state` (the merge
  needs to know the pull request is open and not a draft) or without
  `land.pr_ready` (it needs to know the pull request is green). Read
  from the target's `shuyi-crew.ron`, like every other command `land`
  runs. `docs/shuyi-crew-ron.md` says the command must not arm a
  merge for later (GitHub's `--auto`): `land` treats exit 0 as merged
  and checks it (below).
- **`land.pr_ready: Option<String>`**, with `{branch}`: the project's
  own answer to "may this pull request be merged now", one word on its
  first line, `ready`, `pending` or `not-ready`, and a reason after it
  for the last two. What it looks at is the project's: the host's
  checks having passed, the host calling it mergeable (no conflict),
  and its review handled by the project's own rule. Shuyi Crew reads
  only the word.
- **Only an item of a journaled run.** The merge step runs only when
  the item `land` is landing has a start in the journal on this
  branch. `land` on a branch with no start pushes as today and merges
  nothing (`merge-held`, why: no run of Shuyi Crew's).
- **`land.pr_state` gains `draft`**: one word, `open`, `draft`,
  `merged` or `closed`. The stale-lock rule reads `draft` as `open`;
  only the merge step tells them apart. An older command that never
  prints `draft` reads unchanged.
- **The merge step**, after a successful push (step 5), only when the
  target names `land.merge`:
  - `land` runs `land.pr_state` for the branch; it merges only on
    `open`. On `draft`, no pull request yet, or any other answer, it
    doesn't merge, writes `merge-held { item, branch, why }`, says in
    plain words that the pull request waits (for its `Waits on:` line,
    or for the user) and ends as today, exit 0: the lock stays pushed.
  - It never merges an item the target's `graph` command marks
    `"human": "sign-off"`, nor one whose diff from `{fork}` changes
    `shuyi-crew.ron`: `merge-held` with that why.
  - Then it runs `land.pr_ready`. On `pending` it doesn't merge,
    writes `merge-held` with the reason and ends exit 3, as a queued
    landing does, its last line saying to land again when the checks
    have ended; the lock stays pushed. On `not-ready`, or any other
    answer, `merge-held` with the reason, exit 0 as for a draft: the
    pull request waits for a fix or for the user.
  - Only on `ready` it runs `land.merge`, once. On exit 0 it reads
    `land.pr_state` again: `merged` writes `merge-done { item, branch,
    commit }` and frees the lock by today's merged rule, in the same
    call. Exit 0 with the pull request still `open` (a command that
    only armed a merge) is a failure: `merge-refused`, why "the merge
    command returned without merging". Any other exit keeps the
    command's output, writes `merge-refused { item, branch, why }` and
    exits 1, the lock still pushed; the user can merge by hand as
    today. `land` never retries the merge in one call.
  - A project without `land.merge` runs none of this and writes none
    of these events: today's output and exit codes, byte for byte.
- **Green** is `land`'s own checks (the target's) passing, then
  `land.pr_ready` saying `ready`: `land` decides, in the call that
  merges. Nothing is delegated to the host to do later.
- **No order gate added:** no wait on another pull request, no
  message between sessions; `land`'s lock is the only order.
- **The skills:** where the project merges, the worker opens its pull
  request before `land` (as a draft with its `Waits on:` line when one
  applies, ticket 0114) and never merges one by hand; on a draft's
  `[shuyi-landed]`, after `gh pr ready`, it runs `land` again so the
  merge step sees it open. The conduct skill's floor line says a merge
  by `land` on a project that opted in is the user's standing yes, set
  in the project file, and the conductor never merges by hand. No
  skill or brief names `gh pr merge` as something an agent runs:
  `land` is the only way a merge is issued.
- **Docs:** `docs/shuyi-crew-ron.md` (`land.merge`, `land.pr_ready`,
  `pr_state`'s `draft`), `docs/land.md` (*Merging a green pull request*: the
  opt-in, what it never merges, the events, why it is the user's
  standing yes), `docs/live-state.md` (the three events).

**Out (do not do):**
- GitHub's auto-merge toggle (`gh pr merge --auto`, or the
  repository's "Allow auto-merge" setting), a merge queue, or anything
  else that merges later without `land` running: not what Nick asked
  for (Context).
- Anything account-wide or for other projects: a setting of the
  user's account or of the host, a rule in the user's own harness
  settings, a blanket permission for `gh pr merge`.
- Any host API or `gh` call in Shuyi Crew's code: the merge and the
  state are the project's commands.
- Which green pull requests need the user by review level: 0054.
- This repository's own opt-in in `shuyi-crew.ron`: 0132 (blocked by
  0055).
- Shuyi Engine's profile (`docs/profiles/shuyi-engine.ron`): it stays
  without `land.merge`; turning it on is the engine owner's call.
- A merge under `LocalMain`, which already moves `main` itself.

## Implementation steps

1. `config.rs`: `land.merge`, `land.pr_ready`, their `check`
   refusals; `pr_state`'s `draft`.
2. `store.rs` and the journal schema: `merge-held`, `merge-done`,
   `merge-refused`.
3. `land.rs`: the merge step after the push, its holds and outcomes.
4. The skills and the docs; the tests below.

## Acceptance criteria

- [x] Default off: on a `PullRequest` fixture without `land.merge`
      whose host stand-in records any merge, a green `land` merges
      nothing, writes none of the three events, and its output and exit
      code are today's.
- [x] With `land.merge` (a stand-in that writes a marker file and
      turns the stand-in's state to `merged`), `pr_state` printing
      `open` and `pr_ready` printing `ready`, a green `land` of a
      started item writes the marker once, journals `merge-done` and
      frees the land lock in the same call.
- [x] `pr_ready` printing `pending` leaves no marker, journals
      `merge-held` with its reason and exits 3; `not-ready` leaves no
      marker, journals `merge-held` and exits 0; a second `land` after
      the stand-in turns `ready` merges (a test each).
- [x] A `land.merge` stand-in that exits 0 and leaves the pull request
      `open` (as an armed auto-merge would) journals `merge-refused`
      and exits 1.
- [x] `land` on a branch whose item has no start in the journal
      pushes and merges nothing, with `merge-held`.
- [x] No profile (`shuyi-crew.ron`, `docs/profiles/*.ron`), skill or
      brief has a merge command with `--auto`, and no skill or brief
      tells an agent to run `gh pr merge` (a test that reads them).
- [x] A draft is never merged: `pr_state` printing `draft` leaves no
      marker, journals `merge-held`, exits 0, and the stale-lock rule
      still reads the lock as held.
- [x] A sign-off item, and an item whose diff changes `shuyi-crew.ron`,
      are pushed and never merged, each with `merge-held`.
- [x] A branch that adds `land.merge` to its own `shuyi-crew.ron` on a
      target without it is not merged (the target's file decides).
- [x] A `land.merge` that exits 1 journals `merge-refused`, exits 1 and
      leaves the lock pushed.
- [x] `check` refuses `land.merge` under `LocalMain`, without
      `{branch}`, without `land.pr_state` and without `land.pr_ready`,
      naming the field.
- [x] `docs/profiles/shuyi-engine.ron` does not name `land.merge`.
- [x] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- Integration (`crates/shuyi-crew/tests/land.rs`): the fixtures above,
  each on a bare `origin` with stand-in commands for `pr_state`,
  `pr_ready` and `merge`.
- Unit (`config.rs`): parsing `land.merge`, `land.pr_ready` and
  `pr_state`'s `draft`; `check`'s refusals.
- The words: no merge command with `--auto` in a profile, skill or
  brief, no `gh pr merge` asked of an agent (`xtask/tests/skills.rs` or `tests/conduct.rs`).

## Completion notes

A project that names `land.merge` has `land` merge an item's pull
request itself, in the call that finds it ready (`docs/land.md`,
*Merging a green pull request*). It is off by default, and this
repository doesn't name it. The step is in
`crates/shuyi-crew/src/land/merge.rs`, after `land`'s push.

Choices a reader wouldn't expect:

- 0185 and 0211 were done first, so `land.pr_ready` was there, and side
  by side the merge takes the land lock right before it asks
  `land.pr_ready` and lets go of it after, merged or not. While another
  landing merges, this one is queued (`land-queued`, exit 3).
- The events carry `item_branch`, not `branch`, as `land-released` does:
  an event's own `branch` is its writer's. `merge-done`'s `commit` is
  `null` when git shows no commit on `main` with the pushed tree.
- Before it merges, `land` checks that `origin` still has the branch at
  the commit it pushed.
- After a merge command that exits 0, `land.pr_state` is read up to 3
  times, a second apart, before "returned without merging": a host may
  show its merge late.
- `land.merge` must also have `{head}`, the commit `land` pushed and judged,
  so a branch that moves meanwhile merges nothing (on GitHub,
  `--match-head-commit`). 0132 names it.
- The pull request's state decides what a merge came to, not the command's
  exit: a command that failed after the host merged is a `merge-done`, and
  one whose state can't be read is a fourth event, `merge-unknown`, exit 1.
  The next `land` reads the state first, and settles either.
- A worker opens its pull request after its first `land`, not before it:
  its allowlist has no `git push`, so `land` makes the first push, says no
  pull request is open, and is run again.
- A hold that can't be checked (`origin` or the journal can't be read) is
  a `merge-held` with exit 1.
- The brief `step` writes (`conduct.rs`) and its line on a detached
  landing (`step.rs`) say what a merging project does, beside the skills.
- `docs/profiles/*.ron`, the skills, the brief's source and `AGENTS.md`
  are read by a test that fails on `gh pr merge` or an `--auto`.

For Nick: nothing changes here. You still merge each pull request; 0132
turns this on for this repository. Not tried against GitHub itself: the
tests use stand-in commands. Side by side, a `land` run again after `main`
moved takes `main` in, so the checks run again before it merges; 0212
spares that.

Follow-ups: none (0132, 0212 and 0054 were written before).
