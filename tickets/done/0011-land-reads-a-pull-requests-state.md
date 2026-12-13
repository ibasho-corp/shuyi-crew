---
id: "0011"
title: "shuyi-crew land reads a pull request's state through a command the project names, so a closed pull request whose branch is kept frees the land lock"
type: feature
milestone: First release
model: sonnet-5 / gpt-6.1-terra
effort: medium
status: done
blocked_by: []
nick_input: none
completed: 2026-12-13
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

- [x] A pushed lock whose `pr_state` prints `closed`, its branch still on
      `origin`, is freed (`land-lock` `closed`), and the next item lands.
- [x] `merged` frees it as `merged` when `main` has the recorded push,
      and keeps it, saying why, when it doesn't (a merge of an earlier
      push); `open` keeps it, even when the branch is gone.
- [x] A `pr_state` that fails or prints another word keeps the lock, the
      landing waiting with the error said once.
- [x] `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo nextest run --workspace`, `cargo test --workspace --doc` and `cargo deny check` pass.

## Tests required

- Integration, in `crates/shuyi-crew/tests/land.rs`'s two-clone fixture:
  a `pr_state` fixture step reading the answer from a file the test
  writes; each criterion.

## Completion notes

`land.pr_state` (`{branch}` its placeholder, checked when the file is
read) is run by a lander that sees a pushed lock, through the same
`capture` as the land steps, so a command that leaves a process holding
its pipes never holds the lander. Its one word, any case, is a new
`PrState` in the planner, and `LockHeld::Pushed` carries it: `verdict`
frees on `closed` (as `merged` when `main` has the push too), on
`merged` only with `main` having the push, never on `open`, and an
unread answer is a wait for every lander, the lock's own item too (no
take-over on an answer it can't read). Without the field, nothing
changes: `origin` is read as before. The mismatch (`merged`, `main`
without the push) and an unread answer are said once a landing, however
many times it looks.

Deviation: the record's branch comes from `origin`, and is substituted
into a shell line; a branch that isn't a plain name (letters, digits,
`.`, `_`, `-`, `/`) is never given to the shell, and is an unread
answer. The fixture's `pr_state` is `git config --file <answers>
pr.{branch}`, not a step of the test binary: libtest prints its own
lines on standard output, and the answer must be one word.

After review (CodeRabbit): a `pr_state` is stopped at `--wait`'s end
(or after 60 seconds without one), and a lander past `--wait` never
takes its own lock over; an answer whose output something it started
still holds past the 5-second grace is unread, so a cut `closed` frees
nothing. Not done: a release rule recorded in the lock itself, so a
clone without `pr_state` can't free a lock another clone holds by it
(both read the same committed `shuyi-crew.ron` on `main`, so they differ
only while one is behind), and a pull request reopened between the look
and the release (no host's answer can outlast its own reading).
Second review: a stopped lookup's output is read no further; an
all-digit branch is never given (`gh pr view 123` reads a number); and
with `pr_state` named, `land` refuses a branch it can't give before the
lock, so no push of its own is ever stranded. Not done: stopping what a
stopped lookup started (its process tree), which `land`'s other steps
don't do either. Third review: a pushed lock whose branch can't be
given (one pushed before the project named `pr_state`) is read by
`origin` alone rather than held for good, and an answer read after the
lookup's limit is never used. Later reviews: the grace is capped at the
limit (a test times it), a Ctrl-C makes the answer unread, a lookup's
standard error is shown outside the capture lock and never kept, its
standard output kept up to 4096 bytes (more is unread), and a branch
`pr_state` can't be given is refused only a new lock, so its own pushed
lock is still taken over. Not done: a binary older than this one
refuses a `shuyi-crew.ron` naming `pr_state`, as it refuses any field it
doesn't know (`deny_unknown_fields`).

Follow-ups: none.
