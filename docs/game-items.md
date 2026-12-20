# A game's work items and decisions

A game made with Shuyi keeps its work as one file per entry, at the
project's root (ticket 3709):

- `work/W-NNNN.md`, a work item: what to do, what it waits for, what it
  touches;
- `decisions/D-NNNN.ron`, a decision: someone's words, verbatim, and the
  rule they make.

One file per entry, so parallel sessions add files instead of editing one
list. Both are Shuyi Crew's own formats: it reads them as it reads its own
`shuyi-crew.ron`, and no game's or engine's file (`AGENTS.md`, rule 4).
`shuyi-crew new` writes them, `list` and `ready` read them, and `check`
lints them.

Any other file in the folders is left alone (the template's `README.md`).
A file whose name starts with `W-` in `work/`, or `D-` in `decisions/`,
is an entry's, and must be named `W-0032.md` or `D-0007.ron`: four
digits.

## A work item: `work/W-NNNN.md`

```markdown
---
id: "W-0032"
title: "The player jumps higher on a spring"
blocked_by: ["W-0030"]
touches: ["src/player/jump.rs", "assets/spring/**"]
assumes: ["D-0007"]
rank: 0
model: ""
effort: "medium"
agents: 1
done:
---

## Why

Springs are in the level design, and the jump can't reach them.

## Steps

1. ...
```

| Field | What it is |
|---|---|
| `id` | the item's id, its file's name: `W-0032` |
| `title` | what it does, one line, not blank |
| `blocked_by` | the items it waits for, each `W-NNNN` |
| `touches` | the paths and globs it is expected to change |
| `assumes` | the decisions it builds on, each `D-NNNN` |
| `rank` | lower starts first, 0 to 65535 |
| `model` | the model it asks for; empty is any |
| `effort` | `low`, `medium`, `high`, `xhigh` or `max`; empty is any |
| `agents` | how many agents it runs with, 1 or more |
| `done` | empty while open; the day it landed, `YYYY-MM-DD` |

Every field is there, and no other. A value is quoted (`"..."`, with
`\"` and `\\` inside) or bare; a list is `["a", "b"]`. A line starting
with `#` is a comment.

**`done:` is the only status.** Only the item's own landing writes it.
Claimed, running, held and the rest are live state, in the journal, the
claims and the refs ([`live-state.md`](live-state.md)), never in a
tracked file: a status field would be a second, stale copy of them.

The body is free: why the item exists, and its steps.

## A decision: `decisions/D-NNNN.ron`

```ron
(
    id: "D-0007",
    words: "Make the jump floatier, it feels like a brick.",
    by: "Nick",
    rule: "A jump's apex hangs at least 0.25 s.",
    scope: ["src/player/**"],
    supersedes: ["D-0003"],
    standing: true,
    provisional: false,
)
```

| Field | What it is |
|---|---|
| `id` | the decision's id, its file's name: `D-0007` |
| `words` | the words it was given in, verbatim; not blank |
| `by` | who gave them; not blank |
| `rule` | the rule they make, as the agents follow it; not blank |
| `scope` | the paths and globs it governs; `[]` is the whole game |
| `supersedes` | the decisions it replaces, each `D-NNNN` |
| `standing` | whether it holds now: `false` once another supersedes it |
| `provisional` | whether it holds only until someone confirms it |

Every field is there, and no other. A decision is never deleted: one
that no longer holds is superseded, and its `standing` set to `false`.

## The commands

The game's `shuyi-crew.ron` is read as for any project
([`shuyi-crew-ron.md`](shuyi-crew-ron.md)): without one, each command
but `init game` says so and exits 0.

| Command | What it does |
|---|---|
| `shuyi-crew new work <title>` | takes the next work id, reserved for this branch, writes `work/W-NNNN.md` with the title and every other field empty or its default, and prints its path |
| `shuyi-crew new decision <rule> --by <who> --words <said>` | takes the next decision id, reserved, writes `decisions/D-NNNN.ron`, standing and not provisional, its scope the whole game, and prints its path |
| `shuyi-crew list` | every item (`open`, or `done` and the day) and every decision (`standing`, `provisional` or `not standing`), one a line, its id first |
| `shuyi-crew ready` | the items that can start: not done, every blocker done; by rank, then id; one a line, `W-NNNN  <title>`, or `No work item is ready.` |
| `shuyi-crew check` | the lint, below: each problem a line, `<code>  <what>`, and exit 1; or `check: passes` |
| `shuyi-crew touches <id>` | the item's footprint, footprint v1 ([`shuyi-crew-ron.md`](shuyi-crew-ron.md)): its own `work/W-NNNN.md`, then each of its `touches`, and no resource; a file path not in the folder yet is `planned` |
| `shuyi-crew overlaps <id>...` | conflicts v1: a row for each pair of the items, trusted, `together: false` at 1000‰ when a path one writes and a path the other writes can name one file (the planner's glob match: a file, a folder `a/`, a glob with `*` or `**`), each such pair a reason; else `together: true` at 0 |
| `shuyi-crew init game` | writes the game's `shuyi-crew.ron` (below), its `work/` and `decisions/` folders, and the lines of its `.claude/settings.json` that offer Shuyi Studio to everyone who trusts the folder, kept up to date ([`studio-plugins.md`](studio-plugins.md#for-every-teammate)); the one command that needs no `shuyi-crew.ron`, and refuses (exit 1, writing nothing) when one is there or when those settings can't be read or already say otherwise |

A text with a credential's shape is refused, and nothing is written
(ticket 0028). A file that doesn't read is left out of `list` and
`ready`, with a warning naming `check`.

### The ids

A new entry's id is reserved as every project's ids are
([`ids.md`](ids.md)): kind `work` for items and `decision` for
decisions, four digits, from 1. The next id is one past the highest that
`main`'s tree and history, the checkout, the open changes and the
reservations hold, so an id once given is never given again, even once
its file is gone. Its ref is `refs/shuyi-crew/ids/work/0032` or
`refs/shuyi-crew/ids/decision/0007`, made by compare-and-swap on
`origin`, or, in a game with no remote, as a local ref every worktree of
the clone shares. A reserving run lets go of the refs whose id is on
`main`.

The open changes are the project's `ids.open`, when its `ids` names one;
without it a warning says they aren't read.

### The lint: `shuyi-crew check`

| Code | The problem |
|---|---|
| `unreadable` | a file doesn't read: a field missing, unknown, given twice, or not of its kind |
| `bad-name` | an entry's file isn't named `W-NNNN.md` or `D-NNNN.ron` |
| `id-mismatch` | an entry's `id` isn't its file's |
| `duplicate-id` | two entries have one id |
| `empty` | a `title`, `words`, `by` or `rule` is blank |
| `cycle` | open items wait for each other; the problem names each |
| `unknown-blocker` | an item is blocked by an id that is no item |
| `dangling-assumes` | an item assumes an id that is no decision |
| `no-agents` | an item runs with `agents: 0` |
| `dangling-supersedes` | a decision supersedes an id that is no decision |
| `superseded-standing` | a decision another supersedes is still `standing: true` |

Cycles, unknown blockers, dangling `assumes` and `agents` are the
planner's own check (`shuyi_crew_plan::check`), run on the open items;
a done item's id is known to them as done.

## A game's `shuyi-crew.ron`

`shuyi-crew init game`, in the game's root, writes it (ticket 0111), so
`shuyi-crew plan` plans the game's items with no file written by hand:

```ron
commands: (
    items: "shuyi-crew ready",
    items_none: Some("No work item is ready."),
    footprint: "shuyi-crew touches {id}",
    conflicts: "shuyi-crew overlaps {ids}",
    checks: [],
),
```

Its commands run `shuyi-crew` from the `PATH`. `checks` is left `[]`,
with a comment saying so: they are the game's own build and tests, which
Shuyi Crew can't know, and the game names them. Two items whose
`touches` can name one file are held apart, so `plan` starts one and
holds the other until it lands; an item with no `touches` shares only
its own file. A footprint from the game's asset graph is the engine's to
give later (engine#3711).

Shuyi Engine's `shuyi new` gives a new game the two folders, each with a
README saying its format (engine#4049), and nothing more: the engine
ships nothing that names Shuyi Crew (its ADR-0214), so the file is Shuyi
Crew's to write and the lint is `shuyi-crew check`, not `shuyi check`.
