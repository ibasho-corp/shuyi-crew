---
id: "0085"
title: "No tracked file is a copy of another: the conduct skill lives once, in the plugin, this repository's skill points at it, the docs link the engine's profile, and a check refuses a new copy, so two green pull requests can't break `main` by changing one side each"
type: bug
milestone: "0.3.0"
model: opus-5.5 / gpt-6.1-sol
effort: medium
status: done
blocked_by: []
nick_input: none
completed: 2026-12-18
---

# 0085 — No tracked file is a copy of another

## Context

On 2026-12-17 `main` went red after two green merges. #87 (0046) added
`studio/skills/conduct/`, a copy of `.claude/skills/conduct/`, and a
test in `crates/shuyi-crew/tests/hook.rs`,
`the_plugin_ships_the_conduct_skill_as_it_is_and_its_version_is_the_crates`,
that fails when the two differ. #88 (0078), branched before #87,
changed the original. Each pull request passed on its own base. After
both merged, the files differed on `main`. #92 (0083) copied the file
again. It guards only that one copy, and its notes say `Follow-ups:
none`. 0084's *Out* left the class for this ticket.

**The class** (`AGENTS.md` rule 14) is a check whose answer depends on
two tracked files that two pull requests can change separately, one
side each, with no textual conflict for git to report. No pull request
here runs on its base again before it merges (Nick merges what is
green), so each such check breaks `main` the first time two pull
requests cross. Shuyi Engine found the same class (engine#3906: four
red `main`s in one retro). It sorted each check into one of three
kinds: written by a bot on `main`, tolerant within a margin, or one
only a person can settle.

**Its members here, found on 2026-12-17** (a search for tests and
checks that read more than one tracked file):

- **The conduct skill's copy** (above). The plugin is installed from
  this repository's `./studio` (`.claude-plugin/marketplace.json`), so
  the plugin needs a tracked file under `studio/`, and Claude Code
  reads this repository's own skills from `.claude/skills/`.
- **The engine's profile, embedded in its docs page.** In
  `crates/shuyi-crew/src/config.rs`,
  `the_engine_profile_is_the_docs_example_and_reads` asserts that the
  `ron` block under *Example: Shuyi Engine's profile* in
  `docs/shuyi-crew-ron.md` equals `docs/profiles/shuyi-engine.ron`. A
  pull request that edits the page's block while another edits the
  profile breaks it the same way.
- **The plugin's version, equal to `shuyi-crew`'s** (the second half of
  the same hook test). Both change only in a release's preparing pull
  request (`docs/releasing.md`), one at a time, and on two lines that a
  second release would conflict on. That is not this class. It stays
  as it is, and this ticket's docs say why.
- **The ticket lint's rules across tickets**: an "Either order with B"
  clause needs its other half (0025), `blocked_by` must name an
  existing ticket, and 0079's rule on a new ticket ready only because
  its own pull request finished its blockers. Each reads several
  tickets. They are engine#3906's third kind, "one only a person can
  settle": a crossing names the two tickets, and fixing it is an edit
  to a ticket. They stay errors, and this ticket's docs say which kind
  each is.

**Why remove the copies instead of syncing them.** A bot that rewrites
the copy on `main` after each merge (engine#3906's first kind, like
the engine's `adr-index` workflow) needs a deploy key that only Nick
can add, and it would still leave `main` red between the merge and
the bot's commit. A copy that does not exist can't drift. Claude Code
reads a project skill's body as instructions, so this repository's
`conduct` skill can be a short file that sends the reader to the
plugin's. That is one source, and nothing to keep equal.

## Nick input

None.

## Scope

**Touches:** `.claude/skills/conduct/`, `studio/skills/conduct/`,
`studio/README.md`, `crates/shuyi-crew/tests/hook.rs`,
`crates/shuyi-crew/tests/conduct.rs`, `crates/shuyi-crew/src/conduct.rs`,
`crates/shuyi-crew/src/config.rs`, `docs/shuyi-crew-ron.md`,
`docs/course.md`, `docs/live-state.md`, `docs/studio-plugins.md`,
`xtask/src/copies.rs`, `xtask/src/main.rs`, `xtask/tests/copies.rs`,
`xtask/tests/skills.rs`, `xtask/tests/taken.rs`

**In:**

- **The conduct skill lives once, in `studio/skills/conduct/`**, with
  its `references/`. `.claude/skills/conduct/` keeps only `SKILL.md`:
  the same `name`, a `description` in its own words (the triggers this
  repository's sessions need), and a body of a few lines saying the
  skill is `studio/skills/conduct/SKILL.md`, to read it and follow it,
  and that its references sit beside it. The plugin's copy is the one
  any user of the plugin runs, so this repository runs the same text.
- **Every reader of the skill's text follows it** to `studio/skills/
  conduct/`: the tests that pin its wording (`crates/shuyi-crew/tests/
  conduct.rs`, `xtask/tests/skills.rs`, `xtask/tests/taken.rs`), the
  code that names it (`crates/shuyi-crew/src/conduct.rs`), and the
  docs that link it (`docs/course.md`, `docs/live-state.md`,
  `docs/studio-plugins.md`, `studio/README.md`, whose "a test keeps
  them equal" goes). The open tickets whose `**Touches:**` line names
  `.claude/skills/conduct/SKILL.md` name `studio/skills/conduct/
  SKILL.md` instead, so `plan` still sees their overlaps. Their prose
  is left alone.
- **The hook test's copy half goes.** What stays tests the plugin as
  it ships: the manifest's name, its version against `shuyi-crew`'s,
  and that `studio/skills/conduct/SKILL.md` exists with the frontmatter
  a plugin skill needs.
- **The engine's profile is linked, not embedded**: `docs/shuyi-crew-
  ron.md`'s *Example* section links `docs/profiles/shuyi-engine.ron`
  and says what it shows. `the_engine_profile_is_the_docs_example_and_
  reads` keeps only its second half: the profile parses, and its
  `items_none` is the engine's line.
- **The guard: no tracked file is a copy of another.** `cargo xtask
  copies` (a test in `xtask/tests/copies.rs` runs it, so `cargo nextest
  run` and CI fail on it):
  - hashes every file `git ls-files` lists, with line endings
    normalised, and fails on two paths whose contents are equal and
    longer than 64 bytes. Each failure names both paths and says to
    keep one, linking `docs/` where a pointer is the way;
  - leaves out files that are equal on purpose, each listed in
    `xtask/src/copies.rs` with its reason. A search on 2026-12-17 found
    three such sets besides the conduct skill: the test fixtures under
    `xtask/tests/fixtures/` (tickets that differ only by folder), the
    goldens under `crates/shuyi-crew/tests/golden/hook/` (Claude Code's
    and Codex's answers are the same JSON on purpose), and
    `LICENSE-MIT` and `LICENSE-APACHE` in each crate, which
    `cargo package` includes only from the crate's own folder. None of
    them can drift in a way a test misses: a fixture or golden is read
    by its own test, and the license texts don't change.
  It catches a whole-file copy, which is the class's common member. A
  block of a file embedded in another (the profile's case) is not
  detected. This ticket removes the one there is, and the docs page on
  checks (below) says not to add one.
- **Docs**: a short section in `tickets/README.md` (or the page where
  this repository's checks are described, if one exists then), *A check
  over two tracked files*, that names the class, engine#3906's three
  kinds, which kind each member above is, and the rule: no copy (one
  source, a pointer), and a check across tickets is a person's to
  settle.

**Out (do not do):**

- A bot that writes to `main`. It needs Nick's deploy key and still
  leaves `main` red for a while. If a copy ever has to stay, that
  ticket asks Nick for the key.
- Moving Shuyi Studio to its own repository (0004, parked). When it
  moves, this repository's skill installs the plugin rather than
  pointing at a path, and 0004 says so then.
- Changing the ticket lint's rules across tickets: they stay errors
  (see Context).
- The engine's own copies and checks: the engine's tickets.

## Implementation steps

A suggested plan; say where order matters and why.

1. Move the conduct skill's files to `studio/skills/conduct/`, write
   the pointer, and follow every reader and the open tickets'
   `Touches` lines.
2. The hook test, the profile test and the docs page.
3. `cargo xtask copies` and its test. Write it last, because until
   step 1 it fails on the conduct skill, which shows it works.
4. The docs section.

## Acceptance criteria

- [x] `.claude/skills/conduct/` holds only a `SKILL.md` that points at
      `studio/skills/conduct/SKILL.md`; the skill's text and
      `references/` exist only under `studio/skills/conduct/`.
- [x] A session in this repository that invokes `conduct` is led to the
      plugin's text (the pointer names the path, and a test pins it).
- [x] No test, code or doc reads or links `.claude/skills/conduct/`
      for the skill's text; the open tickets' `Touches` lines name
      `studio/skills/conduct/SKILL.md`.
- [x] `docs/shuyi-crew-ron.md` links the engine's profile and embeds
      no copy; the profile test checks only that it parses and what it
      says.
- [x] `cargo xtask copies` fails on a fixture repository with two equal
      files, naming both, and passes on this repository; each exception
      in `xtask/src/copies.rs` has its reason.
- [x] `claude plugin validate --strict studio` and `claude plugin test
      studio` pass (CI's `studio` job).
- [x] The docs section names the class, its kinds and each member's.
- [x] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- `xtask/tests/copies.rs`: a temporary repository with two equal
  tracked files fails and names both; short and listed-exception files
  pass; line endings don't hide a copy.
- The pointer: a test reads `.claude/skills/conduct/SKILL.md` and
  checks it names `studio/skills/conduct/SKILL.md` and holds no step
  of the skill (it is under a size bound).
- The moved readers' tests pass against the new path.

**Estimated size:** about 350 lines, most of them moved paths, tests
and docs.

## Completion notes

- **The conduct skill lives once**, in `studio/skills/conduct/` with its
  `references/`. `.claude/skills/conduct/` holds only a `SKILL.md` that
  keeps the skill's name, words its description for this repository,
  and says to read and follow `studio/skills/conduct/SKILL.md`, its
  references beside it. Its readers follow it: `tests/conduct.rs`,
  `xtask/tests/skills.rs`, `xtask/tests/taken.rs`, `src/conduct.rs`'s
  doc, `docs/course.md`, `docs/live-state.md`, `docs/studio-plugins.md`
  and `studio/README.md`. Sixteen open tickets' `**Touches:**` lines
  name `studio/skills/conduct/` now; 0086 named both paths, so it names
  the one.
- **The hook test** (`the_plugin_ships_the_conduct_skill_and_its_version_is_the_crates`)
  checks the plugin's skill has `name: conduct` and a description, and
  the manifest as before; the copy half is gone. A new test in
  `tests/conduct.rs` pins the pointer: it names the plugin's file, is
  under 1500 bytes, holds no step, and is its folder's only file.
- **The engine's profile** is linked from `docs/shuyi-crew-ron.md`,
  which says what its commands are; the test is now
  `the_engine_profile_parses_and_reads`.
- **`cargo xtask copies`** (`xtask/src/copies.rs`) groups `git
  ls-files` by content, CRLF read as LF, and fails on a group over 64
  bytes that no exception covers; an exception is a glob that must
  match every path of the group (`**/LICENSE-MIT`, `**/LICENSE-APACHE`,
  the hook goldens, `xtask/tests/fixtures/**`), each with its reason.
  `xtask/tests/copies.rs` runs it on scratch repositories and on this
  one, so `cargo nextest run` and CI fail on a new copy.
- **The docs section** is `tickets/README.md`, *A check over two
  tracked files*: no page describes this repository's checks yet.

Locally, `claude plugin validate --strict studio` (Claude Code 2.1.291)
refuses `studio/hooks/register.tsx`, which this branch doesn't change
and which is the same as on `main`; CI's `studio` job is the check.

Guard: `xtask/tests/copies.rs`'s
`no_tracked_file_of_this_repository_is_a_copy_of_another` fails, naming
both paths, when a tracked file is a copy of another again.

Coordinated: told 0084 (`local_0ebd80b7-8f07-49ff-8d50-033172eb7388`) and 0080 (`local_e54578e9-f63a-458e-85a7-cc0f4d483ea8`) before the first edit
Coordinated: 0084 (docs/live-state.md, different sections: 0085 changes three conduct links, 0084 adds a refs table at the top; no shared piece, no order, the second to land merges origin/main)

Follow-ups: none
