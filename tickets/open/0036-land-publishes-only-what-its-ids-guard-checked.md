---
id: "0036"
title: "`land` publishes only the commit its ids guard checked, and re-reads each new id's reservation right before the push or merge"
type: bug
milestone: First release
model: opus-5.5 / gpt-6.1-sol
effort: medium
status: todo
blocked_by: []
nick_input: none
completed:
---

# 0036 — `land` publishes only what its ids guard checked

## Context

Ticket 0034 made `shuyi-crew land` run the guard of reserved ids before
its checks (`Lander::ids_guard` in `crates/shuyi-crew/src/land.rs`, which
calls `crate::id::guard`, which calls `shuyi_crew::ids::Ids::check`): each
id the branch adds over what it was rebased on needs its reservation,
`refs/shuyi-crew/ids/<kind>/<number>`, naming the branch's head. CodeRabbit's
review of PR #21 found two ways past it, left open there:

1. **The checks can move `HEAD`.** `land` publishes whatever `HEAD` is at
   its `Push` or `Merge` step. A project check command that commits on
   the branch makes `land` push for the pull request (`to: PullRequest`),
   or move `main` to (`to: LocalMain`), a commit the guard never checked,
   with an id no one reserved.
2. **A reservation can go between the guard and the publication.** An
   `id reserve` for the same head, run elsewhere, takes the ref over
   (ticket 0032's `replace`), then finds a conflicting open change in its
   re-check and deletes the ref. The guard passed on the ref as it was;
   nothing reads it again before the push or merge, so the change lands
   on an id no reservation holds, which the next allocator hands out
   again.

## Nick input

None.

## Scope

**In:**
- `land` remembers what its guard checked: the commit, and the
  reservations the change's new ids passed on (the guard's report names
  them).
- Right before the push (`to: PullRequest`) or the merge (`to:
  LocalMain`), before anything is published: `land` refuses if `HEAD` is
  not the commit the guard checked, and re-reads each of those
  reservations, refusing one that is gone or names another head.
- That refusal is a failure of the push or merge step through `land`'s
  normal failure path (the branch put back, the lock let go of), naming
  the cause.
- A project without an `ids` section lands exactly as before.
- Integration tests in `crates/shuyi-crew/tests/ids_git.rs`; `docs/ids.md`
  and `docs/land.md`.

**Out (do not do):**
- Two differently configured setups sharing one `origin`.
- Reloading `shuyi-crew.ron` after the rebase.
- Time limits on project commands (ticket 0024).
- Making the re-read and the publication one atomic update: a
  reservation deleted in the instant between them is not seen (said in
  `docs/ids.md`).

## Implementation steps

1. `shuyi_crew::ids::Report` gains `held`: the reservations (ref names)
   the change's new ids passed on. `Ids::still_held(names, owner)` reads
   them again: an error for each that is gone or names another head.
2. `crate::id::guard` gives the warnings, the reservations held and the
   owner; `crate::id::still_reserved` runs `still_held` for `land`.
3. `Lander` keeps the guard's commit and reservations; `push` and
   `merge` first run the re-check (`ids_publish`), which refuses a moved
   `HEAD` (any move: after the guard only the checks run, and they
   commit nothing) and a reservation no longer this branch's. A journal
   step event, `ids`, records it.
4. Tests, then the docs.

## Acceptance criteria

- [ ] A check command that commits a new unreserved id after the guard:
      `land` fails at its merge (or push), saying `HEAD` moved after the
      guard; `main` and `origin` are untouched, the branch is back where
      it was and the lock is let go of.
- [ ] A reservation deleted between the guard and the publication (a
      check command that deletes the ref): `land` fails, naming the
      reservation that is no longer this branch's; nothing is pushed and
      the lock is let go of.
- [ ] The normal path still lands, by pull request and on a local `main`.
- [ ] A project without `ids` lands as before (no re-check runs).
- [ ] `docs/ids.md` and `docs/land.md` say what `land` re-checks, and when.
- [ ] `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo nextest run --workspace`, `cargo test --workspace --doc`, `cargo deny check` and `cargo xtask ticket-lint` pass.

## Tests required

- `ids_git.rs`: a check that commits ticket 0009, unreserved, after the
  guard, on a local `main` with local refs: refused, `main` unmoved.
- `ids_git.rs`: a check that deletes the branch's reservations on a bare
  `origin`, landing by pull request: refused, nothing pushed, lock free;
  reserved again, it lands.
- `ids.rs` (the library's tests): `still_held` passes a reservation still
  the owner's, and fails one gone or another's.

## Completion notes

*(Filled in by the session that completes the ticket.)*
