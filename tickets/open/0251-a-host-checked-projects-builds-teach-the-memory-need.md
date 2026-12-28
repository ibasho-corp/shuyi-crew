---
id: "0251"
title: "In a project whose host runs the checks, the builds its workers start teach Shuyi Crew the memory a worker needs"
type: feature
milestone: Later
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: todo
blocked_by: ["0189"]
nick_input: none
completed:
---

# 0251 — A host-checked project's builds teach the memory need

## Context

0189 learns the memory a worker needs from the checks `land` and
`shuyi-crew checks` run. With `land.host_checks: true` (0211) `land` runs
only the quick checks and the host the rest, so a landing says nothing of
what a worker holds, and 0189 counts none. Such a project (this
repository and Shuyi Engine are two) learns only where a worker runs
`shuyi-crew checks` itself, and otherwise stays at 4 GiB unless its file
says a number.

**Ready on landing:** it needs only what 0189 lands with.

Its workers do build here, through `shuyi-crew run -- <command>` (0229).

## Nick input

None.

## Scope

**Touches:** `crates/shuyi-crew/src/share.rs`, `crates/shuyi-crew/src/need_cmd.rs`, `crates/shuyi-crew/src/need.rs`, `crates/shuyi-crew/src/land.rs`, `crates/shuyi-crew/tests/need.rs`, `docs/shuyi-crew-ron.md`, `changelog/0251.md`

**In:**
- `shuyi-crew run -- <command>` in a run's worktree samples what the
  worktree holds, with 0189's sampler, and raises that run's peak.
- With `land.host_checks`, a run counts once its landing pushed (with or
  without a `land.checks`) and at least one command under `run` that took a minute or more
  passed in it. A run whose `shuyi-crew checks` passed counts as in 0189,
  landed or not, and any other project counts as there.
- It fails open as 0189's: the command's streams, exit code and time stay
  its own.

**Out (do not do):**
- Guessing from a command's line whether it is a build.
- Any change to the arithmetic, the file's place or which number wins.

## Implementation steps

1. The sampler around `run`'s child.
2. What makes a run count with `host_checks`.
3. The docs.

## Acceptance criteria

- [ ] With `host_checks`, 5 runs that each landed, with a command under
      `shuyi-crew run` that took a minute or more and passed, teach the
      need; 5 that only landed don't, nor 5 whose commands were shorter.
- [ ] With `host_checks`, 5 runs whose `shuyi-crew checks` passed still
      teach it, with no landing.
- [ ] A command under `run` gives the same output and exit code with the
      sampler failing.
- [ ] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- `tests/need.rs`: each case of the first two criteria (the minute set
  shorter for the test), and a state folder
  that can't be written.

## Completion notes

*(Filled in by the session that completes the ticket.)*
