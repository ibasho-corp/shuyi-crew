---
id: "0031"
title: "shuyi-crew land returns at once when the lock is held, says what frees it, judges an item by its target's config, and holds what no recorded answer may unlock yet"
type: feature
milestone: "0.2.0"
model: opus-5.5 / gpt-6.1-sol
effort: high
status: done
blocked_by: ["0011"]
nick_input: none
completed: 2026-12-16
---

# 0031 — `land` returns at once and judges by the target

## Context

Ticket 3704 made `shuyi-crew land` a local merge queue (PR #15). While
it was in review, the unhobbling review (PR #16) amended the open 3704
after "Unhobbling agent harnesses" (claude.dev blog, 2026-12-08) and
Anthropic's shared skills (`anthropics/skills`, commit c82f95b:
`claude-api/shared/harness-audit.md` H3 and H4,
`claude-api/shared/prompt-audit.md` 1d,
`claude-api/shared/evals/eval-audit.md` §4). PR #15 implemented the text
before the amendment, so 3704 is done without it. This ticket carries
the amendments the landed code doesn't have, against that code:

- **`land` blocks on the lock.** `Lander::take`
  (`crates/shuyi-crew/src/land.rs`) looks every `--every` seconds, for
  as long as `--wait` allows, no limit by default. An engine lock is
  held through CI and review, hours, far past any harness's tool-call
  limit: the harness kills the call, the agent runs it again, and that
  is a poll loop (H3, fire-then-poll). Giving up past `--wait` is an
  error, exit 1, as a failed landing is, so 3732's retry bound would
  count it.
- **Nothing addressable says a run is queued or that a lock was let go
  of without a merge.** The journal has `land-lock` `wait` (the holder
  as text) and `release` (`failed at <step>`, `closed`, `holder-gone`,
  `broken`), which name neither the item a run waits behind nor its
  branch, so 3752 can't address them, and nothing tells a queued run
  what will wake it.
- **The item judges itself.** `main.rs` reads `shuyi-crew.ron` from the
  current folder, which for `land` is the item's own worktree and
  branch. A branch that sets `checks: ["true"]` passes a game's local
  landing, which has no pull request review; only rule 9's prose ("never
  weaken a gate") stops it (H3's last row: a guardrail that rests on the
  model).
- **A recorded answer an agent can write unlocks a push.** `push-main`
  pushes on any `floor` event `yes`, and `shuyi-crew floor push-main
  yes` is a command any session can run; its refusal even names that
  command. 3712 found every surface an agent can drive, and until Nick
  names a user surface none counts.
- **A crashed landing's re-run is untested.** A re-run starts over on
  the branch the crash left (its step commits kept), which is safe only
  if every step repeats cleanly; no test kills a lander. A crash during
  the rebase leaves the worktree mid-rebase, on a detached `HEAD`, and
  the re-run fails on that (`git::branch`) instead of cleaning up after
  its own dead attempt (H4, a start that isn't safe to repeat).
- **A mechanical path the item deleted comes back.** `Lander::rebase`
  takes `main`'s side (`checkout --ours`) of every conflicted path
  `land.mechanical` prints; for a path the item deleted and `main`
  changed, that restores the file on the item, and `regenerate` need
  not remove it (0019's rule, written for this step).

What PR #16 asked that the code already does, or does differently
and well enough, stays as it is (*Out*). A pull request closed with its
branch kept is 0011's.

**Either order with 3752:** if 3752 is done, an open `land-queued` is
one of its implied waits on the item it names as `behind`, and its
addressing and wake carry `land-released` to the runs of this clone
queued behind that item as they carry `landed`; if not, nothing to do
(3752 adds both).

**Either order with 3712:** if 3712 is done, it has already made
`push-main` accept only a floor answer whose `via` is a user surface
(3712's list, from Nick's answer), and this ticket keeps that check; if
not, `push-main` accepts no recorded answer (below), and 3712 replaces
that with its `via` check. In neither order does a `floor` event with
no `via` (the `floor` command's) unlock a push.

**Amended on 2026-12-15** after Nick's merge-order note (Nick,
2026-12-15: order matters for "resolving errors", not for green
features): 0052 holds an item that waits for a fix of its own failure
before the lock, so this ticket's holds gain one, below.

**Either order with 0052:** if 0052 is done, its hold of an item with
an open `fixes` wait exits 1; make it one of this ticket's holds before
the lock, exit 3 with no `land-queued`, its message as 0052 wrote it;
if not, nothing to do (0052 returns exit 3 among these holds).

## Nick input

None.

## Scope

**In:**
- **`land` never blocks on the lock.** When another landing holds it,
  `land <item>` returns at once, exit 3 (neither a failure, 1, nor a
  usage error, 2), and writes `land-queued { item, behind, branch,
  attempt }`: the item queued, the holder's item and branch, and the
  holder's attempt (below). `--wait <seconds>` keeps today's wait, for a
  person at a terminal; past its deadline it returns the same way,
  exit 3, never as a failure. Exit 3 and `land-queued` are not a failed
  `land`: 3732's bound doesn't count them.
- **The held-lock message says what frees the lock**, one line each,
  and names no way to take it except its stale-lock rule (`land
  --break` stays in `docs/land.md`, for a person):
  - the holder's item, branch and state (landing; or pushed, held until
    its pull request merges or closes);
  - for a pushed holder, that its merge is seen only after a fetch:
    the next `land` fetches `origin` before it looks, and (where 3752
    is done) the merge's `landed` line comes at this clone's first
    `shuyi work` call, after a fetch shows the merge on `origin/main`,
    whose merge check completes and writes it (a fetch alone writes
    nothing, and 3752's check fails open: a call that can't finish it
    writes nothing, and a later one does);
  - that a closed pull request frees the lock at the next `land` that
    looks (0011's `pr_state`), and nothing before one: nothing of Shuyi
    Crew's watches the host;
  - where the holder is this clone's, that a `land-released` this
    clone writes reaches this run (3752's wake, when done), and that a
    release another clone's `land` makes (it saw the pull request
    closed) does not, so to run `land` again if the pull request
    closes; where the holder is another clone's, a wake only for the
    merge, and to run `land` again if its pull request closes or its
    landing fails;
  - without 3752, or for a run 3752 lists as `unreachable`: run `land`
    again once that pull request merges or closes, and no promise of a
    notification.
- **A lock let go of without a merge says so.** Whatever lets the lock
  go with the item not on `main` (a failed step, a stop, a pull request
  closed, the stale-lock rule, `--break`) writes `land-released { item,
  branch, attempt, why }` in the same step, in place of today's
  `land-lock` `release` for those cases; `land-queued` replaces
  `land-lock` `wait`. The schema keeps both old actions for journals
  already written (journal schema minor version, additive). Its message
  says to run `land` again.
- **A holder is this clone's by its attempt.** The lock names its
  holder's attempt, `<clone>-<folder>`: `<folder>` is the attempt's log
  folder name (`attempt_folder`, `<secs>-<pid>`, unique only in its own
  folder), and `<clone>` is a clone id kept in `<git common
  dir>/shuyi-crew/clone-id`, written once at its first use as the `git
  hash-object` of the host name, that folder's absolute path and the
  clock in nanoseconds, so two clones' attempts never share a name. It
  is in the ref's record (`Record`) and in `land.holder`,
  and in the `land-lock` `take` event. A holder is this clone's only
  when this clone's journal has a `take` with that attempt; an earlier
  attempt here at the same item doesn't make another clone's lock its
  own. Taking over a pushed lock (`LockVerdict::Adopt`) is unchanged.
- **A re-run after a crash is safe.** Re-running from the start, on the
  branch the crash left, is the resume: the steps get `{fork}`,
  `{before}` and `{onto}`, commit only what they change, and a branch
  already on `onto` isn't rebased. A rebase left in progress is aborted
  by the re-run once it holds the lock (so the attempt that left it is
  dead), and the branch it was on is checked out again; a re-run that
  finds the item already on `main` (a game's merge whose event never
  reached the journal) writes the missing event and ends, exit 0. The
  tests below prove the rest, and any step they show isn't repeatable
  is fixed here.
- **A held push says what happens next.** `push-main` with no answer
  it accepts returns at once, exit 3, saying: pushing leaves the
  machine, so it needs the user; the item is on local `main`; carry on
  with the next item; and where no answer can count yet (3712 not
  done, or Nick has named no surface), that the user pushes by hand
  (`git push origin <commit>:<main>`). It names no command that records
  an answer. Until 3712, no `floor` event unlocks it: `floor` still
  records the answer, and its output says that it doesn't unlock a
  push yet.
- **The target's config judges the item.** The worktree's
  `shuyi-crew.ron` only says where the item lands (`land.to`,
  `land.main`); everything `land` runs comes from `git show
  <target>:shuyi-crew.ron`, the commit it lands onto (`origin/<main>`,
  fetched, or the local `main`), and its output says so. A target whose
  config names another target, or has none, is refused before the lock
  (the item that adds the file is landed by hand).
- **A change to `shuyi-crew.ron` is said, and on a local `main` held.**
  When the item's diff from `{fork}` changes `shuyi-crew.ron`, `land`'s
  output names it. Landing on a local `main` (no pull request review),
  such an item is held before the lock, exit 3, its message saying the
  user merges it by hand, so the queue goes on. No answer unlocks it
  here: the sign-off that does is a `SignOff` item's, by 3732's patch
  identity and 3712's `via`, and 3732 adds it.
- **A mechanical path the item deleted fails the rebase.** A conflicted
  path that `main` changed and the item's commit deleted fails the
  landing, naming it, even when `land.mechanical` prints it; a path
  `main` deleted stays deleted, as today.
- `docs/land.md` (the steps, the journal, the held messages, and the
  limits below), `docs/shuyi-crew-ron.md`, `docs/live-state.md`, the
  journal schema, and `land`'s help.

**Out (do not do):**
- A pull request closed with its branch kept, and a host's merge read
  through a command: 0011.
- Resuming a landing step by step from the journal or from commit
  trailers: the re-run from the start is the resume, unless a test
  here shows a step that isn't repeatable.
- A `land-released` that reaches a run queued in another clone, and one
  that another clone's `land` writes reaching this clone's run queued
  behind this clone's holder: events stay per clone (3752's and 0020's
  *Out*); that run runs `land` again, as its message says.
- An observer that sees a holder's pull request closed with no `land`
  call: a documented limit. No timer of Shuyi Crew's reads the host
  (ADR-0187 §8).
- A command of the target's config that runs a file of the item's own
  tree (a script the item changed): a documented limit in
  `docs/land.md`; a project that wants its checks out of an item's
  reach names commands that don't read its tree's scripts.
- The sign-off that unlocks a `shuyi-crew.ron` change, and the patch
  identity: 3732's. The `via` rule: 3712's.

## Implementation steps

A suggested plan.

1. The planner (`crates/shuyi-crew-plan/src/land.rs`): a `Queued`
   outcome beside `verdict`'s `Wait`, unit-tested.
2. The config read from the target, in `land` and `push-main`.
3. `take` returns at once; `land-queued`, `land-released` and the
   attempt in `Record`, `land.holder` and `take`; the held messages.
4. `push-main`'s hold; the `shuyi-crew.ron` hold; the deletion check in
   `rebase`.
5. The crash tests, and the fixes they find; the docs.

## Acceptance criteria

- [x] Two landers at once, in one clone or in two: the second returns
      within a second, exit 3, with `land-queued` naming the holder's
      item and branch, and its message says what frees the lock; run
      again after the first item is on `main`, it lands. With `--wait`,
      it waits as today, and past the deadline returns exit 3. In one
      clone, two more `land X` while X's own lander lives before its
      push: both return exit 3 with `land-queued`, neither touches X's
      worktree (no rebase aborted), and a `land X` run again after that
      lander ends takes the lock and lands X. (The tests bound "within a
      second" at 10 seconds, the old look's pause, as a loaded CI
      runner's git calls alone can take more than one; a run that
      blocked would never return.)
- [x] A holder that fails before its push, and one whose pull request
      closes (seen at the next `land`): each writes `land-released`,
      and the queued run's `land`, run again, takes the lock and lands.
- [x] A run queued in clone B behind a holder in clone A: B's message
      promises no wake for a release, says the merge's wake comes after
      a fetch shows it, and B's journal has no `land-released` when A
      fails; clone B with an earlier attempt at X (even one whose log
      folder has the name of A's attempt's), while A holds the lock for
      X: B's `land X` is queued, not taken over. A run queued
      in A behind A's pushed holder, whose pull request B's `land` sees
      closed and lets go of: A's held message said to run `land` again
      if it closes, A's journal has no `land-released`, and A's `land`,
      run again, takes the lock.
- [x] A lander killed after `renumber` committed but before its event,
      during the rebase, after its push, and after a game's merge
      before its event, then run again: no second renumber commit, no
      second push of a new commit, `main` has the item once, and the
      re-run lands or ends saying the item is on `main`.
- [x] A fixture branch whose `shuyi-crew.ron` sets `checks: ["true"]`
      and breaks a test is refused by `land`, whose output names the
      target's checks as the ones that ran.
- [x] On a local `main`, an item that changes `shuyi-crew.ron` is held
      before the lock, exit 3, while another item lands meanwhile.
- [x] `push-main` with a `floor` `yes` recorded by the `floor` command
      stays held, exit 3, in either order with 3712, its message naming
      no command that records an answer; with 3712 done, an answer
      whose `via` is a user surface pushes once. (The second half is
      3712's to test: no answer has a `via` yet, and `unlocks` is the
      one place 3712 changes.)
- [x] A conflicted path `land.mechanical` prints, deleted by the item
      and changed on `main`, fails the landing with `main` untouched and
      the file not restored on the item; so does one an item's earlier
      commit deleted and a later commit added back.
- [x] `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo nextest run --workspace`, `cargo test --workspace --doc` and `cargo deny check` pass.

## Tests required

- Unit: the planner's `Queued` outcome; the target's config read and
  the refusals before the lock; `Record` and `land.holder` reading back
  the attempt; two clones whose attempts get the same log folder name
  (forced by the test) naming two different attempts.
- Integration, in `crates/shuyi-crew/tests/land.rs`'s fixtures (one
  clone, two clones): each criterion, each kill at a named point
  through a hook the tests set (an environment variable `land` reads
  only under `cfg(debug_assertions)`, which exits the lander there).
  These tests are the guards: each fails if `land` blocks again, reads
  the item's config, pushes on a recorded answer, or repeats a step on
  a re-run.

## Completion notes

Ticket 3752, 3712, 0052 and 3732 are all still open, so each "either
order" clause takes its "not done" branch: the held message promises no
notification and says to run `land` again; `push-main` accepts no
recorded answer (`unlocks`, false for every `floor` event, which 3712
replaces with its `via` check); no `fixes` hold; nothing counts a retry.

What was built:

- The planner's `LockVerdict::Queued` and `busy`: a wait with no
  `--wait` left is queued. `land` writes `land-queued` and exits 3 (a
  refusal), at once without `--wait`, past it with one; the message
  names the holder, its state and attempt, whose clone it is, what frees
  the lock, and on its last line when to run `land` again. It names no
  `--break`.
- `land-released` for every let-go with the item not on `main` (failed
  or stopped step, closed, holder-gone, `--break`); `land-lock` keeps
  `take` (with its `attempt`) and the releases on `main` (`landed`,
  `merged`, `adopter broken`). The schema keeps `wait` for old journals.
- Attempts are `<clone>-<folder>`, the clone id kept in
  `<git common dir>/shuyi-crew/clone-id`; the ref's `Record`,
  `land.holder` and the `take` event carry it, and a holder is this
  clone's only when this journal has its `take`.
- The target's `shuyi-crew.ron` (`git cat-file` of `origin/<main>`,
  fetched, or `<main>`) is what `land` and `push-main` run; the
  worktree's gives only `land.to` and `land.main`. Read again at `onto`
  under the lock: a change since fails the landing, asking to land
  again. The deadlines are the target's too.
- An item changing `shuyi-crew.ron` is named; on a local `main` it is
  held before the lock, exit 3.
- A conflicted path with `main`'s side and no item's side (the item
  deleted it) fails the rebase, `land.mechanical` or not.
- Re-runs: a rebase left in progress is aborted under the lock; an item
  already on the target ends, exit 0, writing the missing `merge` event
  when a landing of it began. The kill hook is `SHUYI_CREW_LAND_KILL`
  (`renumber`, `rebase`, `push`, `merge`), exit 86, debug builds only;
  the tests found every step repeatable as it was.

Deviations:

- `land-queued`'s holder branch is `behind_branch`, and
  `land-released`'s branch `item_branch`, not `branch`: every event has
  a `branch` of its own (the writer's), and a kind field of that name
  writes the key twice, which made the whole journal unreadable (found
  by the tests). Guard: `every_kind_reads_back_inside_an_event` in
  `store.rs`, which round-trips every kind inside an event.
- A lander holds `land/<item>/lander.lock` for its life, and a `land` of
  an item whose lander runs in this clone is queued behind it before it
  looks at the worktree: the first criterion's "neither touches X's
  worktree (no rebase aborted)" needs it, as the worktree of a running
  lander may be mid-rebase, detached or dirty.
- A target with no `shuyi-crew.ron`, or one naming another target, exits
  1, as the other refusals before the lock (`this is main`) do; the
  holds exit 3.
- The clone id's `git hash-object` hashes a seed file written in the
  store, not standard input: the guard of ticket 0024 allows no child
  waited for without a deadline.
- The conduct skill's step 6 and its journal-events table say what
  exit 3 and `land-queued` mean, so a conductor never finishes a queued
  item as landed.
- The charter gate before `land` still reads the worktree's
  `commands.charter`: it is the read-id gate, not a step `land` runs.

Follow-ups: none (3752, 3712, 0052 and 3732 each already carry their
half of the "either order" clauses).
