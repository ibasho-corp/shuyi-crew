# Live state: the journal, the claims and the watcher

Many runs work one clone at once, each on its own branch in its own
worktree (one item, one branch, one PR). What they need to know of each
other (who started what, who writes what, which branches no longer
merge) is **live state**: shared by every worktree of the clone, kept
when a chat crashes, and never a tracked file, since two branches
writing one status file would conflict (ticket 3703, after Shuyi
Engine's ADR-0187 §1).

It lives in `<git common dir>/shuyi-crew/` (`git rev-parse
--git-common-dir`), which every worktree of a clone shares, no branch
tracks and `cargo clean` doesn't touch:

| File | What |
|---|---|
| `lock` | held while the journal or the claims are written, so two writers take turns |
| `journal.jsonl` | append-only, one event a line |
| `claims.ron` | the resources each live run holds |
| `land.lock`, `land.holder` | the land lock of a project landing on its local `main`, and who holds it ([`land.md`](land.md)) |
| `land/<item>/<step>.log` | each landing step's output |

A file here can be lost without harm to the repository: the journal is
the record of the runs, not the source of an item or a decision.

## The journal

```text
shuyi-crew journal                                print every event, one a line
shuyi-crew journal start <item>                   a worker starts <item> on this branch
shuyi-crew journal finish <item> <outcome> [--branch <b> | --start E<n>]
                                                  ... and ends it (landed, abandoned)
shuyi-crew journal rework <item> --caused-by <id> <item> is redone because of <id>
shuyi-crew journal --compacted [--as <worker>]   <worker>'s chat was compacted (charter.md)
```

Each line is a JSON object, its schema
[`crates/shuyi-crew/schemas/journal-event.v1.json`](../crates/shuyi-crew/schemas/journal-event.v1.json):

```json
{"v":1,"id":"E7","at":1765500000,"branch":"t3703-live","head":"23ba2b8…","kind":"start","item":"3703","worktree":"D:/crew/w"}
```

- `id` is `E<n>`, one more than the line before: unique and rising.
- `at` is seconds since the Unix epoch; `branch` and `head` are the
  branch and the commit the writer's worktree was at.
- `kind` is one of `start`, `finish`, `outcome-unknown`, `claim`,
  `release`, `rework`, `conflict`, `cleared`, and `land-lock`,
  `land-step`, `floor` and `push-main`, a landing's
  ([`land.md`](land.md)), and `charter-read`, `ack` and `compacted`,
  the charter's read ids' ([`charter.md`](charter.md)), each with its
  own fields (the schema).
- A branch works one item at a time (ticket 0014). `start` on a branch
  with an open start of the same item journals nothing and prints that
  start's id, so a worker resumed mid-item takes no second slot of the
  cap. Of the same item in another worktree, or of another item, it is
  refused, naming the open start: a run is one branch in one worktree.
- `finish` closes one open start of `<item>`: this branch's, or with
  `--branch <b>` that branch's, or with `--start E<n>` that one, so a
  conductor finishes a worker's run from its own worktree. `--branch`
  closes whichever run is open on that branch when it runs; a conductor
  that finishes a run it saw earlier (a delayed or retried finish)
  passes that run's `--start E<n>`, so it never closes a later run of
  the same item. Its event names the start it closed (`start`), and
  closes every open start of that start's branch and item: a journal
  written before ticket 0014 may hold one run as several starts.
  `--start` may also name a start the sweep closed as `outcome-unknown`
  whose run no finish has given an outcome since, to record how it
  really ended (a landing the journal missed): once a run, whichever of
  its starts it names. A finish naming no start, written before ticket
  0014, that closed no run counts as the outcome of each run of its item
  that had none then. A finish whose run has its outcome already is
  refused, naming the finish that gave it. With no such start it is refused,
  naming the item's open starts and the flag for each: a finish that
  would close nothing never exits 0, so a landed item is never left open
  for the sweep to call `outcome-unknown` when its branch is deleted.
- `rework`'s `caused_by` names the item or decision that made the redo
  necessary, so a grader tells a redo another item caused from an item's
  own defect. Shuyi Engine's `engine#3716` isn't done yet: when it is,
  this event takes the shape its grader's fixture defines.

**Versions.** Two builds of `shuyi-crew` may share one journal (a
pinned one and a newer one), so it changes only in a way an older build
reads (ticket 0040):

- a new kind keeps `v: 1`. A build reads a line of a kind it doesn't
  know, counts its id, and passes over it: every command keeps working,
  and `journal` prints the line as it was written;
- a change to an existing kind's fields raises `v`. A build refuses a
  line whose `v` isn't one it reads, naming the line and its version.

A build from before ticket 0040 can't read a kind newer than it; from
0040 on, none is stopped by one.

Writes are safe against two writers and a crash. An event is appended
under the lock as one whole line with its newline, synced to disk before
the lock is let go. A reader takes only lines that end in a newline, so
it never reads a half-written one, and the next writer cuts off what a
crash left half-written (it was never acknowledged). Every event a
command printed the id of is in the file.

## Claims that grow on first write

Tickets name about a third of the files they end up touching, so a
claim made up front misses most of a run. A run claims a resource when
it first writes it:

```text
shuyi-crew claim --staged       claim what the staged paths write
shuyi-crew claim <path>... --ack R<n>   the same, for these paths
shuyi-crew release              let go of this branch's claims
shuyi-crew release --holder <branch>   let go of <branch>'s, on origin too
```

The paths are mapped to resources by the project's own `resources`
command ([`shuyi-crew-ron.md`](shuyi-crew-ron.md)), which gets them on
its standard input and prints which resources they write and which of
them are exclusive. Shuyi Crew never reads a project's resource tables
itself. Every path is also a resource of its own, `path:<path>`, never
exclusive, so the claims show who writes what; a listed resource whose
id starts `path:` is refused, as it would be read as a path. One an
older version claimed exclusively refuses every claim of another branch
until its branch lets go of it, since the project may name that resource
otherwise now. Without a `resources` command, the paths are the only
resources, and nothing is refused, but for such an older claim.

A claim is **refused**, exit 1, claiming nothing, when another live run
holds a resource it needs and that resource is exclusive. The error
names each resource, its paths and its holder's branch and worktree,
and says how to free it:

```text
shuyi-crew: refused: this write needs what another live run holds:
  rules (rules.txt) is held exclusively by branch `a` (worktree D:/w/a)
Wait for that run to land, or, once it is over, free its claims with `shuyi-crew release --holder <branch>`.
```

`claim <path>...` changes state at an agent's choice, so it quotes a
fresh read id of the charter, `--ack R<n>` ([`charter.md`](charter.md)).
`claim --staged` takes no `--ack`: it is the guard before every commit,
not an agent's choice (ADR-0187 §4). What runs it before a commit is a
hook of Shuyi Studio's mod, never a tracked hook of the project.

`claims.ron`:

```ron
(
    version: 1,
    claims: [
        (
            resource: "rules",
            exclusive: true,
            branch: "t3703-live",
            worktree: "D:/crew/w",
            event: "E8",          // the `claim` event that took it
            shared: Some((
                name: "refs/shuyi-crew/claims/res/0123456789abcdef",
                commit: "…",      // the commit made for the ref
                pushed: true,     // false: local only, pushed again at the next claim
            )),
        ),
    ],
)
```

### Across clones: the claim refs

When the clone has an `origin`, a claim on an **exclusive** resource is
also pushed as `refs/shuyi-crew/claims/res/<h>`, `<h>` the first 16 hex
digits of the resource id's SHA-256, so a run in another clone is
refused too. The push is a compare-and-swap (`git push
--force-with-lease=<ref>: origin <commit>:<ref>`), which fails when the
ref exists. The commit is made for that one ref: the empty tree with no
parent, its message naming the ref, the resource, the branch and a
nonce, so a claim publishes no file. A release deletes the ref with a
lease on its own commit, so it never deletes another holder's. The
local claim is written only once the ref is won.

Offline, or when `origin` refuses the push, the claim is local only,
with a warning, and the next claim pushes it again. A clone with no
`origin` keeps its claims in `claims.ron` alone, written under the lock,
which every worktree of the clone shares.

### A run that is gone

A run is live while its branch and its worktree both exist; a crashed
chat leaves both, so its claims hold. Each `claim` and each pass of
`watch` first lets go of every run that is gone (its branch deleted or
its worktree removed): its claims are released (a `release` event whose
`why` says what is gone), and each `start` it left open is closed by an
`outcome-unknown` event, so the history never ends on an open start.

## The watcher

```text
shuyi-crew watch [--every <seconds>] [--once] [--base <ref>]
```

Every `--every` seconds (60), it merges every pair of live branches,
and each with `--base` (`origin/main`), in memory (`git merge-tree
--write-tree`, which writes nothing to any worktree). The live branches
are those with a claim or an open start. A pair that starts to conflict,
or conflicts on other paths than before, is a `conflict` event naming
both sides and the paths; a pair that merges cleanly again is a
`cleared` event. What the journal last said of a pair is its state, so a
pair that keeps conflicting is one event, across passes and across
watchers. `--once` runs one pass. A base that doesn't exist is left out,
with a note.

The watcher only reports. Pausing a run on a conflict is the
conductor's (3708), which reads the event.
