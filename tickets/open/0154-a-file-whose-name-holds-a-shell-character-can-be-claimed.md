---
id: "0154"
title: "A real file whose name holds `$`, a backtick or `%…%` can be claimed and committed: only a word nobody expanded is refused"
type: bug
milestone: "0.3.1"
model: opus-5.6 / gpt-6.1-sol
effort: low
status: in-progress
blocked_by: []
nick_input: none
completed:
---

# 0154 — A file whose name holds a shell character can be claimed

## Context

Ticket 0128 made `claim` refuse every `path:` resource holding `$`, a
backtick or `%…%`, so that no writer stores an unexpanded shell word as
a claim. Its Scope asked for that by the text alone. The cost: a file
really named so (a route file `posts.$slug.tsx`, a class file
`A$B.class`, `50%off%.md`) can no longer be claimed, so the edit hook
and the commit hook deny every write of it in a Crew project. Shuyi
Crew knows no project's naming, so it must not refuse a name a project
uses.

The refusal is `claim`'s `expansion_wanted` check in
`crates/shuyi-crew/src/claim.rs`; the hook's own filter (`added` in
`hook.rs`) is right as it is and stays.

## Nick input

None.

## Scope

**Touches:** `crates/shuyi-crew/src/claim.rs`, `crates/shuyi-crew/src/live.rs`, `crates/shuyi-crew/tests/hook.rs`

**In:**
- `claim` takes a path holding `$`, a backtick or `%…%` when git says it
  is a file of the worktree: tracked, staged, or untracked and present
  (read with literal pathspecs, never a shell). The worker decides
  where the check runs so that `claim` keeps its one refusal for every
  writer.
- A path that is none of those is still refused, naming it, as 0128
  does: an edit hook's claim of a file not yet written with such a name
  is the worker's to decide and to say in the completion notes.
- 0128's release of a stored claim keeps to the same rule: a stored
  claim of a real file is not let go of.

**Out (do not do):**
- Expanding shell variables.
- Changing `added`'s filter in `hook.rs`.

## Implementation steps

1. The check against git, with its tests.
2. The stored claim's release under the same rule.

## Acceptance criteria

- [ ] A commit of a staged file `routes/posts.$slug.tsx` through the
      hook is claimed under its real path and passes (a test).
- [ ] `git add "tickets/open/$t.md" && git commit`, no file so named,
      still claims no `$t` path, and `claim` of such a path alone is
      still refused (0128's tests pass unchanged in what they assert of
      it).
- [ ] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- As in the criteria.

## Completion notes

*(Filled in by the session that completes the ticket: what was done,
the choices a reader wouldn't expect (an interface or a format that
differs from what Scope names, a split), notes for Nick, and always a `Follow-ups:` line naming the
tickets it leaves, each item starting with its id or a placeholder
(`engine#?<slug>`), or saying `Follow-ups: none`. A `bug` adds a `Guard:`
line: what now fails if the problem comes back, or `Guard: none, <why>`.
A criterion that wasn't done stays unticked, `- [ ] ~~…~~ (not done:
moved to NNNN)` or `(not done: dropped, <why>)`.)*
