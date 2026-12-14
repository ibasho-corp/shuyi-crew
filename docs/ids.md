# Ids: reserved before they are used

Many sessions on one project number things at once: tickets, ADRs,
migrations, versions. Two sessions that each take "one past the highest"
from their own checkout take the same number. This repository's two PRs
both took ticket 0011 (ticket 0032), and Shuyi Engine had met it before
(engine#2052, engine#3564). So Shuyi Crew gives a project's new ids
itself, reserves each one for the branch that takes it, and refuses a
landing that adds an id not reserved for it (ticket 0034). It is on by
default for any project whose `shuyi-crew.ron` has an `ids` section.

Shuyi Crew knows no project's files (`AGENTS.md`, rule 4). It reads paths
from git only (trees, the history, the checkout) and from the project's
`ids.open` command, and asks the project's `ids.of` which of them are
ids. It never reads a file's name or contents to decide that itself.

## The project's part, in `shuyi-crew.ron`

```ron
ids: Some((
    of: "cargo xtask ids-of",
    kinds: [(name: "ticket", digits: 4, from: 1, below: Some(3700))],
    open: Some("my-open-changes --json"),
)),
```

- **`of`** gets paths on its standard input, one a line, and prints
  `<kind> <number> <path>` for each that is an id, say `ticket 32
  tickets/open/0032-slug.md`. A path it says nothing of is no id. A line
  about a path it wasn't given is skipped, as is any other line it prints
  (a tool's banner); a line about a given path whose number isn't one is
  an error, and so is a kind `kinds` doesn't name. A path holding a line
  break can't be given one a line, and is an error, never skipped. Like
  `land`'s steps, `of` and `open` may leave nothing holding their output
  once they exit: after a few seconds, the answer is an error.
  One id names one path: for an id spread over several files (a
  migration's up and down), `of` names one of them.
- **`kinds`**: each kind's `name` (letters, digits, `_` and `-`; its
  refs' folder), the `digits` it is written with (1 to 9: `4` writes
  `0032`), and the range new ones come from: `from` (1 when left out) up
  to `below` (left out, up to what `digits` writes). An id outside the
  range is read, as taken, and never given: this repository's 37xx
  tickets, moved from Shuyi Engine, keep their numbers and are never
  extended. A kind's `digits` is part of its refs' names (`0032`): changing
  it while reservations are out could give one number two refs, so a kind
  keeps its digits. A ref of another width still holds its number: `id
  new` skips it and `id reserve` refuses it.
- **`open`** prints the open changes (pull requests) as JSON, a list:

  ```json
  [{"head": "ibasho-corp/shuyi-crew:t0040-x", "paths": ["tickets/open/0040-x.md"],
    "complete": true, "name": "PR #42"}]
  ```

  `head` is `<owner>/<repo>:<branch>`; `paths` the paths it changes;
  `complete` false when those aren't all of them (a forge lists at most so
  many), true when left out; `name`, how a message names it (its head
  when left out). A list cut at a limit is written `{"changes": [...],
  "complete": false}`. Without `open`, `id new` and `id reserve` warn
  that the open changes aren't read.

  For GitHub, one way is `gh pr list --state open --limit 1000 --json
  number,files,changedFiles,headRefName,headRepository,headRepositoryOwner`
  passed through `--jq` into that shape.

A project without an `ids` section numbers nothing as far as Shuyi Crew
knows: no command reads it, and `land` lands as before.

## The commands

| Command | What it does |
|---|---|
| `shuyi-crew id new <kind> [--count <n>] [--dry-run]` | prints the next ids of `<kind>`, one a line (`--count` 1 to 9), each reserved for this branch's change to come; `--dry-run` reserves nothing. Run it from the branch the change comes from. |
| `shuyi-crew id reserve <kind> <number> [--for <owner>/<repo>:<branch>]` | reserves a number chosen by hand, written with its digits (`0032`), for this branch, or for the head named; or fails naming who holds it. Run again by the same head, it confirms its reservation. |
| `shuyi-crew id check [--base <rev>] [--head <owner>/<repo>:<branch>]` | the guard, below. With `--base` (CI) each failure is an error, exit 1; without it the base is where `HEAD` left `main`, and each is a warning. `--head` defaults to this checkout's branch. |

A project that names `commands.new_id`, its own allocator (Shuyi
Engine's `cargo xtask next-id ticket {block}`), gets it from `id new`
in place of the built-in one: `{block}` is the word after `id new`, and
`--count <n>` and `--dry-run`, when given, follow its line. `id reserve`
and `id check` stay the built-in ones, and need `ids`.

## The next id

`id new` reads every place an id may already be:

- `main`'s tree, fetched (`origin/main`);
- `main`'s history: every path ever added, merges included. An id once
  given stays taken after its file is gone (a revert) and after its
  reservation is pruned. A shallow clone's history is fetched in full
  first; when it can't be (`origin` is shallow too), it is an error,
  never a shorter list;
- the checkout: tracked, staged and untracked paths, not ignored ones;
- the open changes' paths (`ids.open`);
- the reservations.

The next id is one past the highest of the kind *within its range*, or
`from` when there is none. It never fills a gap (an id once given may be
linked from somewhere) and is never one outside the range. With `0001`
to `0010` and `3768` taken, and `below: Some(3700)`, the next ticket is
`0011`. When the range is full, it is an error.

## Reserving

An id is reserved by creating its ref with an empty lease, which fails
when the ref exists, at a commit made for it: the empty tree, no parent,
its message naming the ref, its owner (`Owner: <owner>/<repo>:<branch>`,
the change to come) and a nonce. It carries no file of the checkout.

- **A lost race** (another run created the ref first) takes the next
  id, at most five times in a row.
- **A won ref is checked again**: the open changes, `main` fetched anew,
  and its history. An id another holds there is let go (the ref deleted,
  leased on its own commit) and the next one taken.
- **A same-owner confirmation** (`id reserve` of a number this head
  holds) first moves the ref to a new commit of its own, then checks
  again, so the earlier run can no longer let it go on an older reading.
- **A result the re-check couldn't verify** (the open changes failed the
  second time, or aren't all listed) is kept and says `NOT VERIFIED`,
  with a warning that says what wasn't read.
- **A write refused** for another reason (no rights, offline) prints the
  ids `not reserved`, and exits 0: the guard fails the change until `id
  reserve` succeeds.
- Each reserving run **prunes** the kind's refs whose id is on `main`.

## The refs

A reservation is `refs/shuyi-crew/ids/<kind>/<number>`, its number
written with its kind's digits: `refs/shuyi-crew/ids/ticket/0032`. No
ref is written outside `refs/shuyi-crew/` (`AGENTS.md`, rule 5).

- In a clone with `origin`, the refs live on `origin`, so every clone
  sees them, and `main` is `origin/main`.
- In a clone with no remote (one clone, many worktrees), they are local
  refs, which every worktree of the clone shares, as an offline claim is
  local ([`live-state.md`](live-state.md)), and `main` is the local
  branch. The owners name the repository `local/clone`: its branches
  tell the worktrees apart.

The refs already made by this repository's `cargo xtask next-id`
(`refs/shuyi-crew/ids/ticket/*`) are read as kind `ticket`, unchanged.

## The guard

`id check`, and `land` before its checks, judge a change: each path of
the checkout whose id is new to the base fails when the id

- is the base's already, under another path (a collision no reservation
  clears);
- was given before in the base's history, since removed (an id is never
  reused);
- is outside its kind's range;
- is new in another path of the same change too (one id, one path);
- isn't reserved, or is reserved for another head, or the reservations
  can't be read.

Ids are compared, not paths: a path moved (`open/` to `done/`) or
renamed (a new slug) keeps its id and needs no reservation; a renamed
path with a new number is judged by that number. Each failure names its
path and the command that fixes it: `shuyi-crew id reserve <kind>
<number>`, or `shuyi-crew id new <kind>` and a renumber.

### `land`

For a project with `ids`, `land` runs the guard after its rebase and
its `renumber`, `regenerate` and `bless` steps, and before its checks,
for both `to: LocalMain` and `to: PullRequest`, against `{onto}`, the
`main` commit it rebased on, strict. A new id not reserved for the
branch fails the landing, naming `shuyi-crew id reserve`, before
anything is pushed or merged ([`land.md`](land.md)). A project's
`land.renumber`, which renumbers what `main` took, takes its new numbers
with `id new`, so they are reserved too.

`land` then publishes only what its guard passed (ticket 0036). It keeps
the commit the guard checked and the reservations the branch's new ids
passed on, and right before the push or the merge, before anything is
published:

- `HEAD` must still be that commit. After the guard only the checks
  run, and they commit nothing, so a move is a check that rewrote the
  branch: the landing fails, saying `HEAD` moved after the guard, rather
  than publish a commit, and maybe an id, the guard never saw.
- Each of those reservations is read again and must still name the
  branch. A reservation can go meanwhile: another `id reserve` for the
  same head takes the ref over, then deletes it when its re-check finds
  a conflicting open change. One gone, or another head's now, fails the
  landing, naming the ref and `shuyi-crew id reserve`.

What is then pushed, or what `main` is moved to, is that checked commit
itself, never `HEAD` read again: another writer moving the branch after
the re-check can't get an unchecked commit published.

Either failure is the push's or the merge's, through `land`'s failure
path: the branch is put back and the lock let go of. The re-read and the
publication are two updates, not one: a reservation deleted in the
instant between them is not seen, and the next allocator's re-check, or
CI's guard, is what catches it then.

### A fork's change

A fork's branch has its own `origin`: a reservation it makes there isn't
this repository's. A maintainer reserves its id here, from a clone whose
`origin` is the project's:

```sh
shuyi-crew id reserve ticket 0033 --for 'someone/project:their-branch'
```

The guard's message for a fork's change names that command, the head
quoted.

### In CI

A project adds the guard to its pull requests' checks, the history
checked out whole (it refuses an id the base's history gave before):

```yaml
- uses: actions/checkout@<pinned>
  with:
    fetch-depth: 0
- run: shuyi-crew id check --base HEAD^1 --head "$HEAD"
  env:
    HEAD: ${{ github.event.pull_request.head.repo.full_name }}:${{ github.head_ref }}
```

`HEAD^1` is the base of the merge commit a pull request's checkout is.
The head comes through `env`, never into the script.

The check reads `shuyi-crew.ron` and runs `ids.of` from the checkout it
judges, as any CI job runs the code it tests: a pull request can change
them: one that drops its `ids` section passes. Where that matters, a
project runs the step with both from the base, which the pull request
can't change: the base's `shuyi-crew.ron` (`git show
HEAD^1:shuyi-crew.ron`) and an `ids.of` built or installed from the base,
not from the checkout; and with no more rights than reading the refs
needs.

## This repository

Shuyi Crew's own tickets run on the same code: `cargo xtask next-id
ticket` and the ticket lint's guard call `shuyi_crew::ids` with this
repository's kind (`ticket`, four digits, 0001 to 3699), its ticket
files as the ids, and `gh pr list` as its open changes; their messages
name `cargo xtask next-id`.
