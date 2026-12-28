---
id: "0229"
title: "A command that builds or tests runs through `shuyi-crew run`: on its share of the cores, below the priority of the person's own programs, so four workers never each take the whole machine"
type: feature
milestone: "0.4.0"
model: opus-5.6 / gpt-6.1-sol
effort: high
status: done
blocked_by: []
nick_input: none
completed: 2026-12-26
---

# 0229 — A worker's builds take their share of the machine

## Context

Nick, 2026-12-24: "in general lets optimize the crap out of our process,
both crew itself and building crew [...] one test shouldn't eat 50% CPU
for example. idk what the cutoff should be, just be like that looks
weird, investigate, make optimziations, etc."

Up to four workers run at once here, and each starts cargo, clippy and
nextest on all 24 threads at normal priority. `shuyi-crew checks` and
`land` replace `{jobs}` with all the cores whatever else runs
(`jobs_per_session(cores, 1)` in `main.rs` and `land.rs`), though
`jobs_per_session` can divide; and no check of this repository's
`shuyi-crew.ron` has a `{jobs}`. While that went on, `shuyi-crew status`
took over 120 s and `land.pr_state` over its 15 s.

Measured on 2026-12-24 and 25 on Nick's machine (24 logical processors),
one run each, a command's whole process tree counted by a Windows job
object. Other work kept the machine at 99 to 100% busy all the while, so
CPU seconds are the figure to trust, and wall times are longer than on a
quiet machine.

| Command | CPU s | Wall s | Processes |
|---|---|---|---|
| clippy, first in a worktree, 6 jobs | 154 | 58 | 180 |
| the same after a change to `shuyi-crew`'s `lib.rs` | 24 | 12 | 62 |
| a rebuild of every target after that change, 6 jobs | 74 | 46 | 221 |
| a sample of the tests (68 of its 70 ended), 6 threads | 93 | 100 | 4372 |

**Low priority alone has a price.** An eighth of the suite at 6 threads
and below normal got 1.5% of the full machine and ended 47 of its 180
tests in 150 s; the sample in the table, at normal priority, got 3.9%.
They are different tests, so this is a sign and no proof. But tests here
have time windows (0070), and a starved one can fail. So the share comes
first, and priority is the project's to set.

A stopgap script of the main chat's (6 threads through
`CARGO_BUILD_JOBS`, `NEXTEST_TEST_THREADS` and `RUST_TEST_THREADS`, and
below normal) has the workers over until this lands.

0212 limits how many landings run project commands at once. This ticket
sets how much of the machine each command takes. Either order.

## Nick input

None.

## Scope

**Touches:** `crates/shuyi-crew/src/share.rs`, `crates/shuyi-crew/src/main.rs`, `crates/shuyi-crew/src/run.rs`, `crates/shuyi-crew/src/land.rs`, `crates/shuyi-crew/src/config.rs`, `crates/shuyi-crew/src/conduct.rs`, `crates/shuyi-crew/tests/share.rs`, `shuyi-crew.ron`, `docs/shuyi-crew-ron.md`, `studio/skills/conduct/references/worker-brief.md`, `.claude/skills/work-ticket/SKILL.md`, `changelog/0229.md`

**In:**
- **`shuyi-crew run -- <command>`** runs any command with its streams and
  its exit code, on this session's share and at the project's priority.
- **The share, in one place:** the cores divided by the runs at work in
  the journal, itself included, never less than 2 (or the cores, if
  fewer). With no other run at work, all the cores. It is read when the
  command starts and not changed after.
- **How a tool hears it is the project's to say** (`AGENTS.md` rule 4):
  `{jobs}` in the command as today, and a new optional
  `session.jobs_env`, the names of environment variables set to the
  share. Here: `CARGO_BUILD_JOBS`, `NEXTEST_TEST_THREADS`,
  `RUST_TEST_THREADS`. A variable the caller has set already stays.
- **`session.priority`**: `Normal` or `BelowNormal`, `BelowNormal` by
  default. On Windows the priority class at the start, which children
  inherit; elsewhere `nice`. No `unsafe`.
- **Every command of the project that builds** (`run::builds`: the checks
  and `land`'s steps) gets both, through the same code.
- **The worker's brief and `work-ticket`** say that a build, a lint or a
  test runs through `shuyi-crew run --`.

**Out (do not do):**
- Rewriting a session's own shell calls in a hook.
- Commands that answer a question (`items`, `land.pr_state`): the
  conductor waits on them.
- Changing a running command's share.
- 0212's slot for landings.

## Implementation steps

1. The share and the settings, then `run`, then the checks and `land`.
2. Before the default is settled, run one same set of tests at both
   priorities while another build fills the machine. If tests fail for
   their time windows only when low, this repository's `shuyi-crew.ron`
   says `Normal`, and the notes say so.

## Acceptance criteria

- [x] With four runs at work on 24 cores, a command under `shuyi-crew run`
      sees 6 in each variable of `session.jobs_env` and in `{jobs}`; with
      none, 24.
- [x] A child of a child of the command has the lower priority, on
      Windows and on Linux.
- [x] The exit code and both output streams are the command's own.
- [x] `checks` and `land`'s building steps go through the same code; a
      test fails when one doesn't.
- [x] Without a journal, or outside a project, `run` still runs the
      command, on all the cores.
- [x] The notes give step 2's result.
- [x] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- The share for 0, 1, 4 and 40 runs, as a pure function.
- `tests/share.rs`: a command that prints its variables and its
  priority, through a second process; the exit code; a set variable kept.

## Completion notes

`shuyi-crew run -- <command>`, `checks` and `land`'s building steps take
one share, read in `share.rs` as the command starts. A `ProjectCommand`
reads it by its field and is the only thing that starts a project's
command, so no caller can leave it out.

**Step 2's result: `BelowNormal` stays, here too.** The same 77 tests with
time windows (`deadline`, `watch`, `hosted`, `wake`), 6 threads, one after
the other on Nick's machine on 2026-12-25, while the other workers built
(load 97 to 100% before the first, 65 to 97% before the second): all
passed at both priorities, in 95 s below normal and 96 s at normal. One
run each, and no build of its own ran beside them: auto mode refused the
script that would have started one, so the load was the other workers'
and wasn't the same for both. It shows no failure, not that none can
happen; `session.priority: Normal` is the way back.

What a reader wouldn't expect:

- `jobs_per_session` itself now gives at least 2 (or the cores, if
  fewer), so `cap`'s `jobs:` line says the same number a build gets.
- `land` takes `jobs_env` and `priority` from the file of the main it
  lands on, as it does its deadlines.
- `harness allowlist` proposes `shuyi-crew run --` only before one of the
  project's checks: `run` starts any program, so an open rule for it would
  allow every call.
- On Windows `run` makes the hard link `land` makes (0209), so a command
  may rebuild the `shuyi-crew` it runs from.
- `run` has no deadline, and 0024's guard names its one wait. On Windows
  it and all it started are one job object (the new, permissive
  dependency `win32job`), so a build ends with the `run` that is stopped,
  also when only that process is; elsewhere `run` becomes the command.
- A `shuyi-crew` built before this refuses a `shuyi-crew.ron` that names
  `jobs_env`, as for each earlier new field (0147, 0220): a worktree that
  is open when this lands merges `origin/main` and runs `cargo xtask crew`
  before its next `land`.
- Touched beyond **Touches:** `cap.rs`, `plan.rs`, `handoff.rs` (exit
  codes past 255), `hosted.rs`, `ready.rs`, `allowlist.rs`, `deadline.rs`,
  `docs/land.md` and `docs/studio-hooks.md`, a few lines each.

Coordinated: 0097 (no shared piece; either lands first, the other merges
main). Told 0168 and 0232; 3752 had no session handle.

Follow-ups: none
