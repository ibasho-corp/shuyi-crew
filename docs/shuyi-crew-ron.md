# `shuyi-crew.ron`: how Shuyi Crew reaches a project

Shuyi Crew knows no project (`AGENTS.md`, rule 4). A project tells it,
in one file at its root, `shuyi-crew.ron`, which of its own commands
answer Shuyi Crew's questions. Without the file, Shuyi Crew does
nothing there, and Shuyi Studio's hooks exit 0 (rule 6).

Nothing reads the file yet: ticket 0002 does. This page is its first
schema, and 0002 may change it.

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
        // `{jobs}`, if present, is the cores this session's build may use.
        checks: [String],
    ),
    // What one building session needs; the default when absent.
    session: Option<(
        cores: u32,       // logical cores, default 2
        memory_mib: u64,  // memory, default 4096
        disk_mib: u64,    // disk for a worktree and its build, default 10240
    )>,
)
```

Each command is run in the project's root, by the platform's shell, with
its placeholders replaced. Shuyi Crew reads only its exit code and its
standard output; standard error is shown, never parsed.

## A run's cap and `session`

A run starts at most as many building sessions at once as the machine
fits: its logical cores, its free memory and the free disk on the
worktrees' volume, each divided by what `session` says one session needs
(each at least 1), and the lowest of the three. The user's agent count
caps it again (`shuyi-crew cap --agents <n>` prints both and why). With
more than one session building, each gets the machine's cores divided
among them, as `{jobs}` in its `checks` commands: a Rust project writes
`cargo build --jobs {jobs}` so ten builds don't each claim every core.
A command without `{jobs}` runs as written.

## Example: Shuyi Engine's profile

Shuyi Engine's commands, as they are on its `main` today
(2026-12-11). Its items are `tickets/open/` (`cargo xtask tickets
ready` lists the ready ones).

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
