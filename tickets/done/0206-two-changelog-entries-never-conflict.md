---
id: "0206"
title: "Two tickets' changelog entries never conflict: each ticket writes its entry in a file of its own, and a release collects them into CHANGELOG.md"
type: bug
milestone: "0.3.1"
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: done
blocked_by: []
nick_input: none
completed: 2026-12-24
---

# 0206 — Two changelog entries never conflict

## Context

Found by the conductor of the 0.3.1 course on 2026-12-23. Every ticket
that changes the program adds its entry at the same place, under
`## Unreleased` in `CHANGELOG.md` (`work-ticket` step 5), so any two
such branches conflict there. That day the journal has, between the
course's items or with `origin/main`, 13 `conflict` events up to E2821,
and all 13 name `CHANGELOG.md` alone. After 0145 merged, 0176, 0191 and
0198 each conflicted with `main` in that file only (E2770 to E2772), and
each worker had to merge by hand and run its checks again. It also makes
`overlap` events between items that share nothing else (E2683, 0191 with
0198; E2691, 0145 with 0176), and each overlap wakes the conductor and
both workers.

**Decided: one file per ticket, not a union merge.** `CHANGELOG.md
merge=union` in `.gitattributes` would settle the merge in a local git,
but:

- **GitHub seems not to apply it** to a pull request's mergeability, and
  a pull request it calls conflicting can't be merged. The request for
  it (github.com/orgs/community/discussions/9288, open since 2021) still
  had a report of such conflicts in December 2026, and quotes GitHub
  Support in 2017 saying a repository's own `.gitattributes` isn't
  considered. Unconfirmed: no current answer from GitHub, and not tried
  here, as a try needs a public pull request. Files that never collide
  don't depend on the answer.
- Two branches would still change one file, so the `overlap` events and
  the plan's overlaps between `**Touches:**` lines would stay.
- A union keeps both sides' lines with no check of their order, so two
  entries, or a release's move of the section, could end up mixed.

Builds on 0071 (a released section stays as released, whose lint reads
this file). **0164** touches `docs/releasing.md`, `write-ticket` and the
lint, but leaves the changelog to the release; it isn't a blocker, and
whichever lands second keeps both. Everything on `main` ships in the
next release, so the collection takes every entry, whatever its kind.

**The files are already being written (2026-12-23).** Finished tickets now
open their pull requests side by side, by hand, from a brief (`<git
common dir>/shuyi-crew/briefs/side-by-side.md`; 0211 replaces it), which
has each one take its entry out of `CHANGELOG.md` and put the same words
in `changelog/<its id>.md`. 0149, 0150, 0154, 0164, 0179, 0199, 0201 and
0202 go up that way. Read on their branches that evening, 0154, 0164,
0179, 0199 and 0201 have their file; 0149, 0150 and 0202 have no entry
at all, as they change nothing a user of the program sees. So
`changelog/` will be on `main`, with those files in it, before this
ticket starts, and nothing collects them until it lands. The format in
Scope is the brief's.

**0210, the 0.3.1 release, needs this first:** as written on 2026-12-23
it turns `## Unreleased` into the version's section, reads no
`changelog/`, and doesn't wait on 0206, so it would leave those entries
out.

## Nick input

None.

## Scope

**Touches:** `changelog/`, `CHANGELOG.md`, `xtask/src/changelog.rs`, `xtask/src/main.rs`, `xtask/src/lib.rs`, `xtask/src/ticket_lint.rs`, `xtask/tests/changelog.rs`, `xtask/tests/ticket_lint.rs`, `xtask/tests/fixtures/`, `xtask/tests/skills.rs`, `.claude/skills/work-ticket/SKILL.md`, `.claude/skills/write-ticket/SKILL.md`, `docs/releasing.md`, `tickets/README.md`, `tickets/open/`

**In:**
- **`changelog/<NNNN>.md`**, one file per ticket, in the format the files
  on `main` already have: the heading of the part it changes
  (`` ### `shuyi-crew` ``, `### Shuyi Studio`, or another the changelog
  already uses), a blank line, then the entry word for word as
  `CHANGELOG.md` will have it, a `- ` item that names its ticket's id;
  both headings, each with its entry, when it changes both. No version,
  no frontmatter. A ticket with no entry has no file.
- **`cargo xtask changelog collect <version>`**, the release's step:
  writes the section `## <version>` under an empty `## Unreleased`, the
  entries grouped by heading and ordered by id, and removes the files it
  took. It takes every file in `changelog/`, those written before this
  ticket included. It refuses a version whose section exists, and a
  file it can't read, changing nothing. The release's author still writes the
  section's title and opening words.
- **The lint** (`cargo xtask ticket-lint`) fails, naming the fix, on:
  an entry under `## Unreleased`; a file in `changelog/` whose name
  isn't a ticket's id, that is empty, has an unknown heading, or doesn't
  name its own id; an open ticket whose `**Touches:**` names
  `CHANGELOG.md`, unless it names `changelog/` too (a release, which
  empties that folder).
- **What is there now moves**: each entry under `## Unreleased` when this
  lands goes to its ticket's file, word for word. The files already in
  `changelog/` stay as they are: the lint passes them unchanged. Open
  tickets' `Touches:` lines (0052, 0134, 0136, 0138, 0173, 0188, 0189 and 0197 on
  2026-12-23) name their own `changelog/<NNNN>.md` instead.
- `work-ticket`, `write-ticket`, `docs/releasing.md` step 1,
  `tickets/README.md` and `CHANGELOG.md`'s own opening say it.
- **The release collects them:** `docs/releasing.md` step 1 is `cargo
  xtask changelog collect <version>`, and 0210, if still open, names
  that step, `changelog/` in its `Touches:`, and 0206 in its
  `blocked_by`.

**Out (do not do):**
- A released section: none changes (0071).
- A `.gitattributes`.
- Teaching the program to leave a changelog out of overlaps: it knows no
  project's files (`AGENTS.md` rule 4). No shared file, no overlap.
- Which tickets a release takes (0164), and the release itself.
- A lint that a ticket has an entry: not every ticket needs one.

**Estimated size:** about 300 lines (code 130, tests 120, the rest text).

## Implementation steps

1. The files' reader and its lint, then `collect`, with their tests.
2. Move the entries, change the open tickets' lines.
3. The words. A branch in flight that lands after this one still has its
   entry in `CHANGELOG.md`: it conflicts once more or the lint names it,
   and the entry moves to its file then. Say so in the pull request.

## Acceptance criteria

- [x] A test merges two branches, each with its own ticket's entry, with
      no conflict, and `git diff --name-only` of the two shares no path.
- [x] `collect` turns three entries under two headings into one section
      in the order above, leaves `## Unreleased` empty and first, removes
      the three files, and the result passes 0071's lint.
- [x] `collect` changes nothing when it refuses.
- [x] The files that were on `main` before this ticket pass the lint
      unchanged, and `collect`, run on a copy of this branch, puts each
      of their entries in the section and leaves no file behind.
- [x] `docs/releasing.md` names `collect` as a step, and an open release
      ticket names it too.
- [x] The lint fails on each case above and passes each corrected twin.
- [x] Nothing is left under `## Unreleased` on this branch, and each
      entry that was there is in its ticket's file, unchanged.
- [x] No open ticket's `Touches:` names `CHANGELOG.md` but a release's.
- [x] `xtask/tests/skills.rs` fails, naming the file and 0206, when
      `work-ticket` no longer says where the entry goes.
- [x] The checks in `AGENTS.md` rule 9 pass (the whole suite on the pull
      request's CI; here fmt, clippy, xtask's tests and the ticket lint).

## Tests required

- `xtask/tests/changelog.rs`: the merge, `collect` and its refusals, each
  lint case with its twin.
- `xtask/tests/ticket_lint.rs`: the `Touches:` case, and the release's.
- `xtask/tests/skills.rs`: the required phrase.

## Completion notes

A ticket's changelog entry is `changelog/<NNNN>.md`. `cargo xtask
changelog collect <version>` makes the release's section of them, and the
ticket lint checks the files, an empty `## Unreleased` and the open
tickets' `Touches:` lines. The five entries under `## Unreleased` (0139,
0145, 0176, 0190, 0191) moved to their files unchanged. The six files
already on `main` pass as they were, and a trial `collect 0.3.1` on this
branch put all eleven entries in the section and left no file.

Choices a reader wouldn't expect:

- The headings a file may use are a fixed list, `shuyi-crew`,
  `shuyi-crew-plan`, then Shuyi Studio, which is also their order in a
  section. A new part is added to `HEADINGS` in `xtask/src/changelog.rs`.
- The lint also refuses a file named for an id no ticket has, and each
  `- ` item, not only the file, names its ticket.
- `collect` also refuses when `changelog/` is empty or an entry is still
  under `## Unreleased`, so a release can't leave one out unseen.
- 0210 waits on 0206 and on 0211, as the course's conductor asked.

A branch in flight with its entry still in `CHANGELOG.md` conflicts there
once more, or the lint names it: the entry moves to its file then.

Guard: `cargo xtask ticket-lint` fails an entry under `## Unreleased` and
an open ticket whose `Touches:` names `CHANGELOG.md`; the test
`two_branches_entries_merge_without_a_conflict` merges two entries; and
`xtask/tests/skills.rs` fails when `work-ticket` loses the entry's place.

Follow-ups: none
