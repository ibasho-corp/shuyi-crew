# The checks before a push: `shuyi-crew gates`

`shuyi-crew gates` runs a project's own list of checks before a push, one
after another, and stops at the first that fails (ticket 0275). The tool is
one; the list is each project's own, in the `gates` section of its
[`shuyi-crew.ron`](shuyi-crew-ron.md). Without that section it says so in one
line and exits 0.

```text
shuyi-crew gates [--fast] [--push] [--all] [--base <rev>]
shuyi-crew gates <name>...
shuyi-crew gates --list
```

| Call | What runs |
| --- | --- |
| `gates` | every check but those for a push alone, less those the changes can't affect |
| `--fast` | of these, only the ones marked `fast` |
| `--push` | those for a push alone too |
| `--all` | nothing is skipped for what changed |
| `<name>...` | these alone, whatever changed, in the list's order |
| `--list` | nothing: it prints the list |

`--fast`, `--push`, `--all` and `--base` go together.

## The list

```ron
gates: Some((
    groups: Some("bash scripts/changed-groups.sh"),
    list: [
        (name: "fmt", run: ["cargo fmt --all --check"], fast: true, job: Some("lint"),
         hint: Some("run `cargo fmt --all`")),
        (name: "push-guard", run: ["cargo xtask push-guard"], fast: true, on: Push),
        (name: "docs", run: ["npm run lint"], dir: Some("site"), env: {"CI": "1"},
         when: Paths(["site/**", "**/*.md"])),
        (name: "tests", run: ["cargo nextest run"], when: Groups(["code"]), job: Some("test")),
        (name: "sound", ci_only: Some("needs the runner's sound device"), job: Some("sound")),
    ],
)),
```

The checks run in the order they are written, so write the fast ones first.

| Field | Left out | What it is |
| --- | --- | --- |
| `name` | needed | letters, digits, `.`, `_` and `-`; given once |
| `run` | needed, or `ci_only` | its steps, each a command line, run as every other command of the file ([*Running the commands*](shuyi-crew-ron.md#running-the-commands)); the first that fails fails the check |
| `ci_only` | none | in place of `run`: why only CI runs it, so it is listed and never run |
| `fast` | `false` | `--fast` runs it |
| `on` | `Any` | `Push`: only a run with `--push`, or its name, runs it |
| `when` | `Always` | `Paths([...])`: globs of the paths it is for. `Groups([...])`: the groups it is for, by the `groups` command |
| `job` | none | the CI job it stands for, shown beside it |
| `hint` | none | what to do when it fails |
| `dir` | the root | the folder its steps run in, inside the project, with `/` |
| `env` | empty | environment variables for its steps |

In a glob `*` is anything within a folder, `**` any folders.

## What changed

What the branch's commits change since it left the base, and what the
worktree changes besides, files git doesn't track yet included. The base is
`origin/<land.main>` as last fetched, or `--base`. A renamed file counts by
both of its paths, and a submodule's new commit by its folder. Paths are from
the project's root; where that is a folder of its repository, one outside it
is from the repository's.

`groups` is for a project whose CI already sorts paths into groups by a script
of its own. It is given the changed paths on its standard input, one a line,
and prints the groups they are in, separated by spaces or lines; nothing where
they are in none. It runs only when a check that may run has `Groups`. Shuyi
Crew reads no CI file to learn a project's rules.

**In doubt a check runs.** With no base, or a `groups` command that fails or
names a group no check has, nothing is skipped for what changed, and the first
line says why.

## What it prints

A table on standard output, to paste into the pull request: each check as
passed, failed, skipped and why, only in CI and why, or not run, as an earlier
one failed. After a failure, which command failed and how, the check's `hint`,
and the names of those not run. What the checks print goes to standard error.

It exits 1 when a check fails or a name is no check's, 2 for a flag it doesn't
know, and 0 otherwise.

Each step takes this session's share of the machine, as `shuyi-crew run` gives
one ([*A build's share of the
machine*](shuyi-crew-ron.md#a-builds-share-of-the-machine)), and has
`deadlines.checks_secs`. Inside `shuyi-crew run`, `checks` or `land` it has the
share that one was given.

## In `checks`, in `land` and before a push

`shuyi-crew checks` and `land` know nothing of the list: they run the command
lines `commands.checks` and `land.checks` name. A project that wants its list
there names `shuyi-crew gates --fast`. In a landing the list is that of the
main the item lands on, as all that judges an item is
([`land.md`](land.md#the-targets-shuyi-crewron-judges-the-item)), so no branch
loosens its own.

Shuyi Crew installs no git hook, as a clone's settings are its owner's. For a
project's own `pre-push` hook these two lines are enough. The first lets the
push through where `shuyi-crew` isn't installed; the second drops the
variables git gives a hook, which would lead a check's own git calls
elsewhere astray:

```sh
#!/bin/sh
command -v shuyi-crew >/dev/null 2>&1 || exit 0
unset $(git rev-parse --local-env-vars); exec shuyi-crew gates --fast --push
```
