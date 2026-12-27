---
id: "0249"
title: "A project whose `conflicts` answers only the pairs it knows about says so in its answer, and `plan` then warns of no missing row: this repository's own plans stop warning on every call"
type: bug
milestone: "0.4.1"
model: opus-5.6 / gpt-6.1-sol
effort: low
status: todo
blocked_by: []
nick_input: none
completed:
---

# 0249 — A partial conflicts answer warns of nothing

## Context

In this repository every call that plans two or more items warns, as on
2026-12-27: "`commands.conflicts` (`cargo xtask tickets conflicts 0132
0152 …`) gave no row for 21 of 21 pairs … planned on their footprints
alone".

**Nothing is planned wrongly.** `cargo xtask tickets conflicts` always
prints `{"pairs":[]}` (`xtask/src/main.rs`): 0022 chose that, since the
footprints and `tickets resources` already say what two tickets share.
`docs/shuyi-crew-ron.md` allows it: "a project's `conflicts` may answer
only the pairs it knows about".

**The warning is the flaw.** 0018 added it so that an answer that lost
its rows is noticed, and Crew can't tell that from a project that knows
no pair. Here it is always there and never asks for anything, which
hides the warnings that matter.

**Why 0.4.1.** It is noise that 0018 brought, not a fault of something
new in 0.4.0, and the plans are right, so it holds no release.

## Nick input

None.

## Scope

**Touches:** `crates/shuyi-crew/src/answers.rs`, `docs/schemas/conflicts.v1.json`, `crates/shuyi-crew/src/plan.rs`, `crates/shuyi-crew/src/wave.rs`, `crates/shuyi-crew/tests/plan.rs`, `xtask/src/main.rs`, `docs/shuyi-crew-ron.md`, `changelog/0249.md`

**In:**
- **`partial`**, an optional boolean beside `pairs` in conflicts v1,
  false when left out: the answer lists only the pairs the project has
  something to say about. The version stays 1, as an older `shuyi-crew`
  ignores a field it doesn't know.
- With `partial: true`, no warning for a pair without a row. The pair is
  planned on its footprints alone, as today. Without it, 0018's warning
  stays as it is.
- `cargo xtask tickets conflicts` answers `{"pairs":[],"partial":true}`.
- `docs/shuyi-crew-ron.md` says it, in the contract, in *How `plan`
  reads them* and in this repository's profile.

**Out (do not do):**
- Removing 0018's warning, or silencing it for every empty answer: that
  is the lost answer it is there to show.
- Making `commands.conflicts` optional, or computing pairs in xtask.
- Shuyi Engine's own answer.

## Implementation steps

1. The field, its schema and the check in `plan.rs`'s `conflicts_of`.
2. xtask's answer and the docs.

## Acceptance criteria

- [ ] `{"pairs":[],"partial":true}` for two or more items gives a plan
      with no warning about rows, and the same plan as without the field.
- [ ] `{"pairs":[]}` still warns, naming the count and the first pairs.
- [ ] With `partial: true`, a row that is given still counts.
- [ ] `shuyi-crew plan` in this repository, with two or more items to
      plan, prints no warning about rows.
- [ ] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- `crates/shuyi-crew/tests/plan.rs`: the first three criteria.
- xtask: its own `conflicts` answer says `partial`, so the warning
  doesn't come back here.

## Completion notes

*(Filled in by the session that completes the ticket.)*
