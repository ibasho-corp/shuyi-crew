---
id: "0145"
title: "A merge of main into a run's branch claims only the branch's own paths, never every path main changed"
type: bug
milestone: "0.3.1"
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: done
blocked_by: []
nick_input: none
completed: 2026-12-23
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

The same day 0121's worker hit it from the other side: told to merge
`origin/main` after 0124 to 0126 landed, its `git commit` of the merge
was refused by the claim hook, because the paths main had changed
(`store.rs`, the journal's schema, the planner's model) were read as
0121's writes and found held by 0048's run. The refusal journaled a
discovered edge 0048 → 0121 (E1006) that is false: 0121 changes none of
them. The worker rebased instead. The conduct skill and the briefs tell
a worker to merge `main` when a peer lands (0125), so every such merge
can hit this, as a false claim or as a false refusal.

A path that came in from the branch the merge takes is no work of this
run: claiming it holds others off files it doesn't change.

## Nick input

None.

## Scope

**Touches:** `crates/shuyi-crew/src/claim.rs`, `crates/shuyi-crew/src/hook.rs`, `crates/shuyi-crew/tests/hook.rs`, `docs/live-state.md`

**In:**
- When a merge is in progress (`MERGE_HEAD` exists), the commit's claim
  (`claim --staged`, and the hook's commit check that calls it) takes
  only the staged paths whose entry, its content and its file mode,
  differs from every merged parent's tree: the paths the merge's own
  resolution or this branch changed, never one whose staged entry equals
  `MERGE_HEAD`'s. A path staged with `MERGE_HEAD`'s content and another
  mode (the executable bit) is changed, and claimed.
- A path the hook reads as staged by the command itself before its
  commit (`git add x && git commit`) is still checked as today: the
  merge case narrows what a merge brought in, never what the command
  adds.
- The same for a `git merge` command the hook reads that commits at once
  (no conflict): its claim takes only the branch's own paths.
- Such a commit is not refused for a path the merge brings in that
  another run holds, and no edge is journaled for a path the branch
  doesn't change.
- `docs/live-state.md` says so.

**Out (do not do):**
- Changing what a claim of a path this run edits means.
- Releasing any run's claims.
- Rebase and cherry-pick (a ticket of their own if they show the same).

## Implementation steps

1. Find where `claim --staged` lists staged paths; add the merge case.
2. The hook's reading of `git merge ...`.
3. Tests, then the doc.

## Acceptance criteria

- [x] A merge of a branch that changed `a` and `b` into a run that
      changed only `c`, with a conflict on `c` resolved, claims `c` only.
- [x] A merge that commits at once claims none of the merged branch's
      paths.
- [x] A conflict on a path both changed, resolved to content or a mode
      that differs from the merged branch's, claims it; resolved to the
      merged branch's own version, it doesn't, as the run then changes
      nothing there.
- [x] A path staged with the merged branch's content and another file
      mode is claimed.
- [x] `git add <a path the merge didn't bring> && git commit`, during a
      merge, still checks that path.
- [x] Committing a merge of `main` that brings in a path another run
      holds is not refused and journals no edge.
- [x] A branch's own change to a held path, staged in the same merge, is
      still refused.
- [x] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- `tests/hook.rs`: the cases above on a fixture repository, as the
  hook's `git commit` and `git merge` see them, and `claim --staged`
  directly.

## Completion notes

Done: during a merge, `claim --staged` and the hook's commit check leave
out each path whose index entry is a merged commit's own, content and
mode. The reading is one type, `git::Merging`, which both use; without a
merge it starts no git process, so the commit hook's limit (0196) holds.

- The change to `claim --staged`'s list is in `git.rs` (`staged`), where
  the paths are read; `claim.rs` needed none.
- A `git merge` that commits at once still claims nothing, not even the
  paths it merges from both sides: the branch's own commits claimed
  those.
- The hook leaves a path out only when nothing in the worktree is on top
  of what is staged, as `git commit -a` would take that change.
- A path the command itself adds (`git add x && git commit`) is claimed
  as before, even one the merge brought in.
- With nothing left to claim, `claim --staged` says "nothing staged by
  this branch: nothing to claim".

Coordinated: told 0135, 0176, 0191 and 0198 before the first edit; 0176,
0191 and 0198 share `CHANGELOG.md`, and 0198 `git.rs` and
`docs/live-state.md`, in separate places, so no landing order.

Guard: `tests/hook.rs`, `a_merges_commit_claims_the_resolved_path_and_none_the_merge_brought`
and the tests after it: four of the six fail with the merge case taken out.

Follow-ups: 0200 (`git merge --continue` isn't read as a commit), 0201
(the watcher reads an unfinished merge's paths as overlaps), 0202 (a
`status` test reads the real clock: it failed once in the local gates, on
a loaded machine, and passes alone).
