---
id: "0231"
title: "Before a push a session runs the tests its change touches, and CI alone runs them all: a full local run costs about half an hour of CPU and repeats what CI does; and a stress run needs Nick's yes"
type: infra
change: fix
milestone: "0.4.1"
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: in-progress
blocked_by: []
nick_input: none
completed:
---

# 0231 — A session runs the tests its change touches

## Context

Nick, 2026-12-24: "in general lets optimize the crap out of our process,
both crew itself and building crew [...] one test shouldn't eat 50% CPU
for example. idk what the cutoff should be, just be like that looks
weird, investigate, make optimziations, etc."

`AGENTS.md` rule 9 has every session run the whole suite before a push.
CI then runs the same suite for the same pull request on Windows, Linux
and macOS. The sessions' logs show 22 to 54 full local runs a day from
2026-12-18 to 24 (commands started, by a search of the logs), plus 33 to
80 partial ones.

Measured on 2026-12-24 and 25 on Nick's machine (24 logical processors),
one run each, a command's whole process tree counted by a Windows job
object. Other work kept the machine at 99 to 100% busy all the while, so
CPU seconds are the figure to trust, and wall times are longer than on a
quiet machine.

- 70 tests picked by hash, 68 of which ended, took 93 s of CPU and 4,372
  processes. For all 1,344 tests that makes about 1,700 s of CPU, half an
  hour, and over 80,000 processes (an estimate from that sample). In the
  logs a full run took 152 to 356 s on all 24 threads.
- So 22 to 54 full runs are about 10 to 25 hours of CPU a day
  (estimated): by far the largest cost found.
- **No single test is the culprit.** The six integration tests measured
  alone took 2 to 8 s of CPU each, starting 106 to 371 processes; two of
  them were cut at 90 s. It is their number that costs.

CI stays the gate, whole, on three systems (0211 already leaves it the
checks when `land` runs). What changes is who runs the rest first.

**A stress run** is the special case: on 2026-12-24 one ran 64 copies of
a test beside 48 busy loops, and the machine was full for everyone. It
needs Nick's yes, and at most 8 copies at once.

## Nick input

None.

## Scope

**Touches:** `xtask/src/touched.rs`, `xtask/src/lib.rs`, `xtask/src/main.rs`, `xtask/tests/touched.rs`, `xtask/tests/skills.rs`, `AGENTS.md`, `.claude/skills/work-ticket/SKILL.md`, `docs/shuyi-crew-ron.md`

**In:**
- **`cargo xtask test-touched [--base <rev>]`** runs with nextest: the
  unit tests of each package the change touches; each `tests/*.rs` it
  changes; and for a changed `src/<name>.rs` or `src/<name>/`, the
  `tests/<name>*.rs` beside it. The base is the merge base with
  `origin/main`, and uncommitted changes count. It prints what it chose
  and why, and that CI runs the rest.
- **It runs everything** when the change touches `Cargo.toml`,
  `Cargo.lock`, `rust-toolchain.toml`, `.config/` or `.cargo/`. A change
  of tickets and docs alone runs only the `xtask` tests that read them.
- **Rule 9 and `work-ticket`'s step 4** name it in place of the full
  suite before a push. The full run stays allowed, for a change whose
  reach the session can't tell. CI's jobs stay as they are.
- **The stress rule**, in rule 9 and in `work-ticket`: many copies of a
  test at once, or a busy loop beside one, needs Nick's yes in chat, runs
  at most 8 copies, and never while his own work needs the machine.
  `xtask/tests/skills.rs` fails when either text loses it.

**Out (do not do):**
- Any change to CI's jobs, or a test left out of them.
- A map of which source each test runs through.
- `commands.checks` in `shuyi-crew.ron`, which stays the whole list.

## Implementation steps

1. The choice as a pure function from changed paths to a nextest filter,
   then the command, then the texts.
2. Try it on the last ten merged pull requests, and write in the notes
   how many tests each would have run.

## Acceptance criteria

- [ ] A change to `crates/shuyi-crew/src/land.rs` chooses
      `tests/land.rs` and the package's unit tests, and not
      `tests/course.rs`.
- [ ] A change to `Cargo.lock` chooses every test.
- [ ] A path the command doesn't know in a crate chooses that crate's
      every test, never none.
- [ ] `ci.yml` still runs the whole suite on three systems (the existing
      workflow test).
- [ ] The stress rule's text is guarded by a test.
- [ ] The notes have step 2's numbers.
- [ ] The checks in `AGENTS.md` rule 9 pass, the whole suite once.

## Tests required

- The choice, for each case above and for a file deleted or renamed.
- The guarded text.

## Completion notes

*(Filled in by the session that completes the ticket.)*
