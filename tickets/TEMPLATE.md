---
id: "NNNN"
title: Short imperative title
type: feature
# change: fix | feature | breaking; without it, a bug is a fix and any other type a feature
# milestone: the next patch for a fix, the next minor for a feature, or a name such as Later
milestone: Later
# release: "X.Y.Z", only on a release ticket: the version it publishes
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: todo
# blocked_by: "NNNN", "engine#NNNN", "game#NNNN"; not yet a ticket: "engine#?<slug>", "game#?<slug>", "?<slug>"
blocked_by: []
nick_input: none
completed:
---

# NNNN — Short imperative title

## Context

Why this ticket exists. Link the tickets it builds on, here, in Shuyi
Engine (`engine#NNNN`) or in the game (`game#NNNN`).

## Nick input

`None.` — or — **Decision:** the question. — or — **Setup:** exact steps.
— or — **Sign-off:** what Nick should look at and what to comment on.

## Scope

**Touches:** `crates/shuyi-crew/src/a.rs`, `docs/a.md`, `xtask/src/*.rs`

**In:**
- …

**Out (do not do):**
- …

## Implementation steps

A suggested plan; say where order matters and why.

1. …
2. …

## Acceptance criteria

- [ ] …
- [ ] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- …

## Completion notes

*(Filled in by the session that completes the ticket: what was done,
the choices a reader wouldn't expect (an interface or a format that
differs from what Scope names, a split), notes for Nick, and always a `Follow-ups:` line naming the
tickets it leaves, each already written and each item starting with its
id, or saying `Follow-ups: none`. A `bug` adds a `Guard:`
line: what now fails if the problem comes back, or `Guard: none, <why>`.
A criterion that wasn't done stays unticked, `- [ ] ~~…~~ (not done:
moved to NNNN)` or `(not done: dropped, <why>)`.)*
