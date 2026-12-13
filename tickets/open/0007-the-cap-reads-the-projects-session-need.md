---
id: "0007"
title: "shuyi-crew cap reads the project's session need, and each build gets its {jobs}"
type: feature
milestone: First release
model: sonnet-5 / gpt-6.1-terra
effort: medium
status: todo
blocked_by: ["0002"]
nick_input: none
completed:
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

- [ ] A `shuyi-crew.ron` with `session` changes `cap`'s numbers; one
      with a 0 in it is refused naming the field (tested).
- [ ] A check with `{jobs}` gets a whole number from 1 (tested).
- [ ] `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace` and `cargo deny check` pass.

## Tests required

- Unit: the field's parse and refusal; `{jobs}` filled.

## Completion notes

*(Filled in by the session that completes the ticket: what was done,
deviations, notes for Nick, and always a `Follow-ups:` line naming the
tickets it leaves or saying `Follow-ups: none`. A `bug` adds a `Guard:`
line: what now fails if the problem comes back, or `Guard: none, <why>`.
A criterion that wasn't done stays unticked, `- [ ] ~~…~~ (not done:
moved to NNNN)` or `(not done: dropped, <why>)`.)*
