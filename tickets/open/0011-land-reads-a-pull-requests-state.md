---
id: "0011"
title: "shuyi-crew land reads a pull request's state through a command the project names, so a closed pull request whose branch is kept frees the land lock"
type: feature
milestone: First release
model: sonnet-5 / gpt-6.1-terra
effort: medium
status: todo
blocked_by: []
nick_input: none
completed:
---

# 0011 — `land` reads a pull request's state

## Context

Ticket 3704 made `shuyi-crew land` a local merge queue. A project that
lands by pull request (Shuyi Engine) holds the land ref
`refs/shuyi-crew/land` from its rebase until its pull request merges or
closes (`docs/land.md`, *The stale-lock rule*). Shuyi Crew reads no pull
request from the host, so it sees a merge in `origin`'s `main` (the
pushed commit, or its tree) and a close only as the branch gone from
`origin`. A pull request closed with its branch kept holds the lock
until someone deletes the branch, and `land --break` refuses a pushed
lock by design. So does a pull request the host merged while a landing
of its own item was taking the lock over (a fix on top): the new record
waits for a tree the merge never had.

The host's answer is the project's to give, as everything else is
(`AGENTS.md`, rule 4): a command it names, such as `gh pr view {branch}
--json state --jq .state`.

## Nick input

None.

## Scope

**In:**
- `land.pr_state: Option<String>` in `shuyi-crew.ron` (`{branch}` its
  placeholder): prints `open`, `merged` or `closed` (any case), one
  word. A lander that sees a pushed lock runs it when it is named.
  `closed` frees the lock. `merged` frees it only when `origin`'s `main`
  has the recorded push (its commit, or its tree since its base, as
  today): a pull request merged before a fix of its item took the lock
  over describes an earlier push, so the lock is kept and the mismatch
  said, until the fix lands or `land --break` is used as its rule says.
  An answer it doesn't read is an error naming the command, and the
  lock is kept.
- Without it, as today.
- `docs/land.md` and `docs/shuyi-crew-ron.md`.

**Out (do not do):**
- Any host's API called by Shuyi Crew itself.
- Opening or closing pull requests.

## Implementation steps

1. The field, its check and its docs.
2. `Lander::see` runs it for a pushed lock.
3. Tests.

## Acceptance criteria

- [ ] A pushed lock whose `pr_state` prints `closed`, its branch still on
      `origin`, is freed (`land-lock` `closed`), and the next item lands.
- [ ] `merged` frees it as `merged` when `main` has the recorded push,
      and keeps it, saying why, when it doesn't (a merge of an earlier
      push); `open` keeps it, even when the branch is gone.
- [ ] A `pr_state` that fails or prints another word keeps the lock, the
      landing waiting with the error said once.
- [ ] `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo nextest run --workspace`, `cargo test --workspace --doc` and `cargo deny check` pass.

## Tests required

- Integration, in `crates/shuyi-crew/tests/land.rs`'s two-clone fixture:
  a `pr_state` fixture step reading the answer from a file the test
  writes; each criterion.

## Completion notes
