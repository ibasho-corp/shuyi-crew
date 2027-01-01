# Tickets

All work is ticketed (`AGENTS.md`). One ticket = one branch = one PR,
and the PR moves the ticket from `open/` to `done/`. The form is
[`TEMPLATE.md`](TEMPLATE.md); the `write-ticket` skill writes one, the
`work-ticket` skill works one.

## Numbering

- This repository's tickets are `0001` and up, taken in order. Take the
  id with `cargo xtask next-id ticket` (`--count <n>` for several, one a
  line), from the branch that will open the PR: it gives one past the
  highest below 3700 that neither `origin/main`, this checkout, an open
  PR nor a reservation has taken, never fills a gap, and reserves it for
  this branch's PR as `refs/shuyi-crew/ids/ticket/NNNN` on `origin`.
  `--dry-run` only prints. An id chosen by hand is reserved with `cargo
  xtask next-id reserve ticket NNNN`, which fails naming who holds it.
- The guard: on a PR, `cargo xtask ticket-lint --base <rev>` fails each
  ticket the PR adds whose id is new to the base and not reserved for
  the PR's head, naming the `reserve` command that fixes it (ticket
  0032). Ids reserved and never used stay reserved: an id is never
  reused.
- A fork's PR: its author doesn't run `next-id` (it would reserve on the
  fork, where the guard never looks) but asks a maintainer for the id,
  giving the fork's head branch. The maintainer picks it with `cargo
  xtask next-id ticket --dry-run` from a clone whose `origin` is this
  repository, then reserves it with `cargo xtask next-id reserve ticket
  NNNN --for <fork-owner>/<repo>:<branch>`; if that fails naming a
  holder, the maintainer picks again.
- The tickets moved here from Shuyi Engine keep their numbers (37xx).
- Another repository's ticket is written with its prefix: `engine#NNNN`
  for Shuyi Engine's, `game#NNNN` for Visions of Shuyi's. Shuyi Engine
  writes this repository's `crew#NNNN`.

## Frontmatter

```yaml
---
id: "0001"
title: Short imperative title
type: feature        # feature | infra | decision | bug | research
change: feature      # optional: fix | feature | breaking (*Releases*)
milestone: "0.4.0"   # the release it ships in, or a name such as Later
model: opus-5.6 / gpt-6.1-sol    # the Claude / OpenAI pair, as Shuyi Engine's
effort: medium       # low | medium | high | xhigh | max
status: todo         # todo | in-progress | blocked | done
blocked_by: []       # "0002", "3701", "engine#3756", "engine#?graph-command"
nick_input: none     # none | decision | setup | sign-off
completed:           # YYYY-MM-DD when done
---
```

A release ticket has one more, `release: "0.4.0"`, the version it
publishes.

## Releases

Polish and fixes ship in a patch release, features in a minor, breaking
changes in a major, and there is no major until Nick declares 1.0
(Nick, 2026-12-20; ticket 0164). `change` names a ticket's kind:

- `fix`: a bug, a polish, a doc or a process fix;
- `feature`: new behaviour, a new command, a new option;
- `breaking`: a removed or changed interface a user relies on.

Without the field, `type` says it: a `bug` is a `fix`, every other type
a `feature`. So a `feature`, `infra` or `research` ticket that only
polishes, or changes only how this repository works, says `change: fix`.

The ticket lint holds each open ticket to it:

- a `milestone` that is a version fits the ticket's `change`: a `fix` in
  X.Y.Z with Z above 0, a `feature` in X.Y.0. A milestone that is a name
  (`Later`, `Engine: studio`) isn't read;
- a `breaking` ticket has a name as its milestone, and no ticket releases
  a major, until Nick's decision of 1.0 is in `docs/decisions.md`;
- a release ticket's `blocked_by` names only tickets whose milestone is
  its `release` and whose `change` fits it: a patch waits on no feature,
  a minor on no fix. Another repository's ticket, or one not yet written,
  isn't read.

A ticket's changelog entry waits for its release in a file of its own,
`changelog/<NNNN>.md`, so two tickets' entries never conflict (0206):
the heading of the part it changes, a blank line, then a `- ` item that
names the ticket. A ticket whose change no user of the program sees has
none. `cargo xtask changelog collect <version>` moves them all into
`CHANGELOG.md` at the release (`docs/releasing.md`), so only a release's
`**Touches:**` names `CHANGELOG.md`, with `changelog/`; the ticket lint
checks both.

What a minor can't ship without is part of its feature, whatever it
repairs: it says `change: feature`.

## Blockers

A ticket is **ready** when `status: todo`, it isn't parked, and every id
in `blocked_by` is done:

- this repository's id, when it is in `done/`;
- an `engine#NNNN`, when Shuyi Engine's `main` has it in
  `tickets/done/`:

  ```sh
  gh api repos/ibasho-corp/shuyi-engine/contents/tickets/done --jq '.[].name'
  ```

  A name starting `NNNN-` is done. When that can't be read, the ticket
  isn't ready.

A ticket that waits on one **not yet written** names it by a
placeholder: `engine#?<slug>`, `game#?<slug>` or `?<slug>` (this
repository's), the slug lowercase words joined by hyphens, such as
`engine#?graph-command`. A placeholder is never done, so the ticket isn't
ready, and `tickets graph` gives it `reason: "waits on <slug>, not yet a
ticket"`. When that ticket is written, its id replaces the placeholder.
Never say a wait only in prose ("ready once …"), nor with `status:
blocked`, which is for parked tickets: nothing reads either (0079).

A `crew#` id is never a blocker in Shuyi Engine: the engine never waits
on Shuyi Crew.

## Splitting

Split a part of a ticket off into a new ticket when it can land green
and be useful on its own, and keeping it would make the PR hard to
review or hold back work others wait on. Leave a part unsplit when its
acceptance criteria are in this ticket: they say it belongs to this
change, and a line count alone (tests and docs are most of a PR's
lines and least of its review) is no reason to cut. The implementer
chooses the cut. The split-off part is a new ticket (`write-ticket`)
with this one in its `blocked_by` or the other way round, as the work
needs, because one ticket = one branch = one PR. A ticket's
`**Estimated size:**` line is information, not a trigger.

A split-off ticket whose only blocker is the ticket the same PR moves to
`done/` is ready the moment the PR lands. The ticket lint's `--base` pass
(CI) refuses that unless it is meant: name what it really waits on in
`blocked_by` (an id, or a placeholder for a ticket not yet written), or
add a `**Ready on landing:** <why>` line to its Context (0079).

In the same pass, each `Follow-ups:` item of a ticket the PR finishes
starts with the id of a written ticket (`NNNN`, in `open/` or `done/`,
`engine#NNNN` or `game#NNNN`), or the line says `Follow-ups: none`. A
placeholder is refused there: nothing reads a done ticket's notes again,
so the follow-up is written in the same PR (0135). One that belongs to
Shuyi Engine or the game and has no ticket there yet is a ticket here
that waits on it (`blocked_by: ["engine#?<slug>"]`), named by its id
here.

## Parked tickets

A ticket whose title starts with `Parked:` has `status: blocked` and a
**Parked** note under its heading saying when it may start. Nobody starts
it until Nick unparks it, which sets `status: todo` and removes
`Parked:` from the title.

## Nick input

- `none`: no Nick involvement.
- `decision`: the ticket asks Nick a product question.
- `setup`: Nick must create an account, a key or a repository; the
  ticket lists the exact steps.
- `sign-off`: Nick looks at the result and approves or comments, and
  `shuyi-crew land` merges nothing before his yes. A ticket that changes
  how Shuyi Studio looks is always one, a refactor too: the ticket lint
  fails a branch that changes a file Studio draws with while its ticket
  isn't (0132; [`docs/shuyi-crew-ron.md`](../docs/shuyi-crew-ron.md#this-repositorys-own-profile)
  names the files).

## A check over two tracked files

A check whose answer depends on two tracked files that two pull requests
can change separately, one side each, with no textual conflict for git
to report, breaks `main` the first time two pull requests cross: each is
green on its own base, and no pull request here runs on its base again
before it merges (`AGENTS.md` rule 14; 0085, after #87 and #88 crossed
on 2026-12-17). Shuyi Engine found the same class (engine#3906) and
sorts each such check into one of three kinds:

1. **Written by a bot on `main`**: the second file is generated from
   the first after each merge (the engine's `adr-index`). It needs a
   deploy key only Nick can add, and leaves `main` red between the merge
   and the bot's commit. None here.
2. **Tolerant within a margin**: the check accepts a drift up to a
   bound, so one side's change alone doesn't fail it. None here.
3. **One only a person can settle**: a crossing names the two files, and
   fixing it is an edit a person makes. Here: the ticket lint's rules
   across tickets, which read several tickets at once. An "Either order
   with B" clause needs its other half (0025), `blocked_by` must name a
   ticket that exists, and a new ticket can't be ready only because its
   own pull request finished its blockers (0079). They stay errors: a
   crossing points at the two tickets, and the fix is an edit to one.

Its other members here were removed, not synced (0085):

- **The conduct skill** lives once, in `studio/skills/conduct/`, where
  the plugin ships it; this repository's `.claude/skills/conduct/SKILL.md`
  only points at it.
- **The engine's profile**, `docs/profiles/shuyi-engine.ron`, is linked
  from `docs/shuyi-crew-ron.md`, not embedded in it.
- **The plugin's version, equal to `shuyi-crew`'s**, is not this class:
  both change only in a release's preparing pull request
  (`docs/releasing.md`), on lines two releases would conflict on. Its
  test stays.

**The rule.** Never keep a copy: keep one source and point at it (a link
in a doc, a short skill that names the file). `cargo xtask copies`, run
by a test, fails on two tracked files whose contents are equal and
longer than 64 bytes; the few equal on purpose (licenses, goldens,
fixtures) are listed in `xtask/src/copies.rs` with why. It sees a
whole-file copy, not a block of one file embedded in another: don't
write one, and don't write a test that compares one. A check across
tickets is kind 3: a person's to settle, never a bot's.

## Pull requests

The PR's title is `[NNNN] <the ticket's title>`. A PR that only writes or
edits tickets is `Ticket NNNN: …`, or `Tickets NNNN, NNNN and NNNN: …`. A
release's first PR, which leaves its ticket open, is `Release <version>: …`.
CI holds each to what its title says (ticket 0272,
[`docs/tickets.md`](../docs/tickets.md)).
