---
id: "0211"
title: "Finished items run their CI side by side: on a project whose host runs its checks, land pushes each item as soon as it is finished, whatever other pull request is open, and only the merge keeps an order"
type: bug
milestone: "0.3.1"
model: opus-5.6 / gpt-6.1-sol
effort: high
status: done
blocked_by: []
nick_input: none
completed: 2026-12-24
---

# 0211 — Finished items run their CI side by side

## Context

Nick, 2026-12-23, in the engine course's chat:

> make this a standing rule idc about landing one at a time that part is
> fine-ish but the checks should at least be able to run in parallel

And then:

> and dont rely on flaky memories, tell ur crew parent session about the
> issue

So Shuyi Crew itself holds this, not a memory or a conductor's habit.

**What happens today.** By pull request, `land` takes the land lock
before its rebase and keeps it until the pull request merges or closes
(`docs/land.md`, *The land lock*). Every other finished item gets
"queued", exit 3: no push, no pull request, no CI. The conduct skill and
the worker's brief tell a worker to land only through `land`, and `step`
lists the queued ones as "waiting, nothing to do". So N finished items
cost N rounds of local checks and CI, one after another: 25 to 45
minutes a round on the engine, about 25 here, by the conductors' reports.

**Seen on 2026-12-23**, by the same reports. On the engine, 4247, 3857,
4808 and 3908 sat finished, some for most of a day, while 3390, 4261 and
4514 went through CI one by one. Here, eight finished tickets queued
behind one landing. 0143's completion notes had already asked for it:
"A queued ticket runs its CI before its turn."

**The practice this replaces.** Since that day conductors work around
`land` by hand, from a brief, `<git common
dir>/shuyi-crew/briefs/side-by-side.md`: merge `origin/main`, run only
the format check and the ticket lint, push with plain git, open the pull
request, `journal finish <item> ended-unfinished --waits merge`, and let
the host's CI be the full check. That skips `land`'s guards (the report,
the claims, the reserved ids), and lasts as long as the conductor
remembers it.

**A fix, for 0.3.1.** Told that this was first in line for 0.4.0, Nick
answered on 2026-12-23: "feels like a minor ver to me, prob 0.3.1", the
small, patch release. The fault it fixes: finished work waits hours for
checks that could have started at once. `land.host_checks` is only how a
project says that they can. So it is kept to what starts a finished
item's push, pull request and CI at once, with the rule and its guard;
the rest is 0212's, for 0.4.0.

**It goes before 0134, 0185 and 0209** where they share files (`land.rs`,
`config.rs`, `step.rs`, the docs and the conduct skill), so that the
0.3.1 tickets after it land side by side. Nothing in them must land
first: 0134 frees the land lock only where an item's push holds it, 0185
reads pull requests and not the lock, and 0209 only links `land`'s own
program. Whichever of them is in flight merges `main` once this is in.

**Decided:**

- **The project says its host runs the checks:** `land.host_checks:
  true`, off by default. Shuyi Crew can't see a host's CI (`AGENTS.md`
  rule 4), and without one, today's serial queue is what makes each item
  green on the `main` it lands on. So a project without the field, or
  one that lands on its local `main`, keeps today's behaviour.
- **What the land lock still protects: the merge.** A push changes only
  the item's own branch, which its lease and `lander.lock` already
  protect, so it takes no land lock. Where the user merges on the host,
  Shuyi Crew merges nothing and takes the lock for nothing. Where `land`
  merges (0131), it holds the lock from right before it reads the
  verdict until the merge is settled, so merges go one at a time.
- **The local checks are the quick ones.** With `host_checks`, `land`
  runs `land.checks` if the project names it, and never falls back to
  `commands.checks`: the host runs those.
- **No limit yet on landings that run project commands at once.** The
  queue also kept a machine from building for every item at once, and
  landings here failed on git's timeouts at 100% CPU. What `land` still
  runs is quick, as in the brief, and 0198 gives a push that runs a hook
  its time. A limit is 0212's.

**Either order with 0131:** 0131 has `land` merge, and says its lock is
held until the pull request merges or closes. If 0131 is done, this
ticket moves its merge step under the short lock above, for a project
with `host_checks`; if not, 0131 builds it so.

What a merge does to the other open pull requests' checks is 0185's
(old checks count, and the line says so) and 0212's (the exception).
Neither is a blocker: until 0212, a waiting item runs again when the
host shows a conflict, as in the brief above.

An older `shuyi-crew` refuses a `shuyi-crew.ron` with a field it doesn't
know. The engine's own file is the engine's: it sets the field when it
moves to the release that has it.

## Nick input

None. Nick decided it (Context).

## Scope

**Touches:** `crates/shuyi-crew/src/land.rs`, `crates/shuyi-crew-plan/src/land.rs`, `crates/shuyi-crew/src/config.rs`, `crates/shuyi-crew/src/waiting.rs`, `crates/shuyi-crew/src/plan.rs`, `crates/shuyi-crew/src/step.rs`, `crates/shuyi-crew/src/conduct.rs`, `crates/shuyi-crew/tests/land.rs`, `crates/shuyi-crew/tests/conduct.rs`, `shuyi-crew.ron`, `docs/profiles/shuyi-engine.ron`, `docs/land.md`, `docs/shuyi-crew-ron.md`, `AGENTS.md`, `studio/skills/conduct/SKILL.md`, `studio/skills/conduct/references/worker-brief.md`, `.claude/skills/work-ticket/SKILL.md`, `xtask/tests/skills.rs`, `changelog/0211.md`

**In:**
- **`land.host_checks: bool`**, default `false`, read from the target's
  `shuyi-crew.ron` as the rest of `land`'s is. `shuyi-crew check`
  refuses it under `LocalMain`.
- **With it, `land` pushes without waiting for another item:** the holds
  and the claim check as today; `origin/<main>` taken into the branch by
  today's rules; the project's steps, the guard of reserved ids and
  `land.checks`; then the push of the branch alone, leased on its tip.
  It neither reads nor writes `refs/shuyi-crew/land`, but to let go of a
  record its own item left there. Exit 0 and its last line say `pushed`,
  as today. An item whose branch is pushed and already has `<main>`'s
  tip pushes nothing and exits 0.
- **Nobody waits for the land lock.** On such a project, `step`, `plan`,
  `course` and `status` never list a run as waiting for the lock: each
  run that ended `--waits lock` (an older session's) is offered under
  `resume`, all of them, within the worker limit, and before new items.
- **Without it, today's queue,** unchanged.
- **The brief `step` writes** (`land_line`), and `worker-brief.md`: with
  the field, the worker lands as soon as it has reported, opens its pull
  request at once, waits for its CI, and is never told to wait for the
  lock. Without it, today's words.
- **This repository opts in:** `host_checks: true`, and `land.checks`
  the format check and the ticket lint. `AGENTS.md` rule 9 stays: the
  worker runs its checks on its work before it lands, and CI runs them
  again. `docs/profiles/shuyi-engine.ron` opts in too, with no
  `land.checks`, as its pre-push hook runs its quick gates.
- **The standing rule, in two places, each a guarded phrase** in
  `xtask/tests/skills.rs`, as 0135 did, its reason naming 0211:
  - `AGENTS.md`, under rule 1: "Finished tickets run their CI side by
    side: each is pushed and gets its pull request as soon as it is
    done, and only the merge keeps an order";
  - the conduct skill, *Its worker lands it*: "Finished items run their
    CI side by side: never hold a finished item back for another's pull
    request".
- `work-ticket`, `docs/land.md` (*Side by side*, and what the lock
  protects in each mode) and `docs/shuyi-crew-ron.md` say it.

**Out (do not do):**
- What a merge does to the pull requests still open: 0185, 0212.
- A limit on landings that run project commands at once, a queued
  `land` that names the field, and 0166's words: 0212.
- Merging: 0131, 0132. GitHub's own merge queue.
- An order between pull requests: an agreed one stays a draft (0114).
- Opening the pull request from `land`: the worker does, as today.
- Any change to landing on a local `main`.
- Limiting what workers run outside `land`: 0188 and 0189 have a
  worker's memory.
- The engine's own `shuyi-crew.ron`.

**Estimated size:** about 400 lines (code 150, tests 170, the rest text).

## Implementation steps

1. `config.rs`: the field and its refusal.
2. `land`'s steps for this mode.
3. `waiting.rs`, `plan.rs`, `step.rs`; the brief.
4. The profiles, the rule and its guard, the docs. This repository's
   opt-in goes last: from then on `land` here runs the new path.

## Acceptance criteria

- [x] **The 2026-12-23 case as one test:** with `host_checks`, three
      finished items land one after the other with no pull request
      merged: all three branches are on `origin`, no `land` exits 3, and
      no `land-queued` is written.
- [x] Two `land`s of two items started together both push.
- [x] With `host_checks` and no `land.checks`, `commands.checks` aren't
      run; with `land.checks`, only that is, and its failure pushes
      nothing.
- [x] The report, sign-off, claims and reserved-ids holds refuse as
      they do today, in this mode too (a test each).
- [x] An item pushed before `main` moved lands again by a merge, never a
      rewritten branch.
- [x] Two runs that ended `--waits lock` are both offered by one `step`,
      and its prose has no "waiting" line for the lock.
- [x] Without the field, by pull request and on a local `main`, today's
      `land` tests pass unchanged.
- [x] The brief of each mode is as in Scope.
- [x] `xtask/tests/skills.rs` fails, naming the file and 0211, when
      either sentence of the rule is taken out.
- [x] This repository's `shuyi-crew.ron` and the engine's profile have
      `host_checks: true`, and a test fails when one loses it.
- [x] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- `crates/shuyi-crew/tests/land.rs`: the push, checks, holds and
  merge cases above, on a bare `origin`.
- `crates/shuyi-crew/tests/conduct.rs`: the offers and the briefs.
- Unit: the field and its refusal.
- `xtask/tests/skills.rs`: the two phrases, and the opt-ins.

## Completion notes

With `land.host_checks: true`, `land` takes no land lock: it keeps every
hold, brings `origin/<main>` in, runs the project's steps, the guard of
reserved ids and `land.checks` if named, then pushes the branch alone on
its lease. Runs that ended `--waits lock` are all offered under `resume`,
before new items. This repository and the engine's profile opt in, and the
rule stands in `AGENTS.md` and the conduct skill.

Choices a reader wouldn't expect:

- A branch `origin` has as it is still goes through the holds, the steps
  and the quick checks before `land` says there is nothing new to push: a
  worker may have pushed it by hand, past the guards.
- With no lock there is no `take` in the journal, so 0142's bound on
  landings cut off counts one from its rebase, and a landing that failed
  writes `land-released`, so it isn't counted as cut off.
- Two landings of one clone fetch `origin/<main>` at once: a fetch git
  refuses for the ref's lock is tried again.
- The tests of the offers are in `tests/course.rs`, beside 0195's, and
  that of the ids guard in `tests/ids_git.rs`, where their fixtures are.
- Outside `Touches:`: `ready.rs` (a pull request's line no longer says its
  worker is queued for the lock), `queued_at` in `store.rs`,
  `allowlist.rs` (a test's new field), the journal schema's text and the
  conduct skill's `journal-events.md`.
- The whole test suite ran on CI, on its three systems; here, the tests of
  what changed, clippy, the format check and the ticket lint.

Guard: `finished_items_are_all_pushed_with_no_pull_request_merged`
(`tests/land.rs`) lands three finished items with no pull request merged,
`side_by_side_every_run_queued_for_the_lock_is_offered_at_once`
(`tests/course.rs`) holds that nobody waits for the lock, and
`xtask/tests/skills.rs` fails when either sentence of the rule or either
`host_checks: true` is taken out.

Follow-ups: 0212 (a merge sends a waiting item round again only where its
checks depend on it; a limit on landings that run commands at once).
