---
id: "0283"
title: "After a change of Shuyi Studio merges, the main chat's own copy of Studio is the merged one, never the older one a preview found there"
type: bug
milestone: "0.4.1"
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: todo
blocked_by: []
nick_input: none
completed:
---

# 0283 — The chat's Studio follows what landed

## Context

Found while running the 0.4.0 course. The main chat loads Shuyi Studio from
a copy of its own, `~/.claude/dev-mods/<session>/shuyi-studio`, which 0166's
preview changes while the user looks at a sign-off item. After the look, the
chat was back on a Studio older than `main`, and 0244's quiet notices were
gone from it.

**Why**, read in `crates/shuyi-crew/src/preview.rs` at 17417bac:
- `swap_in` keeps the files it replaces as they were *in the chat's folder*
  (`preview/main`), and `put_back` writes those back. `docs/land.md` calls
  them "`main`'s files", which holds only while the folder is at `main`.
- Nothing else ever writes the folder. The user's yes takes the preview down
  before the merge (`signed`), and no step after the merge brings the folder
  to what landed.

So the folder stays at the version the chat began with, however much lands.
The journal shows 0244's case: its own preview was a `conflict` (E5251), so
it was never copied. 0262's previews had `main` merged in, and so 0244's
change too (from E5350 on); each `restored` (the last is E5710) took it out
again.

## Nick input

None.

## Scope

**Touches:** `crates/shuyi-crew/src/preview.rs`, `crates/shuyi-crew/tests/land/preview.rs`, `docs/land.md`, `docs/studio-plugins.md`, `changelog/0283.md`

**In:**
- **The recorded folder follows the main branch.** Where `mod.json` names a
  folder that is still Shuyi Studio and no preview is up, `settle` brings its
  files to `studio/` of the main branch as `land::onto` reads it, whenever
  that differs from the commit it last wrote there. So it covers an item
  `land` merged, one merged on GitHub, one never shown (0244's conflict) and
  a change that isn't a sign-off.
- **Taking a preview down ends at the main branch's files too**, not at what
  the folder held before: after the yes, that is `main` before the merge, and
  the next `settle` after the merge brings what landed. A decline and
  `--restore` end the same way.
- **Only what Crew may write:** the files git tracks under `studio/`, and
  those an earlier version Crew wrote there had and the new one hasn't. What
  the app put beside them (`tsconfig.json`, `types`) stays. A file that is
  neither what Crew last wrote nor any version `main` has had was edited by
  hand: the folder is left alone and one line says so, once.
- **Never backwards:** a main branch that is an ancestor of the commit last
  written changes nothing.
- A crash halfway ends the same at the next `settle`, as a preview's does.
- `docs/land.md` (*The user's look*) and `docs/studio-plugins.md` say it.

**Out (do not do):**
- An installed plugin, which every chat shares: only a folder `preview --mod`
  takes.
- The band's line that such a copy is older than its `shuyi-crew`: 0290.
- Rebuilding the chat's `shuyi-crew` where the landed Studio needs a newer
  one (0262 says that at the look).

## Implementation steps

A suggested plan.

1. A failing test first: a folder older than `main`, a preview, a yes, a
   merge.
2. The commit last written, kept in the store beside `mod.json`; one function
   that brings the folder to a commit's `studio/`.
3. `put_back` and `settle` call it.

## Acceptance criteria

- [ ] After a yes and the merge, the next `plan` or watcher's pass leaves the
      chat's folder with exactly the tracked files of the merged `studio/`.
- [ ] A folder older than `main` when the preview loads ends at the landed
      version, not at the older one.
- [ ] A `studio/` change that merged without being shown reaches the folder.
- [ ] A file edited by hand is never overwritten, and is said once; the app's
      own files stay.
- [ ] Killed halfway, the next pass ends at the landed version.
- [ ] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- `crates/shuyi-crew/tests/land/preview.rs`: one test per criterion, and
  `a_studio_change_is_loaded_and_the_users_yes_puts_mains_back_and_lands_it`
  goes on to the landed files.

## Completion notes

*(Filled in by the session that completes the ticket: what was done,
the choices a reader wouldn't expect (an interface or a format that
differs from what Scope names, a split), notes for Nick, and always a `Follow-ups:` line naming the
tickets it leaves, each already written and each item starting with its
id, or saying `Follow-ups: none`. A `bug` adds a `Guard:`
line: what now fails if the problem comes back, or `Guard: none, <why>`.
A criterion that wasn't done stays unticked, `- [ ] ~~…~~ (not done:
moved to NNNN)` or `(not done: dropped, <why>)`.)*
