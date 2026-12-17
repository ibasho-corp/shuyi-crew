---
id: "0068"
title: "CI on `main` never cancels a run, so every merge's result is seen; only a PR's superseded run is cancelled"
type: bug
milestone: "0.3.0"
model: sonnet-5 / gpt-6.1-terra
effort: low
status: in-progress
blocked_by: []
nick_input: none
completed:
---

# 0068 — CI on `main` never cancels a run

## Context

On 2026-12-16 `main` went red and no run on `main` showed it. Tickets
0024 (#46) and 0029 (#49) were each green on their own PR, and broke
together once both were merged: 0024's timed-out claim text starts
`refused: `, which 0029 reads as a refusal. `.github/workflows/ci.yml`'s
`concurrency` is `group: ci-${{ github.ref }}` with
`cancel-in-progress: true`, on `push` to `main` as well. 0029's merge
cancelled 0024's run on `main`, 0017's merge cancelled 0029's, and
0059's cancelled 0017's. For over an hour `main`'s last finished run
was 0018's, green, while `main` was broken: merges came faster than a
run takes, so none finished. The first run to show the failure was a
PR's (52, ticket 0061). Two sessions
then found it independently and ticketed it twice (0062, and 0063,
dropped; 0067).

Cancelling a superseded run is right on a PR, where only the head
matters. On `main` each merge is its own result, and a cancelled one
hides which merge broke it.

## Nick input

None.

## Scope

**Touches:** `.github/workflows/ci.yml`, `.github/workflows/engine-profile.yml`, `xtask/tests/workflows.rs`

**In:**
- `ci.yml`'s concurrency cancels only a pull request's runs:
  `cancel-in-progress: ${{ github.event_name == 'pull_request' }}`, so
  `main`'s runs queue and each finishes.
- The same in `engine-profile.yml` if it runs on pushes to `main`.
- A guard: an `xtask` check (or a test reading the workflow files) that
  fails when a workflow run on `push` to `main` can be cancelled in
  progress.

**Out (do not do):**
- A merge queue, or re-testing a PR against the latest `main` before it
  merges: that is Nick's call on GitHub's settings, not this ticket.
- Telling sessions that `main` is red (3752, 0067).

## Implementation steps

1. The `concurrency` change in each workflow.
2. The guard and its test.

## Acceptance criteria

- [ ] Two quick pushes to `main` each get a run that finishes; a PR's
      superseded run is still cancelled.
- [ ] The guard fails on a workflow that sets `cancel-in-progress: true`
      for pushes to `main`.
- [ ] `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo nextest run --workspace`, `cargo test --workspace --doc` and `cargo deny check` pass.

## Tests required

- The guard's test: one workflow that passes, and one that fails it.

## Completion notes
