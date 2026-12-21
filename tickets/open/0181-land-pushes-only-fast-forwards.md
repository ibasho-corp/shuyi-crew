---
id: "0181"
title: "`land` pushes only fast-forwards, so a project whose pre-push hook refuses a forced update still lands through it"
type: bug
milestone: "0.3.0"
model: opus-5.5 / gpt-6.1-sol
effort: high
status: in-progress
blocked_by: []
nick_input: none
completed:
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

- [ ] With that hook installed, a first landing, a second item's
      landing after the first's record, a rerun after a refused push,
      and a landing of a branch the worker pushed before `main` moved
      all push and land, on the `PullRequest` path and on `LocalMain`;
      on today's `main` the first already fails at push.
- [ ] Every existing `tests/land.rs` landing runs with that hook
      installed and passes: the regression guard, named on the
      completion notes' `Guard:` line.
- [ ] A unit test in `land.rs` fails if a push that carries the branch
      or `main` passes `--no-verify`.
- [ ] A conflicting merge of `main` into a pushed branch fails the
      landing as a rebase conflict does, and pushes nothing (a test).
- [ ] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- `tests/land.rs`: the hook in the shared fixture; the four landings in
  the first criterion; the conflicting merge.
- `land.rs` unit: no `--no-verify` on a code push; the land ref's new
  record is a child of the old one.

**Estimated size:** medium, about 300 lines, most of them tests.

## Completion notes

*(Filled in by the session that completes the ticket: what was done,
the choices a reader wouldn't expect (an interface or a format that
differs from what Scope names, a split), notes for Nick, and always a `Follow-ups:` line naming the
tickets it leaves, each item starting with its id or a placeholder
(`engine#?<slug>`), or saying `Follow-ups: none`. A `bug` adds a `Guard:`
line: what now fails if the problem comes back, or `Guard: none, <why>`.
A criterion that wasn't done stays unticked, `- [ ] ~~…~~ (not done:
moved to NNNN)` or `(not done: dropped, <why>)`.)*
