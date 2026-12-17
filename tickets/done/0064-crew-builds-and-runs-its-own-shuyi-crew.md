---
id: "0064"
title: "Shuyi Crew runs on its own repository: `cargo xtask crew` builds this repository's own `shuyi-crew` and prints its path, and `AGENTS.md` and the skills tell a session to use it"
type: infra
milestone: First release
model: sonnet-5 / gpt-6.1-terra
effort: medium
status: done
blocked_by: []
nick_input: none
completed: 2026-12-17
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

- [x] `cargo xtask crew` prints one path, and `<path> --help` runs.
- [x] `cargo xtask crew --run status` runs `shuyi-crew status` here and exits with its code.
- [x] `AGENTS.md` and the skills say to run Crew's commands this way.
- [x] `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo nextest run --workspace`, `cargo test --workspace --doc`, `cargo deny check` and `cargo xtask ticket-lint` pass.

## Tests required

- Unit: argument parsing and the stdout contract (one line).
- Integration: build in a temp workspace and run `--help`.

## Completion notes

`cargo xtask crew [--run <args>...]` (`xtask/src/crew.rs`) runs `cargo
build --locked -p shuyi-crew --bin shuyi-crew` in this checkout with the
cargo that runs xtask, and prints the program's absolute path, one line;
`--run` runs it instead and exits with its code (1 for a code no exit
status carries). Cargo's progress and diagnostics go to standard error.
The path is read from cargo's `--message-format=json-render-diagnostics`
messages rather than built from `target/debug`, so a `CARGO_TARGET_DIR`
or `build.target-dir` is followed. `AGENTS.md` (*Environment*), `work-ticket`
and `conduct` each say in one line that `shuyi-crew <args>` is run this
way. Checked by hand here: the printed path's `--help` runs, and `--run
status` and `--run` of an unknown command exit with the program's own
code (0 and 2). The tests build a fixture workspace (a `shuyi-crew`
package of a few lines), not this repository's, so they stay fast.
On the full run here, three `shuyi-crew` timing tests (`deadline`,
`land`) failed on a machine loaded by other sessions and passed when
rerun alone; this change doesn't touch that crate (0070's subject).

Follow-ups: none.
