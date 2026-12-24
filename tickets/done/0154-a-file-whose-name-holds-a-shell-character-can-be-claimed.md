---
id: "0154"
title: "A real file whose name holds `$`, a backtick or `%…%` can be claimed and committed: only a word nobody expanded is refused"
type: bug
milestone: "0.3.1"
model: opus-5.6 / gpt-6.1-sol
effort: low
status: done
blocked_by: []
nick_input: none
completed: 2026-12-23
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

- [x] A commit of a staged file `routes/posts.$slug.tsx` through the
      hook is claimed under its real path and passes (a test).
- [x] `git add "tickets/open/$t.md" && git commit`, no file so named,
      still claims no `$t` path, and `claim` of such a path alone is
      still refused (0128's tests pass unchanged in what they assert of
      it).
- [x] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- As in the criteria.

## Completion notes

`claim` asks git, with literal pathspecs, whether a path holding `$`, a
backtick or `%…%` is a file of the worktree: in its index, on its disk
(ignored or not), or in `HEAD`, so that a staged deletion is one. It
refuses only a path that is none of those, for every writer, and its text
now says what to do for a new file of that name: create it first.

- **A file not yet written.** The edit hook only checks (`claim::check`),
  which never refused such a name, so writing a new `posts.$slug.tsx`
  passes. By the commit the file exists and is claimed. Only `claim
  <path>` of a file that isn't there is refused.
- **A stored claim** is let go of only when no worktree of the clone has
  the file and neither `HEAD`'s nor the branch's history names it. This is
  wider than `claim`'s own check: a sub-agent's claim is its parent's
  while its file is in the sub-agent's worktree, and a deletion the run
  committed leaves the file in no tree. Where git can't say, the claim
  stays.
- `live.rs` needed no change. `docs/live-state.md` says the rule.
- The changelog's line is in `changelog/0154.md`, not `CHANGELOG.md`, so
  open pull requests don't clash on it; 0206 collects these files at the
  release.
- 0128's test of the refusal claimed real, staged files of such names,
  which this ticket allows: it now claims the same names with no file
  there, and asserts the same.

Guard: `a_real_file_named_with_a_shell_character_is_claimed_and_kept` in
`crates/shuyi-crew/tests/hook.rs`, and 0128's two tests beside it.

Coordinated: told 0135, 0139, 0150, 0176, 0179, 0190, 0198, 0199, 0201 and 0202 before the first edit
Coordinated: 0139 (each adds its own test to `tests/hook.rs`; no shared piece, so no order)

Follow-ups: none
