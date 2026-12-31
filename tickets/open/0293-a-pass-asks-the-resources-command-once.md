---
id: "0293"
title: "A watcher's pass asks the project's `resources` command once for all its runs, not once for each"
type: feature
change: fix
milestone: "0.4.2"
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: todo
blocked_by: ["0264"]
nick_input: none
completed:
---

# 0293 — A pass asks the `resources` command once

## Context

0264 made a watcher's pass start git by the run and never by the pair. What
is left that repeats is the project's own `commands.resources`: a pass runs
it once for each run that changes a file (`overlap::changes`) and once for
each different list of conflicting paths (`marks`), though nothing changed.

Measured on 2026-12-31, on Windows, with a debug build and a command that is
one `echo`: an idle watcher with ten runs starts 23 processes a minute, ten
of them this command, and takes 1.18% of one core, over the 1% 0255 set.
With two runs it takes 0.38%. A project whose command builds or starts a
program pays far more: at 50 runs, 50 times what one call takes, each pass.

**Ready on landing:** it changes only how often a pass asks, and needs
nothing but 0264.

## Nick input

None.

## Scope

**Touches:** `crates/shuyi-crew/src/watch.rs`, `crates/shuyi-crew/src/watch/overlap.rs`, `crates/shuyi-crew/tests/watch.rs`, `docs/live-state.md`, `changelog/0293.md`

**In:**
- A pass gives the command every path its runs change and its conflicts
  name in one call, and reads each run's and each conflict's resources from
  that one answer.
- What a pass finds stays the same, for a command that lists a resource
  whatever paths it is given too.
- When the one call fails, each run and each conflict is treated as when
  its own call fails today.

**Out (do not do):**
- Keeping the command's answer for the next pass: it can hang on files of
  the project that no commit names.
- The claims' and the landing's own calls of the command.

## Implementation steps

1. Read the paths of every run first, then ask, then map each run's.
2. The conflicts' paths are known only after the merges: ask after both.

## Acceptance criteria

- [ ] A pass over runs that change files and conflict starts the command
      once (a test that counts).
- [ ] The events of a pass are those of one call for each run and conflict,
      with a command that answers by the paths and one that doesn't (tests).
- [ ] The completion notes have the CPU of an idle watcher with ten runs,
      against 1% of one core.
- [ ] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- Those named, in `tests/watch.rs`.

**Estimated size:** small.

## Completion notes

*(Filled in by the session that completes the ticket.)*
