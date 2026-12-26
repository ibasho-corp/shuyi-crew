# The charter and the refusal

A harness compacts a long chat, and a compaction can silently drop a
standing rule. Shuyi Crew writes no summariser and makes no model call:
the harness compacts. Since ticket 0122 it does keep the conductor's own
context small: what a command prints into the
conductor's turn is a few lines of prose with the whole in a file, every
non-trivial job runs in a sub-agent off the conductor's thread. Claude
Code's own auto-compaction compacts the conductor's chat at about 400K
tokens; Shuyi Studio's mod asks for it at 400K too, which the Claude
desktop app refuses today ([`course.md`](course.md), *The conductor's
own context*). What
a compaction still drops, it makes show (ticket 3705, after Shuyi
Engine's ADR-0187 §4). Each call that
changes state quotes a **read id** that only a fresh read of the
charter gives, so the rules were printed into the chat again since the
last compaction, the last change of the charter, and at most 25 such
calls ago.

This shows the rules were printed again, not that they are followed:
it is a guard against accidental loss, not a security boundary. Nothing
stops a conductor forwarding a worker's id, and the gates still catch a
broken code rule.

```text
shuyi-crew charter [--as <worker>]               the rules, their digest and a read id R<n>
shuyi-crew journal --compacted [--as <worker>]   <worker>'s chat was compacted
shuyi-crew land <item> --ack R<n> [--as <worker>] [--json]
shuyi-crew claim <path>... --ack R<n> [--as <worker>] [--json]
```

## The charter

The standing rules are the project's, reached only through the command
its `shuyi-crew.ron` names (`AGENTS.md`, rule 4): `commands.charter`
prints them as text ([`shuyi-crew-ron.md`](shuyi-crew-ron.md)). For
Shuyi Engine, that is its generated standing-rules page; Shuyi Crew never
reads the page itself.

`shuyi-crew charter` prints:

1. the rules, verbatim, in their **canonical text**: each line without
   its trailing spaces and ending in `\n`, no blank line at the end;
2. `---`;
3. `charter  sha256:<hex> (<n> rules)`: SHA-256 of the canonical text,
   and how many rules it has;
4. `read     R<n> for worker <worker>: ...`: the read id, with its uses
   and where that number comes from.

The rules come first, so the id never reaches a chat without them. A
**rule** is a list line (`- ` or `* `) whose first thing is a code span,
which may be a link's text: the span is its id (``- [`D-2026-10-14.1`](…): …``).
A rule listed twice is counted once. `status` shows these ids and the
digest, never a read id.

A project whose `shuyi-crew.ron` names no `commands.charter` has an empty
charter; `charter` says so on standard error, and still issues read ids,
so its state-changing calls are guarded all the same.

## Read ids

`charter` journals a `charter-read` event, `E<n>`, naming the worker and
the digest it read; its read id is `R<n>`. The worker is `--as
<worker>`, or this branch's name: one worker works one branch (rule 1),
and the conductor, on `main`, is `main`. `shuyi-crew context` (3706)
issues one too, since its pack prints the rules
([`context.md`](context.md), *The read id*).

A **state-changing call** takes `--ack R<n>`: `land <item>`, `journal
pause <item>` and `journal resume <item>` (ticket 0130), and `claim
<path>...`. `claim --staged` takes none: it is git's guard, run for any
commit, a person's too. `claim --check <path>...` takes none, and an
`--ack` given to it is bad usage: it claims nothing and journals nothing,
so it uses no read id (ticket 0044; before it, a refused `claim <path>
--ack` was the only way to ask, and it spent a use of the id).
`land --break`, `floor` and `push-main` take none. The calls ADR-0187 §4 lists that aren't built yet take it in the
ticket that adds each: `answer` and `level` in 3712, `done` in 3714,
`stack` in 3720, `problem --blocking` in 3708.

An accepted call journals an `ack` event, one use of the id, and says on
standard error how many are left:

```text
shuyi-crew: R12: 3 of 25 left
```

A `land <item> --detach` is one use: its landing, run by its own
supervisor, runs on that acceptance and charges none
([`land.md`](land.md#a-landing-longer-than-a-call), ticket 0176).

A refused call does nothing else, exits 3, a refusal's code apart
from an error's 1 ([`live-state.md`](live-state.md#exit-codes)), and says, on standard error,
the error code, the cause and its evidence, then the one next step:

| Cause (`--json`'s `cause`) | Message |
|---|---|
| `missing` | `no --ack given` |
| `unknown` | `R12 is no charter read` |
| `other-worker` | `R12 was issued to worker w2, not to w1` |
| `compacted` | `compacted at E431 after R12` |
| `charter-changed` | `charter changed since R12 (digest a1b2c3d4e5f6 to 0f1e2d3c4b5a)` |
| `used-up` | `R12 is used: 25 of 25` |

```text
shuyi-crew: ack-refused: R12 is used: 25 of 25: read `shuyi-crew charter` for a new id
```

A call made `--as <worker>` is told to read `shuyi-crew charter --as
<worker>`, so its new id is issued to the same worker. `claim --staged`,
`claim --check` and `land --break` are exempt only as written: a `--staged` after a
path, or a `--break` after an item, is still a gated call. `--ack`,
`--as` and `--json` are taken wherever they are; a path that starts
with `--` is refused (bad usage), never dropped: write it `./--x`.
A leading `./` is dropped from every path, so `./--x` and `./a.rs` are
the files git calls `--x` and `a.rs`, one resource each.

The **error code** is `ack-refused`, Shuyi Crew's own. With `--json`,
the refusal is one JSON line on standard output instead:

```json
{"error":"ack-refused","cause":"used-up","message":"R12 is used: 25 of 25: read `shuyi-crew charter` for a new id"}
```

The causes, in the order they are checked:

- **missing**: no `--ack`.
- **unknown**: `R<n>` names no `charter-read` event.
- **other-worker**: the read was issued to another worker than the
  caller's.
- **compacted**: a `compacted` event of the caller's worker came after
  the read. Another worker's compaction expires nothing of this one's.
- **charter-changed**: the digest `commands.charter` prints now isn't
  the one read.
- **used-up**: the read has made its 25 calls (the 26th is refused).

## Compaction

`shuyi-crew journal --compacted [--as <worker>]` journals a `compacted`
event for the worker, so every read id issued to it before expires. The
harness's compaction hook runs it (Shuyi Studio's mod). A client with no
hook writes no event: then the 25-call limit is what makes it read
again, so a dropped rule lives at most 25 calls.

## The 25: a setting with its provenance

A read id's uses are 25, the number ADR-0187 §4 fixes. **This is a
departure from the ADR**: there the number is fixed; here it is a
setting, because it encodes a model assumption (how often a chat loses
a rule it read) that no round has measured. The ADR guessed it; ticket
3705 carries it over; no round of 3717 or 3768 has measured it yet, and
`charter` says so beside the number:

```text
read     R12 for worker main: ...; 25 uses (set by ADR-0187 §4 of Shuyi Engine, carried by ticket 3705; no round has measured it yet); ...
```

The read-id expiry is part of the charter gate, a staleness check, so:

- it is read **only from an eval arm's config**: the RON file the
  environment variable `SHUYI_CREW_ARM` names (3717's arms, 3768's
  `off_switch`), as `(read_id_uses: Some(10))`;
- an arm may change the number, **never remove the check**: 0 is
  refused;
- a project's `shuyi-crew.ron` never sets it: a `read_id_uses` field
  there, at any level, is refused, naming this page.

Whether the 25-call expiry earns its cost is a before/after round of
3717 or 3768.
