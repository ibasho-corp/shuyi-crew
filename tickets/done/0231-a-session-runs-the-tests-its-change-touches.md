---
id: "0231"
title: "Before a push a session runs the tests its change touches, and CI alone runs them all: a full local run costs about half an hour of CPU and repeats what CI does; and a stress run needs Nick's yes"
type: infra
change: fix
milestone: "0.4.1"
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: done
blocked_by: []
nick_input: none
completed: 2026-12-25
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

- [x] A change to `crates/shuyi-crew/src/land.rs` chooses
      `tests/land.rs` and the package's unit tests, and not
      `tests/course.rs`.
- [x] A change to `Cargo.lock` chooses every test.
- [x] A path the command doesn't know in a crate chooses that crate's
      every test, never none.
- [x] `ci.yml` still runs the whole suite on three systems (the existing
      workflow test).
- [x] The stress rule's text is guarded by a test.
- [x] The notes have step 2's numbers.
- [x] The checks in `AGENTS.md` rule 9 pass, the whole suite once.

## Tests required

- The choice, for each case above and for a file deleted or renamed.
- The guarded text.

## Completion notes

`cargo xtask test-touched` chooses by name in `xtask/src/touched.rs`, and
rule 9 and `work-ticket`'s step 4 name it before a push. The stress rule
stands word for word in both, and `xtask/tests/skills.rs` keeps it.

Tests each of the last ten merged pull requests would have run, of 1,354
(their paths against this branch's tests):

| Pull request | Tests | Why |
|---|---|---|
| 0224 | 591 | one source file and its tests |
| 0236, a ticket | 79 | tickets alone |
| 0233 | 1,354 | `Cargo.toml` |
| 0229 to 0234, tickets | 79 | tickets alone |
| 0147 | 696 | two packages' source |
| 0167 | 1,166 | a schema or golden file of the crate: its every test |
| 0223 | 176 | Shuyi Studio's files |
| 0220 | 1,354 | `Cargo.lock` |
| 0151 | 1,091 | a schema or golden file of the crate: its every test |
| 0223 to 0225, tickets | 79 | tickets alone |

That is 6,665 tests in place of 13,540, about half. This ticket's own
change ran 175 before the last full run.

Choices a reader wouldn't expect:
- A file outside the packages runs `xtask`'s tests that read the
  repository. A skill, a Studio file or a file of `docs/schemas/` also
  runs the tests of `shuyi-crew` that read it: those are neither tickets
  nor docs, and `xtask`'s tests alone would say little about them.
  Some of these readers were added after the table was made, on
  CodeRabbit's review: a Studio change now runs `xtask`'s unit tests too,
  so 0223's count is higher by those.
  `each_reader_of_a_file_outside_its_package_is_chosen_for_it` now fails
  when a source or a test names such a file and the rules don't run it for
  that file. It reads paths spelled out from the package's folder; one
  put together at run time it can't see.
- A path no rule knows outside a package runs everything.
- `src/main.rs` and `src/lib.rs` run the unit tests alone, as no
  `tests/main*.rs` or `tests/lib*.rs` exists.
- The workflow test this ticket calls existing didn't check that CI runs
  the whole suite on three systems, so `xtask/tests/touched.rs` does.
- `docs/shuyi-crew-ron.md` is unchanged: what it says of
  `commands.checks` still holds.

The whole suite ran once: 1,355 passed. The machine was at 100% with
other work, so no wall time here is a measure.

Coordinated: told 0097 (`a4eaa5468ef34cbdc`) and 0234 (`a8dcec7bf5e06a3d1`) before the first edit
Coordinated: 0097 (0231 lands first; 0097 writes its rows of `xtask/tests/skills.rs` beside these and lands second)
Coordinated: 0234 (keeps `docs/shuyi-crew-ron.md`, which 0231 leaves alone)
Coordinated: 3752 (its start in the journal has no session handle) unreachable
Coordinated: 0158 only waits, not told

Follow-ups: none
