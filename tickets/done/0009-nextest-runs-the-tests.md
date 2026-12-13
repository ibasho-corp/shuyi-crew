---
id: "0009"
title: cargo-nextest runs the tests, locally and in CI, and cargo test runs the doctests
type: infra
milestone: First release
model: sonnet-5 / gpt-6.1-terra
effort: low
status: done
blocked_by: []
nick_input: none
completed: 2026-12-12
---

# 0009 — cargo-nextest runs the tests, locally and in CI

## Context

Nick asked for cargo-nextest as this repository's test runner. Shuyi
Engine already runs its CI tests on it (`engine#3925`, its ADR-0206):
every test in its own process, across the cores, and one failing test
doesn't hide the others. Its `.config/nextest.toml` and its CI's `test`
job are the model here, without the engine's test groups and mutation
profile, which this repository has no use for yet.

nextest runs no doctests. There are none today, but one written later
must not go unrun, so `cargo test --doc` runs after the tests wherever
they run.

## Nick input

None.

## Scope

**In:**
- `.config/nextest.toml`: a `ci` profile, as the engine's (no fail-fast,
  no retry, a test past 60 seconds reported `SLOW`).
- CI's `test` job: cargo-nextest installed with
  `taiki-e/install-action` (pinned by hash, the engine's), the tests run
  with `cargo nextest run --workspace --locked --profile ci`, then the
  doctests with `cargo test --workspace --locked --doc`, after a failing
  test too.
- The gates before a push (`AGENTS.md` rule 9, the `work-ticket` skill,
  the ticket template's acceptance line) name `cargo nextest run
  --workspace` and `cargo test --workspace --doc` for `cargo test
  --workspace`.

**Out (do not do):**
- Rewriting the gate line of the tickets already open: a session that
  works one ticks the gates `AGENTS.md` names then.
- Test groups, retries, a mutation profile or a flake ledger: none is
  needed here yet.
- Any change to the tests themselves.

## Implementation steps

1. `.config/nextest.toml` with its `ci` profile.
2. CI's `test` job.
3. `AGENTS.md`, the `work-ticket` skill and `tickets/TEMPLATE.md`.

## Acceptance criteria

- [x] `cargo nextest run --workspace` runs every test `cargo test
      --workspace` ran, and they pass, on Windows with the GNU toolchain.
- [x] CI's `test` job runs the tests on nextest with the `ci` profile, on
      all three systems, and the doctests on cargo after them.
- [x] `AGENTS.md`, the `work-ticket` skill and the template name the new
      gates.
- [x] `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo nextest run --workspace`, `cargo test --workspace --doc` and `cargo deny check` pass.

## Tests required

- None new: the existing tests, run on nextest locally and in CI.

## Completion notes

- `.config/nextest.toml` holds the `ci` profile, the engine's without
  its test groups and mutation profile. Locally nextest's default
  profile runs.
- CI's `test` job installs cargo-nextest with `taiki-e/install-action`,
  pinned to the hash Shuyi Engine pins, runs the tests with `--profile
  ci` on all three systems, then the doctests with `cargo test --doc`,
  after a failing test too but not when the tests never ran.
- `AGENTS.md` rule 9, the `work-ticket` skill and the template's
  acceptance line name the new gates; rule 9 says how to install
  cargo-nextest.
- Checked on Windows, GNU toolchain, cargo-nextest 0.9.152: nextest ran
  76 tests, all passing, the 76 `cargo test --workspace` ran; the
  workspace has no doctest yet, and `cargo test --doc` passes on none.
- No deviation from the steps.

Follow-ups: none
