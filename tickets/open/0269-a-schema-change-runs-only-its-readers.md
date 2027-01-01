---
id: "0269"
title: "`test-touched` runs only the tests that read a changed schema or shared test file, not every test of the crate"
type: infra
change: fix
milestone: "0.4.2"
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: todo
blocked_by: []
nick_input: none
completed:
---

# 0269 — A schema change runs only its readers

## Context

`cargo xtask test-touched` (0231) is there so that a session doesn't run
the whole suite before a push. For two pull requests of 2026-12-30 it
nearly did, on a machine busy with other builds (nextest's own summaries;
the whole suite was 1,606 tests on 2026-12-28):

| Pull request | Tests chosen | Time |
|---|---|---|
| 227 (0244) | 1,442 | 86 minutes |
| 231 (0262) | 1,362 | 96 minutes, stopped at the 549th by a failure |
| 233 (0265) | 883 | 11 minutes |

The time is mostly the machine's load: 231's same 1,362 tests took 15
minutes on 2026-12-28. The number of tests is what this ticket changes.

**Why so many.** `beside` in `xtask/src/touched.rs` knows `src/` and
`tests/<name>.rs` of a package. Any other file of it runs the package's
every test, "no rule here knows the file". In `crates/shuyi-crew` those
are:

- `schemas/*.json`, which changes with every new journal event or answer
  field: 227 and 231;
- `harnesses.ron`: 227;
- files shared by tests, `tests/on_github/mod.rs`, `tests/land/preview.rs`
  and `tests/trace/mod.rs`, and `tests/golden/`.

Of the last 60 commits of `main` on 2026-12-30, 21 changed such a file, 19
of them without `harnesses.ron`; 5 more ran everything for a `Cargo.toml`
or the like.

**What each can break.**
- No schema is compiled into the program: only `#[cfg(test)]` code
  includes one, and some integration tests read one from disk. So a schema
  can break only the crate's unit tests and the tests that name it.
  `journal-event.v1.json` is read by `tests/course.rs`, for example.
- A shared test file can break only the tests that declare it (`mod
  on_github;`), and a golden file the tests that read it.
- `harnesses.ron` is compiled into the program (`src/harness.rs`), so any
  test that runs the program can depend on it. It stays as it is.

By a count of `#[test]` on `main` at 2a572b5b, 231 would go from 1,444
tests to about 945, and 227 would stay whole for its `harnesses.ron`. What
is left is mostly the 570 unit tests of `shuyi-crew`. They are one
program, where any source can break any of them, so they stay. 233 changed
`land.rs` and `hosted.rs`, whose tests are 160 of its 883: its choice is
right.

## Nick input

None.

## Scope

**Touches:** `xtask/src/touched.rs`, `xtask/tests/touched.rs`

**In:**
- **A schema of a package** (`schemas/<file>`) runs the package's unit tests
  and the integration tests that read it.
- **A file shared by tests** (`tests/<folder>/…`) runs the tests that
  declare the folder or the file as a module or name it. A golden file is
  one of these.
- **The readers are found, not listed:** `packages` reads each integration
  test's source, with the shared modules it declares, and notes the files
  and folders it names. A test that names a folder reads every file in it.
  `choose` stays without I/O.
- **In doubt, every test.** A file with no reader found, one that a source
  outside `#[cfg(test)]` includes (`harnesses.ron`), and any other file of
  the package no rule knows run the package's every test, as today.
- The words it prints name the readers it found.

**Out (do not do):**
- Any change to CI, which still runs every test on three systems.
- Fewer unit tests, or fewer tests for a changed `src/` file.
- A record of which source each test runs through (0231's *Out*).
- `Cargo.toml` and `Cargo.lock`, which still run everything.

## Implementation steps

1. The readers in `Package`, and the scan in `packages`. The guard's own
   scan in `xtask/tests/touched.rs` (`reads`, `literals`) shows how the
   paths are spelled.
2. The two rules in `beside`.
3. Run the choice alone on the last twenty merged pull requests, before and
   after, and write the numbers in the notes.

## Acceptance criteria

- [ ] A change of `schemas/journal-event.v1.json` chooses `shuyi-crew`'s
      unit tests and `tests/course.rs`, and not `tests/hook.rs`.
- [ ] A change of `tests/on_github/mod.rs` chooses each test that declares
      it and no other.
- [ ] `harnesses.ron`, a schema nothing names and an unknown file each
      choose every test of the crate.
- [ ] A test fails when an integration test reads a file of its own package
      and a change of that file doesn't choose it, as
      `each_reader_of_a_file_outside_its_package_is_chosen_for_it` does for
      the files outside.
- [ ] A test fails when a source outside `#[cfg(test)]` includes a schema,
      as the program would then depend on it.
- [ ] The notes have step 3's numbers.
- [ ] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- The choice for each case above, on this repository's own packages and on
  made-up ones.
- The two guards.

## Completion notes

*(Filled in by the session that completes the ticket: what was done,
the choices a reader wouldn't expect (an interface or a format that
differs from what Scope names, a split), notes for Nick, and always a `Follow-ups:` line naming the
tickets it leaves, each already written and each item starting with its
id, or saying `Follow-ups: none`. A `bug` adds a `Guard:`
line: what now fails if the problem comes back, or `Guard: none, <why>`.
A criterion that wasn't done stays unticked, `- [ ] ~~…~~ (not done:
moved to NNNN)` or `(not done: dropped, <why>)`.)*
