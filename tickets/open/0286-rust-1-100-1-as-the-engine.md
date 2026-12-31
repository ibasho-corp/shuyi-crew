---
id: "0286"
title: "The pinned Rust is 1.100.1, as Shuyi Engine's is"
type: infra
change: fix
milestone: "0.4.1"
model: sonnet-5.6 / gpt-6.1-terra
effort: low
status: todo
blocked_by: []
nick_input: none
completed:
---

# 0286 — Rust 1.100.1, as the engine's

## Context

`AGENTS.md` (*Environment*): the pinned Rust is Shuyi Engine's, and moves
when the engine's does. The engine's `rust-toolchain.toml` on `main` says
`1.100.1` since its #664 (2026-12-26); this repository's says `1.100.0`
(both read 2026-12-31).

Nothing noticed: no check compares the two. The nightly `engine-profile.yml`
has the engine's `main` checked out beside this repository, so it can.

**A cheaper model:** one version and one short step of a workflow.

## Nick input

None.

## Scope

**Touches:** `rust-toolchain.toml`, `.github/workflows/engine-profile.yml`

**In:**
- `channel = "1.100.1"`, or the engine's channel on the day this is worked.
- A step of `engine-profile.yml` that fails, naming both versions, when the
  two `channel` lines differ. It reads one line of a TOML file, never
  `shuyi.ron`, Rust or an asset (`AGENTS.md` rule 4).
- What the new version's rustfmt or clippy refuses is fixed here.

**Out (do not do):**
- `rust-version` in `Cargo.toml` (`1.100`, the oldest Rust the crates build
  with): it needn't move for a patch.
- The components and targets, which are this repository's own.
- A pull request opened by a bot.

## Implementation steps

A suggested plan.

1. The version, then the whole suite: the toolchain reaches every test
   (`test-touched` says so).
2. The workflow's step; this pull request runs it, as it changes that file.

## Acceptance criteria

- [ ] `rust-toolchain.toml` names the engine's channel.
- [ ] `engine-profile.yml` is green on the pull request, and its new step
      fails when the channels differ (tried once on the branch, the run named
      in the completion notes).
- [ ] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- None but the workflow's step.

## Completion notes

*(Filled in by the session that completes the ticket: what was done,
the choices a reader wouldn't expect (an interface or a format that
differs from what Scope names, a split), notes for Nick, and always a `Follow-ups:` line naming the
tickets it leaves, each already written and each item starting with its
id, or saying `Follow-ups: none`. A `bug` adds a `Guard:`
line: what now fails if the problem comes back, or `Guard: none, <why>`.
A criterion that wasn't done stays unticked, `- [ ] ~~…~~ (not done:
moved to NNNN)` or `(not done: dropped, <why>)`.)*
