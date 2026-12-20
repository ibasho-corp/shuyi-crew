---
id: "0145"
title: "A merge of main into a run's branch claims only the branch's own paths, never every path main changed"
type: bug
milestone: "0.3.0"
model: opus-5.5 / gpt-6.1-sol
effort: medium
status: todo
blocked_by: []
nick_input: none
completed:
---

# 0145 — A merge of main claims only the branch's own paths

## Context

On 2026-12-20, 0048's worker merged `origin/main` into its branch to
take the coordination fixes (0124–0126). The merge stopped on a
conflict in `CHANGELOG.md`; once resolved, its `git commit` ran the
commit's claim (`claim --staged`, through Shuyi Studio's `PreToolUse`
hook on `git commit`), which read every staged path of the merge, so
the branch claimed 43 paths main had changed, the journal and plan
schemas among them. A peer's commit (0120) was then refused on a schema
the branch never edited, until the worker ran `shuyi-crew release` by
hand (problem E1009).

A path that came in from the branch the merge takes is no work of this
run: claiming it holds others off files it doesn't change.

## Nick input

None.

## Scope

**Touches:** `crates/shuyi-crew/src/claim.rs`, `crates/shuyi-crew/src/hook.rs`, `crates/shuyi-crew/tests/hook.rs`, `docs/live-state.md`

**In:**
- When a merge is in progress (`MERGE_HEAD` exists), the commit's claim
  (`claim --staged`, and the hook's commit check that calls it) takes
  only the staged paths whose content differs from every merged parent's
  tree, the paths the merge's own resolution or this branch changed,
  never one whose staged content equals `MERGE_HEAD`'s.
- The same for a `git merge` command the hook reads that commits at once
  (no conflict): its claim takes only the branch's own paths.
- `docs/live-state.md` says so.

**Out (do not do):**
- Changing what a claim of a path this run edits means.
- Rebase and cherry-pick (a ticket of their own if they show the same).

## Implementation steps

1. Find where `claim --staged` lists staged paths; add the merge case.
2. The hook's reading of `git merge ...`.
3. Tests, then the doc.

## Acceptance criteria

- [ ] A merge of a branch that changed `a` and `b` into a run that
      changed only `c`, with a conflict on `c` resolved, claims `c` only.
- [ ] A merge that commits at once claims none of the merged branch's
      paths.
- [ ] A conflict resolved on a path both changed claims it.
- [ ] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- `tests/hook.rs`: the three cases above on a fixture repository, as the
  hook's `git commit` and `git merge` see them, and `claim --staged`
  directly.

## Completion notes

*(Filled in by the session that completes the ticket: what was done,
the choices a reader wouldn't expect, notes for Nick, and always a
`Follow-ups:` line naming the tickets it leaves or saying `Follow-ups:
none`. A `bug` adds a `Guard:` line: what now fails if the problem comes
back, or `Guard: none, <why>`.)*
