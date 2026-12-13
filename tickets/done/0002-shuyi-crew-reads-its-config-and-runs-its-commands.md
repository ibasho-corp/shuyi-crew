---
id: "0002"
title: "Shuyi Crew reads shuyi-crew.ron and runs its commands, and a nightly CI job plans Shuyi Engine's main through the engine's profile"
type: feature
milestone: First release
model: opus-5.5 / gpt-6.1-sol
effort: high
status: done
blocked_by: []
nick_input: none
completed: 2026-12-12
---

# 0002 — Shuyi Crew reads `shuyi-crew.ron` and runs its commands

## Context

Shuyi Crew reaches a project only through the commands its
`shuyi-crew.ron` names (`AGENTS.md`, rule 4). The seed wrote the file's
first schema, with Shuyi Engine's profile as its example
([`docs/shuyi-crew-ron.md`](../../docs/shuyi-crew-ron.md)); nothing
reads it yet. This ticket makes the program read it and run each
command, and proves it on the engine every night, so a change to the
engine's commands or their JSON shows here first, as a red job in Shuyi
Crew's CI and nowhere in the engine's (Shuyi Engine's decision of
2026-12-03: the engine never waits on Shuyi Crew).

## Nick input

None.

## Scope

**In:**
- `shuyi-crew` reads `shuyi-crew.ron` from a project's root (`serde`
  and `ron`, both permissive): the schema of the docs page, with a clear
  error naming the field for a bad file, and "no `shuyi-crew.ron`
  here" (exit 0, nothing done) for a project without one.
- `shuyi-crew items`, `footprint <id>`, `conflicts <id>...` and
  `checks`: each runs the project's command in its root, replaces the
  placeholders, and prints the command's output, parsed where the schema
  says JSON (an output that doesn't parse is an error naming the
  command).
- A nightly scheduled workflow, `engine-profile.yml`: it checks out
  `ibasho-corp/shuyi-engine`'s `main`, writes the docs page's profile as
  its `shuyi-crew.ron` (the engine keeps none), and runs `items`, then
  `footprint` and `conflicts` on the first ready items. Red only here.
- The docs page updated to what the program reads.

**Out (do not do):**
- Planning (the planner is the moved tickets, 3701 onward), claims or
  starting agents.
- A `shuyi-crew.ron` in Shuyi Engine: the engine adds one only by a
  ticket of its own.
- Parsing any of the project's files (rule 4): only the commands'
  output.

## Implementation steps

1. The config type and its reader, with tests over good and bad files.
2. The command runner: placeholders, the platform's shell, exit codes,
   JSON parsing; tests with a fake project whose commands are `echo`s.
3. The subcommands.
4. The nightly workflow, pinned actions, and one manual run of it
   (`workflow_dispatch`) linked in the completion notes.

## Acceptance criteria

- [x] A project without `shuyi-crew.ron` exits 0 and does nothing.
- [x] A bad file names the field that's wrong.
- [x] The nightly job's manual run passes on Shuyi Engine's `main`
      (link in the completion notes).
- [x] `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` and `cargo deny check` pass.

## Tests required

- Unit: the reader, on each field's error.
- Integration: each subcommand on a fake project in a temporary folder.

## Completion notes

Done. `shuyi-crew` reads `shuyi-crew.ron` from the current folder
(`crates/shuyi-crew/src/config.rs`: serde, `ron` and
`serde_path_to_error`, so every error starts with the field's path, as
`commands.checks[1]`). It also checks the version, blank commands and
each command's placeholder (`{id}`, `{ids}`, `{block}`).
`src/run.rs` runs a command by `sh -c` or `cmd /D /S /C` in the root,
standard error passed through, and reads its exit code and output.
`items`, `footprint <id>`, `conflicts <id>...` and `checks` are in
`main.rs`. Without the file every subcommand exits 0 and does nothing.
Unit tests cover each field's error, and `tests/project.rs` runs each
subcommand on a fake project, under `cmd` on Windows and `sh` on Linux and macOS in CI.

The nightly job `.github/workflows/engine-profile.yml` checks out Shuyi
Engine's `main`, writes the profile as its `shuyi-crew.ron` and runs
`items`, then `footprint` on the first three items and `conflicts` on
them together. Manual run, passing on the engine's `main` at 72df117:
https://github.com/ibasho-corp/shuyi-crew/actions/runs/49052600071

Deviations:
- The profile is a file of its own, `docs/profiles/shuyi-engine.ron`,
  which the job copies. A unit test checks that the docs page's example
  block is that file, and that it reads.
- The job also runs on a PR that changes it or the profile. A
  `workflow_dispatch` works only for a workflow GitHub already knows,
  and a new file on a branch is known only once some event has run it.
- An id is letters, digits, `.`, `_` and `-`, so a placeholder never
  needs shell quoting: another id given on the command line is bad usage
  (exit 2), and another in `items`' output is an error.
- `items` reads up to the first blank line after the first item (the
  engine prints its game-waiting tickets after one), and prints each item
  as `id  rest`.
- `doubts` and `new_id` are read and checked; no subcommand runs them
  yet (the ticket asked for none).

Follow-ups: 0008 (the engine's `No ticket is ready.` is read as an item
`No`, so the nightly job would go red on a day with no ready ticket).
