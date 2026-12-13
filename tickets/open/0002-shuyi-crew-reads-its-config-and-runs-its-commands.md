---
id: "0002"
title: "Shuyi Crew reads shuyi-crew.ron and runs its commands, and a nightly CI job plans Shuyi Engine's main through the engine's profile"
type: feature
milestone: First release
model: opus-5.5 / gpt-6.1-sol
effort: high
status: todo
blocked_by: []
nick_input: none
completed:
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
- `shuyi-crew cap` takes the file's `session` need in place of
  `SessionNeed::DEFAULT` (`crates/shuyi-crew/src/main.rs`, from 0003),
  through `SessionNeed::new`, and `checks` get `{jobs}` filled by
  `cap::with_jobs`.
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

- [ ] A project without `shuyi-crew.ron` exits 0 and does nothing.
- [ ] A bad file names the field that's wrong.
- [ ] The nightly job's manual run passes on Shuyi Engine's `main`
      (link in the completion notes).
- [ ] `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` and `cargo deny check` pass.

## Tests required

- Unit: the reader, on each field's error.
- Integration: each subcommand on a fake project in a temporary folder.

## Completion notes

*(Filled in by the session that completes the ticket: what was done,
deviations, notes for Nick, and always a `Follow-ups:` line naming the
tickets it leaves or saying `Follow-ups: none`. A `bug` adds a `Guard:`
line: what now fails if the problem comes back, or `Guard: none, <why>`.
A criterion that wasn't done stays unticked, `- [ ] ~~…~~ (not done:
moved to NNNN)` or `(not done: dropped, <why>)`.)*
