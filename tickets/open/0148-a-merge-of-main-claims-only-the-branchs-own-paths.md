---
id: "0148"
title: "Committing a merge of main claims only the paths the branch itself changes"
type: bug
milestone: "0.3.0"
model: opus-5.5 / gpt-6.1-sol
effort: medium
status: todo
blocked_by: []
nick_input: none
completed:
---

# 0148 — A merge of main claims only the branch's own paths

## Context

During the course "Finish 0.3.0" (2026-12-20), the conductor told the
worker on 0121 to merge `origin/main` after 0124 to 0126 landed. Its
`git commit` of the merge was refused by the claim hook: a merge stages
every path `main` changed since the fork (`store.rs`, the journal's
schema, the planner's model), so the claim read them as 0121's writes,
found them held by 0048's run, and journaled a discovered edge 0048 →
0121 (E1006) that is false: 0121 changes none of them. The worker
rebased instead. The conduct skill and the briefs tell workers to merge
`main` when a peer lands (0125), so every such merge can hit this.

## Nick input

None.

## Scope

**Touches:** `crates/shuyi-crew/src/claim.rs`, `crates/shuyi-crew/src/hook.rs`, `docs/live-state.md`

**In:**
- The claim a commit makes counts only the paths that differ from
  the base the branch would land on (or from the merge's other parent,
  `MERGE_HEAD`), not every path a merge stages.
- No edge is journaled for a path the branch doesn't change.

**Out (do not do):**
- Releasing any run's claims.

## Implementation steps

1. Find where the hook's claim reads the staged paths, and diff the
   index against `MERGE_HEAD` while a merge is in progress.

## Acceptance criteria

- [ ] Committing a merge of `main` that brings in a path another run
      holds is not refused and journals no edge (a test).
- [ ] A branch's own change to a held path is still refused (a test).
- [ ] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- As in the criteria, with temp repositories.

## Completion notes
