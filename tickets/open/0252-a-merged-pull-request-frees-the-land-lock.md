---
id: "0252"
title: "A land lock never outlives its pull request: a merge of a later push of the branch, squashed or not, frees it, and a lock that stays says why and what frees it"
type: bug
change: feature
milestone: "0.4.0"
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: in-progress
blocked_by: []
nick_input: none
completed:
---

# 0252 — A merged pull request frees the land lock

## Context

**It holds 0.4.0, so it says `change: feature`** (`tickets/README.md`,
*Releases*: what a minor can't ship without is part of its feature):
`land` merging a pull request by itself (0131, 0132) is a feature of 0.4.0,
and with this bug it merges nothing.

Seen live on 2026-12-28, on the first real `shuyi-crew land` that was to
merge (0189, pull request 223; journal E4972). The land lock
`refs/shuyi-crew/land` on `origin` (61ebd842) was still held by 0198, since
2026-12-24, so every `land` that merges was queued behind it for good:

- 0198's lock records its push c378ccb0. Later pushes to its branch
  followed, made with git and not by `land`, so the record stayed.
- Pull request 157 was squash-merged from the head 33327a42, as ddde643e.
  c378ccb0 is an ancestor of 33327a42.
- `land` still said "the merge was of an earlier push, so the land lock is
  kept until this one lands". `see` (`crates/shuyi-crew/src/land.rs`) looks
  on `main` for the recorded commit, or for a commit with its very tree. A
  squash of a later push has neither. It then calls every such merge one of
  an earlier push, without knowing which commit merged.

The rule is 3704's, `land.pr_state` 0011's, the lock taken only for the
merge 0211's, and `free_landed` 0134's.

The other ways a lock outlives its pull request, found by reading:

- the same squash in a project with no `land.pr_state`, or one whose answer
  is the word alone;
- the merged head isn't in this clone (pushed from another, its branch
  deleted on the host): git can't compare it until it is fetched;
- `land.pr_state` prints `none`, which `docs/shuyi-crew-ron.md` allows:
  `land` read it as an unknown word, so a push whose pull request was never
  opened, its branch deleted, was held for good, and its own item couldn't
  land again either;
- where items land side by side, `free_landed` returned before it looked, so
  a pushed lock from before the project named `land.host_checks` was never
  let go of when its item landed, its run closed as landed all the same;
- a lock kept for a real earlier push, or taken over on a machine that is
  gone, didn't say what to do.

A pull request closed frees the lock at the next look, and one reopened
after that takes it anew when it lands again: no change.

## Nick input

`None.`

## Scope

**Touches:** `crates/shuyi-crew/src/land.rs`, `crates/shuyi-crew/src/land/merge.rs`, `crates/shuyi-crew/src/refs.rs`, `crates/shuyi-crew/src/config.rs`, `crates/shuyi-crew-plan/src/land.rs`, `crates/shuyi-crew/tests/land.rs`, `xtask/src/tickets/hosted.rs`, `xtask/src/tickets/hosted/tests.rs`, `xtask/src/main.rs`, `docs/land.md`, `docs/shuyi-crew-ron.md`, `tickets/open/0225-the-0-4-0-release.md`

**In:**
- `land.pr_state` may print a second line after `merged`, `head <commit>`:
  the commit of the pull request that merged. This repository's prints it.
  Every reader of the word still reads the first line.
- A pushed lock is freed as merged when the merged head is, or descends
  from, the recorded push. A head this clone lacks is fetched first.
- Without a head, `origin`'s branch answers where it can: a commit on
  `main` with the tree of a later push of the branch.
- `none` leaves the lock to what `origin` says, as with no
  `land.pr_state`.
- `free_landed` looks where items land side by side too.
- What can't be told keeps the lock. Each lock that is kept says why, and
  what frees it.

**Out (do not do):**
- Another way to free a lock by hand: `land --break` still refuses a pushed
  one.
- A change to `shuyi-crew.ron`.

## Implementation steps

1. Read `land.pr_state`'s answer in one place, the word and the head.
2. The proof that a merge has the recorded push, in `see`.
3. The messages, `free_landed`, `none`.
4. This repository's `pr-state`, the docs, the tests.

## Acceptance criteria

- [ ] A pull request squash-merged from a push after the recorded one frees
      the lock, also with `main` moved meanwhile, with its branch deleted,
      and with its head in no clone but the one that pushed it.
- [ ] One merged from a real earlier push keeps the lock, and says to land
      the item again.
- [ ] A head that can't be fetched, or that neither has nor precedes the
      recorded push, keeps the lock and says what to do.
- [ ] With no head given, a squash of a later push frees it while the
      branch shows it.
- [ ] `none` frees the lock once the branch is gone, and lets its own item
      land again.
- [ ] Side by side, a merge heard frees an old pushed lock of its branch.
- [ ] The live lock of 0198 is let go of by the fixed `land`, by this rule.
- [ ] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- `tests/land.rs`: each criterion above but the live one, on real
  repositories; `hosted/tests.rs`: `pr-state`'s second line.

## Completion notes

*(Filled in by the session that completes the ticket: what was done,
the choices a reader wouldn't expect (an interface or a format that
differs from what Scope names, a split), notes for Nick, and always a `Follow-ups:` line naming the
tickets it leaves, each already written and each item starting with its
id, or saying `Follow-ups: none`. A `bug` adds a `Guard:`
line: what now fails if the problem comes back, or `Guard: none, <why>`.
A criterion that wasn't done stays unticked, `- [ ] ~~…~~ (not done:
moved to NNNN)` or `(not done: dropped, <why>)`.)*
