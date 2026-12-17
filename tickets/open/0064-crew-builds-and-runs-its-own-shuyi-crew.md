---
id: "0064"
title: "Shuyi Crew runs on its own repository: `cargo xtask crew` builds this repository's own `shuyi-crew` and prints its path, and `AGENTS.md` and the skills tell a session to use it"
type: infra
milestone: First release
model: sonnet-5 / gpt-6.1-terra
effort: medium
status: in-progress
blocked_by: []
nick_input: none
completed:
---

# 0064 — Crew builds and runs its own `shuyi-crew`

## Context

Nick, 2026-12-15 (`docs/decisions.md`): Shuyi Crew runs on its own
repository; announcing, planning and the journal are core to Crew and
must not exist only in the engine. Today no session here can run
`shuyi-crew`: there is none on PATH and nothing builds one from this
checkout (found by the announce-gap investigation, 2026-12-15).

The engine's `cargo xtask crew` builds the pinned release from its lock
and prints the program's path. Here the program is this workspace's own
`shuyi-crew` bin, built from the session's checkout, so a session
exercises the code it is changing and no release is needed first.

## Nick input

None.

## Scope

**In:**
- `cargo xtask crew`: runs `cargo build --locked -p shuyi-crew --bin
  shuyi-crew` in this checkout (the worktree it is run from) and prints
  the absolute path of the program, one line, nothing else on stdout.
  `--run <args…>` builds, then runs it with the arguments.
- `AGENTS.md` (*Environment*) and `work-ticket`/`conduct`: a session
  runs Crew's commands through `cargo xtask crew`, never a global
  install, so each worktree uses its own build. One line each.
- Windows GNU toolchain: no MSVC.

**Out (do not do):**
- `shuyi-crew.ron` and the `tickets` commands: done by 0022.
- Announcing: 0065 and 0066.
- Installing anything on PATH or editing a user's settings.

## Implementation steps

A suggested plan.

1. `xtask` command, reusing `repository_root()`.
2. The two doc lines.
3. A test on a fixture workspace that the printed path exists and runs.

## Acceptance criteria

- [ ] `cargo xtask crew` prints one path, and `<path> --help` runs.
- [ ] `cargo xtask crew --run status` runs `shuyi-crew status` here and exits with its code.
- [ ] `AGENTS.md` and the skills say to run Crew's commands this way.
- [ ] `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo nextest run --workspace`, `cargo test --workspace --doc`, `cargo deny check` and `cargo xtask ticket-lint` pass.

## Tests required

- Unit: argument parsing and the stdout contract (one line).
- Integration: build in a temp workspace and run `--help`.

## Completion notes
