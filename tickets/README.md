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
milestone: First release
model: sonnet-5 / gpt-6.1-terra   # the Claude / OpenAI pair, as Shuyi Engine's
effort: medium       # low | medium | high | xhigh | max
status: todo         # todo | in-progress | blocked | done
blocked_by: []       # "0002", "3701", "engine#3756"
nick_input: none     # none | decision | setup | sign-off
completed:           # YYYY-MM-DD when done
---
```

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

A `crew#` id is never a blocker in Shuyi Engine: the engine never waits
on Shuyi Crew.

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
- `sign-off`: Nick looks at the result and approves or comments.

## Pull requests

The PR's title is `[NNNN] <the ticket's title>`. A PR that only writes or
edits tickets is `Ticket NNNN: …`.
