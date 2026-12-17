# `shuyi-crew status`: the work's state in one answer

The chat holds nothing that exists nowhere else (Shuyi Engine's ADR-0187
§4). A compaction, a crash or a new chat loses only the conversation,
and one call rebuilds what the chat needs: `shuyi-crew status`
(ticket 3705).

```text
shuyi-crew status [--json] [--budget <bytes>] [--since <digest>] [--agents <n>]
```

## What it shows

In this order:

| Part | From |
|---|---|
| `brief` | the project's brief (a game's) or north star line (the engine's), as `commands.brief` prints it |
| `course` | the course in force ([`course.md`](course.md), ticket 3732): its event as a ref, the conductor's title in the user's words, the goal, how many items, whether it fills idle slots, and the conductor's groups, so a restarted chat reads them back; `null` when none is |
| `mode` | `attended` or `hands-off` (ticket 3732); the text shows it while a course is set or the user is away |
| `charter` | the charter's digest and its rules' ids ([`charter.md`](charter.md)); never a read id |
| `cap` | the run's cap, and what bound it (ticket 0003): `shuyi-crew cap`; `bound` is `agents`, `machine` or `usage` (the usage window, ticket 0050). With a usage reading in force, `usage` (each window's percentage, reset and the reading's age) and `why`, the bound in plain words |
| `running` | each live run: its item, its branch, the resources it holds |
| `next_wave` | as `shuyi-crew plan`: the items to run, the speculative ones, and each held item with its why |
| `blocked` | the held items whose why is a blocker not done |
| `checks` | each item's last `checks` landing step, when it failed and its run (the one open on its branch then; several starts from before ticket 0014 are one run, open until its last start is closed) hasn't ended since: a late finish of an earlier run keeps a successor's failure, and a check written with no open run ends with a run that began after it |
| `playtest`, `questions` | none yet: no store holds them (3710, 3712) |
| `problems` | each open problem a run reported (`shuyi-crew problem`, ticket 3708): its event as a ref, its item, its kind, and whether it holds the item |
| `next_action` | the one next step |
| `limits` | the budget, and what was cut |

Every row has `last`, its last journal event as a ref (`journal:E57`),
and `age`, the number of journal events written since that one (since
the journal began, when the row has none). There is no clock in the
answer: a stall shows as a number that grows.

The **next action** is the first of: fix an item's failing check (then
read the charter and land it again with `--ack R<n>`); start
a worker on the first item to run; start the first speculative item;
settle a blocking problem (fix what it reports or ask the user, then
resolve it); wait for a running item; nothing can start (every ready
item waits); nothing is ready.

## The budget

The answer is at most `--budget` bytes, 6,144 by default, the clock
block included. That number is ADR-0187 §4's; no round of 3717 or 3768
has measured it yet. When the whole doesn't fit, parts are cut from
their end, one row at a time, in this order:

1. the charter's rule ids (`shuyi-crew charter` prints them all);
2. the blocked rows (`shuyi-crew plan` lists them);
3. the held rows;
4. the open problems (`shuyi-crew journal` has each);
5. the failing checks (`shuyi-crew journal` has each landing step);
6. the running rows' claims;
7. the brief, to its first line, then to 160 bytes.

`limits.cut` says, a line each, what was cut and where the whole is. The
items to run and the running items are never cut: an answer that still
doesn't fit says by how much it is over as measured, the clock block
counted at its widest (a run line only when a start is open, not for
a branch that only holds claims), so the
note never depends on the time.

## Deterministic, and its digest

Two calls on the same state are the same bytes but for the clock. The
`digest` is SHA-256 of the answer's JSON without `schema`, `digest`,
`clock` and `cap`'s `usage` and `why`, compact and its keys in order, as `--json` prints it: a client
recomputes it from the answer. The plan, the running rows and the ages
come from one read of the store, so an item is never both running and
in the next wave; the answer also leaves out of the next wave any item
it lists as running. `--since <digest>` answers one line, `unchanged  <digest>`,
and the clock, when the digest is that one still, and the whole answer
otherwise.

## The clock beside the body

A model paces and parallelizes when it sees elapsed time against a real
limit, and a count of journal events can't tell a fast item from a
quiet stall. So `status` prints a `clock` block after the answer, left
out of its digest, of `--since` and of the byte-identical tests:

```text
clock        now 2026-12-14T10:22:03Z, outside the digest
clock        the run began 1h02m ago (journal:E3)
clock        0001: 12m05s since journal:E57
clock        the watcher's last pass was 45s ago (store:watch.pass)
```

It gives now (UTC), the time since the run's oldest open start, and each
row's wall-clock age since its last event (the events' `at`), beside
its age in events. The planner stays clock-free (`AGENTS.md`, rule 7):
the clock is the program's, outside what the planner builds. A run or
item time limit, once 3708 or 3732 adds one, will show its time left
here; neither is invented here.

The last line is the time since a watcher's last pass here (ticket
0017), read from `watch.pass` in the store, or `no watcher has passed
here`; in `--json`, `clock.watch`, an age like the run's, or `null`. A
watcher that died shows as an age that keeps growing, never as no
conflicts.

The subscription's usage window, where the harness reports it
([`shuyi-crew-ron.md`](shuyi-crew-ron.md#the-usage-window)), shows the
same way, outside the digest since its times move: in text, a `usage`
line before the clock's, the cap's bound in plain words; in `--json`,
`cap.usage` and `cap.why`:

```text
usage        slowing down: 80% of this week's usage used, resets in 2 days
```

With no reading in force, neither is printed. The budget counts them
at their widest.

## `--json`

`--json` prints the answer as one JSON object, its schema
[`crates/shuyi-crew/schemas/status.v1.json`](../crates/shuyi-crew/schemas/status.v1.json)
(`shuyi-crew/status/v1`); a test checks real answers against it:

```json
{"schema":"shuyi-crew/status/v1","digest":"sha256:…","brief":"One pane for a whole game.","course":null,"mode":"attended","charter":{"digest":"sha256:…","rules":["D-2026-10-14.1"],"rule_count":1},"cap":{"cap":1,"agents":1,"sessions":8,"bound":"agents","sessions_bound":"cores"},"running":[{"item":"0001","branch":"t0001","claimed":["path:src/a.rs"],"last":"journal:E4","age":2}],"next_wave":{"run":[{"item":"0002","after":[],"last":null,"age":6}],"speculative":[],"held":[]},"blocked":[],"checks":[],"playtest":null,"questions":[],"problems":[],"next_action":"…","limits":{"budget_bytes":6144,"cut":[]},"clock":{"now":"2026-12-14T10:22:03Z","run":{"since":"journal:E1","seconds":620,"span":"10m20s"},"rows":[],"watch":null}}
```

Shuyi Studio's mod shows the status; `status --json` serves it to any
other client. (The MCP resource `shuyi://status` and its tool were cut
when the ticket moved from Shuyi Engine.)
