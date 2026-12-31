---
id: "0271"
title: "`shuyi-crew tickets lint` checks any project's tickets by the rules its `shuyi-crew.ron` names, and this repository uses it in place of its own copy"
type: feature
milestone: "0.5.0"
model: opus-5.6 / gpt-6.1-sol
effort: high
status: done
blocked_by: []
nick_input: decision
completed: 2026-12-31
---

# 0271 — One ticket checker for every project

## Context

Nick, 2026-12-30. Asked whether the ticket checker, the pull request size
check and the checks before a push should move into Shuyi Crew, he worried
first:

> "PR size idk how we can have them separate as diff configs"

The answer he was given: the tools live in Shuyi Crew, and each project
keeps its own limits and lists in its own `shuyi-crew.ron`; the ticket
checker comes first, then the size check, then the checks before a push,
in a release after 0.4.0. He said: "Write the tickets". This is the first
of four: 0272 (what a pull request must do to its ticket), 0273 (size) and
0275 (the checks before a push).

**Three copies exist today**, all `cargo xtask ticket-lint`: this
repository's `xtask/src/ticket_lint.rs`, Shuyi Engine's
`crates/xtask/src/tickets.rs` with its `tickets/` modules, and the game's.
A rule learned in one reaches the others only when someone writes it again.

**What all three share** is the tool, with no setting:

- `tickets/open/` and `tickets/done/`, a file named `NNNN-slug.md`, the
  slug in `[a-z0-9-]`; a `README.md` in a folder is left alone;
- front matter with `id`, `title`, `type`, `milestone`, `model`, `effort`,
  `status`, `blocked_by`, `nick_input` and `completed`; the id is the file
  name's, and no two files have one id;
- `effort` is `low`, `medium`, `high`, `xhigh` or `max`; `status` is
  `todo`, `in-progress`, `blocked` or `done`;
- `blocked_by` is a list of quoted ids, and each exists.

**Five rules only some copies have, which every ticket already meets**
(counted over the 3,730 tickets on the three `main`s, 2026-12-30: none
breaks one). They become part of the tool too, as a setting nobody would
turn off is only one more thing to read:

- the slug's letters (this repository's lint doesn't check them);
- `status: done` and a `completed:` date in `done/`, and neither in
  `open/` (this one checks only the date's form);
- a `Parked:` title has `status: blocked` (the game has no such rule yet);
- a ticket that isn't parked and is `blocked` has an open blocker, or an
  empty `blocked_by` (the engine's);
- a done ticket has no blocker still open (the game's).

**What differs is a setting**, each off, or the list below, when left out:

| Setting | This repository | Shuyi Engine | The game |
| --- | --- | --- | --- |
| `types` (feature, infra, decision, bug, research) | the default | the default | `design-decision` for `decision`, and `content`, `tuning`, `playtest` |
| `nick_input` (none, decision, setup, sign-off) | the default | the default | and `answer-first` |
| `models`, now and retired (any text) | left out | 2 pairs now, 8 retired | 4 now, 1 retired |
| `more_fields` | `change`, `release`, `tier` | `touches`, `rank`, `tier` | `blocks` |
| `siblings`, and how each is checked | `engine` looked up, `game` by its form (its repository is private) | `game` and `crew` looked up | `engine` by its form |
| `placeholders` (`engine#?slug`) | on | off | off |
| `parked_note`, the `> **Parked**` note under the heading | off | on | wanted (game#0181) |
| `blocks`, the other half of `blocked_by`, kept in step | off | off | on |
| `either_order`, the clause named back by the other ticket | on | its own, see below | off |
| `notes`: `Follow-ups:` on a done ticket, `Guard:` on a done bug, from a date on | on, every done ticket | on, from its switch | off (754 done tickets have none) |
| `boxes`: an unticked box of a done ticket says why, from a date on | off (21 done tickets have one) | on | wanted, from 2026-12-04 (game#0147) |
| `estimate`: a size line on an open feature or infra ticket of high effort | off | on, `**Split:**` past 1,000, with a let-off list | wanted, about 3,000 (game#0181) |

**What stays in its project**, because it reads files or knows things only
that project has. The project's own command runs `shuyi-crew tickets lint`
and then these:

- here: the release kinds (`change` against `milestone`), `CHANGELOG.md`
  in a `Touches:` line, a changed look needing a sign-off, the changelog
  and the marketplace;
- the engine: its release list and roadmap, moved ids, decision ids, open
  questions, the footprint's areas, the flaky ledger, the known bugs, and
  its many forms of a clause between two tickets, which only its own
  tickets are written for;
- the game: the playtest heading, a bare mention in a title, old owner
  names, and the check that a quote is Nick's.

**Reserved ids stay where they are**: `shuyi-crew id check`
([`docs/ids.md`](../../docs/ids.md)). This adds no second guard.

**The front matter needs no YAML crate.** Every front matter line of those
3,730 tickets is one `key: value` on one line, so this repository's
hand-written reader does for all three.

**Rule 4 of `AGENTS.md` doesn't allow this as written.** "A project is
reached only through the commands its `shuyi-crew.ron` names, and their
output": a checker that opens a project's ticket files goes past that. It
is the question below.

**Moving over is each project's own work, when it is ready**:
`engine#?ticket-lint-from-shuyi-crew` and
`game#?ticket-lint-from-shuyi-crew`. `cargo xtask ticket-lint` can stay
there as a thin caller, so nothing that calls it changes. No ticket here
waits on either.

**What this replaces**: engine#3448 asked where the shared tools should
live, and engine#3449 would have built them in the engine. Both are to be
dropped once these four tickets are on `main`. game#1423 waits on
engine#3448 today, and the ticket it plans next on engine#3449: the game
points both at these instead.

**Either order with 0239:** if 0239 is done, its one shared function calls
the new checker; if not, this ticket leaves `ticket done` as it is and
0239 makes both commands call the same function.

## Nick input

**Decision:** May Shuyi Crew read a project's ticket files itself?

Until now Shuyi Crew never opens a project's own files; it only runs the
commands the project names. A shared ticket checker has to open the
tickets.

- **Yes (recommended):** only the ticket files, in the folder the project
  names, and only in a project that turns the checker on. Where a ticket
  waits on a ticket of another project, it may also look up on GitHub
  which ticket numbers that project has. Still never code, never the
  engine's `shuyi.ron`, never images or sounds.
- **No:** each project keeps its own ticket checker, as today, and 0271
  and 0272 are dropped. 0273 then loses only the engine's "say why it is
  big" line, which the engine keeps itself.

**Answered** (Nick, 2026-12-31): "Yes, within limits": only the ticket
files, only in projects that turn the checker on, a lookup of another
project's ticket numbers on GitHub, never code or game files.

## Scope

**Touches:** `crates/shuyi-crew/src/tickets.rs`, `crates/shuyi-crew/src/tickets/lint.rs`, `crates/shuyi-crew/src/lib.rs`, `crates/shuyi-crew/src/main.rs`, `crates/shuyi-crew/src/config.rs`, `crates/shuyi-crew/src/tickets_cmd.rs`, `crates/shuyi-crew/tests/tickets_lint.rs`, `xtask/src/ticket_lint.rs`, `xtask/src/*.rs`, `xtask/tests/*.rs`, `xtask/tests/fixtures/clean/done/0003-third.md`, `shuyi-crew.ron`, `docs/tickets.md`, `docs/shuyi-crew-ron.md`, `docs/decisions.md`, `AGENTS.md`, `README.md`, `.claude/skills/work-ticket/SKILL.md`, `changelog/0271.md`

**In:**
- `shuyi-crew tickets lint [--json]`: the shared rules and the settings
  above, over the folder `tickets.folder` names (`tickets` when left out).
  One line per finding, the file first and what to write last; errors exit
  1, warnings don't.
- An optional `tickets` section in `shuyi-crew.ron`. For the engine:

  ```ron
  tickets: Some((
      models: Some((
          now: ["sonnet-5.6 / gpt-6.1-terra", "opus-5.6 / gpt-6.2-sol"],
          retired: [/* the 8 its done tickets name */],
      )),
      more_fields: ["touches", "rank", "tier"],
      siblings: {
          "game": LookUp("<owner>/<repository>"),
          "crew": LookUp("ibasho-corp/shuyi-crew"),
      },
      parked_note: true,
      notes: Some((since: Some("<the day it switches>"))),
      boxes: Some((since: Some("<the day it switches>"))),
      estimate: Some((split_over: 1000, let_off: Some("tools/unestimated-tickets.txt"))),
  )),
  ```

  and for the game:

  ```ron
  tickets: Some((
      types: ["feature", "infra", "design-decision", "content", "bug", "tuning", "research", "playtest"],
      nick_input: ["none", "decision", "setup", "sign-off", "answer-first"],
      models: Some((now: [/* its 4 pairs */], retired: [/* its 1 */])),
      siblings: {"engine": ByForm},
      blocks: true,
      parked_note: true,
      boxes: Some((since: Some("2026-12-04"))),
      estimate: Some((split_over: 3000)),
  )),
  ```

- A front matter field that is neither shared nor in `more_fields` is an
  error that names the fields there are. A retired model passes in
  `done/` only.
- A sibling that is looked up is read once a run, both folders whole
  (GitHub's contents listing stops at 1,000 files, and the engine's `done/`
  is near it: engine#4209). One that can't be read is a warning, never an
  error.
- The config's version stays 1. The section is optional, as every section
  added since: a file without it reads as before. An older `shuyi-crew`
  refuses a file that has it, so a project adds it in or after the change
  that moves its pinned Shuyi Crew, and the docs say so.
- With no `tickets` section the command says in one line that this project
  names none, and exits 0. No hook runs it, so Shuyi Studio still fails
  open.
- This repository names its section and uses the command: `cargo xtask
  ticket-lint` calls it through the library, then its own rules. The
  shared half of `xtask/src/ticket_lint.rs` is deleted, not kept beside
  it.
- Once Nick says yes: rule 4 of `AGENTS.md` names this second exception, as
  he allowed it, and `docs/decisions.md` has the decision of
  2026-12-30 and his answer.

**Out (do not do):**
- What a pull request must do to its ticket: 0272.
- Any change in Shuyi Engine or the game.
- A setting for a rule in "stays in its project" above.
- Writing or fixing a ticket: the command only reads.

## Implementation steps

1. The `tickets` section in `config.rs`, with a test that a file without
   it reads as before.
2. Move the shared half of `xtask/src/ticket_lint.rs` into the library
   with its tests, then add the rules and settings it lacks.
3. Point `cargo xtask ticket-lint` and the other callers of its helpers
   (`xtask/src/tickets/`, `ticket.rs`, `looks.rs`) at the library.
4. The docs, the rule and the decision.

## Acceptance criteria

- [x] Each shared rule and each setting has a fixture that fails it and
      one that passes, and each setting left out reports nothing.
- [x] Fixtures in the engine's and the game's ticket shapes pass with the
      two sections above.
- [x] On this repository's tickets, `cargo xtask ticket-lint` refuses all
      that it refused before: its present fixtures still fail, whichever
      half now holds the rule.
- [x] A `shuyi-crew.ron` with no `tickets` section: the command exits 0
      with one line, and every other command answers as before.
- [x] `xtask` has no second copy of a rule the library has.
- [x] A sibling that can't be read gives a warning and exit 0.
- [x] `AGENTS.md` rule 4 and `docs/decisions.md` say what Nick decided.
- [x] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- `crates/shuyi-crew/tests/tickets_lint.rs`: the fixtures above, the
  sibling lookup against a stand-in for `gh`, and the run with no section.
- `config.rs`: the section read, a wrong field named in the error, and the
  file without it.
- `xtask/tests/ticket_lint.rs`: this repository's own rules still run
  after the shared ones.

## Progress

- Done: all of Scope, CodeRabbit's eight findings and its follow-up. All
  of it is pushed at 94f21a51, and every review thread is answered and
  resolved. Only this section's commit is not pushed.
- Pull request #253 is a draft, waits on the 0.4.1 release. 0264 and 0291
  are on `main` and merged in here; the release itself is still to come.
- Next: read the checks of 94f21a51 (they were running) and fix what
  fails. After 0.4.1: merge `origin/main`, run the checks, remove this
  section, `gh pr ready 253`. `land` leaves the merge to Nick, as
  `shuyi-crew.ron` changes.
- A checkout that takes this branch runs `cargo xtask crew` first: an
  older build refuses the `tickets` section of `shuyi-crew.ron`.

## Completion notes

`shuyi-crew tickets lint [--json]` is the shared checker
(`shuyi_crew::tickets`, `docs/tickets.md`), and `cargo xtask ticket-lint`
calls it by this repository's `tickets` section, then its own rules. Run on
Shuyi Engine's 2,218 tickets of 2026-12-31 with its section (every done
ticket's boxes read, not only the new ones): no error.

What differs from Scope:

- **`estimate.let_off` is a list of ids in `shuyi-crew.ron`, not a path.**
  Nick's yes covers the ticket files and no other file, and a list in
  `tools/` is one. The engine writes its ids there when it moves over; an id
  no longer needed is only a warning, so they can go in one change.
- `blocks` is held to in `done/` too. The game's own tickets weren't tried.
- A done ticket's blocker is read as still open only for this project's own
  ids: a sibling's may have been reopened since.
- A title still `Parked:` in `done/` is an error of its own.

An older build of `shuyi-crew` refuses this repository's `shuyi-crew.ron`
from now on: a checkout that merges this runs `cargo xtask crew` before
anything else.

Follow-ups: 0272
