# `shuyi-crew.ron`: how Shuyi Crew reaches a project

Shuyi Crew knows no project (`AGENTS.md`, rule 4). A project tells it,
in one file at its root, `shuyi-crew.ron`, which of its own commands
answer Shuyi Crew's questions. Without the file, Shuyi Crew does
nothing there, and Shuyi Studio's hooks exit 0 (rule 6).

`shuyi-crew` reads it from the current folder, the project's root
(ticket 0002). With no `shuyi-crew.ron` there, every subcommand says so
on standard error and exits 0, doing nothing.

## The schema, version 1

```ron
(
    version: 1,
    commands: (
        // Lists the work items ready to start, one a line, its id first.
        items: String,
        // A work item's footprint, as JSON: the files and shared
        // resources it is expected to change. `{id}` is the item.
        footprint: String,
        // Which items may run together, as JSON. `{ids}` is the items,
        // separated by spaces.
        conflicts: String,
        // The doubts about the items' dependencies, warnings only.
        doubts: Option<String>,
        // A new id, reserved for the branch it runs on. `{block}` is the
        // block the id is taken from.
        new_id: Option<String>,
        // The checks a branch passes before it lands; exit 0 is a pass.
        checks: [String],
    ),
)
```

What the program checks when it reads the file:

- `version` is `1`; no other field than these, at either level.
- Every command is a string that isn't blank; `checks` may be `[]`.
- `footprint` has `{id}`, `conflicts` has `{ids}`, and `new_id`, when
  given, has `{block}`.
- `doubts` and `new_id` are written `Some("...")` or `None`, or left out.

A bad file is an error (exit 1) that starts with the field that is
wrong, then says where and why:

```text
shuyi-crew: shuyi-crew.ron: commands.footprint: 5:20-5:21: Expected string
shuyi-crew: shuyi-crew.ron: commands.conflicts: has no `{ids}` placeholder
shuyi-crew: shuyi-crew.ron: commands.checks[1]: is empty: a command is needed
```

## Running the commands

Each command is run in the project's root by the platform's shell
(`sh -c` on Linux and macOS, `cmd /D /S /C` on Windows), with its
placeholders replaced. Shuyi Crew reads only its exit code and its
standard output; standard error is shown, never parsed. An exit other
than 0 is an error naming the command's field and line.

An id is letters, digits, `.`, `_` and `-`, so a placeholder never needs
quoting in a shell. An id given to `shuyi-crew` that isn't one is bad
usage (exit 2); a line of `items` whose id isn't one is an error.

| Subcommand | Runs | Reads its output as | Prints |
|---|---|---|---|
| `shuyi-crew items` | `items` | the lines up to the first blank line after the first item, each an item: its first word the id, the rest a description | each item, its id first, then two spaces and the rest |
| `shuyi-crew footprint <id>` | `footprint`, `{id}` the id | JSON | the JSON, pretty |
| `shuyi-crew conflicts <id>...` | `conflicts`, `{ids}` the ids | JSON | the JSON, pretty |
| `shuyi-crew checks` | each of `checks`, its output shown | exit codes only | `pass  <line>` or `fail  <line>  (exited with N)` for each; exit 1 when one failed |

Output that isn't JSON where JSON is read is an error naming the
command. Shuyi Crew doesn't interpret the JSON yet: the planner (3701
onward) does. `doubts` and `new_id` are read and checked, and no
subcommand runs them yet.

## Example: Shuyi Engine's profile

Shuyi Engine's commands, as they are on its `main` today
(2026-12-12). Its items are `tickets/open/` (`cargo xtask tickets
ready` lists the ready ones). The engine keeps no `shuyi-crew.ron`:
this profile is
[`profiles/shuyi-engine.ron`](profiles/shuyi-engine.ron), which the
nightly job `engine-profile.yml` writes into a checkout of the engine's
`main` and runs `items`, `footprint` and `conflicts` on, so a change to
the engine's commands shows here first, red in Shuyi Crew's CI only. A
test keeps the block below and that file the same.

```ron
(
    version: 1,
    commands: (
        items: "cargo xtask tickets ready",
        footprint: "cargo xtask tickets footprint {id} --json",
        conflicts: "cargo xtask tickets conflicts {ids} --json",
        doubts: Some("cargo xtask tickets doubt --json"),
        new_id: Some("cargo xtask next-id ticket {block}"),
        checks: ["cargo xtask gates --fast"],
    ),
)
```

The engine's `tickets ready` prints `No ticket is ready.` when none is,
which Shuyi Crew reads as an item `No`; its `tickets conflicts` needs
two ids or more.
