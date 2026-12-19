# shuyi-crew

**Shuyi Crew** runs many coding-agent sessions on one repository's
tickets at once: one chat runs several tickets together, each on its own
branch, none on another's files, and lands each that passes the
project's own checks.

It knows no language, framework or engine. A project is reached only
through the commands its `shuyi-crew.ron` names
([the format](https://github.com/ibasho-corp/shuyi-crew/blob/main/docs/shuyi-crew-ron.md)),
and their output.

In Claude Code, install Shuyi Studio, its pane and hooks, and press
*Install Shuyi Crew* in the band above the prompt: it installs this
program at the plugin's version
([Shuyi Studio](https://github.com/ibasho-corp/shuyi-crew/tree/main/studio)).
Without it:

```sh
cargo install shuyi-crew --locked
shuyi-crew --help
```

## What it does

- `shuyi-crew plan` says what can run now: the items to run together,
  and each held item with why.
- `shuyi-crew land` is a local merge queue: one item at a time, rebased,
  checked through the project's commands, then pushed or merged.
- `shuyi-crew status` rebuilds a chat's working memory in one budgeted
  answer, and `shuyi-crew context <item>` gives a worker what its item
  needs.
- `shuyi-crew id new` gives a project's next id and reserves it, so
  parallel sessions never take the same one.
- `shuyi-crew announce` picks the sessions to tell what an item starts
  on and writes their messages, and `announce --step` prints the step a
  project's skill follows to do it.
- The live state every worktree of a clone shares (a journal, claims and
  a watcher) is kept under `refs/shuyi-crew/*` and
  `<git common dir>/shuyi-crew/`.

The planner is its own crate,
[`shuyi-crew-plan`](https://crates.io/crates/shuyi-crew-plan): pure,
`no_std`, with no I/O, no clock and no floats.

The documentation, the tickets and the changelog are in the repository:
<https://github.com/ibasho-corp/shuyi-crew>.

## License

Licensed under either of Apache License, Version 2.0 or MIT license, at
your option. "Shuyi" is a person's name, and the name Shuyi Crew is not
covered by those licenses: please give a fork its own name.
