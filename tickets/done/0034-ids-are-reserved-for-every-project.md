---
id: "0034"
title: "Every project that numbers things in parallel hits the 0011 collision: Shuyi Crew reserves a project's new ids itself, by default, and `land` refuses an id not reserved for its branch"
type: feature
milestone: First release
model: opus-5.5 / gpt-6.1-sol
effort: high
status: done
blocked_by: []
nick_input: none
completed: 2026-12-13
---

# 0034 — Shuyi Crew reserves a project's new ids, by default

## Context

Ticket 0032 fixed parallel sessions taking one ticket id, for this
repository alone: `cargo xtask next-id` picks the next id no `main`,
history, open PR or reservation holds, reserves it as
`refs/shuyi-crew/ids/ticket/NNNN` on `origin` with an empty lease, and
the ticket lint's guard fails a PR that adds an id not reserved for its
head. Shuyi Engine had built the same thing for itself before
(engine#2052, engine#3564). So that is two copies. Any project Shuyi Crew
runs sessions on, which by design runs many at once, numbers something
(tickets, ADRs, migrations, versions) and hits the same collision, then
has to build a third.

Nick's call (2026-12-13): this is a default-on, shipped part of Shuyi
Crew, not something each project builds.

What Shuyi Crew has today: `commands.new_id` in `shuyi-crew.ron` ("a
new id, reserved for the branch it runs on"), which is read and checked
but run by no subcommand ([`docs/shuyi-crew-ron.md`](../../docs/shuyi-crew-ron.md)),
and `land.renumber`, a project's own step that renumbers what `main`
took ([`docs/land.md`](../../docs/land.md)). Both leave the allocator and
the guard to the project.

The design to ship is 0032's, as its review hardened it (PR #18), moved
from `xtask` into the `shuyi-crew` crate:
- **The next id.** It is one past the highest id *within the kind's
  range* (`from` up to `below`) that `main`'s tree, `main`'s history
  (every file ever added, merges included, a shallow clone fetched in
  full or an error), the checkout, the open changes' files and the
  reservations hold, or `from` when none is. Ids outside the range (this
  repository's 37xx) are read as taken and never raise the next one: with
  0001 to 0010 and 3768 taken, the next ticket is 0011. It never fills a
  gap and never reuses an id; when the range is full, it is an error.
- **Reserving.** A reservation is created with an empty lease, at a
  commit made for it that names its owner. A lost race takes the next
  id. A won ref is re-checked against the open changes, `main` and its
  history; an id held there is let go. A same-owner confirmation takes
  the ref over first, then checks. A result the re-check couldn't verify
  says `NOT VERIFIED`. Each reserving run prunes the refs whose id is on
  `main`.
- **The guard.** It fails a new id that isn't reserved for the head, is
  reserved for another head, is the base's under another file, or was
  given before in the base's history. Ids are compared, not paths, so
  moves and renames keep theirs. Strict with a base, warnings without.

## Nick input

None. Nick decided it is default-on and shipped (Context).

## Scope

**In:**
- **What a project says, in `shuyi-crew.ron`** (`version` stays 1; the
  section is optional, absent means no id kinds, so nothing changes for
  a project that numbers nothing):
  ```ron
  ids: Some((
      // Which paths are ids: the paths on its standard input, one a
      // line; it prints `<kind> <number> <path>` for each that is one.
      of: "cargo xtask ids-of",
      // Each kind: its name, the digits it is written with, and the
      // range new ones come from (ids outside it are read, never given).
      kinds: [(name: "ticket", digits: 4, from: 1, below: Some(3700))],
      // The open changes, as JSON: [{"head": "<owner>/<repo>:<branch>",
      // "paths": [...], "complete": bool}]. Absent: a warning that open
      // changes aren't read.
      open: Some("gh pr list --state open --limit 1000 --json ... --jq ..."),
  )),
  ```
  Shuyi Crew reads paths only from git (trees, `log --diff-filter=A`,
  the checkout) and the `open` command, and asks the project's `of`
  which of them are ids, so it never reads a project's file names or
  contents itself (`AGENTS.md` rule 4, as `resources` already works).
- **The commands:**
  - `shuyi-crew id new <kind> [--count <n>] [--dry-run]` prints the next
    ids, reserved for this branch's change to come.
  - `shuyi-crew id reserve <kind> <number> [--for <head>]` reserves a
    number chosen by hand.
  - `shuyi-crew id check [--base <rev>] [--head <owner>/<repo>:<branch>]`
    is the guard, for a project's CI.
  - The refs are `refs/shuyi-crew/ids/<kind>/<number>` on `origin`. In a
    clone with no remote (one clone, many worktrees) they are local refs,
    as an offline claim is ([`docs/live-state.md`](../../docs/live-state.md)).
- **Default on:**
  - `land` runs the guard against `main` before the project's checks,
    for both `to: LocalMain` and `to: PullRequest`. A new id not reserved
    for the branch fails the landing, naming `shuyi-crew id reserve`.
  - `commands.new_id`, when a project names it, replaces `id new` with
    the project's own allocator (the engine's): the built-in is the
    default, not the only way.
- **One implementation:** the allocator, the re-check, the history read
  and the guard move from `xtask/src/ids.rs` and `ticket_lint.rs` into
  `crates/shuyi-crew`. This repository's `cargo xtask next-id` and its
  ticket lint's guard become thin calls into it, with this repository's
  kinds, so its tests keep guarding the same cases.
- `docs/shuyi-crew-ron.md` (the `ids` section) and a new `docs/ids.md`:
  the commands, the refs, the fork flow (a maintainer reserves with
  `--for`), and the CI step a project adds (`shuyi-crew id check --base
  HEAD^1 --head …`, the history checked out whole).

**Out (do not do):**
- Renumbering at land: `land.renumber` stays the project's (`docs/land.md`).
- Any forge's API inside Shuyi Crew: the open changes come from the
  project's `open` command, as `land.pr_state` does.
- Shuyi Engine's own `next-id`: the engine moves to the built-in, or not,
  in an engine ticket of its own (`AGENTS.md` rule 12 keeps this
  repository from planning the engine's work).
- Changing `refs/shuyi-crew/ids/ticket/*` refs that already exist: the
  built-in reads them as kind `ticket`.

## Implementation steps

A suggested plan.

1. `crates/shuyi-crew/src/ids.rs`: the allocator, the re-check, pruning
   and the guard, behind an `Origin` trait as in `xtask` today, now with
   kinds and the project's `of` and `open` commands.
2. `config.rs`: the `ids` section, checked like the rest (each kind's
   name an id, `digits` 1 to 9, `from` below `below`).
3. `main.rs`: `id new`, `id reserve`, `id check`; `land.rs`: the guard
   before the checks.
4. `xtask`: `next-id` and the ticket lint's guard call the crate; the
   tests move with the code, and `xtask`'s keep this repository's cases.
5. The docs.

## Acceptance criteria

- [x] With fixture `of` and `open` commands, `id new ticket` skips what
      `main`, its history, an open change and a reservation hold; never
      fills a gap or gives an id outside its kind's range; `--count 3`
      gives three in order, each reserved.
- [x] Every case of 0032's tests holds for the built-in: a lost race, a
      re-check that finds the id on `main`, in its history or in an open
      change, a refused push (`not reserved`), a shallow clone, a cut
      open-change list, the take-over on confirm, the guard's cases (PR
      #16 replayed, a fork with `--for`, moves and renames).
- [x] `land` fails a branch that adds an unreserved new id, naming `id
      reserve`, and lands one whose id is reserved for it, in a test
      project with an `ids` section; a project without one lands as
      before.
- [x] A project with `commands.new_id` gets its own command from `id new`.
- [x] This repository's `cargo xtask next-id` and ticket lint run on the
      crate's code; `xtask/src/ids.rs` holds no allocator of its own.
- [x] No code reads a project's file contents or names other than
      through `ids.of`, and no ref is written outside `refs/shuyi-crew/`.
- [x] `docs/shuyi-crew-ron.md` and `docs/ids.md` say all of the above.
- [x] `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo nextest run --workspace`, `cargo test --workspace --doc`, `cargo deny check` and `cargo xtask ticket-lint` pass.

## Tests required

- Unit: the allocator, the re-check and the guard over an in-memory
  origin, by kind.
- Integration: `id new`, `id reserve`, `id check` and `land`'s guard
  against a bare `origin` and a fixture project whose `ids.of` and
  `ids.open` are shell one-liners; a clone without a remote.

## Completion notes

`crates/shuyi-crew/src/ids.rs` holds the allocator, the re-check, pruning
and the guard, behind `Origin`, with kinds (`Kind`), the project's `of`
(`Of`) and `open` (`Open`). `GitOrigin` works on `origin`, or on local
refs and the local `main` in a clone with no remote. The binary's
`src/id.rs` adds `id new`, `id reserve` and `id check`, reaching the
project through `ids.of` and `ids.open`. `land` runs the guard before its
checks. `config.rs` reads and checks the `ids` section. `xtask` keeps
only this repository's part: its kind, its ticket-file rule as `of`,
`gh pr list` as `open`, and messages that name `cargo xtask next-id`.
`next-id` and the ticket lint's guard call the crate, and a test fails if
`xtask/src/ids.rs` or `ticket_lint.rs` grows an allocator or a guard of
its own. Docs: `docs/ids.md` is new; `docs/shuyi-crew-ron.md`,
`docs/land.md` and `README.md` are updated.

Where it goes past or departs from the steps:
- The guard in `land` runs after `renumber`, `regenerate` and `bless`
  and right before the checks, against `{onto}`, so a project's renumber
  can take its new numbers (with `id new`) first.
- The checkout is `git ls-files` (tracked, staged and untracked, not
  ignored), not a project's folders, which Shuyi Crew doesn't know.
- `ids.of` lines about a path it wasn't given are skipped (a tool's
  banner, the test binary's), and a line naming a kind not in `kinds` is
  an error. `ids.open` also takes `{"changes": [...], "complete": false}`
  for a list cut at a limit, and an optional `name` per change.
- `commands.new_id`: `{block}` is the word after `id new`, and
  `--count`/`--dry-run` are added to its line, as the engine's `next-id`
  takes them.
- The guard also refuses a new id outside its kind's range, naming the
  range, so it never suggests an `id reserve` that would be refused.
- The integration tests' `ids.of` is the test binary itself
  (`fixture_ids_of`), as `land`'s fixture steps are, not a shell
  one-liner: the tests run on Windows' `cmd` too. `ids.open` is an
  `echo`.
- In a clone with no remote, owners name the repository `local/clone`.
- The generic tests of 0032 moved to `crates/shuyi-crew/tests/ids.rs`
  (in memory, by kind) and `tests/ids_git.rs` (git, the CLI, `land`);
  `xtask`'s tests keep this repository's cases (its file-name rule,
  `gh`'s JSON, PR #16 replayed, the fork, the lifecycle on a bare
  origin).
- `id.rs`'s help block lost its first line's indent to a `\` string
  continuation; fixed with `\x20` and a test. `live.rs` and `land.rs`
  have the same bug, which is ticket 0035.
- From the PR's review: the guard refuses two new paths with one id in
  one change; `ids.of` and `ids.open` run with `land`'s bounded output
  capture; a path holding a line break is an error, never skipped; an
  unverified `id new` warns `NOT VERIFIED`; a local ref's cleanup hint is
  `git update-ref -d`; `xtask` lists its ticket folders on disk, as
  before.

Follow-ups: 0035 (every help line is indented).
