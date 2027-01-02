# `shuyi-crew status`: the work's state in one answer

The chat holds nothing that exists nowhere else (Shuyi Engine's ADR-0187
§4). A compaction, a crash or a new chat loses only the conversation,
and one call rebuilds what the chat needs: `shuyi-crew status`
(ticket 3705).

```text
shuyi-crew status [--json] [--budget <bytes>] [--since <digest>] [--agents <n>]
shuyi-crew status --pane --json [--since <digest>] [--agents <n>]
```

## What it shows

In this order:

| Part | From |
|---|---|
| `brief` | the project's brief (a game's) or north star line (the engine's), as `commands.brief` prints it |
| `course` | the course in force ([`course.md`](course.md), ticket 3732): its event as a ref, the conductor's title in the user's words, the goal, how many items, and whether it fills idle slots, so a restarted chat reads them back; `null` when none is |
| `mode` | `attended` or `hands-off` (ticket 3732); the text shows it while a course is set or the user is away |
| `groups`, `lines`, `unworded` | the conductor's groups in force, in the course's order of priority ([`course.md`](course.md#the-order-of-priority-0281)), one with nothing started included, each with its items and its line; each item's own line; and each held item with no line, its own or its group's ([`live-state.md`](live-state.md#the-conductors-groups-and-lines), ticket 0045), so a compacted chat reads them back and sees what it hasn't worded |
| `next` | what is marked next (`course --next`, ticket 0281), the first first: each an `item` or a `group`, with its open blockers: `up`, those on the course, which go just ahead of it; `off_course`, those the course doesn't hold; `elsewhere`, those the project doesn't list. Left out when nothing is marked; the text prints each after `marked next` |
| `regroup` | what is out of balance in the groups ([`live-state.md`](live-state.md#groups-out-of-balance), ticket 0152), empty when nothing is: each row's `kind` (`ungrouped`, an item in no group once any is named; `alone`, a group of one item; `crowded`, a group far above the others; `many`, more than six groups), the `item`, the `group` and the `count` it is about, and its `line`, which the text prints after `regroup:` |
| `charter` | the charter's digest and its rules' ids ([`charter.md`](charter.md)); never a read id |
| `cap` | the run's cap, and what bound it (ticket 0003): `shuyi-crew cap`; `bound` is `agents`, `machine` or `usage` (the usage window, ticket 0050). With a usage reading in force, `usage` (each window's percentage, reset and the reading's age) and `why`, the bound in plain words. `memory` is what a session needs of it, in MiB, and whose number that is: `from` is `file`, `learned` (from `runs` runs) or `default`; with less than a learned need free, one session still builds where the default would let it (ticket 0189) |
| `prs` | for each open pull request of the course, whether it can be merged, as `shuyi-crew pr` says it (ticket 0185): read afresh by each call, side by side under one deadline, one not read in time `waiting`, and one whose checks depend on what merged since `needs a fix: take in the base` (ticket 0212). Left out when there is none, or when the project names no `land.pr_ready` and isn't on `github.com` (ticket 0254); `--pane` never has it |
| `owed` | what is owed and not closed ([`live-state.md`](live-state.md), ticket 0136), the due ones first: each `owed` event's `id`, `what`, `to`, `due` and `is_due`. Left out when there is none; in the digest, so `--since` says when a line comes due |
| `follow_ups` | what became of the course's follow-ups ([`course.md`](course.md#follow-ups-join-it), ticket 0055), as the end report says it: each row's `kind` (`pending`, what a landed item left and no plan could take yet, `taken`, `held`, `left-out`, planned for another milestone, or `idea`), its `item` (left out for `pending` and `idea`), the landed item it came `from`, and its `line`. Left out when there is none |
| `inbox` | the unread messages of the run of the worktree it runs in, as `shuyi-crew inbox` counts them ([`messages.md`](messages.md), ticket 0167): `unread`, the `oldest` ref, and each thread they are in: its `ref`, the other `run` (its branch, or `main`) with its `item`, and its `unread`. Left out when nothing is unread; `status` marks nothing read |
| `wakes` | the runs that wait on an item that landed and haven't heard ([`messages.md`](messages.md), ticket 3752): the `landed` event's `ref`, the item that `landed`, the waiter's `item` and `run`, and its session's `address`, `null` for one no push reaches. Left out when there is none |
| `running` | each live run: its item, its branch, the resources it holds |
| `next_wave` | as `shuyi-crew plan`: the items to run, the speculative ones, and each held item with its why |
| `blocked` | the held items whose why is a blocker not done |
| `checks` | each item's last `checks` landing step, when it failed and its run (the one open on its branch then; several starts from before ticket 0014 are one run, open until its last start is closed) hasn't ended since: a late finish of an earlier run keeps a successor's failure, and a check written with no open run ends with a run that began after it |
| `playtest`, `questions` | none yet: no store holds them (3710, 3712) |
| `problems` | each open problem a run reported (`shuyi-crew problem`, ticket 3708): its event as a ref, its item, its kind, and whether it holds the item |
| `next_action` | the one next step |
| `limits` | the budget, and what was cut |

Every row of `running`, `next_wave`, `blocked`, `checks` and `problems`
has `last`, its last journal event as a ref (`journal:E57`),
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
2. the unworded items (`shuyi-crew plan` lists the held items);
3. what to regroup (a larger `--budget` lists it all);
4. the inbox's threads, never its count (`shuyi-crew inbox`);
5. the follow-ups (`shuyi-crew course --report` says each);
6. the blocked rows (`shuyi-crew plan` lists them);
7. the held rows;
8. the open problems (`shuyi-crew journal` has each);
9. the failing checks (`shuyi-crew journal` has each landing step);
10. the running rows' claims;
11. the brief, to its first line, then to 160 bytes;
12. what is owed (`shuyi-crew journal` has each `owed` line);
13. the pull requests' lines (`shuyi-crew pr <item>` says each).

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

After those lines come what a conductor's run leaves behind (ticket
0142), each only when there is one, and none of it in the digest:

```text
clock        kept 0007: .worktrees/0007 (212 MiB), E91 errored:tool, its run open
clock        detached land 0009: running for 4m10s (journal:E120), log .git/shuyi-crew/detached/0009-land-1797762123.log
clock        backstop 0003: 412 of 500 tool calls
```

- `kept`: the worktree of a start `step` made that no session works in
  now, and that still exists: an item that failed, was capped, is held
  by a blocking problem, or landed with a worktree git wouldn't remove.
  One the app made for a chat is the app's to remove, so it isn't listed
  once it landed (0097).
  Its disk use is counted (up to 200,000 entries; past that the size
  reads `at least`) and stands for ten minutes, kept in the store's
  `sizes.json` (0234), at most 6 rows, then a count of the
  rest. Nothing removes one but `step`, for a landed item, with `git
  worktree remove` and never `--force`.
- `detached`: a landing started with `land --detach`
  ([`land.md`](land.md)) that hasn't journaled its finish: `running`,
  or `gone` when its process ended with none.
- `backstop`: an open run's backstop, used against its limit, where its
  harness's row in `harnesses.ron` sets one: what its sessions' `usage`
  events reported, or `none reported`.

In `--json` they are `clock.kept` (with `bytes`), `clock.kept_more`,
`clock.detached` and `clock.backstops`, each left out when empty.

### Pull requests that aren't watched live (0257)

`status`, `status --pane` and `step` name each open pull request of the
course that no watcher hears live, and why; nothing when all are:

```text
unwatched    Not watched live: #12, #14 (no watcher runs). Run in the background: `shuyi-crew watch --until-event --after E57 --harness claude-code --prose --fetch`
unwatched    Not watched live: #12 (checked every 15 seconds: GitHub allows no more live connections)
```

- **Watched live** means: a watcher holds its lock, it looked less than 3
  minutes ago or is in a call whose own deadline isn't over (0291), the conductor's own session started it, and its record says
  `live` for that pull request. One of another chat wakes nobody here, so
  it counts as none. The watcher Shuyi Crew starts beside a course of chats
  counts by the course its record names (0258).
- A line names ten at most, then how many more; `--json` has each.
- With no watcher it is one line, which ends with the command to run. In a
  course of chats, where that one is refused, it is `watch --now`, which
  starts the watcher there.
- With no watcher, `status` and `step` ask the host which are open, for 5 s
  at most; where it doesn't say, and always in `--pane`, the last watcher's
  record and the journal do. One opened since the watcher's last look is
  named, or not, after its next one.
- Where nothing can read the project's pull requests (no `land.pr_state`,
  and `origin` on another host) nothing is said: no watcher would hear them.
- `step` as a watcher runs it says nothing of them: that watcher ends.

In `--json` they are `clock.unwatched` here, and `unwatched` in the pane's
and in `step`'s, whose lines are `watching`: each its `number`, `title` and
`why`, and its `item` but in the pane's. Left out when empty.

The pane's alone has `since` too (0260): since when it isn't watched live.
That is the last time a watcher heard it live, however many ran since; for
one that another chat's or course's watcher hears, when that watcher began,
or this chat took over the course; and never before the pull request opened
or joined the course. Shuyi Studio says nothing of one for five minutes.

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
{"schema":"shuyi-crew/status/v1","digest":"sha256:…","brief":"One pane for a whole game.","course":null,"mode":"attended","groups":[],"lines":[],"unworded":[],"regroup":[],"charter":{"digest":"sha256:…","rules":["D-2026-10-14.1"],"rule_count":1},"cap":{"cap":1,"agents":1,"sessions":8,"bound":"agents","sessions_bound":"cores","memory":{"mib":4096,"from":"default","runs":3}},"running":[{"item":"0001","branch":"t0001","claimed":["path:src/a.rs"],"last":"journal:E4","age":2}],"next_wave":{"run":[{"item":"0002","after":[],"last":null,"age":6}],"speculative":[],"held":[]},"blocked":[],"checks":[],"playtest":null,"questions":[],"problems":[],"next_action":"…","limits":{"budget_bytes":6144,"cut":[]},"clock":{"now":"2026-12-14T10:22:03Z","run":{"since":"journal:E1","seconds":620,"span":"10m20s"},"rows":[],"watch":null}}
```

Shuyi Studio's mod shows the status; `status --json` serves it to any
other client. (The MCP resource `shuyi://status` and its tool were cut
when the ticket moved from Shuyi Engine.)

## The pane's snapshot

Shuyi Studio's pane ([`studio-plugins.md`](studio-plugins.md#the-pane-claude-code))
refreshes every few seconds and on each turn. `status` can't feed it:
it plans, which runs every project command (about 205 ms with `echo`
commands, and in the engine each is a `cargo xtask`). So `status --pane
--json` (ticket 0045) answers from the store alone: the journal, the
last plan `plan` or `status` wrote, `shuyi-crew.ron` and the machine for
the cap. It runs no project command and fetches nothing. `--pane`
without `--json` is bad usage (exit 2); in a repository without
`shuyi-crew.ron` it prints nothing and exits 0, as every subcommand does.

**The last plan written.** `plan` and `status` write what they planned,
each item's id, title and row (to run, speculative, or held with its
code), every title the plan saw, the disk each running worker's worktree
takes and the items that wait for a sign-off (both for the pane's cap,
0188), and the journal's length then, to
`<git common dir>/shuyi-crew/pane/plan.json` (written beside, then
renamed over, under the store's lock). Its **landed window** is where
this stretch of work's landings start: the first plan written starts
one; a plan written from idle (no run open, and the last plan queued
nothing) that queues work starts a new one; any other keeps the last
one's, so a stretch's landings stay counted while it ends. `plan` and
`status` keep it; the pane's board counts a course's landings, from its
event (below).

**The conductor's course only** (ticket 0110). The studio is the
conductor's view: the board holds the course's items, and only them,
whatever else the journal holds (a run open on another branch, one merged
outside `land` that no landing was journaled for). With no course in
force the board is empty: no runs and no groups, every count 0. The
other fields answer as always (`cap`, `level`, `plan_age`), so the
pane draws its whole UI, ready for a course to start, and the band, which
only counts pieces, draws nothing.

The answer, its schema
[`crates/shuyi-crew/schemas/status-pane.v1.json`](../crates/shuyi-crew/schemas/status-pane.v1.json)
(`shuyi-crew/status-pane/v1`):

| Field | What |
|---|---|
| `cap` | the run's cap and what bound it, as `status` gives it, its `memory` too; with a usage reading in force, its `usage` and `why` (ticket 0050), outside the digest |
| `goal` | the course's title in the user's words; `null` without a course or a title |
| `chats` | `true` when the course's workers are chats of their own (`course --chats`, ticket 0244), left out otherwise: Shuyi Studio then has Claude Code compact the conductor's chat inside a turn, and never runs `/compact` there ([`course.md`](course.md#the-conductors-own-context-0122)) |
| `level` | how much the user is asked (3710's `direction`): `null` until 3710 |
| `runs` | each piece on the board (the course's items; none without a course, ticket 0110): its `item` (a key, never drawn), `title`, `group`, `state`, `reason`, `review`, `session` and `at_work`, and `preview` when it has one |
| `threads` | each pair of live runs with unread messages between them (ticket 0167): `runs`, their two items in order, and `unread`, how many messages of one the other hasn't read, both ways; by the pairs' items, `[]` when nothing is unread. A run's footprint is the one a command last read ([`messages.md`](messages.md#the-piggyback)) |
| `questions` | the questions waiting for the user (3751's posted waiting items, 0039's blocking questions): 0 until they land |
| `reviews` | `{waiting, batch}`: the pull requests held for the user's sign-off and the landed changes in the course's end review (0054): `{0, 0}` until 0054, and each run's `review` `null` |
| `groups` | one per group the conductor named, in the course's order of priority (ticket 0281), `{name, ready, running, waiting, landed, line, named}`, `named` its place by when it was first named, which a new order never changes (`null` for no group): the course's items in it queued in the last plan, with a worker at work, held in the last plan or their open run paused or with no worker at work, and landed since the course's event; the items in no group count under `name: null`. `[]` without a course |
| `next` | what is marked next and hasn't started, the first first (ticket 0281): each `{item}`, a key, never drawn, or `{group}`. Left out when there is none |
| `plan_age` | the journal events since the last plan was written; `null` when none was |
| `me` | the `item` of the open run on the branch of the worktree the command runs in; `null` on `main`, on a detached `HEAD` or on a branch with no open run (ticket 0080). A key, never drawn |
| `unwatched` | each open pull request of the course that isn't watched live, `{number, title, why, since}` ([above](#pull-requests-that-arent-watched-live-0257)); `number` is `null` where nothing said it yet, and `since`, in seconds since the epoch, is left out where it isn't known (ticket 0260). From the store alone; left out when there is none |
| `to_merge` | each open pull request of the course that is `ready` and the user's to merge (ticket 0304), `{number, title, url, why}`, by number: one with no item, one that changes `shuyi-crew.ron`, as `land` journaled, and any in a project with no `land.merge`. From the journal and the watcher's record, never the host; one whose change the user has still to look at isn't in it. A title that starts with its ticket's number loses it; `url` is on `origin`'s host. Left out when there is none |
| `conductor` | the harness's id of the session that conducts, the one that last ran `shuyi-crew step` ([`scope.md`](scope.md#what-is-kept)); `null` when none is noted (ticket 0262). A key, never drawn, and in the digest. The mod marks its own chat as the conductor's by it, so the mark outlives a resume, a compaction, a restart of the app and an update of the mod |

**A run's `session`** (ticket 0086) is the journal's handle for the
item's open start: the one `journal start <item> --session <handle>` or
`--own <handle>` recorded, a successor's once one came. Who records it,
and when ([`live-state.md`](live-state.md), the `work-ticket` skill's
step 2):

- **A conductor**, for each worker it launches: in the Claude desktop
  app the `local_…` id of the linked session it started (ticket 0097),
  else its sub-agent tool's own id (in Claude Code the Agent tool's `agentId`, the `id`
  `$.agent.list()` gives), with `--session`, in the worker's worktree,
  once it has launched it; again for each worker it relaunches on an
  idle run.
- **A session the user started** (`/work-ticket NNNN` in a chat of its
  own), for itself: its own id (in the desktop app the `sessionId` of
  `get_session` of `self`), with `--own`, at its start after the claim,
  and again from a new chat that resumes the run (ticket 0087).
- **A conductor's worker** records none. An `--own` is journaled only
  on a run that a session started with one and no conductor's handle is
  on, so a worker's never takes its conductor's place, before its
  conductor's record or after.

The mod opens the worker when the person clicks it on the map: with
`$.ui.view`, else `open_session_in`, else a drafted line. The snapshot
doesn't say which kind a handle is (the journal does: a `session` event
or an `own-session` one), as the mod needs no kind to choose: it tries
the two ways in that order, and a desktop session's id goes on to the
second wherever `$.ui.view` refuses it or fails, and `$.ui.view`
refuses an id no agent holds (`{ deny }`, Claude Code's `UiViewResult`;
checked by 0096). The map draws a worker as one to open when its handle
is among `$.agent.list()`'s, or, where the app lists
`open_session_in`, any handle at all, so a run the user's own session
works opens in the desktop app's split view (0096). It is `null` with no
handle and whenever `at_work` is false: an idle run's old session could
resume a cut-off turn. Every desk takes a press all the same, and one
that opens nothing says why (0186, [`studio-plugins.md`](studio-plugins.md)). Like `item`, a key:
never drawn, never in a user string, and in the digest.

**A run's `preview`** (ticket 0166) is its change, shown to the user for
their sign-off ([`land.md`](land.md#the-users-look)): `{state, url}`.
`loaded` makes the run needs-you, its change at `url`, or in the pane itself
where that is `null`; `waiting` (another's is before it) makes it waiting;
`conflict` (with the main branch) a snag. A run without one has no such
field.

**A run's `at_work`** (tickets 0089, 0186) says whether a worker is at
work on it: a run of it is open, not idle, and not **never launched**,
a start `step` made (it names a `harness`) that no worker's handle is on
yet, which `step` lists as `unlaunched` or `ask`. A session a message
resumed is at work again once its handle is recorded again
([`live-state.md`](live-state.md)). It is the one fact the counts and
the drawing read: `state` is `working` only where it is true (a worker
that asks, waits or is in a snag sits at its desk in that state), and a
group's `running` counts the runs where it is, less the paused ones. A
paused run (ticket 0130) whose worker's session hasn't ended keeps its
`at_work` and its `session`, so it sits at its desk in the waiting pose
and a press opens it. The map draws a piece with none as an empty desk with
its state's mark, never a person, where it needs the user, and at no
desk where it only waits (0173). It isn't `session === null`: a run
whose start recorded no handle (a session the user started that passed
no `journal start --own`, ticket 0087) is at work all the same. `session` is `null` whenever `at_work` is false. In the
digest.

**`me`** is how the mod knows which worker is this session's without
working it out from a branch's name or the journal (ADR-0187 §6). A
refused edit (`claim --check`) claims nothing and writes no journal
event, so that run's `state` stays `working`; the mod keeps the refusal's
time itself and draws the `me` run's worker amber, in the waiting pose,
while it is recent.

**A run's state** is `waiting` while its open run is paused (`journal
pause` with no `resume` since, ticket 0130), whatever else it waits for;
else it is the first that holds of needs-you (its worker asks
the user in its own session, `journal ask` with no `answered`, `session`
or `finish` of its start since, ticket 0089; a hold for the user,
`question`, or `human` in a plan written before 0089; a posted
question; or a `loaded` preview), snag (a failing
check, a blocking problem, a `conflict` preview, a `failed` or `problem`
hold), waiting (a refused claim still open, a `waiting` preview, any other
hold), working (`at_work`) and
queued (to run, or speculative, with no run open); an open run that is
none of these waits. With a worker at work, a hold of the last plan
isn't read, as the plan was written before the run was live again: that
run's question, failed check, blocking problem and refused claim come
from the journal (0186). An item landed since the course's event
with no run open is landed. Its `reason` is `paused`, or `paused: <why>`
where the why is plain, for a paused run; else the conductor's line for the item,
else its group's, else `null`.

**Plain words only.** The CLI counts and copies; it adds no word of its
own but `paused`, and a hold code reaches no user string: a user reads the
conductor's line, an item's title, or nothing. Every user string
(`goal`, a run's `title`, `group` and `reason`, a group's `name` and
`line`) passes `plain::check`, which refuses an item id (one the store
knows, four digits in a row, `engine#3701`, `E12`), a branch (a run's,
`refs/…`), a file path (a `/` or `\`, a file's extension, a dot-file) or
a hold code (in a code's form: the whole string, in backticks or
brackets, before a `:`; a code with a `-` anywhere; the planner's
`<item> waits:` line). A title that fails it is `null`, and the pane
names that run by its group.

**No clock.** Ages are event counts, as in `status`. The `digest` is
SHA-256 of the answer's JSON without `schema`, `digest` and `cap`'s
`usage` and `why`; two calls on one store from one worktree give the
same bytes, and `--since <digest>` answers `{"unchanged":"<digest>"}`
when nothing changed. `me` is in the digest: a branch switched in a
worktree changes it with no journal event, and `--since` must not hide
that. So two worktrees of one store may give two digests; nothing
compares them, as each session's pane asks with its own.
