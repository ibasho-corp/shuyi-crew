# The ticket checker: `shuyi-crew tickets lint`

`shuyi-crew tickets lint` checks a project's ticket files: their front
matter, their names, what they wait for and what a finished one says
(ticket 0271). The rules below hold in every project; the rest are
settings of the `tickets` section of its
[`shuyi-crew.ron`](shuyi-crew-ron.md). It only reads.

## What it reads, and what it never does

It is one of the two exceptions to `AGENTS.md` rule 4, and Nick set its
limits ([`decisions.md`](decisions.md), 2026-12-30):

- only the ticket files, `*.md` in the `open/` and `done/` of the folder
  the section names, never code, an asset or another file. A link on the
  way to one, a file or a folder, is an error and isn't followed;
- only in a project whose `shuyi-crew.ron` has a `tickets` section. With
  none, it says so in one line and exits 0;
- of another project a ticket waits on, only which ticket numbers it has:
  the names of the files in `tickets/open` and `tickets/done` on the `main`
  of its GitHub repository, through `gh` with the sign-in it has.

With `--base`, git is asked for the names of the files a branch changes and
of the base's tickets (ticket 0272), never for what is in one.

## What it answers

One line a finding, `error: ` or `warning: ` first, then the file, from the
tickets folder, what is wrong, and what to write; then a line with the
counts. An error exits 1; a warning alone exits 0. `--json` prints the same
as one object:

```json
{
  "schema": "shuyi-crew/tickets-lint/v1",
  "tickets": 274,
  "errors": ["open/0012-a-slug.md: `effort: huge` isn't one of low, medium, high, xhigh, max"],
  "warnings": []
}
```

## The rules every project has

- Tickets are in `open/` and `done/`, each in a file `NNNN-slug.md`, the
  slug in lowercase letters, digits and hyphens. A `README.md` there is
  left alone.
- The front matter is between two `---` lines, each field one `key: value`
  on a line. It has `id`, `title`, `type`, `milestone`, `model`, `effort`,
  `status`, `blocked_by`, `nick_input` and `completed`, and no field the
  project doesn't name. `title`, `milestone` and `model` aren't empty.
- `id` is the file name's number, and no two files have one id.
- `effort` is `low`, `medium`, `high`, `xhigh` or `max`; `status` is
  `todo`, `in-progress`, `blocked` or `done`.
- `blocked_by` is a list of quoted ids, `["0002"]` or `[]`, and each is a
  ticket.
- A ticket in `done/` has `status: done` and a `completed` date,
  `YYYY-MM-DD`; one in `open/` has neither.
- A title that starts with `Parked:` goes with `status: blocked`, and no
  done ticket has one.
- An open ticket that is `blocked`, and not parked, has a blocker that is
  still open, or an empty `blocked_by`. A blocker in another project counts
  as done only when that was looked up.
- A done ticket has no blocker of its own project still open.

## The settings

```ron
tickets: Some((
    folder: "tickets",      // holds open/ and done/, from the project's root
    types: ["feature", "infra", "decision", "bug", "research"],
    nick_input: ["none", "decision", "setup", "sign-off"],
    models: None,           // or Some((now: [...], retired: [...]))
    more_fields: [],
    siblings: {},           // {"engine": LookUp("<owner>/<repository>"), "game": ByForm}
    placeholders: false,
    parked_note: false,
    blocks: false,
    either_order: false,
    notes: None,            // or Some(()), or Some((since: Some("2026-12-31")))
    boxes: None,            // as `notes`
    estimate: None,         // or Some((split_over: 1000, let_off: ["0009"]))
    pull_requests: None,    // or Some((works: [...], ...)), below
    ready_on_landing: false,
    written_follow_ups: false,
)),
```

Those are the defaults: `tickets: Some(())` has the rules above alone.

- `models`: a ticket's `model` is one of `now`; one in `done/` may keep a
  `retired` one, what it was worked on. Left out, `model` is any text.
- `more_fields`: fields a ticket may have beside the shared ones. Their
  values are the project's to check.
- `siblings`: the projects a `blocked_by` may name a ticket of, written
  `<word>#NNNN`. `LookUp` refuses a number its repository doesn't have, and
  is read once a run, only when a ticket names it. One that can't be read
  (no `gh`, offline, a private repository) is a warning, never an error.
  `ByForm` takes any number.
- `placeholders`: a blocker may be a ticket not yet written, `?<slug>` or
  `<word>#?<slug>`. It is never done.
- `parked_note`: the first thing under the `# ` heading of a parked ticket is
  a `> **Parked**` note.
- `blocks`: tickets may have a `blocks` field, the other half of
  `blocked_by`: where one names a ticket of this project, that ticket names
  it back in the other. Without the field, a ticket blocks none.
- `either_order`: an open ticket that says "Either order with NNNN" is named
  in the text of that one, while it is open too.
- `notes`: the completion notes of a done ticket have a `Follow-ups:` line,
  and a done bug's a `Guard:` line.
- `boxes`: under `## Acceptance criteria`, a done ticket's unticked box says
  `(not done: <why>)`, and a ticked one never does.
- `since`, of `notes` and `boxes`: the first `completed` date the rule holds
  for; left out, every done ticket.
- `estimate`: an open `feature` or `infra` ticket of effort `high` or above,
  not parked, has an `**Estimated size:** about N lines` line; past
  `split_over` lines, a `**Split:**` line says past what number of lines it
  splits. `let_off` lists the ids written before the rule, in the file
  itself: a list in a file of its own would be one more file to read. An id
  there that needs no letting off is a warning.

- `pull_requests`, `ready_on_landing` and `written_follow_ups` are checked
  only with `--base`, as the next part says.

## What a pull request does: `--base`

`shuyi-crew tickets lint --base <rev> [--title <title>] [--branch <branch>]
[--wip]` checks the tickets as above, then what the branch checked out does
to them since it left `<rev>` (ticket 0272). What isn't committed yet counts
too. Shuyi Crew never asks GitHub for the title: CI passes it, and a run on
your own computer does without. `pull_requests` names the project's title
forms:

```ron
pull_requests: Some((
    works: ["[{id}] "],
    writes: ["Ticket {ids}: ", "Tickets {ids}: "],
    none: (titles: ["Release "], branches: ["dependabot/**"]),
    branch: Some("t{id}-"),
    ticket_paths: ["tickets/**", "docs/decisions.md"],
)),
```

A form is the start of a title. `{id}` is one ticket's id, `{ids}` a list of
them with commas or `and`; all else is as written. Only `works` is required.
The title says which of three kinds the pull request is:

- **It works a ticket** (`works`): that ticket is in `done/`, and wasn't on
  the base. Where its branch has the form `branch`, that names the same id.
  `--wip`, for a draft, makes "isn't in `done/` yet" a warning, and nothing
  else.
- **It only writes tickets** (`writes`): it changes no path outside
  `ticket_paths`, and finishes no ticket.
- **It has none** (`none`, by its title, or by its branch when the title has
  no form): nothing is asked of it.

A title of no form is an error that lists the forms. With no `--title`, the
kind comes from the branch alone, and a warning says so; with no `--branch`,
the branch is the one checked out.

Two rules stand on their own, each off until the project turns it on:

- `ready_on_landing`: an open ticket the branch adds, whose every blocker is
  done on the base or finished by the branch, would be ready the moment it
  lands. Its Context says why it may on a `**Ready on landing:**` line.
- `written_follow_ups`: the `Follow-ups:` line of a ticket the branch
  finishes says `none`, or starts each item with the id of a written ticket.

In a workflow, pass the title through `env`, never into the script, as
anyone who opens a pull request writes it:

```yaml
run: shuyi-crew tickets lint --base HEAD^1 --title "$PR_TITLE" --branch "$PR_BRANCH"
env:
  PR_TITLE: ${{ github.event.pull_request.title }}
  PR_BRANCH: ${{ github.head_ref }}
```

`HEAD^1` is the base of the merge commit GitHub checks out; fetch the
history with it (`fetch-depth: 0`). A title changed later is read at the
next push: a run started again keeps the old one.

## Taking it over

The section is optional and the version of `shuyi-crew.ron` stays 1, but a
`shuyi-crew` from before it refuses a file that has it (`Unexpected field
named "tickets"`). So add the section in the change that moves the
project's pinned Shuyi Crew to a release that has it, or after.

A rule that reads other files of the project, or that only it has, stays in
its own command, which runs `shuyi-crew tickets lint` first. This repository
does: `cargo xtask ticket-lint` calls the same checker through the library
(`shuyi_crew::tickets`), then adds the release kinds, `CHANGELOG.md`, the
reserved ids and the sign-off of a change to how Shuyi Studio looks.
