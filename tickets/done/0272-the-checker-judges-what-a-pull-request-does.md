---
id: "0272"
title: "`shuyi-crew tickets lint --base` checks what a pull request does to its ticket: the ticket its title names is moved to done, a pull request that only adds tickets changes nothing else, and each project names its own title forms"
type: feature
milestone: "0.5.0"
model: opus-5.6 / gpt-6.1-sol
effort: high
status: done
blocked_by: ["0271"]
nick_input: none
completed: 2027-01-01
---

# 0272 — The checker judges what a pull request does

## Context

The second of the four tickets from Nick's answer of 2026-12-30 (0271 has
it whole): the shared tools live in Shuyi Crew, and each project's limits
and lists in its `shuyi-crew.ron`.

0271 checks the ticket files. This one checks a branch against its base,
which needs git, the pull request's title and its branch. It is a ticket of
its own because 0271 is useful without it (it replaces this repository's
copy), and the two together would be hard to review.

**How the copies differ today:**

- **Shuyi Engine** reads the kind of a pull request from its title and
  branch: `[NNNN] …` works a ticket and must move it to `done/`; `Ticket
  NNNN: …` only writes tickets, and may change only ticket paths; others
  (a pin move, a bot's, an advisory) have no ticket. A `t<NNNN>-` branch
  must match the title. `--wip` lets a draft pass.
- **The game** knows only the `t<NNNN>-` branch, so a pull request from a
  branch of another name isn't checked. It wants the title forms too, with
  its own words (game#0143).
- **This repository** checks neither, and has two rules the others don't:
  a ticket the branch adds that would be ready at once says so
  (`**Ready on landing:**`, 0079), and a finished ticket's `Follow-ups:`
  names only written tickets (0135). Of its last 230 merged pull requests,
  204 are titled `[NNNN] …`, 23 `Ticket NNNN: …` or `Tickets NNNN, …: …`,
  and 3 have another form.

The common part is the three kinds (works a ticket, only writes tickets,
has none) and what each must do. The words and paths are settings.

Moving over is `engine#?ticket-lint-from-shuyi-crew` and
`game#?ticket-lint-from-shuyi-crew`, as in 0271; nothing here waits on
them. A yes to 0271's question covers this ticket too: it reads the same
files, at the base's commit.

## Nick input

None.

## Scope

**Touches:** `crates/shuyi-crew/src/tickets.rs`, `crates/shuyi-crew/src/tickets/lint.rs`, `crates/shuyi-crew/src/tickets/pull_request.rs`, `crates/shuyi-crew/src/tickets_cmd.rs`, `crates/shuyi-crew/src/main.rs`, `crates/shuyi-crew/tests/tickets_lint.rs`, `xtask/src/ticket_lint.rs`, `xtask/src/main.rs`, `xtask/tests/ticket_lint.rs`, `.github/workflows/ci.yml`, `shuyi-crew.ron`, `docs/tickets.md`, `docs/shuyi-crew-ron.md`, `docs/releasing.md`, `tickets/README.md`, `changelog/0272.md`

**In:**
- `shuyi-crew tickets lint --base <rev> [--title <t>] [--branch <b>]
  [--wip]`: 0271's checks, then the branch's. The branch is git's when not
  given; with no title, the kind comes from the branch alone, and the
  output says so.
- `pull_requests` in the `tickets` section, off when left out. For the
  engine:

  ```ron
  pull_requests: Some((
      works: ["[{id}] "],
      writes: ["Ticket {ids}: ", "Tickets {ids}: "],
      none: (titles: ["Crew pin: ", "Post: "], branches: ["dependabot/**", "sonar/**"]),
      branch: Some("t{id}-"),
      ticket_paths: ["tickets/**", "docs/ROADMAP.md", "docs/decisions.md"],
  )),
  ```

  and for the game:

  ```ron
  pull_requests: Some((
      works: ["[{id}] "],
      writes: ["[ticket] {ids}: ", "[tickets] "],
      none: (titles: ["Engine pin: "], branches: ["engine-pin/**", "sonar/**"]),
      branch: Some("t{id}-"),
      ticket_paths: ["tickets/**", "docs/research/**"],
  )),
  ```

  A title form is the start of a title: `{id}` is one id, `{ids}` a list
  with commas or `and`, all else is literal. No regular expressions.
- A pull request that **works** a ticket moves it from `open/` to `done/`;
  its branch, where it has the `branch` form, names the same id. One that
  only **writes** tickets changes nothing outside `ticket_paths` and
  finishes none. One of **none** is asked for nothing. A title of no form
  is an error that lists the forms there are.
- `--wip` turns "isn't in `done/` yet" into a warning, and nothing else.
- Two settings of their own, both off when left out and on here:
  `ready_on_landing` and `written_follow_ups`, this repository's two rules
  above, moved from `xtask/src/ticket_lint.rs`.
- This repository names the section, and its CI passes the title through
  `env`, never into the script. Its forms are `[{id}] `, `Ticket {ids}: `,
  `Tickets {ids}: ` and the bots' branches.

**Out (do not do):**
- Reading the title from GitHub: CI passes it, and a local run does
  without. No network call is added.
- Warnings about phrases in the notes ("should be fixed later"), the
  `Game:` line and the check of a quote: each is one project's own words
  and stays in that project.
- Any change in Shuyi Engine or the game.

## Implementation steps

1. The forms and their matcher, pure, with its tests.
2. The base's ticket ids from git's objects, as `ticket_lint::landing`
   reads them today.
3. The three kinds, then this repository's two rules moved over.
4. The CI step and the docs.

## Acceptance criteria

- [x] Each kind has a passing and a failing case for each thing it must
      do, with the engine's section and with the game's.
- [x] A title of no form fails and lists the forms.
- [x] A branch `t0001-x` under a title `[0002] …` fails and names both.
- [x] `--wip` passes a ticket still in `open/` with a warning, and still
      fails every other error.
- [x] With no `pull_requests` section, `--base` checks what 0271 checks
      and says nothing about the pull request.
- [x] This repository's fixtures for 0079 and 0135 still fail as before.
- [x] CI's `tickets` job checks the title on a pull request.
- [x] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- `crates/shuyi-crew/tests/tickets_lint.rs`: scratch repositories with a
  base and a branch for each case above.
- `pull_request.rs`: the matcher, on the title forms of all three
  projects.
- `xtask/tests/workflows.rs` still passes: no pull request text in a
  script.

## Completion notes

`shuyi-crew tickets lint --base` judges the branch checked out since it left
the base (git's merge base), uncommitted files included: the settings, the
matcher, the three kinds and the two rules are in
`crates/shuyi-crew/src/tickets/pull_request.rs`, the command in
`tickets_cmd.rs`. `cargo xtask ticket-lint --base` runs the same through the
library, with `--pr-title`, which CI passes through `env`.

Choices a reader wouldn't expect:

- This repository has one title form more than Scope names, `Release `, for a
  pull request with no ticket. A release here takes two pull requests, and
  the first leaves the release's ticket open, so as `[NNNN] …` it would fail.
  `docs/releasing.md` and `tickets/README.md` say so.
- `cargo xtask ticket-lint` without `--base` doesn't ask what the branch's
  kind asks: it runs when a ticket starts too, before it can be done.
- A ticket written and finished by one pull request passes: it has to be in
  `done/` here and not on the base. One done on the base already fails.
- That there is no title, or that it is a draft's open ticket, is a warning,
  so `--json` has it too.
- The two moved rules name the project's own `siblings` in their messages,
  and no longer the `write-ticket` skill, which not every project has.
- CI doesn't pass `--wip`: a draft made ready starts no new run. A title
  changed later is read at the next push.

Follow-ups: none
