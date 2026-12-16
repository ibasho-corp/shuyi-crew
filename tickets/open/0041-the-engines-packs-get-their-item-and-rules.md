---
id: "0041"
title: "The engine's context packs get its ticket, its standing rules, outlines and docs, through commands the engine is asked for"
type: feature
milestone: "0.2.0"
model: sonnet-5 / gpt-6.1-terra
effort: medium
status: todo
blocked_by: ["engine#4046", "engine#4047"]
nick_input: none
completed:
---

# 0041 — The engine's context packs get its ticket, its standing rules, outlines and docs

## Context

3706 built `shuyi-crew context <item>`: a budgeted pack whose sections
come from commands a project's `shuyi-crew.ron` names (`docs/context.md`).
Shuyi Engine's profile (`docs/profiles/shuyi-engine.ron`) names only
`context.decisions`, `cargo xtask adrs-for {paths}`; the engine has no
command for the rest, so an engine pack is its ticket's id, no standing
rules, and its paths where the outlines and the docs would be. A pack
for an open engine ticket fits 24,576 bytes and holds its governing
decisions (3706's nightly step checks it), but not its standing rules:
3706's first criterion is unticked for that, moved here.

The engine's standing-rules page (`docs/standing-rules.md`) is 557
rules, 94 KB: named as the charter, every engine pack is about 102 KB,
over the budget, and `charter` reprints it every 25 calls (3705's notes
asked for a shorter command too).

Rule 4 (`AGENTS.md`): Shuyi Crew never reads the engine's files; it is
the engine's to answer through its own commands. Rule 12 doesn't apply:
the engine is ours, and a request becomes a ticket there (Shuyi Engine's
`AGENTS.md`, *Sibling repositories*).

**The requests, filed** (step 1, 2026-12-16, in
[ibasho-corp/shuyi-engine#1015](https://github.com/ibasho-corp/shuyi-engine/pull/1015)):
`engine#4046`, `cargo xtask tickets show <NNNN> --json` (the item) and
`cargo xtask charter` (the rules of four topics, about 8 KB, capped at
10,240 bytes); `engine#4047`, `cargo xtask outline` (paths on standard
input) and `cargo xtask tickets docs <NNNN>`. Each names its commands in
the engine's own `shuyi-crew.ron`, as `cargo xtask-process …`, the form
that profile uses: name them here in that form too. An engine ticket is
6 KB at the median and 16 KB at the 90th percentile, so a long first
ready ticket can still put the nightly pack over the budget; the
nightly's over-budget check stays, and such a day is a finding for
3717's arm, not a reason to cut the item.

## Nick input

None.

## Scope

**In:**
- File the request in Shuyi Engine, as its `write-ticket` skill writes
  one, for the commands `docs/context.md`, *Shuyi Engine's half*, lists:
  - a ticket's title, goal, text and acceptance as `shuyi-crew/item/v1`
    JSON (`docs/schemas/item.v1.json`), `{id}` the ticket;
  - a standing-rules command short enough for every pack (well under
    24,576 bytes with the item), its rules list lines led by their id
    as `docs/charter.md` reads them;
  - each path's outline (its public items and line ranges), the paths
    on standard input or in `{paths}`;
  - `shuyi docs` hits for a ticket at the pinned revision.
- Once each is on the engine's `main`: name it in
  `docs/profiles/shuyi-engine.ron` (`context.item`, `commands.charter`,
  `context.outlines`, `context.docs`) and the docs page's example, and
  extend the nightly step to check the pack holds the item's acceptance
  and the standing rules.

**Out (do not do):**
- Any command in Shuyi Crew that reads the engine's files.
- Refusing an over-budget pack: that needs its own 3717 arm (3706).

## Implementation steps

1. File the engine's request; put its `engine#NNNN` in `blocked_by`.
2. When it lands, name the commands in the profile and the docs.
3. Extend the nightly step.

## Acceptance criteria

- [ ] A pack for an open engine ticket, through the engine's profile,
      fits 24,576 bytes and holds its acceptance, its standing rules and
      its governing decisions; the nightly job checks it.
- [ ] `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo nextest run --workspace`, `cargo test --workspace --doc` and `cargo deny check` pass.

## Tests required

- The profile test (`the_engine_profile_is_the_docs_example_and_reads`)
  with the new commands; the nightly job's pack step.

## Completion notes
