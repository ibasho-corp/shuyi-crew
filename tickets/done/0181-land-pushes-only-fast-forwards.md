---
id: "0181"
title: "`land` pushes only fast-forwards, so a project whose pre-push hook refuses a forced update still lands through it"
type: bug
milestone: "0.3.0"
model: opus-5.5 / gpt-6.1-sol
effort: high
status: done
blocked_by: []
nick_input: none
completed: 2026-12-21
---

# 0181 — `land` pushes only fast-forwards

## Context

In the recorded run on Shuyi Engine (0143, 2026-12-20 to 21; record
`D:\shuyi-engine\.worktrees\crew-0143-record.md`, *0.3.0 blockers*),
`shuyi-crew land` never pushed. 3612 (E81 in the record) and 4052 (E66
and E92) failed at the push step, detached code 1 (the journal's land
steps E76 to E79, E86 to E88, E95 to E97 and E104 to E107, each push
refused), and the run's one
problem left unresolved at its end is E105: "land's push refused by
the guard's 'A push never needs force'". Every worker then pushed by
hand and opened its pull request itself, so `land`'s land-ref lock and
its pull request were skipped on all six tickets.

Why: `land`'s push (`land.rs`, `Landing::push`) sends, in one
`--atomic` push, the branch and a new record of the land ref
`refs/shuyi-crew/land`, each with `--force-with-lease`. The new record
is a fresh parentless commit of the empty tree (`refs::commit_with`),
so it never descends from the record it replaces; and a branch that
`origin` already holds (a worker's own push, or an earlier landing),
once rebased onto a newer `main`, no longer descends from its pushed
tip. The engine's pre-push hook (its ticket 3741) refuses any update
whose old commit isn't an ancestor of the new one, on every ref but
`refs/shuyi/*`: "A push never needs force". That rule is the
project's own and stays; Shuyi Crew is the one that must not need
force. No change to the engine is planned from here.

Nick, 2026-12-21, of the six problem groups the run found: "All six
block". This is the second; it blocks 0.3.0 (0073). It is a fix
(0164's `fix` kind), made a 0.3.0 blocker by Nick's word.

The class (`AGENTS.md` rule 14): every ref Shuyi Crew pushes through
the project's hooks (`land`'s push and `push-main`). The pushes of
`refs.rs` (claims, reservations) carry no code and skip the hooks with
`--no-verify` by design; they are not this ticket's. A push of code
never skips them.

`effort: high`: it changes how `land` writes the land ref and pushes,
where a bug corrupts state (`AGENTS.md` rule 10's list).

## Nick input

None.

## Scope

**Touches:** `crates/shuyi-crew/src/land.rs`, `crates/shuyi-crew/src/refs.rs`, `crates/shuyi-crew/tests/land.rs`, `docs/land.md`, `CHANGELOG.md`

**In:**
- **The land ref moves forward only.** Each record `land` writes to
  `refs/shuyi-crew/land` while it holds it is a child of the record it
  replaces (`refs::commit_with` takes a parent), so its push is a
  fast-forward. Taking a free lock (a new ref) and releasing it (a
  deletion) stay as they are.
- **A pushed branch is never rewritten.** When `origin` already holds
  the item's branch at a commit the rebase onto `main` would leave out,
  `land` brings `main` in by a merge instead, so the push is a
  fast-forward; a branch not yet on `origin`, or one whose tip there is
  in the rebased history, rebases as today. A merge that conflicts
  fails as a rebase conflict does today.
- **The leases stay**: compare-and-swap on what the landing last saw,
  now over fast-forwards. No `--no-verify` on a push that carries code.
- **The words.** `docs/land.md`, *Push or merge*: the push is a
  fast-forward of each ref, and why.

**Out (do not do):**
- Any change to Shuyi Engine's hook or its `shuyi-crew.ron`.
- The hook-less pushes of `refs.rs` (claims, reservations).
- `land --detach` showing the failed step's reason in its event, and
  `land` merging a pull request (0131).

## Implementation steps

1. The guard's fixture first, failing on today's `main`: the test
   clone every `tests/land.rs` landing pushes from gets a pre-push hook
   written in the test that refuses a non-fast-forward update (the
   engine's rule, written there, not copied from the engine).
2. The land ref's parent.
3. The pushed branch's merge rule.
4. The docs.

## Acceptance criteria

- [x] With that hook installed, a first landing, a second item's
      landing after the first's record, a rerun after a refused push,
      and a landing of a branch the worker pushed before `main` moved
      all push and land, on the `PullRequest` path and on `LocalMain`;
      on today's `main` the first already fails at push.
- [x] Every existing `tests/land.rs` landing runs with that hook
      installed and passes: the regression guard, named on the
      completion notes' `Guard:` line.
- [x] A unit test in `land.rs` fails if a push that carries the branch
      or `main` passes `--no-verify`.
- [x] A conflicting merge of `main` into a pushed branch fails the
      landing as a rebase conflict does, and pushes nothing (a test).
- [x] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- `tests/land.rs`: the hook in the shared fixture; the four landings in
  the first criterion; the conflicting merge.
- `land.rs` unit: no `--no-verify` on a code push; the land ref's new
  record is a child of the old one.

**Estimated size:** medium, about 300 lines, most of them tests.

## Completion notes

`land`'s push is a fast-forward of each ref. `refs::commit_on` makes a
record commit with a parent (`commit_with` stays the parentless one the
claims and reservations use, so `fix.rs` and `ids.rs` are unchanged),
and `land.rs`'s `record_after` writes each record of the land ref
while it is held (the takeover, the push's record, `land --break`'s)
as a child of the one it replaces. Taking a free lock and letting it go
are as before; a failed takeover's putting back of the earlier record
still moves the ref back, by `refs.rs`'s hook-less push, which carries
no code. The rebase step merges `main` into the branch (`--no-ff`, its
message `shuyi-crew land <item>: merge <onto>`) when `origin` has the
branch at a commit the rebase would leave out, with the rebase's
conflict rules (`land.mechanical` taken from `main`, the deleted-path
refusal), the sides read the merge's way round. By pull request that
is `origin`'s branch as read at the step; on a local `main`, which
never pushes the branch, this clone's `origin/<branch>`, read without
the network, so a worker's own later push of it isn't refused either.
Not asked for: a lander killed in that merge leaves it in progress, and
the next landing of the item aborts it first, as it does a rebase
(ticket 0031); it knows the merge as its own by its `MERGE_MSG`.
From the pull request's review: the merge ignores the user's own merge
options, which could leave it uncommitted (and `main`'s changes lost
on a local `main`) or settle a conflict by themselves, and the step
fails unless the branch's commit has `main` and the pushed tip; a
rebase or merge left in progress is aborted only if it is still the
one seen before the wait for the lock; and the test hook is set in the
fixture's own `core.hooksPath`, never in a user's shared folder.
`push-main` pushed without force already; its arguments and `land`'s
are now functions a unit test reads. The LocalMain path pushes nothing,
so "a rerun after a refused push" is tested by pull request only. The
test fixture's `adopted_elsewhere` and its `moved:` origin step add
`--no-verify`: they stand in for another landing's hook-less lock push.

Follow-ups: none

Guard: every `tests/land.rs` landing pushes through the pre-push hook
`refuse_force` installs (every repository the tests make gets it, in
`identity`), which refuses any update that isn't a fast-forward; on
the `main` before this fix 8 of them fail at push with it, and with the
merge rule switched off the new
`through_a_hook_refusing_force_every_landing_pushes_as_a_fast_forward`,
`on_a_local_main_a_branch_its_worker_pushed_takes_main_by_a_merge` and
`a_conflicting_merge_into_a_pushed_branch_fails_and_pushes_nothing`
fail. `land.rs`'s `a_push_of_code_never_skips_the_hooks_nor_forces`
fails on a `--no-verify` or a force in `land`'s or `push-main`'s push,
and `the_land_refs_new_record_is_a_child_of_the_old_one` on a record
with no parent. `the_users_merge_options_never_change_lands_merge` and
`a_merge_begun_while_waiting_is_never_aborted` hold the review's fixes.
