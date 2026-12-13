---
id: "0020"
title: "The watcher sees other clones' runs, read-only: it merges each live branch against origin's branches that hold claim refs or open PRs"
type: feature
milestone: First release
model: opus-5.5 / gpt-6.1-sol
effort: high
status: todo
blocked_by: ["0019"]
nick_input: none
completed:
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

- [ ] Two clones of one bare remote: a pushed branch in clone B that
      holds an exclusive claim ref and conflicts with a live run in
      clone A gives a `conflict` in A's journal after `watch --once
      --fetch`, naming B's branch.
- [ ] That branch deleted on origin and its claim ref released: the next
      `watch --once --fetch` writes `cleared` for the pair, with `why`.
      With the remote unreachable instead, the pair stays in conflict
      and a note says the fetch failed.
- [ ] With `gh` unavailable, the claim-ref holders are still watched
      and a note says open PRs weren't read.
- [ ] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- Integration: two clones and a bare remote; `gh` absent; a remote run
  gone, and a fetch that fails.

## Completion notes
