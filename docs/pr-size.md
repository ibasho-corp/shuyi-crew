# A pull request's size: `shuyi-crew pr-size`

`shuyi-crew pr-size` counts the lines a branch adds and removes, and holds
them to the limits its project names (ticket 0273). The tool is one; the
numbers and the lists are each project's own, in the `pr_size` section of
its [`shuyi-crew.ron`](shuyi-crew-ron.md). Without that section it says so
in one line and exits 0.

```text
shuyi-crew pr-size [--base <rev>] [--title <title>] [--branch <branch>]
                   [--strict] [--json]
```

## What it counts

The lines added and removed, together, from the commit where the branch left
its base to the worktree as it is: what is committed, staged, only changed,
and the files git doesn't track yet and doesn't ignore. The base is
`origin/<land.main>` as last fetched, or `--base`. During a merge, what the
merge brings from the base isn't counted. A renamed file is its new path, a
binary file is left out.

**Every number is git's own** (`git diff --numstat`, `--color-moved`, `git
check-attr`). Shuyi Crew opens no file to count it: one git doesn't track is
counted by git too, through a copy of the index that goes afterwards. The
worktree and its index stay as they were. The one thing read is the `Size:`
line of a ticket, below.

## The settings

```ron
pr_size: Some((
    warn: Some(1000),
    limit: Some(1500),
    over_limit: NeedsReason,
    left_out: ["**/*.snap", "**/golden/**", "**/Cargo.lock"],
    generated: true,
    apart: ["tickets/**"],
    moved_once: true,
    exempt: ["dependabot/**"],
    kinds: {"tests": ["**/tests/**"], "docs": ["docs/**", "**/*.md"]},
)),
```

| Setting | Left out | What it does |
| --- | --- | --- |
| `warn` | none | past this many counted lines, a warning |
| `limit` | none | past this many, what `over_limit` says; never below `warn` |
| `over_limit` | `Warn` | `Warn`: a warning. `NeedsReason`: a failure with `--strict`, unless the ticket says why; it needs a `tickets` section |
| `left_out` | empty | files not counted |
| `generated` | `false` | files that `.gitattributes` marks `linguist-generated` aren't counted either |
| `apart` | empty | files counted apart, so they are shown and not held to the limits |
| `moved_once` | `false` | a block of lines moved, in one file or to another, re-indented or not, counts once: its removed side isn't counted. One moved to a file that isn't counted counts where it left. In a change of so many files that git can't be given their names, both sides count |
| `exempt` | empty | branches with no limit |
| `kinds` | empty | the kinds the counted lines are shown by; a file is of the first that names it, as written, and `other` where none does |

Files and branches are named by globs: `*` is anything within a folder,
`**` any folders. With no number the command only reports.

**A pull request with no limit** is one from an `exempt` branch, or one that
only writes tickets or has no ticket, by the kinds of `tickets.pull_requests`
([`tickets.md`](tickets.md)). Its title says its kind, else its branch. With
neither, one that changes nothing but `ticket_paths` only writes tickets.

**The reason.** With `NeedsReason`, a pull request past the limit passes when
the ticket it finishes (in `done/`, and not there on the base) has this line
in its completion notes, the number within a tenth of the count, and why in
three words or more:

```text
Size: 1612 counted lines, one generated table that has to land whole
```

## What it answers

```text
1,612 counted lines, added and removed, since 1a2b3c4d5e
  by kind: tests 700, docs 112, other 800
  not in that: left out 310, counted apart 45
      640  crates/a/tests/big.rs
      ...
warning: 1,612 counted lines are past the limit of a pull request, 1,500, and ...
```

It shows the five largest files. It exits 1 only with `--strict`, which a
project's CI passes: for a pull request past a limit that needs a reason and
has none (`error:` in place of `warning:`), and for one that can't be
measured. Without `--strict` both are a line, and it exits 0. What can't be
measured (no `origin`, a broken repository) is one line on standard error.

`--json` prints one object: `schema` (`shuyi-crew/pr-size/v1`), `from`,
`counted`, `left_out`, `apart`, `moved`, `kinds`, `largest` (`path` and
`lines`), `warn`, `limit`, `level` (`under`, `warn` or `over`), `no_limit`
(why, or null) and `problem` (the warning or the error, or null).

## Told before the commit

In a project with a `pr_size` section, Shuyi Studio's hook adds one line of
context for the session to the `git commit` or `git push` that takes the
branch past `warn` or `limit` ([`studio-hooks.md`](studio-hooks.md)).

- It is said once, at the call that crosses the number, not at the next. A
  commit is measured against the commit before it, a push against what
  `origin` has of the branch.
- A commit is measured as it would be recorded: the index, with what the
  command's own `git add`s, `-a` and named paths put in it.
- Only plain commands are foretold: `git add`s, then one commit, one push of
  the branch checked out under its own name, or both. Before any other (a
  `git switch`, `git rm` or `git reset` in the same command, `git add -p`,
  `--only`, a variable, a second commit, `HEAD:other`), or where
  `remote.<name>.push` or `push.default` may send something else, it says nothing:
  `shuyi-crew pr-size` and CI count the commits themselves.
- The worktree is the one the call names, by its `cd` and `-C`.
- It never refuses a call and says nothing to the user. What can't be
  measured, or not within 10 seconds, says nothing: the commit's claim is
  made first, and answers as it does without the section.
- On the project's main branch, and for a pull request with no limit by its
  branch, it says nothing.
