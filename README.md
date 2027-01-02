# Shuyi Crew

**Shuyi Crew** runs many agent sessions on one repository's tickets at
once. It reads a repository's work items, asks the project which ones
touch the same files, plans which may run together and in what order,
starts a coding agent on each, keeps their claims and their messages,
and lands what passes the project's own checks. It knows no game and no
engine: it works for any git repository with tickets or work items, and
reaches a project only through the commands that project names in its
`shuyi-crew.ron` ([`docs/shuyi-crew-ron.md`](docs/shuyi-crew-ron.md)).
Where that file asks for it, it checks the project's ticket files too
([`docs/tickets.md`](docs/tickets.md)), and how big a pull request is
([`docs/pr-size.md`](docs/pr-size.md)), and it runs the project's list of
checks before a push ([`docs/gates.md`](docs/gates.md)).
Its crates are `shuyi-crew` (the program) and `shuyi-crew-plan` (the
pure planner).

**Shuyi Studio** is the mod: the plugins and hooks that turn a harness
(Claude's desktop app and Claude Code first, then Codex and Cursor) into
one pane for that work. It lives in [`studio/`](studio/README.md) for
now, and gets its own repository, `ibasho-corp/shuyi-studio`, later.

Both came out of [Shuyi Engine](https://github.com/ibasho-corp/shuyi-engine),
an open-source 2D game engine in Rust, whose own process they were first
built for. The engine and a game stay their first users; they don't
depend on either.

## Status

Nothing runs a session yet. The program reads a project's
`shuyi-crew.ron`, runs the commands it names and prints a run's cap. It
keeps the live state every worktree of a clone shares: a journal,
claims that grow on first write, and a watcher that merges the live
branches against each other ([`docs/live-state.md`](docs/live-state.md)). `shuyi-crew
plan` says what can run now: it reads the ready items, their footprints
and the project's conflict verdicts through the project's commands, and
the runs in flight from the live state, and prints the planner's wave,
with a reason for each item it holds. `shuyi-crew land` is a local
merge queue: one item at a time, rebased, renumbered, regenerated,
re-blessed and checked through the project's own commands, then pushed
for its pull request or merged into the local `main`
([`docs/land.md`](docs/land.md)). `shuyi-crew id new` gives a project's
next id (a ticket's, an ADR's) and reserves it, so parallel sessions
never take the same one, and `land` refuses an id not reserved for its
branch ([`docs/ids.md`](docs/ids.md)). `shuyi-crew status` rebuilds a
chat's working memory in one budgeted answer
([`docs/status.md`](docs/status.md)), and each call that changes state
quotes a fresh read of the project's standing rules, `shuyi-crew
charter`, or is refused ([`docs/charter.md`](docs/charter.md)).
`shuyi-crew context <item>` gives a worker what its item needs in one
budgeted pack, says what it cut, and issues its read id
([`docs/context.md`](docs/context.md)). `shuyi-crew pinned-by` says
which releases each project that pins Shuyi Crew is green on, and
[`docs/releasing.md`](docs/releasing.md) the order of a release.
`shuyi-crew announce` tells the other sessions what an item starts on,
and prints the step a project's skill follows to do it
([`docs/announce.md`](docs/announce.md)). A game keeps its work items
and decisions one file per entry, and `shuyi-crew new`, `list`, `ready`
and `check` write, read and lint them
([`docs/game-items.md`](docs/game-items.md)). The work is in
[`tickets/open/`](tickets/open/).

## License

Licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE)), or
- MIT license ([LICENSE-MIT](LICENSE-MIT))

at your option.

Unless you explicitly state otherwise, any contribution intentionally
submitted for inclusion in the work by you, as defined in the Apache-2.0
license, shall be dual licensed as above, without any additional terms
or conditions.

### Who owns it

Shuyi Crew and Shuyi Studio belong to Nick Wentz personally. Their
repository is hosted in the GitHub organization of the company
Ibasho Corp., for convenience only. That doesn't transfer their
ownership, and gives Ibasho Corp. no rights in them beyond those the
licenses above give everyone.

### The name

"Shuyi" is a person's name, and the names Shuyi Crew and Shuyi Studio
are not covered by the licenses above. You're welcome to say your
project is "run with Shuyi Crew". Please give a fork its own name, and
don't present a fork or a product as official.
