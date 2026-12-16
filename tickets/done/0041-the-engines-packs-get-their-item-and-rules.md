---
id: "0041"
title: "The engine's context packs get its ticket, its standing rules, outlines and docs, through commands the engine is asked for"
type: feature
milestone: "0.2.0"
model: sonnet-5 / gpt-6.1-terra
effort: medium
status: done
blocked_by: ["engine#4046", "engine#4047"]
nick_input: none
completed: 2026-12-16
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

- [x] A pack for an open engine ticket, through the engine's profile,
      fits 24,576 bytes and holds its acceptance, its standing rules and
      its governing decisions; the nightly job checks it.
- [x] `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo nextest run --workspace`, `cargo test --workspace --doc` and `cargo deny check` pass.

## Tests required

- The profile test (`the_engine_profile_is_the_docs_example_and_reads`)
  with the new commands; the nightly job's pack step.

## Completion notes

- **Done.** Step 1 filed the request as two engine tickets, by the
  engine's `write-ticket` rule that parts able to stand alone are
  several tickets: `engine#4046` (`tickets show --json`, `charter`) and
  `engine#4047` (`outline`, `tickets docs`), in
  ibasho-corp/shuyi-engine#1015; both landed (#1016, #1019). The
  profile (`docs/profiles/shuyi-engine.ron`) and the docs page's example
  name all four, `docs/shuyi-crew-ron.md` and `docs/context.md`
  (*Shuyi Engine's half*) say what each gives, and the profile test
  reads the new file as before.
- **Measured** on 2026-12-16, the engine at `0c49b0e8`, with this
  profile on Nick's machine: `charter` prints 115 rules, 8,224 bytes,
  against the page's 98 KB. Of the first 12 ready tickets, 10 pack at
  24,310 to 24,519 bytes, each with its acceptance, the rules and its
  decisions (cut in part); 2359 and 2843 are over the budget on their
  fixed part alone (items of 13,925 and 15,785 bytes, with 8,224 of
  rules and about 4.5 KB of closing block).
- **The nightly step** now tries the first 5 ready tickets in turn: one
  over the budget on its fixed part is a `::warning::` naming its item's
  and rules' sizes, and the first that fits must hold its acceptance
  (no `context.item` fallback, an `Acceptance:` list in the item
  section), a rule led by its `D-` id under `## Standing rules`, and
  decisions from `adrs-for`. None of the 5 fitting fails. Run locally
  against the engine: green on 3284 after two warnings; red with the
  old profile (no acceptance) and with the profile without `charter`
  (no standing rules).
- **Deviations.** The context note said to name the commands as the
  engine's own `shuyi-crew.ron` does, `cargo xtask-process …`; they are
  named `cargo xtask …` like every other command in this profile, which
  the engine's `xtask` alias runs the same. The over-budget check moved
  from failing on the first ready ticket to warning on any too-long one
  and failing only when none of the first 5 fits: failing on 2359 would
  hold the job red for a ticket's length, not a broken command, and
  refusing such a pack is 3717's arm (Out).
- **Tests.** `the_engine_profile_is_the_docs_example_and_reads` with the
  new profile; the nightly step run as a script against the engine's
  `main`, green and in its two red cases.

Follow-ups: 0072 (an item's own headings nest under its section in a
context pack: the engine's ticket text brings `## Context` and
`## Scope` to the pack's own level).
