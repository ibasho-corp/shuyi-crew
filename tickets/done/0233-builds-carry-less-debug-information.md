---
id: "0233"
title: "A dev build keeps file and line for a backtrace and no more, which halves each worktree's build output and makes a rebuild faster"
type: infra
change: fix
milestone: "0.4.1"
model: opus-5.6 / gpt-6.1-sol
effort: low
status: done
blocked_by: []
nick_input: none
completed: 2026-12-25
---

# 0233 — Builds carry less debug information

## Context

Nick, 2026-12-24: "in general lets optimize the crap out of our process,
both crew itself and building crew [...] one test shouldn't eat 50% CPU
for example. idk what the cutoff should be, just be like that looks
weird, investigate, make optimziations, etc."

The workspace has no `[profile.dev]`, so every program carries full debug
information. `shuyi-crew.exe` is 134 MB in a dev build and 12 MB as
installed, and `xtask` and each test file are programs like it, all linked
again after a change to `shuyi-crew`. Windows Defender reads what is
written, and it held 5 to 20% of the whole machine through every reading.

Measured on 2026-12-24 and 25 on Nick's machine (24 logical processors),
one run each, a command's whole process tree counted by a Windows job
object. Other work kept the machine at 99 to 100% busy all the while, so
CPU seconds are the figure to trust, and wall times are longer than on a
quiet machine.

With `CARGO_PROFILE_DEV_DEBUG=line-tables-only` against today, each in a
target folder of its own, 6 jobs, below normal priority:

| | Today | Line tables |
|---|---|---|
| `target/` after the first build | 6.9 GB | 3.6 GB |
| its programs | 4.9 GB | 2.3 GB |
| `shuyi-crew.exe` | 134 MB | 53 MB |
| a rebuild after a change to `lib.rs`: CPU | 74 s | 64 s |
| the same: wall | 46 s | 28 s |
| Defender's CPU meanwhile | 218 s | 109 s |

Defender's figure is the whole machine's, other work included, so its
halving is a sign and no proof. `target/`'s two sizes were taken after
one rebuild each. The first build with line tables took 358 s of CPU;
today's wasn't captured. Over some 60 to 110 starts of each, a
program's size showed no effect on how long a start takes; the noise was
large.

A panic's backtrace keeps its files and lines. A debugger loses the
values of variables, which nobody here uses; the variable
`CARGO_PROFILE_DEV_DEBUG=full` brings them back for one build.

## Nick input

None.

## Scope

**Touches:** `Cargo.toml`, `xtask/tests/workflows.rs`

**In:**
- `[profile.dev] debug = "line-tables-only"` in the workspace's
  `Cargo.toml`, with a comment that says how to get the rest back. The
  test profile inherits it.
- A test that fails when the setting is gone.
- One more try, kept only if a rebuild gets measurably cheaper:
  `[profile.dev.package."*"] debug = false`, for the dependencies.

**Out (do not do):**
- `opt-level`: not measured. The installed program is older than this
  repository's `shuyi-crew.ron` and couldn't run here to compare, and an
  optimized `shuyi-crew` makes each rebuild dearer.
- Another linker, or joining the test files into one program.
- `sccache`: it stores neither programs nor incremental builds, which are
  what a rebuild here is made of.

## Implementation steps

1. The setting; the table above again, on a machine as quiet as can be
   had; then the dependencies' try.

## Acceptance criteria

- [x] The programs under a fresh `target/` take at most 2.5 GB (4.9
      today).
- [x] A test that panics with `RUST_BACKTRACE=1` still names the file and
      line.
- [x] The notes have the table for what was kept and what was tried.
- [x] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- The setting is there.

## Completion notes

Both settings are in the workspace's `Cargo.toml`: line tables for our own
code, and, kept after the try, nothing for the dependencies. One test in
`xtask/tests/workflows.rs` fails when either is gone.

Measured on 2026-12-25 on Nick's machine, 6 jobs, below normal priority,
with other work keeping it 59 to 100% busy. Each setting had a target
folder of its own, built with `cargo test --workspace --no-run`; a rebuild
follows a new function in `shuyi-crew`'s `lib.rs`. CPU is the command's
whole process tree, by a Windows job object. Sizes are in units of 10^9
bytes for the programs and 2^30 for `target/`. "Full" is the state before
this ticket.

| | Full | Line tables | Line tables, dependencies none (kept) |
|---|---|---|---|
| `target/` after the first build | 6.7 GB | 3.5 GB | 3.0 GB |
| its programs | 5.4 GB | 2.4 GB | 1.8 GB |
| `shuyi-crew.exe` | 141 MB | 56 MB | 52 MB |
| the first build: CPU (one run) | 391 s | 368 s | 338 s |
| the same: wall | 105 s | 116 s | 94 s |
| a rebuild: CPU, mean of rounds 1 to 3 | 66.8 s | 61.0 s | 56.4 s |
| a rebuild: CPU, mean of rounds 4 to 9 | not run | 63.1 s | 59.8 s |
| a rebuild: wall, mean of all its rounds | 17.2 s | 21.1 s | 18.2 s |
| Defender's CPU in a rebuild, the same mean | 35 s | 39 s | 30 s |

- **The dependencies' try is kept.** Rounds 1 to 3 differed by less than
  the noise, so six more pairs of the two ran, the order swapped each
  time, with the bar set before them: cheaper in 5 of 6 pairs and by 3% on
  average. It was cheaper in all six, by 5%.
- **No gain in wall time or in Defender's CPU was shown for a rebuild.**
  Both are the busy machine's noise: single rebuilds took 12 to 44 s. The
  Context's 28 s against 46 s didn't repeat. The sizes and the CPU did.
- **What it costs:** a dependency's own frames in a backtrace name the
  function without its file and line. A test made to panic with
  `RUST_BACKTRACE=1` named both for each frame of ours.
  `Cargo.toml` says how to get each kind of debug information back.

Coordinated: told 0097, 0158 and 0224 before the first edit; none
overlaps.
Coordinated: 3752 (its start in the journal has no session handle)
unreachable.

Follow-ups: none
