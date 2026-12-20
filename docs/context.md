# `shuyi-crew context`: what one item needs, in one pack

An engine ticket starts with about 50 KB of reading (`engine#3513`). A
worker given a pack instead gets what its item needs and the decisions
that bind it (ticket 3706, after Shuyi Engine's ADR-0187 §4).

```text
shuyi-crew context <item> [--budget <bytes>] [--since <digest>] [--as <worker>] [--json]
shuyi-crew context <item> --section <name>
```

A pack doesn't bound a session's context: the worker still reads files
and runs builds, and their output dwarfs the pack. So the pack says what
it cut and where the whole is, and tells the worker to read further as
it needs. A pack whose fixed part is over the budget is printed whole,
with a warning; it is never refused.

## What it holds

In this order, each section headed by its digest and the call that
prints its whole:

| Section | From | Its whole |
|---|---|---|
| `item` | `context.item`, `{id}` the item: JSON ([`schemas/item.v1.json`](schemas/item.v1.json)): its title, goal, text and acceptance | `shuyi-crew context <item> --section item` |
| `rules` | `commands.charter`, verbatim ([`charter.md`](charter.md)) | `shuyi-crew charter` |
| `decisions` | `context.decisions`: the decisions governing the item's paths | `--section decisions` |
| `outlines` | `context.outlines`: the footprint's files as outlines (items and line ranges) | `--section outlines` |
| `docs` | `context.docs`: the docs hits, at the pinned revision | `--section docs` |
| `journal` | the store: the last 20 journal events on the item and its resources, newest first | `--section journal`, all of them |

Then the **closing block**, `## Before you start`: the goal, the
acceptance and the standing rules restated once, the read id, `cut:`
with each section cut and its ref (`cut: nothing` when none was), "read
further as you need", and the pack's digest.

The closing block restates the rules **by their ids**: they are printed
whole above and never cut, and a second copy would double a long
charter (Shuyi Engine's standing-rules page is 557 rules, 94 KB).
Whether the closing block earns its bytes at all is an arm of 3717
(score and cost); it changes only on that round's result.

### The project's commands

Each section comes from a command the project's `shuyi-crew.ron` names
in its `context` block ([`shuyi-crew-ron.md`](shuyi-crew-ron.md)), its
output taken as given, never from parsing the project's files
(`AGENTS.md`, rule 4). Only `context.item` is read, as JSON; the others
are text, their lines kept as printed (trailing spaces and carriage
returns dropped).

- `decisions`, `outlines` and `docs` get the item's paths (its
  footprint's) on their standard input, one a line, and in `{paths}`,
  each double-quoted so neither `sh` nor `cmd` globs it. A path a shell
  would still read (one with `"`, `%`, `$`, `` ` ``, `!`, `^` or `\`, or
  starting with `-`) is left out of `{paths}`, with a warning, and stays
  on the standard input. `{id}` is the item. With no path, `decisions`
  and `outlines` aren't run; `docs` is.
- `decisions`, `outlines` or `docs` left out gets **the paths only**: a
  line saying so, then the item's paths, one a line. Without
  `context.item` the item section is its id and a line to read the item
  yourself, and the goal says the same.
- The item section shows the goal under the title when it isn't the
  title, so a change to the goal alone is a change to the section.
- A speculative item (its open start's `scored_against`, ticket 0125)
  has its brief's line at the end of its item section, which is never
  cut: the items it was scored against and on which resources, that
  they may land first, to keep its changes there small and to merge main
  when told one landed. For each of those items journaled `finish …
  landed` after the start, a `Landed first:` line names it, the shared
  files it changed (its last `report`'s paths that a shared `path:`
  resource names) and says to merge main now, until the run's branch
  contains the landing (its `merge` step's commit, else the commit its
  finish was written at). A clean item's section has none of it.
- The item's own headings print two levels down, capped at `######`
  (`## Context` prints as `#### Context`; a line in a fenced code block
  is kept), so they can't read as the pack's sections; the section's
  digest is still of the item as gathered.
- Without `commands.charter`, the rules section says the project names
  no charter; a read id is still issued, as `charter` issues one.

The **journal** section is Shuyi Crew's own: the events on the item (its
starts, finishes, landing steps and locks, reworks), on the branches it
was started on (their conflicts, cleared), and on its resources (claims
and releases of a declared resource of its footprint, or of a `path:`
equal to one of its paths or inside one of its folders; a glob matches
only as written). A conflict on its paths is on it whichever branches
had it, and so is the same pair's `cleared`.

## The budget and the cut

The pack is at most `--budget` bytes, 24,576 by default: ADR-0187 §4's
number and `engine#3513`'s reading budget, which no round of 3717 has
measured. It is the target the over-budget warning reports against, not
a cap.

Over the budget, sections are cut from their end, a line at a time, in
this order:

1. the outlines;
2. the docs;
3. the journal;
4. the decisions.

A section cut in part ends with `[cut here: N more of M lines; whole:
<ref>]`; one cut to no line is left out, heading and all. The closing
block's `cut:` line names each, with its ref.

The **fixed part** (the item, its acceptance, the standing rules and
the closing block) is never cut. A pack still over the budget once
everything else is cut is printed whole, exits 0, and warns on standard
error, naming each section's size:

```text
shuyi-crew: warning: the pack of 3967 is 102247 bytes, over its budget of 24576 after every cut it may make; the item, its acceptance and the standing rules are never cut, so it is printed whole: item 199 bytes, rules 94422 bytes, decisions 0 of 10305 bytes, outlines 0 of 497 bytes, docs 0 of 462 bytes, journal 0 of 161 bytes, closing 7604 bytes
```

No current 3717 arm measures over-budget items (its third arm compares
packs with the full reading list), so refusing one ("split the item")
waits on an arm of its own: split against unsplit over-budget items, in
a ticket of its own, built only on its result.

### The byte count is not the worker's

Showing the worker "N of B bytes" reads as a context budget it should
respect, when B bounds only this generator. So the pack's byte count
against its budget goes on standard error and in `--json`, for the
conductor, 3717 and 3742's prompt-size measure, never in the pack:

```text
shuyi-crew: the pack of 0001 is 6131 of 6144 bytes
```

## The read id

The pack prints the standing rules verbatim, so it issues the worker a
read id, as `shuyi-crew charter` does ([`charter.md`](charter.md)): it
journals a `charter-read` for `--as <worker>` (this branch's name by
default) and gives `R<n>` in its closing block. A state-changing call
quotes it (`land <item> --ack R<n>`). The rules always print, whatever
is cut. A `--since` pack that leaves the rules out issues no id, and
says so.

## `--since`

The pack's **digest** is `pack:` and each section's digest's first 12
hex digits, in the pack's order, joined by `.`:

```text
pack:4204a9d0fd79.8c348a1c49b3.8648b6f730cc.ac4367710646.e082bd1495a4.15ac99741616
```

`--since <digest>` reads each section's digest back from it, so no state
keeps a pack, and prints only the sections whose digest changed, then
the closing block (which names the sections left out). When none
changed, it prints one line and issues nothing:

```text
unchanged    pack:4204a9d0fd79…: nothing changed since that pack
```

A section's digest is of its whole as gathered, before any cut, so a
smaller budget changes no digest.

## `--json`

`--json` prints the pack as one JSON object, its schema
[`crates/shuyi-crew/schemas/context.v1.json`](../crates/shuyi-crew/schemas/context.v1.json)
(`shuyi-crew/context/v1`), which a test checks real answers against:
`text` (the pack the worker reads), `bytes` and `budget`, each section's
digest, ref, bytes and lines kept, the cuts, the warnings, the read id
(or null) and the sections `--since` left out.

## `--section <name>`

Prints one section whole, unbudgeted, and issues nothing: `item`,
`decisions`, `outlines`, `docs` or `journal` (every event on the item
and its resources). The rules are read with `shuyi-crew charter`, which
gives a read id.

## Shuyi Engine's half

The engine's profile ([`profiles/shuyi-engine.ron`](profiles/shuyi-engine.ron))
names a command for every section, each the engine's own, asked of it
as a request (its `AGENTS.md`, *Sibling repositories*; crew#0041):

- **`context.item`**: `cargo xtask tickets show {id} --json`, the
  ticket's title, its context, scope, steps and tests as the text, and
  each acceptance box (`engine#4046`).
- **`commands.charter`**: `cargo xtask charter`, the standing rules of
  the topics the engine's `tools/charter.ron` names, each once and
  without links: 115 rules, 8,224 bytes on 2026-12-16, which the engine
  caps at 10,240 (`engine#4046`). The whole page stays the engine's
  `docs/standing-rules.md`.
- **`context.decisions`**: `cargo xtask adrs-for {paths}`, each ADR
  whose `Governs:` line covers each path (`engine#3516`).
- **`context.outlines`**: `cargo xtask outline`, the paths on its
  standard input: each file's public items or headings and their line
  ranges (`engine#4047`).
- **`context.docs`**: `cargo xtask tickets docs {id}`, the docs search's
  hits for the ticket's title (`engine#4047`).

The nightly job packs the first ready engine tickets in turn and checks
the first whose pack fits the budget: it fails when that pack has no
acceptance from `tickets show`, no rule from `charter` or no decisions
from `adrs-for`, or when none of the first 5 fits. A ticket whose own
text, with the rules and the closing block, is over the budget is a
warning there: on 2026-12-16, 2 of the first 12 ready (their items 13.9
and 15.8 KB), the other 10 at 24.3 to 24.5 KB with their decisions cut
in part. Refusing such a pack waits on its own arm of 3717 (above).
