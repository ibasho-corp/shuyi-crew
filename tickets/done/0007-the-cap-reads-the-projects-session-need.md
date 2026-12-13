---
id: "0007"
title: "shuyi-crew cap reads the project's session need, and each build gets its {jobs}"
type: feature
milestone: First release
model: sonnet-5 / gpt-6.1-terra
effort: medium
status: done
blocked_by: ["0002"]
nick_input: none
completed: 2026-12-12
---

# 0007 — The cap reads the project's session need

## Context

0003 made the run's cap: the building sessions the machine fits, at a
`SessionNeed` each (`crates/shuyi-crew/src/cap.rs`), and `{jobs}`, each
build's share of the cores (`cap::with_jobs`). `docs/shuyi-crew-ron.md`
has the `session` field and the `{jobs}` placeholder. 0002 reads
`shuyi-crew.ron` (`config.rs`, `deny_unknown_fields`) and runs its
commands (`run.rs`, `ProjectCommand::new`), but knows neither: the two
tickets landed apart, and `cap` still uses `SessionNeed::DEFAULT`.

## Nick input

None.

## Scope

**In:**
- `Config` gains `session: Option<…>` (`#[serde(default)]`), turned
  into a `SessionNeed` through `SessionNeed::new`, its error in 0002's
  form (`shuyi-crew.ron: session.memory_mib: …`).
- `shuyi-crew cap` uses the project's need when the file has one, the
  default otherwise, and says which.
- `{jobs}` is an allowed placeholder of `checks`, filled when a check
  runs with the cores divided among the building sessions
  (`cap::jobs_per_session`); a check without it runs as written.
- `docs/shuyi-crew-ron.md` matches what is read.

**Out (do not do):**
- Starting sessions, or knowing how many are building (until a run
  exists, `checks` runs one session: all the cores).

## Implementation steps

1. The field and its error, with tests over good and bad files.
2. `cap` reads it; `checks` fills `{jobs}`.
3. The docs page.

## Acceptance criteria

- [x] A `shuyi-crew.ron` with `session` changes `cap`'s numbers; one
      with a 0 in it is refused naming the field (tested).
- [x] A check with `{jobs}` gets a whole number from 1 (tested).
- [x] `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` and `cargo deny check` pass.

## Tests required

- Unit: the field's parse and refusal; `{jobs}` filled.

## Completion notes

- `config.rs`: `Config` gains `session: Option<Session>`
  (`#[serde(default)]`, `deny_unknown_fields`); each of `cores`,
  `memory_mib`, `disk_mib` left out is `SessionNeed::DEFAULT`'s. It goes
  through `SessionNeed::new`; a 0 is refused as
  `shuyi-crew.ron: session.<field>: is 0; a session needs at least 1`.
- `cap.rs`: `SessionNeed::new`'s error is now a `ZeroNeed { field }`
  (its `Display` the old message), so the config names the field
  without parsing a string.
- `shuyi-crew cap` reads the `shuyi-crew.ron` in the current folder and
  prints a `session:` line with the need and whose it is (the file's,
  or the default with no file or no `session`). A bad file is an
  error (exit 1), as for the other subcommands.
- `shuyi-crew checks` fills `{jobs}` through `cap::with_jobs` with
  `jobs_per_session(cores, 1)`: all the cores, one session building.
- Tests: the field's parse, defaults and refusals (unit, `config.rs`);
  `{jobs}` filled (unit, `main.rs`, and an end-to-end check that prints
  it); `cap` with the default, a file without `session`, a file with one
  (its numbers change), and a 0 refused by name (`tests/project.rs`).
- Deviation: per-field defaults inside `session` are a small addition
  the docs' "default 2" comments suggested; documented on the page.

Follow-ups: none
