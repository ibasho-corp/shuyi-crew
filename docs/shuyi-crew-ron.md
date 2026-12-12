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
        checks: [String],
    ),
)
```

Each command is run in the project's root, by the platform's shell, with
its placeholders replaced. Shuyi Crew reads only its exit code and its
standard output; standard error is shown, never parsed.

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
