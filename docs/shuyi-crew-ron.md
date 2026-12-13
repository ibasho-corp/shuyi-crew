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
        // The line `items` prints when no item is ready.
        items_none: Option<String>,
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
        // The resources some paths write, as JSON. The paths come on its
        // standard input, one a line.
        resources: Option<String>,
        // The checks a branch passes before it lands; exit 0 is a pass.
        // `{jobs}`, if present, is the cores this session's build may use.
        checks: [String],
    ),
    // What one building session needs; the default when absent. A
    // field left out is its default.
    session: Option<(
        cores: u32,       // logical cores, default 2
        memory_mib: u64,  // memory, default 4096
        disk_mib: u64,    // disk for a worktree and its build, default 10240
    )>,
)
```

What the program checks when it reads the file:

- `version` is `1`; no other field than these, at any level.
- Every command is a string that isn't blank; `checks` may be `[]`.
- `footprint` has `{id}`, `conflicts` has `{ids}`, and `new_id`, when
  given, has `{block}`.
- `items_none`, when given, isn't blank.
- `session`'s fields, when given, are at least 1.
- `items_none`, `doubts`, `new_id`, `resources` and `session` are written
  `Some(...)` or `None`, or left out: `session: Some((cores: 4,
  memory_mib: 8192))`.

A bad file is an error (exit 1) that starts with the field that is
wrong, then says where and why:

```text
shuyi-crew: shuyi-crew.ron: commands.footprint: 5:20-5:21: Expected string
shuyi-crew: shuyi-crew.ron: commands.conflicts: has no `{ids}` placeholder
shuyi-crew: shuyi-crew.ron: commands.checks[1]: is empty: a command is needed
shuyi-crew: shuyi-crew.ron: session.memory_mib: is 0; a session needs at least 1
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
| `shuyi-crew items` | `items` | the lines up to the first blank line after the first item, each an item: its first word the id, the rest a description; an output whose only non-blank line is `items_none` (trimmed) is no item | each item, its id first, then two spaces and the rest; nothing, exit 0, when there is none |
| `shuyi-crew footprint <id>` | `footprint`, `{id}` the id | JSON | the JSON, pretty |
| `shuyi-crew conflicts <id>...` | `conflicts`, `{ids}` the ids | JSON | the JSON, pretty |
| `shuyi-crew claim --staged`, `claim <path>...` | `resources`, the paths on its standard input, one a line | JSON: `{"resources": [{"id": "rules", "exclusive": true, "paths": ["rules.txt"]}]}`; `exclusive` and `paths` may be left out (`false`, none) | `claimed  <resource>` for each new claim, or the refusal; [`live-state.md`](live-state.md) |
| `shuyi-crew checks` | each of `checks`, `{jobs}` the machine's cores (one session builds), its output shown | exit codes only | `pass  <line>` or `fail  <line>  (exited with N)` for each; exit 1 when one failed |

Output that isn't JSON where JSON is read is an error naming the
command. Shuyi Crew doesn't interpret the JSON yet: the planner (3701
onward) does. `doubts` and `new_id` are read and checked, and no
subcommand runs them yet. Without a `resources` command, each path is
its own resource and none is exclusive, so a claim is never refused.

## A run's cap and `session`

A run starts at most as many building sessions at once as the machine
fits: its logical cores, its free memory and the free disk on the
worktrees' volume, each divided by what `session` says one session needs
(each at least 1), and the lowest of the three. The user's agent count
caps it again (`shuyi-crew cap --agents <n>` prints both and why, and
whose need it used: the `shuyi-crew.ron` in the current folder's, or the
default when there is no file or it sets no `session`). With more than
one session building, each gets the machine's cores divided among them,
as `{jobs}` in its `checks` commands: a Rust project writes `cargo build
--jobs {jobs}` so ten builds don't each claim every core. Until a run
exists, `shuyi-crew checks` is one session's: `{jobs}` is all the
cores. A command without `{jobs}` runs as written.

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
        items_none: Some("No ticket is ready."),
        footprint: "cargo xtask tickets footprint {id} --json",
        conflicts: "cargo xtask tickets conflicts {ids} --json",
        doubts: Some("cargo xtask tickets doubt --json"),
        new_id: Some("cargo xtask next-id ticket {block}"),
        checks: ["cargo xtask gates --fast"],
    ),
)
```

The engine's `tickets ready` prints `No ticket is ready.` when none is:
its `items_none` (ticket 0008), so that day lists no item, and the
nightly job says so in a notice and runs neither `footprint` nor
`conflicts`. Its `tickets conflicts` needs two ids or more.
