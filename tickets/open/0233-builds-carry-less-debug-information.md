---
id: "0233"
title: "A dev build keeps file and line for a backtrace and no more, which halves each worktree's build output and makes a rebuild faster"
type: infra
change: fix
milestone: "0.4.1"
model: opus-5.6 / gpt-6.1-sol
effort: low
status: in-progress
blocked_by: []
nick_input: none
completed:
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

- [ ] The programs under a fresh `target/` take at most 2.5 GB (4.9
      today).
- [ ] A test that panics with `RUST_BACKTRACE=1` still names the file and
      line.
- [ ] The notes have the table for what was kept and what was tried.
- [ ] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- The setting is there.

## Completion notes

*(Filled in by the session that completes the ticket.)*
