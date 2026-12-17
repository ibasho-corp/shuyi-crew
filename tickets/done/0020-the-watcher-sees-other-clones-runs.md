---
id: "0020"
title: "The watcher sees other clones' runs, read-only: it merges each live branch against origin's branches that hold claim refs or open PRs"
type: feature
milestone: "0.2.0"
model: opus-5.5 / gpt-6.1-sol
effort: high
status: done
blocked_by: ["0019"]
nick_input: none
completed: 2026-12-16
---

# 0020 — The watcher sees other clones' runs

## Context

Found by the coordination lens of the second unhobbling pass
(2026-12-13), after "Unhobbling agent harnesses" (claude.dev blog,
2026-12-08). The effort is `high` because the cross-clone cases are
easy to get subtly wrong.

`push_refs()` pushes only exclusive claims. The journal, `path:`
claims, the watcher's live branches (`runs(lock)` of this clone) and
all messaging are per clone. A run started in another clone (a cloud
session, a second machine, a teammate) is invisible except when it hits
an exclusive refusal. Two clones editing the same non-exclusive files
get no watcher pair, no addressing and no plan hold until their PRs
meet.

## Nick input

None. Reading origin's branches leaves nothing on another machine, so
the floor is not involved.

## Scope

**In:**
- `watch --fetch` (0019) also fetches, into `refs/remotes/origin/`, the
  branches named by origin's claim refs (`refs/shuyi-crew/*`) and the
  heads of open PRs where `gh` can list them, and merges each live
  branch of this clone against them as runs of another clone. Nothing
  is pushed.
- A conflict with another clone's run names its branch and, where
  known, its PR.
- A pass whose fetch and discovery both succeed writes `cleared` (0017's
  `why`, `"remote run gone"`; this ticket adds the field if 0017 isn't
  done) for each pair naming another clone's run that discovery no
  longer finds and whose last state is a conflict. A pass whose fetch
  fails, or that can't list open PRs, clears no pair it couldn't
  discover, and its note says why.
- `docs/live-state.md` states the remaining limit: work in another clone
  that isn't pushed, or is pushed on a branch with no claim ref and no
  open PR, stays invisible.

**Out (do not do):**
- Messaging across clones, or a shared journal: the journal stays per
  clone (3730's "None leaves the machine").
- Watching origin's other branches (pushed, with no claim ref and no
  open PR).

## Implementation steps

A suggested plan.

1. The fetch of claim-ref holders' and open PRs' branches.
2. The pairs against them in `watch::pass`.
3. The docs' limit.

## Acceptance criteria

- [x] Two clones of one bare remote: a pushed branch in clone B that
      holds an exclusive claim ref and conflicts with a live run in
      clone A gives a `conflict` in A's journal after `watch --once
      --fetch`, naming B's branch.
- [x] That branch deleted on origin and its claim ref released: the next
      `watch --once --fetch` writes `cleared` for the pair, with `why`.
      With the remote unreachable instead, the pair stays in conflict
      and a note says the fetch failed.
- [x] With `gh` unavailable, the claim-ref holders are still watched
      and a note says open PRs weren't read.
- [x] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- Integration: two clones and a bare remote; `gh` absent; a remote run
  gone, and a fetch that fails.

## Completion notes

Done on 2026-12-16.

- `others::discover` (new) runs with `--fetch`, before the store's lock:
  one `git ls-remote origin refs/heads/* refs/shuyi-crew/claims/res/*`,
  one fetch of the claim refs' commits (no ref written, as
  `refs::message` already did, now `refs::fetch_commits`) to read each
  `Branch:` line, and `gh pr list --state open --json ...` for the open
  pull requests. The branches found that are on `origin` and aren't
  `<main>` are fetched in one `git::fetch_branches` (what
  `git::fetch_main` now calls: forced, no tag, no submodule, no
  `FETCH_HEAD`) into `refs/remotes/origin/<branch>`. Nothing is pushed.
- `watch::pass` takes what was found and pairs each live branch with
  each `origin/<branch>`, but a branch that is or was a run of this clone
  (its own claim refs and pull requests are on `origin` too). The
  `conflict` event's new optional `pr` (journal schema v1.1, left out
  when none is known) is the pull request's URL.
- A pair with another clone's run not found again is cleared, why
  `remote run gone`, only when the run is known gone: its branch is no
  longer on `origin`, or it is but, every open pull request read, has
  neither a claim ref nor one. Deviation: the ticket would clear nothing
  on a pass that can't list open pull requests; a branch deleted from
  `origin` can't be a pull request's head, so that pass still clears
  it, which is what lets the "branch deleted and claim released"
  criterion hold where `gh` can't read the remote (any local bare
  remote). A branch still on `origin` while the pull requests can't be
  read keeps its pair, with a note.
- `gh` picks the repository from the clone's remotes, perhaps an
  `upstream`, so a pull request counts only when its head's repository
  is `origin`'s (`ids::repo_of`); a fork's pull request is not watched,
  as the docs' limit says.
- The conduct skill's journal-event table has a row for a conflict with
  another clone's run: the worker is told, nothing paused (the fixture
  `conduct::pauses` already returns false for it).
- Tests: unit tests in `others.rs` (the listing, the pull requests'
  filter, when a run is gone); `tests/watch.rs` for each criterion, two
  clones of a bare remote, `gh` unable to list it, plus this clone's own
  pushed run not taken for another's (it fails without the exclusion).
  The "`gh` absent" case is covered as `gh` unable to list a remote on no
  forge: absent or refusing, the note and the watching are the same.

Follow-ups: none.
