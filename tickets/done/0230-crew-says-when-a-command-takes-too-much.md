---
id: "0230"
title: "Crew measures the CPU of each command it runs under `shuyi-crew run`, and says in one line when one takes far more than it did before or than its share"
type: feature
milestone: "0.4.0"
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: done
blocked_by: ["0229"]
nick_input: none
completed: 2026-12-26
---

# 0230 — Crew says when a command takes too much

## Context

Nick, 2026-12-24: "in general lets optimize the crap out of our process,
both crew itself and building crew [...] one test shouldn't eat 50% CPU
for example. idk what the cutoff should be, just be like that looks
weird, investigate, make optimziations, etc."

He wants us to notice by ourselves. Nothing does: each figure in 0229,
0231, 0232, 0233 and 0234 was found by hand. The oddest, a `status` that
spent 33 s of CPU, had been there for days, as its answer was right.

0229 gives one place through which every build and test runs. That is
where to measure.

**What sampling misses:** most of a test run is short processes, about 20
to 50 ms of CPU each and thousands of them, so reading a process list
every second counts almost none of it. The figures in these tickets came
from a Windows job object, which keeps the total of processes that ended.
This workspace forbids `unsafe`, so step 1 finds out what can be had.

## Nick input

None.

## Scope

**Touches:** `crates/shuyi-crew/src/share.rs`, `crates/shuyi-crew/src/effort.rs`, `crates/shuyi-crew/src/main.rs`, `crates/shuyi-crew/src/deadline.rs`, `crates/shuyi-crew/tests/share.rs`, `crates/shuyi-crew/Cargo.toml`, `docs/shuyi-crew-ron.md`, `docs/live-state.md`, `Cargo.lock`, `changelog/0230.md`

**In:**
- **After each command under `run`, one row** in a file of the store's
  folder: the command line, CPU seconds, wall seconds, its share. The
  last 20 for each command line, no more. No journal event.
- **One line on standard error when it looks odd**, and nothing
  otherwise: it took more than twice the median of its earlier rows (from
  the fifth on) and more than 60 s of CPU, or it used more than half of
  the machine for over a minute while other runs were at work. The line
  gives the numbers and what they were compared with.
- **It never fails a command** and never stops one: it speaks, the exit
  code stays.
- **`shuyi-crew run --report`** prints the rows by CPU spent, biggest
  first, for whoever looks into it.
- What can't be measured is left out and said once, never guessed.

**Out (do not do):**
- A cutoff that refuses or kills.
- Sending the figures anywhere.
- CPU of what a session runs outside `shuyi-crew run`.
- Windows Defender's share: it can't be told which command caused it.

## Implementation steps

1. Look for a safe way to the total of a process tree, ended processes
   included: on Windows a crate over job objects, on Unix the children's
   usage. Its license is one of `deny.toml`'s. If there is none for a
   system, that system measures the machine's busy share during the
   command, and the row says it did.
2. The rows, then the comparison as a pure function, then the report.

## Acceptance criteria

- [x] A command that starts many short processes is counted within a
      quarter of the CPU they used, on each system where step 1 found a
      way.
- [x] A command that takes three times its median, past 60 s of CPU,
      prints the line; one at its median prints nothing.
- [x] A row that can't be written or read changes neither the exit code
      nor the command's output.
- [x] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- The comparison over rows given by the test: too few rows, twice, just
  under, a small command.
- One real command of short processes, compared with its own count.

## Completion notes

Every system has a safe way to the total, so none falls back to the
machine's busy share: `win32job`'s accounting query on Windows (the job
0229 already holds the command in), `nix`'s `getrusage` of the children on
Linux and macOS. `nix` was in the lock file; `signal-hook` (MIT OR
Apache-2.0) is new.

What a reader wouldn't expect:

- On Linux and macOS `run` no longer becomes the command: only a parent can
  read the children's usage. It passes a hangup, an interrupt, a quit and a
  termination on, and ends by the command's own signal. A `run` killed with
  `kill -9` leaves the command running, which it didn't before.
- "From the fifth on" is read as: the fifth row of a command line is the
  first compared, with the four before it.
- "More than half of the machine" is the mean over the command's whole
  time, not its busiest minute.
- The rows are in the store's `effort.json`, only where the clone has a
  store. Beside the 20 rows of a line, only the 200 lines run last stay. A row
  holds no argument's value, as one may be a password: the program, a few
  build tools' subcommand, the flags' names, and a hash that is the line's key.
- `--report` prints the 40 biggest rows and names the file for the rest. It
  is also what says how many rows have no CPU count.

Follow-ups: none
