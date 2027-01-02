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
| `lock` | held while the journal or the claims are read or written, so two writers take turns, and never through a network call; a waiter waits at most `deadlines.lock_wait_secs` (below) |
| `lock.holder` | who holds `lock`: `pid <pid> at <seconds since the Unix epoch>`, written by the holder once it holds it, emptied when it lets go |
| `journal.jsonl` | append-only, one event a line |
| `claims.ron` | the resources each live run holds |
| `land.lock`, `land.holder` | the land lock of a project landing on its local `main`, and who holds it: its item, branch and attempt ([`land.md`](land.md)) |
| `land/<item>/<attempt>/<step>.log` | each landing step's output, a folder an attempt |
| `land/<item>/lander.lock`, `lander.holder` | held while a lander of the item runs in this clone, so a second `land` of it is queued before it touches the worktree (ticket 0031) |
| `reports/<branch>.json` | the report the worker on `<branch>` wrote for `shuyi-crew report`, which reads it there without `--file`; its brief names the path (ticket 0137). Lost without harm once `report` has journaled it |
| `clone-id` | this clone's id, written once at its first use: a landing's attempt is `<clone>-<folder>`, so two clones' attempts never share a name (ticket 0031) |
| `stderr/<run>/<field>.log` | what a project command wrote to standard error, each call under a `== <line>` header, `<run>` one call of `shuyi-crew` ([`shuyi-crew-ron.md`](shuyi-crew-ron.md#standard-error)) |
| `sizes.json` | the worktrees' sizes read in the last ten minutes, by worktree and by what asked, each with when: `status`, `plan`, `step` and `cap` walk none again before (ticket 0234) |
| `removing/`, `removing.lock` | the build folders of finished work, moved here to be deleted, and the lock the one process that deletes them holds (ticket 0274). Nothing else is ever put here |
| `freed` | what that process deleted and `step` hasn't said yet: a line a folder, its run's start and its bytes |
| `effort.json` | what the last commands under `shuyi-crew run` took: the last 20 of each command line, of the 200 command lines run last ([`shuyi-crew-ron.md`](shuyi-crew-ron.md#what-a-command-took), ticket 0230) |
| `session-need.json`, `session-need.lock` | the memory each run's checks held at most on this machine, which the cap learns a session's need from, and the lock held while it is changed ([`shuyi-crew-ron.md`](shuyi-crew-ron.md#the-memory-a-session-needs), ticket 0189); deleting it starts over |
| `usage-window.json` | the harness's last usage-window reading, written whole by `shuyi-crew usage record`, read by the cap ([`shuyi-crew-ron.md`](shuyi-crew-ron.md#the-usage-window)) |

A file here can be lost without harm to the repository: the journal is
the record of the runs, not the source of an item or a decision.

Its refs live under `refs/shuyi-crew/` (`AGENTS.md` rule 5), on
`origin`, so every clone sees them. In a clone with no remote, a
reservation and a fix's claim are local refs, which every worktree
shares; an exclusive claim stays in `claims.ron`, and the land lock is
`land.lock`:

| Ref | What |
|---|---|
| `refs/shuyi-crew/claims/res/<h>` | an exclusive claim's ref, so a run in another clone is refused too (below) |
| `refs/shuyi-crew/land` | the land lock of a project landing by pull request ([`land.md`](land.md)) |
| `refs/shuyi-crew/ids/<kind>/<number>` | a reserved id ([`ids.md`](ids.md)) |
| `refs/shuyi-crew/fixes/<key>` | the one owner of a check that fails on `main`: its branch, pull request, the commit it was seen on (`shuyi-crew fix`, ticket 0084, [`fix.md`](fix.md)) |

### The lock's bound

Every writer and reader of the journal and the claims takes `lock`:
`journal`, `claim`, `release`, `watch`, and `plan`'s read of the live
runs. What it covers is local: reading and writing `journal.jsonl` and
`claims.ron`, and the git and file-system probes of a run's liveness.
**No network call runs under it** (ticket 0059): a claim pushes its
refs to `origin`, and a release deletes them, between two short holds of
the lock, the claims pending in between ([below](#pending-claims)), so a
slow or stalled `origin` holds no other writer or reader of the clone.
Nor does a pass of `watch` hold it while it fetches, reads the worktrees
or merges ([below](#when-a-pass-holds-the-lock), ticket 0127).
(`land`'s network calls and its own lock are [`land.md`](land.md)'s; `id`'s
reservations take no store lock.)

A waiter still waits at most `deadlines.lock_wait_secs` (120 by default,
[`shuyi-crew-ron.md`](shuyi-crew-ron.md#deadlines)), then fails, writing
nothing, naming the holder from `lock.holder`:

```text
shuyi-crew: <git common dir>/shuyi-crew/lock: waited 120s for the store's lock and gave up: process 4242 holds it, since 1765843200 (131s ago). Nothing was written; try again, and if the same process still holds it, see what it is waiting on (a network git call ends at `deadlines.network_git_secs`)
```

The record is a file beside the lock because a lock on Windows keeps
every other reader out of the locked file.

## The journal

```text
shuyi-crew journal                                print every event, one a line
shuyi-crew journal start <item> [--session <handle>] [--parent <branch>]
                                                  a worker starts <item> on this branch
shuyi-crew journal start <item> --own <handle>    ... a session the user started, with its own handle
shuyi-crew journal finish <item> <outcome> [--branch <b> | --start E<n>] [--why <text>]
                                                  ... and a session of it ends
shuyi-crew journal usage <item> --harness <h> --role <r> --effort <e> --file <json>
                                                  one session's usage, keyed to the start
shuyi-crew journal rework <item> --caused-by <id> <item> is redone because of <id>
shuyi-crew journal ask <item>                     this run's worker asks the user in its own session
shuyi-crew journal answered <item>                ... and has the answer (ticket 0089)
shuyi-crew journal pause <item> [--why <text>]   <item>'s run is paused, its start open (ticket 0130)
shuyi-crew journal resume <item>                  ... and goes on
shuyi-crew journal owe --what <text> --to <user or item> --due <when>
                                                  something is owed: a promise made for later (ticket 0136)
shuyi-crew journal owe --kept E<n>                ... and was done
shuyi-crew journal owe --dropped E<n> --why <text> ... or the user no longer wants it
shuyi-crew journal held <kind> --from <agent id or #pull request> [--by <ms since the epoch>]
                                                  Shuyi Studio held a notice that needs nothing (ticket 0262);
                                                  after `--by` it isn't counted
shuyi-crew journal held                           ... and how many of each kind, since the course began
shuyi-crew journal --compacted [--as <worker>]   <worker>'s chat was compacted (charter.md)
```

Each line is a JSON object, its schema
[`crates/shuyi-crew/schemas/journal-event.v1.json`](../crates/shuyi-crew/schemas/journal-event.v1.json):

```json
{"v":1,"id":"E7","at":1765500000,"branch":"t3703-live","head":"23ba2b8…","kind":"start","item":"3703","worktree":"D:/crew/w"}
```

- `id` is `E<n>`, one more than the line before: unique and rising.
- A start in a course of chats (`course --chats`, ticket 0097) names no
  worktree, and a branch no git has, `shuyi-crew-awaits-a-chat/<item>`. Its
  chat's `journal start <item>`, run in the worktree the app made, writes
  an `adopted` event; every reader then takes the start as made in that
  worktree, on that branch.
- `at` is seconds since the Unix epoch; `branch` and `head` are the
  branch and the commit the writer's worktree was at.
- `kind` is one of `start`, `finish`, `outcome-unknown`, `claim`,
  `release`, `refused` (below, ticket 0016), `share` (below, ticket
  0151), `rework`, `conflict`, `cleared`,
  `overlap` and `overlap-cleared` (the watcher's, ticket 0126), and `land-lock`,
  `land-queued`, `land-released` (ticket 0031), `land-step`,
  `merge-held`, `merge-done`, `merge-refused` and `merge-unknown`
  (ticket 0131), `preview` (ticket 0166), `floor`
  and `push-main`, a landing's
  ([`land.md`](land.md)), and `charter-read`, `ack` and `compacted`,
  the charter's read ids' ([`charter.md`](charter.md)), and `session`,
  `report`, `problem`, `resolved` and `usage`, a conductor's (ticket
  3708, below), and `course`, `course-ended`, `mode`, `sign-off`,
  `retry`, `failed-cleared` and `done-refused`, a course's and the
  user's ([`course.md`](course.md), ticket 3732), and `course-added`,
  the items the user adds to a course and the branches given for them
  ([`course.md`](course.md#adding-to-a-course), ticket 0120), and
  `course-ordered`, the order the user gives it
  ([`course.md`](course.md#the-order-of-priority-0281), ticket 0281), and `groups`, the
  conductor's groups and lines (below, ticket 0045), and `ask` and
  `answered`, a worker's question to the user in its own session (ticket
  0089: its run reads needs-you on the pane from an `ask` until an
  `answered`, a `session` or a `finish` of its start), and `paused` and
  `resumed`, a run the conductor paused on the user's word (ticket 0130,
  below), and `owed`, `owed-kept` and `owed-dropped`, a promise made for
  later and its close (ticket 0136, below), and `notice-held`, a notice
  Shuyi Studio kept from the conductor's chat (ticket 0262,
  [`course.md`](course.md#notices-that-need-nothing)), and `denied`, a
  conductor's worker's call denied while nobody answers a prompt
  ([`studio-hooks.md`](studio-hooks.md)), and `scope-amended`,
  `scope-accepted` and `scope-declined`, the user's scope change to a
  running item ([`scope.md`](scope.md), ticket 0158), and `detached-start` and
  `detached-finish`, a landing started with `land --detach`
  ([`land.md`](land.md); ticket 0142), and `intent`, `reply`, `choice`,
  `agree` and `note`, what runs say to each other while they work
  ([`messages.md`](messages.md), ticket 3730), and `fix`, who fixes a
  check that fails on `main` ([`fix.md`](fix.md), ticket 0168), and
  `waits`, `landed` and `woke`, a run's wait on an item, its landing and
  the push that wakes the waiter ([`messages.md`](messages.md), ticket
  3752), and
  `pull-requests`, the
  watcher's answer for the course's open pull requests (below, *The
  course's open pull requests*, ticket 0185), each with its own fields
  (the schema).
- A `start` that `step` made for an item the plan admitted as
  speculative carries `scored_against` (ticket 0125): each item of its
  `Soft` edges, with the resources the pair shares (`path:<path>` for a
  file, else the resource's id; empty when the score came from a shared
  word). A clean item's start has none. Its brief and `context` name
  them; it lands when it passes, before or after them, and nothing
  holds its landing.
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
- **Who writes a `finish landed`.** The run's own worker, after its
  landing; its conductor; and, for a project that lands by pull request,
  `course`, `step`, `status` and `plan` themselves (ticket 0183), for
  every open start of this clone whose pull request merged with its
  branch's local tip, whoever started it, on the course or off it.
  Before they count what runs, they read the merged pull requests once,
  outside the store's lock: the project's `land.pr_state` for each open
  start's branch where it names one, the looks sharing one
  `network_git_secs`, else one question to GitHub for all the branches,
  through `gh`, where `origin` is on `github.com` (ticket 0254). A run is
  closed only on proof that what merged has its tip: GitHub's merged head is
  that commit or descends from it, or `land.pr_state` answers `merged` and
  the tip is on the main it lands on (a squash is proven by GitHub's answer;
  without GitHub it stays a run). So a local branch that is only behind, as
  after GitHub's *Update branch*, lands its run (ticket 0307); one that made
  no commit and waits for no merge lands only at the very tip that merged. A
  branch with a commit the merged head lacks, pushed or not, is still work,
  and stays a run. A merged head this clone lacks is fetched by its id, no
  ref written. Where it can't be, or nothing names it, a run that waits is
  neither closed nor offered again, and a note says what couldn't be read
  and the `journal finish … landed --start E<n>` that
  closes it by hand. An idle run that said nothing of a wait, its merged head
  not to be read, is journaled once as `ended-unfinished --waits merge`, so
  no plan offers it either, until a later read can tell.
  And only by a merge made since the run started (ticket 0215): a ticket
  worked on the branch that first carried it starts at a tip that merged
  already. GitHub gives the merge's time (`mergedAt`); for
  `land.pr_state` it is that of the merge commit that brought the tip into
  main, and one in the start's own second is after it. Where the time can't
  be told (GitHub gives none, or the tip is on main's own line, as after a
  fast-forward), the run stays a run, with a note that names the `journal
  finish … landed --start E<n>` to close it by hand. Each
  proven start gets `finish <item> landed --start E<n>`, its `why` naming
  the pull request and the tip, under the lock held only to write, where
  the start is still open and its branch still at that tip: a second
  caller writes nothing, and a run that commits during the read stays a
  run. A read or a `finish` that fails is a note (in `step`'s `notes`,
  else on stderr), and that run still counts. A run's `finish landed`,
  whoever wrote it, lets go of its claims, here and on `origin`, at the
  next `step`, before it plans, its worktree there or not (ticket 0134);
  `release --holder` isn't needed, and isn't refused for a landed branch.
- **`finish` takes `--branch` and `--start` together** when they name one
  run, and is refused, naming the mismatch, when they don't. A second
  `finish landed` of a run that landed writes nothing, says so and exits
  0 (ticket 0134).
- **A landed run's local branch goes with its worktree** (ticket 0134), on
  a project that lands by pull request, once its tip is known to be out: it
  is `origin`'s tip of the branch, the tip the pull request merged, or a
  commit of main. A squash leaves the branch unmerged in git's eyes, so
  that is the test, not `git branch -d`'s. One with a commit never pushed
  is in `step`'s `kept`, with why; one checked out is left.
- **What a project does of its own at a landing** is its `land.landed`,
  run by `step` once for each landing of the course in force. The landings
  done with are in the store's `landings`, a finish id a line.
- **When a landed run's worktree goes** (ticket 0215). `step` removes one
  that a step made once its item landed, its worker's session is known to
  have ended and no process runs in it. A `finish landed` by the run's
  worker or conductor says the session ended; after one Shuyi Crew wrote
  itself, the journal must have the session's end: an outcome that ends a
  session (`ended-unfinished`) or the worker's `usage`, with no new handle,
  question, answer or claim of its branch since. Else it is in `step`'s
  `kept` with why, and the next step looks again. A worktree with changes, a
  locked one and one in use are kept too. The removal is whole or not at
  all: the folder is renamed to `<worktree>.removing` first, which Windows
  refuses while it is in use, then emptied, its `.git` last; elsewhere a
  read-only folder in it is refused before anything is deleted. One that
  fails all the same is moved back with its tracked files, and one cut off
  is ended by the next step. A worktree Shuyi Crew made doesn't wait for
  ever for an end nobody journals: six hours after both the landing and the
  run's last sign it goes, by the other rules (ticket 0274). Its build
  folders are moved out first, as below, and then `step` doesn't wait for
  their deletion; one that can't be moved (the worktree is on another volume,
  say) is deleted with the rest, by `step` itself.
- **When a finished run's build folders go** (ticket 0274), the ones
  `session.build_folders` names. The worktree, its branch and every other
  file stay. `step` looks at the worktrees that a `step` or `next` made and
  git lists as linked ones of this clone: never the main checkout, the one
  the call runs in, the app's, one a person made, or one a chat still sits
  in. The run must be the worktree's last, its session ended, its branch
  taken by no later run, and not launched or resumed by this very step.
  - **At the next step:** a run that waits for its merge (`--waits merge`)
    whose pull request's last verdict is `ready`, and an `abandoned` one. A
    change in the worktree, or a sign since its end, gives it the six hours.
  - **Six hours after its last sign:** any other run whose session ended.
    A sign is any event of the run or of its branch: a handle, a question,
    an answer, a claim, a `finish`.
  - **The look.** No process may run in the worktree; where none can be
    listed, nothing goes. The folder must be a real one, neither it nor a
    part of its path in the worktree a link or a junction; git must ignore
    it, track no file in it and have no worktree in it. Another clone's
    worktree in it keeps it too: each `.git` file in the folder must name a
    repository that is in the folder as well, as a test's does. An ordinary
    clone in it is taken for the build's and goes. The journal is read again
    under the store's lock right before the move.
  - **Moved first, deleted after.** The folder goes to `removing/` in one
    rename. Windows refuses that while a file in it is open, and so does
    another volume: then nothing is touched, and the next step looks again.
    A process in the background, one for the clone, at a priority below
    normal, deletes what is there and follows no link. What it can't delete,
    or a killed one left, is the next one's.
  - **What is said:** `freed` in `step`'s answer, one line in its prose, by
    the first step after the deletion and from 10 GiB on. Less is added to
    the next. It wakes nobody.
- **A landed run's kept claims are no run at work** (ticket 0183): a
  branch whose last run landed, with no start and no claim since, isn't
  among `status`'s running runs and pairs with no run for `conflict` or
  `overlap`. A claim it takes later makes it one again.
- **Outcomes are a closed set** (ticket 3708): `landed`, `abandoned`,
  `capped:<cap>` (`tool-calls`, `bytes`, `context`, `time`),
  `errored:<class>` (`api`, `usage-limit`, `harness-crash`,
  `model-mismatch`, `tool`) and `ended-unfinished`; `finish` refuses any
  other word, naming the allowed ones. Only `landed` and `abandoned`
  close the start. `capped`, `errored` and `ended-unfinished` end a
  session of an open run (refused when its start isn't open): the start
  stays open, the run is **idle**, takes no slot, and `plan` offers its
  item again, to resume in the same worktree and branch, unless it only
  waits: `ended-unfinished --waits merge` (its pull request's merge) or
  `--waits lock` (the land lock, [`land.md`](land.md)) says there is
  nothing for a worker to do yet, so it isn't offered, and its claims are
  held as a run's (ticket 0195). A finish without `waits` reads as one
  when its `why` has the worker's brief's words, or its landing is still
  queued. The read of ticket 0183 ends a wait for a merge that won't
  come: a pull request closed unmerged, its head the branch's local tip or a
  descendant of it, or merged without that tip. One whose head can't be read
  ends no wait (ticket 0307). A reader takes
  an outcome word it doesn't know, an older journal's, as `other`,
  never as a failure, and it closes the run as it did when written.
  `--why` says why in at most 2,048 bytes; longer is refused, never cut.
- `start --session <handle>` records the worker's session (the
  harness's task or session id). On an open start, a handle new to it
  journals a `session` event: a successor took the run over, which is
  live again. The same handle again journals nothing, but on an idle
  run, where it is journaled too: a message resumes an ended session
  under its own id, and the run is live again (ticket 0186; `journal
  sessions --handle` and `--own` alike). An idle run whose branch has
  claimed since its session ended gets a note from `step`, naming the
  call that records its worker: a sign, never proof, so the run stays
  idle until that call. It is the
  conductor's record of its worker (ticket 0086).
- `start --own <handle>` records the session's own handle (ticket
  0087): a session the user started, never a conductor's worker. It
  journals an `own-session` event on the start it makes, and on an open
  start only when that start was made with `--own` and no conductor's
  handle (the start's `session`, a `session` event) is on it; otherwise
  it journals nothing and says so, exit 0. So a worker's own handle
  never replaces or pre-empts its conductor's, in either order, and a
  conductor that takes over a run the user started takes its handle for
  good. `--own` goes without `--session` and `--parent`.
- `start --parent <branch>` starts a sub-agent's branch under its
  parent's open run of the same item: parent and child are one holder
  (the child claims as its parent, so neither's commit is refused on the
  other's claim) and one run (the child takes no slot, and the watcher
  never merges the pair).
- `usage` records one session an item spawned (`worker`, `successor`,
  `sub-agent`, `validator`), keyed to the item's start (this branch's,
  `--branch <b>`'s or `--start E<n>`): what the harness reported, from
  a JSON file whose fields are the schema's `usage` ones; a field the
  harness's `harnesses.ron` row doesn't report is refused, so a field is
  absent, never 0. Beside it, Shuyi Crew's version, the effort, and the
  digests of `shuyi-crew.ron` and `harnesses.ron`. It is written apart
  from the `finish`, so a usage write that fails never fails one.
- `step` and `journal sessions` (ticket 0102, [`course.md`](course.md))
  write the conductor's side of these: a `start` `step` makes carries
  the `harness` and the `effort` its worker is launched at; each handle
  `journal sessions` is given is a `session` event on the item's open
  start; and each usage it is given is a `usage` event keyed by the session's handle to that handle's
  start, open or closed, carrying the handle as `session`, so one
  session's usage is journaled once.
- `report` (`shuyi-crew report`, [`conduct`](../studio/skills/conduct/SKILL.md))
  and `problem` and `resolved` (`shuyi-crew problem`) are a conductor's
  run's: see their help.
- `land-step` carries `ms`, the step's wall-clock milliseconds, from
  ticket 3708 on.
- `rework`'s `caused_by` names the item or decision that made the redo
  necessary, so a grader tells a redo another item caused from an item's
  own defect. Shuyi Engine's `engine#3716` isn't done yet: when it is,
  this event takes the shape its grader's fixture defines.

**A paused run** (ticket 0130): `journal pause <item>` writes a `paused`
event on the item's open start, `journal resume <item>` a `resumed` one.
Both quote `--ack R<n>`, are called from any worktree of the clone (with
two open runs of the item, from the one that is meant), and are safe to
repeat: a pause of a paused run journals nothing unless it gives a new
`--why`, nor does a resume of one that isn't paused. In between, the
start stays open and the run keeps its claims and its worker slot; the
pane reads it `waiting` ([`status.md`](status.md)); `step` launches
nothing for it, new, resumed or never launched, and names it in its
notes; it takes no turn at the land lock; `announce` leaves it out; and
the end report counts it as paused. Nothing else ends a pause, neither a
handle recorded again nor its session's end. Resumed, the run is as it
was: one whose session ended meanwhile is offered again by the next
step.

**What is owed** (ticket 0136). A chat that promises something for later
writes it down in the turn that promises it: `journal owe` journals an
`owed` event with `what` (one line, at most 300 bytes), `to` (`user`, or
an item's id for its worker) and `due`. It is open until an `owed-kept` or
an `owed-dropped` names it, whatever a chat, a note or a summary says.
Whether an open line is due is computed from the journal at each reading:

| `due` | It has come |
|---|---|
| `after-compaction` | at the first `compacted` after it of the checkout it was written in (its branch) |
| `after:<item>` | at the item's `finish landed`; at once when it had landed already and wasn't started again |
| `course-end` | once nothing is left to run (`step` and `status`, which plan: nothing admitted, no open run), at a `course-ended`, or when another course replaces this one, whatever its items came to |
| `next-message` | at once |

`status` prints every open line, the due ones first; `step` prints the
due ones, and every open one once nothing is left to run; the end report
has them under a heading of their own; and the compaction hook adds those
of its own branch ([`studio-hooks.md`](studio-hooks.md)). `watch
--until-event` and `watch --now` count the one `compacted` that made a
line of the conductor's due, and no other compaction, so a reminder never
wakes a chat with nothing to say. The hook on a turn's end never holds a
turn for one. Any session may write and close a line; neither quotes a
read id.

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

### The conductor's groups and lines

Which work goes in which group is judgment, and judgment is the
conductor's (ticket 0045): when it starts a course it names a few groups
("lighting", "shadows", "tests"), puts each of the course's items in one,
may revise them, and writes a short plain line for a group or a waiting
item ("after your answer", "after lighting"). Shuyi Crew records those
choices and counts per group; it infers no group, parses no ticket file
(`AGENTS.md`, rule 4) and asks the project for none.

```text
shuyi-crew groups [--group <name>=<id>,<id>...]... [--line <name or id>=<words>]... --ack R<n>
```

It writes one `groups` event, so it quotes a fresh read id like every
state-changing call ([`charter.md`](charter.md)):

```json
{"v":1,"id":"E31","at":1765500000,"branch":"main","head":"23ba2b8…","kind":"groups","groups":[{"name":"shadows","items":["0004","0005","0003"]}],"lines":[{"group":"lighting","line":"after your answer"},{"item":"0004","line":null}]}
```

- **A call names only what it changes.** A group given replaces that
  group's items; an item is in one group, so naming it in another moves
  it; a group given with no ids is removed, with its line. A line
  replaces that group's or that item's line, and `<target>=` clears it.
  A `--line` target is a group in force after the call's own groups,
  else an item the store knows; any other is refused.
- **The groups in force** are the last `course` event's (its `--group`s)
  revised by each `groups` event after it, and by each `course-added`
  event's groups the same way (`course --add --group`, ticket 0120: the
  event holds each group it names whole, the items it held and the ones
  that joined it, and the others and every line stand), in the order
  `course-ordered` events give them, else the one they were first named
  in (ticket 0281); a new course starts anew,
  and with no course in force the `groups` events after the last
  `course-ended` stand alone. With a course in force, a group naming an
  item off it is refused.
- **Plain words only.** A name or a line holding an item id, a branch, a
  file path or a hold code (`shuyi_crew_plan::plain::check`, the rule
  the pane's every string passes) is refused, naming the string and what
  it holds, and nothing is written; so are a course's `--title` and its
  `--group` names.
- `status` prints the groups and lines in force and each held item that
  has no line (`unworded`), so a compacted chat reads them back and sees
  what it hasn't worded; `status --pane --json` counts each group's
  items ([`status.md`](status.md#the-panes-snapshot)).

#### Groups out of balance

Which item goes where is the conductor's; whether the result is balanced
is arithmetic, so Shuyi Crew reports it (ticket 0152), and moves,
renames and refuses nothing. `course`, `course --add` and `groups` answer
with one `regroup:` line per thing to settle, each saying what to do, and
`status` has the same as `regroup`; balanced groups print nothing.

```text
regroup: 0131 is in no group: put it in one of lighting (4), shadows (3)
```

Only the course's items that haven't landed count: `n` of them, in `g`
groups that hold at least one. The four rules:

- `ungrouped`: an item in no group, once any group is named (the pane
  draws it in "Other"): one added with no `--group`, or a blocker the
  goal's unfolding pulled in.
- `alone`: a group of one item, when `n` is 2 or more. A group whose
  other items landed isn't alone.
- `crowded`: a group of more than twice the mean (`count * g > 2 * n`),
  or of more than 8 items and more than a sixth of `n`, rounded up.
- `many`: more than 6 groups.

At most six groups of even size report nothing, so the conductor can
always regroup until the report is empty.

## Claims that grow on first write

Tickets name about a third of the files they end up touching, so a
claim made up front misses most of a run. A run claims a resource when
it is about to commit it (staging alone claims nothing); an edit never
claims (3731), but the
watcher sees two runs on one resource before either commits
(*Overlaps before a commit*, below):

```text
shuyi-crew claim --staged       claim what the staged paths write
shuyi-crew claim <path>... --ack R<n>   the same, for these paths
shuyi-crew claim --check <path>... [--json]   whether a claim would be granted, claiming nothing
shuyi-crew claim --share <resource> --with <item> --ack R<n>   let <item>'s run in on what this run holds
shuyi-crew release              let go of this branch's claims
shuyi-crew release --holder <branch>   let go of <branch>'s, on origin too, once it is gone
shuyi-crew release --holder <branch> --force --why <reason>   the user's: free a run they say is abandoned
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

**A merge claims only the branch's own paths** (ticket 0145). While a
merge is in progress (`MERGE_HEAD` exists), `claim --staged` and the
commit's hook leave out each path whose staged entry, its content and its
file mode, is the merged branch's own: it came in with the merge, so the
commit neither claims it nor is refused for a run that holds it. What is
left is the branch's own work: a conflict resolved to anything but the
merged branch's version, a path merged from both sides, a path changed on
top of the merge (its file mode alone counts), and every path a `git add`
in the command names. A `git merge` that commits at once claims nothing:
the paths of the branch it touches were claimed by the branch's own
commits.

**A path that holds a shell's character** (`$`, a backtick, `%NAME%`;
tickets 0128 and 0154) is claimed when a file of the worktree is named
so: in its index, on its disk, ignored or not, or in `HEAD`. Git says,
given the path literally. Any other is a word no shell expanded: the
claim is refused, exit 3, naming it, and a run's next claim lets go of
one an older version stored, unless a worktree of the clone or the
run's history has a file so named.

### A claim holds a landing, not a commit

No commit is refused for another run's claim (ticket 0151): work left
uncommitted because another run holds a resource is work one wrong git
command loses. `claim --staged`, and the commit's hook, claim what is
free and make the rest a **wait**: exit 0, the commit made, one
`refused` event a holder (below). What it means is said once per
resource and holder, never again while that event is open: the branch
can't land before the holder does, unless the holder shares.

```text
shuyi-crew: the commit goes ahead, and this branch now waits: it writes what another run holds, so it can't land before that run does:
  rules (rules.txt) is held exclusively by branch `a` (worktree D:/w/a), a live run: its branch and its worktree exist
Recorded: journaled E9: `plan` has the edge 0001 → 0002: 0002 waits for 0001 (branch `a`).
This is said once. Go on and commit as you work: only the landing waits.
This is not a question for the user. Your next steps:
  1. if the two edits can stand side by side, agree on them with that run and ask it to share: it runs `shuyi-crew claim --share <resource> --with <your item> --ack R<n>`, and neither waits for the other;
  2. or, once that run has landed, merge main, then land.
```

What holds is the landing: `land`'s own check ([`land.md`](land.md))
refuses the branch while the other run holds the resource. A wait claims
nothing of the held resource, so it never holds up its holder. Beside an
exclusive `path:` claim of an older version, the commit is made and
nothing is claimed. A claim that can't say what it claimed (a push that
timed out, a pending claim that never finished) still refuses the commit,
as does an unanswered concern ([`messages.md`](messages.md)). An agent's
own `claim <path>...`, and the check before an edit, are refused as
below: nothing is written yet that could be lost.

### Sharing a resource

Two runs that agreed their edits (each adds its own entry to one table)
needn't wait for each other. The run that holds the resource lets the
other in, by its item: `claim --share <resource> --with <item>`. It is an
agent's choice, so it quotes `--ack`, and it journals a `share` event
(`resources`, `holder`, `with`, `with_item`), which reaches the other
run's inbox. From then on both hold the resource: neither's claim, commit
or landing is refused for the other's, a third run's still is, and the
other run's open `refused` on it is closed. The second to land merges
`main` first, as for any overlap. Each may let another run in: all of a
resource's sharers are one group. A run leaves it when it lets go of the
resource (its `release`, its landing), and the others hold on.

- Only a run that holds the resource can share it, with another item
  whose run is open in this clone; anything else is refused, exit 3,
  naming why, and nothing changes. A run in another clone can't be let
  in: a claim's ref on `origin` names one holder.
- That ref stays the one the first holder pushed; once that run lets go
  of it, the other's next claim pushes its own. Between the two, another
  clone may take the resource, and the other run then waits for it.
- Who shares what is read from the journal, never from `claims.ron`, so
  an older build that rewrites that file loses no share. Such a build,
  in another worktree of the clone, knows none: there, the other run's
  claim still refuses.

### A refused claim

A claim is **refused**, exit 3, claiming nothing, when another run
holds a resource it needs and either that run's claim or this write is
exclusive, unless the two share it. The error names each resource, its paths and its holder's
branch and worktree, says whether the holder is live (its branch and
worktree exist), a run in this clone whose liveness git can't read
(ticket 0013), or in another clone, whose liveness can't be read here,
then the sweep's notes, and last the safe next steps (ticket 0015), so
its last line names the recovery (ticket 0029):

```text
shuyi-crew: refused: this write needs what another run holds:
  rules (rules.txt) is held exclusively by branch `a` (worktree D:/w/a), a live run: its branch and its worktree exist
Recorded: journaled E9: `plan` has the edge 0001 → 0002: 0002 waits for 0001 (branch `a`).
`shuyi-crew release --holder <branch>` is only for a run the user says is abandoned.
This is not a question for the user. Your next steps:
  1. go on with what doesn't need it, and commit as you work: no commit is refused for another run's claim, only the landing waits for that run's;
  2. if the two edits can stand side by side, agree on them with that run and ask it to share: it runs `shuyi-crew claim --share <resource> --with <your item> --ack R<n>`;
  3. if your item can't go on without it, report a blocking problem: `shuyi-crew problem <item> --kind other --what <text> --blocking --ack R<n>`;
  4. or wait for that run to land, then try again.
```

The line reads `held by branch `a` …; this write needs it exclusively`
when only this write is exclusive, and `held exclusively by branch `a`
in another clone (<ref> on origin): its liveness can't be read here`
for a ref another clone pushed. Neither the refusal nor the wait the
pre-commit hook shows names `--force`.

Each case also has a text for the user (`claim::Held::user_text`), one
calm sentence with no id, branch, path or hold code in it: "Shadows is
waiting for lighting to finish with the shared shader. Nothing for you
to do." It names the two pieces of work by their groups or their items'
titles, and the resource by the optional `label` of the `resources`
command's JSON.

### A refusal is recorded

A refused claim, and a commit's wait, journals, under the same lock, one
**`refused`** event per blocking holder (ticket 0016): `resources`,
`holder_branch`, and `holder_item`, the item of the holder's open start.
Refused on `x` held by `a` and on `y` held by `c`, a claim writes two.
The event's `branch` is the refused one.

- A holder in this clone has its item from this clone's journal. One in
  another clone has none here (the journal is per clone), so a claim
  ref's commit carries an `Item: <id>` line when its run has an open
  start, and `holder_item` is read from it; the event also keeps the
  ref and the commit it pointed at (`refs`). With neither (a ref an
  older version wrote, a run with no start) `holder_item` is absent.
- An event is **open** until its holder releases (a `release` of
  `holder_branch`), or every resource of it is shared with the refused
  run (ticket 0151), or the holder's open start of the time closes
  (landed, abandoned, or let go by the sweep), or, for a holder in
  another clone, until none of its `refs` points at its commit on
  `origin` (when `origin` can't be read, it stays open).
- A refusal on a holder and resources an open event of the same branch
  already names (and, for another clone, the same ref at the same
  commit) writes nothing: the refusal names that event, and a commit's
  wait says nothing.
- `plan` reads each open one as a **discovered edge** from the holder's
  item to the refused run's (the item of the open start of the event's
  branch): the holder's goes first, the refused one waits, code
  `discovered`, its why `<item> waits: <resources> held exclusively by
  <holder's item>`. A holder that refused one run on two resources is
  one edge, its why naming both. An end that `items` doesn't list but that runs is drawn
  as an item of its own, never planned. A holder in another clone whose
  item is known is a run of `plan`'s that takes no slot, holding those
  resources exclusively. With no `holder_item` (or one that is neither
  listed nor running, or the refused run's own), there is no edge: the
  refused item, when `plan` offers it (its session ended), is held,
  naming the holder's branch. A refused run whose session ended keeps
  its claims a holder's, as one a blocking problem holds.
- The refusal message names the event and the edge `plan` draws, or why
  it draws none.

A refusal keeps its call's warnings. When another clone's ref refuses a
claim after the same call pushed a ref for another resource, the
rollback deletes that ref; if `origin` refuses the delete, the refusal
names the ref left there and how it goes: it names the refused branch,
so that branch's next claim of the resource takes it as its claim and
its release deletes it. If the branch never claims it again, the ref
outlives the run: its release frees only what this clone stored, and
`release --holder <branch>` refuses a branch with refs on `origin` and
no claim here (below), so only the user's release of that branch
deletes it. The refusal names no `--force`. A failed delete is not
retried on its own.

### Releasing another run's claims

`release --holder <branch>` frees another run's claims only when this
clone can see that run is gone. It is refused (exit 3), freeing nothing,
ending on the same next steps, while
`<branch>`'s branch and worktree both exist, or when its liveness can't
be read here: a probe of its branch or worktree that fails (ticket
0013), a branch that holds refs on `origin` and no claim here (a run in
another clone), or an `origin` that can't be read. A run at work
and one whose chat crashed look the same, so only the user, who can
tell, frees a live run: `--force --why <reason>`, the reason journaled
in the `release` event as `forced by the user: <reason>`. `--force` is
never an agent's to pass, and no refusal an agent reads offers it.

It prints what it freed, `released 3 claims of `a`; deleted 1 ref on
origin`, or, when nothing, `` `a` holds no claim here or on origin; the
holders are `b`, `c` ``, exit 0 either way.

`claim <path>...` and `claim --share` change state at an agent's choice,
so each quotes a fresh read id of the charter, `--ack R<n>` ([`charter.md`](charter.md)).
`claim --staged` takes no `--ack`: it is the guard before every commit,
not an agent's choice (ADR-0187 §4). What runs it before a commit is a
hook of Shuyi Studio's plugin, `shuyi-crew hook`, which does its work
in process over every path the worktree would commit
([`studio-hooks.md`](studio-hooks.md)), never a tracked hook of the
project. With every hook off, `land` still checks claims before it
lands ([`land.md`](land.md)).

### A check that claims nothing

`claim --check <path>... [--json]` (ticket 0044) says whether a claim of
these paths would be granted, and changes nothing: it writes no claim
and no journal event, uses no read id (it takes no `--ack`), and pushes
nothing. A hook runs it before an edit ([`studio-hooks.md`](studio-hooks.md)).

- It first fetches `origin`'s claim refs, only `refs/shuyi-crew/claims/*`,
  into `refs/shuyi-crew/fetched/claims/*` (pruned, never pushed), with a
  short timeout (10 s, or `deadlines.network_git_secs` when shorter), and
  keeps the time of a fetch that worked in the store (`claims.fetched`).
- It then reads those refs and this clone's own claims, as a claim
  would: a held resource refuses when either side is exclusive (an
  `origin` ref is an exclusive claim, so it refuses a write that isn't); a
  run of this clone known to be gone holds nothing, nor does a claim
  pending whose process is gone (the sweep would let go of either), but
  a ref it pushed holds; one whose liveness can't be read holds.
- **Stale refs never grant.** When it can't reach `origin`, and nothing
  here refuses, it answers **unknown**, with the age of its last fetch. A
  clone with no `origin` has no other clone to read, and is never unknown.

Exit 0 when a claim would be granted, 1 when refused (1 is also an
error, which prints no JSON), 3 when unknown. With `--json`:

```json
{"ok": false, "unknown": false, "last_fetch_secs": 4,
 "refused": [{"resource": "rules", "holder": "a", "exclusive": true}],
 "agent": "refused: this write needs what another run holds: …",
 "user": "This piece of work is waiting for another piece of work to finish with the rules. Nothing for you to do."}
```

`ok` is false when `unknown` is. `agent` is the refusal a claim would
get (above), or why the check can't be made; `user` is one calm line with
no id, branch, path or hold code, empty when the claim would be granted.
`claim --staged --json` answers in the same shape (`last_fetch_secs`
null), its exit codes a claim's. A commit that waits is `ok`, exit 0, its
`refused` naming what it waits for and `agent` the wait's text when it is
new.

`claims.ron` (version 1 while no claim is pending, which a build from
before ticket 0059 reads too; version 2 while one is, its `pending:
Some((op: Claim, pid: 4242, started: 1765843200))`, `op` `Claim` or
`Release`, which such a build refuses):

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
an `Item:` line when the run has an open start (ticket 0016), and a
nonce, so a claim publishes no file. A release deletes the ref with a
lease on its own commit, so it never deletes another holder's. The
local claim holds only once the ref is won; until then it is pending.

Offline, or when `origin` refuses the push, the claim is local only,
with a warning, and the next claim pushes it again, with a warning each
time it fails. A clone with no `origin` keeps its claims in `claims.ron`
alone, written under the lock, which every worktree of the clone
shares; once it has an `origin`, the next claim makes and pushes a ref
for each exclusive claim it holds.

A push that reached `origin` but reported failure is found at its own
commit by the next try, which counts it as pushed; a release also tries
the leased delete of a ref recorded as not pushed, so such a ref never
stays on `origin`.

A push, a read or a fetch that **times out** (`deadlines.network_git_secs`,
ticket 0024) is not "offline": `origin` may hold the ref or not, and no
one can say. The claim fails closed: it is an error (exit 1), so the
commit is too, nothing is claimed, and each ref it pushed is taken back,
the one whose push timed out too, leased on its own commit (a take-back
that fails is a warning naming the ref). A release whose delete times out releases nothing, so the
next release leases on the ref again.

### Pending claims

The lock is what keeps two worktrees of one clone from claiming one
resource at once: a claim reads `claims.ron`, finds the resource free,
and writes its claim, under the lock. Since its push to `origin` runs
outside the lock (ticket 0059), a claim that pushes takes three steps:

1. **Under the lock**, it checks the claims of the other runs, is
   refused on what they hold, and writes each resource it newly claims
   as **pending** for its holder, with its process id and start time.
   A pending claim holds, as a claim does: a claim of the same resource
   in another worktree is refused, naming it (`rules (rules.txt) is
   being claimed by branch `a` (worktree D:/w/a), its push to origin in
   flight: it holds until that is done`). A claim of a resource pending
   for its own holder in another process (a sub-agent's and its
   parent's, ticket 3708) waits for it, at most
   `deadlines.lock_wait_secs`.
2. **Without the lock**, it pushes the refs of its new exclusive
   resources, then those of its held claims that are local only.
3. **Under the lock again**, it makes its pending claims held (pushed,
   or local only with a warning, as above) and journals the `claim`
   event; or, when another clone holds one or a push timed out, removes
   them, the refs it pushed taken back between steps 2 and 3, and is
   refused.

A claim that pushes nothing (no `origin`, nothing exclusive or local
only) is one step under the lock. A release takes three steps the same
way: its claims are marked pending release under the lock (they hold,
and no other release takes them), their refs are deleted on `origin`
without it, then they are removed and the `release` journaled under it,
or, when a delete timed out, held again as they were. A claim another
process is claiming or releasing now is kept by a release, with a
warning, until that is done.

A pending claim whose process is gone (it died between the steps) holds
until the sweep sees that: its process id no longer runs, or runs a
process started at another time. The sweep then lets go of it, a
`release` event whose `why` says `its process ended before its claim or
release was done (pid <pid>)`, its ref deleted with a lease on its own
commit in case the push reached `origin`; the run itself lives on.

### A run that is gone

A run is live while its branch and its worktree both exist; a crashed
chat leaves both, so its claims hold. Each `claim` and each pass of
`watch` first lets go of every run that is gone (its branch deleted or
its worktree removed): its claims are released (a `release` event whose
`why` says what is gone), and each `start` it left open is closed by an
`outcome-unknown` event, so the history never ends on an open start.
The sweep takes the lock itself and deletes the refs between two holds
of it, as a release does; the run is let go of, its starts closed, once
it holds no claim. One a claim of which another process is claiming or
releasing now is kept, with a warning, and the next sweep tries again.

Each pair naming its branch whose last state is a conflict gets a
`cleared` event whose `why` says what is gone (ticket 0017): the branch
is never merged again, so nothing else would clear it, and a conductor
that pauses on conflicts would keep the other side paused with nothing
saying why.

Only a run known to be gone is let go of. When git can't answer
(it fails to start, the repository can't be opened, the branch's ref is
broken) or the worktree's path can't be checked, the run is kept, its
claims and its start untouched, and a warning names it and the error.
So is a gone run whose release times out (a delete of its ref on
`origin` that doesn't answer, ticket 0024): nothing of it is released,
no `outcome-unknown` is journaled, and the next sweep tries again.

## The watcher

```text
shuyi-crew watch [--every <seconds>] [--once] [--base <ref>] [--fetch] [--until-event --after E<n>]
```

Every `--every` seconds (60), it merges every pair of live branches,
and each with the base, in memory (`git merge-tree --write-tree`, which
writes nothing to any worktree). The live branches are those with a
claim or an open start. A pair that starts to conflict, or conflicts on
other paths than before, or on the same paths marked otherwise, is a
`conflict` event naming both sides and the paths; a pair that merges
cleanly again is a `cleared` event. What the journal last said of a pair
(its paths and their marks) is its state, so a pair that keeps
conflicting is one event, across passes and across watchers. `--once`
runs one pass. A base that doesn't exist is left out, with a note.

**The base** is the `main` an item lands on, as `land` rebases on it
(ticket 0019, [`land.md`](land.md), step 2): the local `<main>`
(`land.main`) for a project landing on it (`LocalMain`, the default, so
a project without a remote is watched against its local `main`), and
`origin/<main>` for one landing by pull request. `--base <ref>` names
another.

**How stale it may be.** The local `main` is as current as the clone:
a landing moves it. `origin/<main>` is what this clone last fetched,
and nothing else in Shuyi Crew fetches it but `land`. Without
`--fetch`, a landing made from another clone or on the forge is not a
conflict for the runs here until something fetches it. With `--fetch`,
each pass first fetches `origin`'s `<main>` into
`origin/<main>` (`git fetch --no-recurse-submodules
--no-write-fetch-head --no-tags origin
+refs/heads/<main>:refs/remotes/origin/<main>`): the destination is
explicit, as a bare `git fetch origin <main>` moves `origin/<main>` only
when the clone's fetch refspec covers it; no tag is made; and no
submodule is fetched, so a submodule whose remote can't be reached
fails nothing. The base is then as stale as one pass (`--every`). A
clone without `origin`, or a fetch that fails, is a note, and the pass
compares with what was last fetched. Nothing is pushed.

**Mechanical conflicts.** The paths of a `conflict` that `land` resolves
on its own are listed again in its `mechanical` (left out when none is;
journal schema v1.1, which an older reader passes over). A path is
mechanical when:

- the project's `resources` command, given the conflicting paths, puts
  it in a resource marked `regenerated` ([`shuyi-crew-ron.md`](shuyi-crew-ron.md)):
  `land.regenerate` rewrites it, and `land.mechanical`, which prints the
  paths of the `regenerated` resources, takes `main`'s side of it in the
  rebase. A lockfile two items each add a dependency to is one;
- both sides have it: a path either side deleted (no stage 2 or no
  stage 3 entry in `merge-tree`'s output) is no regenerated file's
  conflict, and `regenerate` need not write it back;
- and no commit of a run's range (from its fork with the base to its
  tip; for two runs, either's) deletes it, though a later one adds it
  back: the merge of the tips shows all three stages, but the rebase
  replays that commit and stops on the deletion (`git log
  --diff-filter=D`).

A resource the answer doesn't mark `regenerated` makes no path
mechanical, an append-only one among them: two appends at the same end
of a file conflict in content, the rebase stops on it, and no step of
`land` resolves it. A `resources` command that fails is a note, and no
path is marked: a conflict is never hidden. The conductor pauses a run
only on a conflict with a path that isn't mechanical
([`journal-events.md`](../studio/skills/conduct/references/journal-events.md)).

**Submodules.** When both sides move a submodule, `merge-tree`
fast-forwards it only if this clone has both commits, and otherwise
reports a conflict, which the watcher journals as it is, not
mechanical. `land`'s rebase, lacking the same commits, stops on it too,
so the pause is not needless there; `--fetch` stays non-recursive, and
the submodule is judged with the commits this clone has.

**Other clones' runs** (ticket 0020). With `--fetch`, each pass also
finds the runs of other clones (a cloud session, a second machine, a
teammate) on `origin`, read-only:

- the branches its claim refs (`refs/shuyi-crew/claims/res/*`) name,
  each claim commit's `Branch:` line, and the heads of its open pull
  requests where `gh` can list them (`gh pr list --state open`; a pull
  request counts only when its head's repository is `origin`'s, since a
  fork's branch isn't on `origin`). A claim commit whose `Item:` the
  project's `commands.done` names finds no run (ticket 0147: a branch
  pushed with no pull request, whose item landed another way); an open
  pull request still does. Without the command, or when it fails (a
  note), each claim ref counts;
- of those, the ones that are branches on `origin` (`git ls-remote`), are
  not `<main>`, have no pull request merged or closed at the tip `origin`
  has (`gh pr list --state closed`) and none open (ticket 0121: a claim
  ref a finished run left behind names no live run, and a branch pushed
  to after its pull request closed is work again), and are not a branch
  that is or was a run of this clone
  (its own claim refs and pull requests are on `origin` too), are fetched
  into `refs/remotes/origin/<branch>` as `<main>` is (forced, no tag, no
  submodule, no `FETCH_HEAD`), in one fetch;
- each live branch of this clone is merged with each, as a pair whose
  other side is `origin/<branch>`. A `conflict` with one names it so, and
  its `pr` is the pull request's URL when one is known. Two other clones'
  runs are not merged with each other, nor with the base: that is their
  clones' watchers'.

Nothing is pushed, and nothing crosses clones but what `origin` already
holds: the journal, messaging and the `path:` claims stay per clone
(3730). The conductor pauses nothing on such a conflict
([`journal-events.md`](../studio/skills/conduct/references/journal-events.md)).

A pass whose reads and fetch all succeed writes `cleared`, with `why`
`remote run gone`, for each pair still in conflict with another clone's
run it no longer finds, when it knows the run is gone: its branch is no
longer on `origin`, or it is but has no claim ref and no open pull
request, every one read, or its pull request is merged or closed at its
tip (ticket 0121). A done item's claim ref counts as none here (ticket
0147). A pass that can't read the merged and closed pull
requests says so in a note, and takes none of their branches for
finished. A pass that can't list `origin`'s refs, or
fetch the claim refs or the branches, merges no other clone's run and
clears none, and its note says why. A pass that can't read the open pull
requests (no `gh`, not signed in, an `origin` on no forge `gh` knows)
says so in a note, still watches the claim refs' branches, and clears
only the pairs whose branch is gone from `origin`: one still there may
be a pull request's head. Without `--fetch`, no other clone's run is
read, merged or cleared.

**What stays invisible.** Work in another clone that isn't pushed, or is
pushed on a branch with no claim ref and no open pull request (an
ordinary claim pushes no ref: only an exclusive one does), or a pull
request from a fork, is not seen until it lands on `<main>`, or until it
meets this clone's work in a pull request. A branch of another clone
that has the name of one of this clone's runs is taken for this clone's
own, and not watched.

A run that ends by `finish` or `release` rather than by the sweep is no
longer live either: the next pass clears each of its pairs still in
conflict, with `why` "`<branch>` is no longer a live run". A `cleared`
with no `why` is a pair that merged cleanly again.

Only the store's errors end the watcher (ticket 0017). A pair git can't
merge, such as one whose branch was deleted after the pass read the
runs or whose ref git can't read, is a warning naming the pair and
git's reason, its state kept, and the pass goes on to the other pairs.
Each side is resolved to a commit before the merge: `git merge-tree`
exits 1, its "they conflict", for a side it can't read too. Each pass
ends by writing its time to `watch.pass` in the store, and `status`'s
clock shows how long ago that was ([`status.md`](status.md#the-clock-beside-the-body)),
so a watcher that died is seen, never read as "no conflicts".

### What a pass asks git

A pass starts git by the run, never by the pair (ticket 0264): 50 runs
are 1,275 pairs, and five processes a pair took minutes.

- One `git for-each-ref` reads every branch, for the sweep and the
  merges. A branch it doesn't list is asked for on its own before it
  counts as gone, as git leaves a ref it can't read out of the list.
- One `git merge-tree --stdin` merges 64 pairs at a time, so a pass that is
  stopped loses no more than one git's answers (0291). Git ends there on a pair
  it can't merge: that one is asked on its own, for its warning, and
  another git takes the pairs after it. A project's merge driver could
  take pairs from git's input: where one is configured and an answer is
  missing, each pair is asked on its own instead.
- One `git status` a run reads its worktree, and three more read its
  commits, only when its branch or the base moved.

How two commits merge, and what a run's commits change, is kept in
`merges.json` in the store, by the commits' ids, so the next pass and the
next watcher ask only about a commit that moved. A pass drops what it
didn't use, unless it was stopped. A file that can't be read, of another version, or written
under other rules counts as none: git's `merge.*` and `diff.*` settings,
the clone's `info/attributes` and every `.gitattributes` of the worktree
but an ignored one. A path's
mechanical mark isn't kept: it hangs on the project's `resources` command
too, asked at each pass.

### A pass keeps no listener waiting

`watch --until-event` looks at the host first. Its pass then runs on a
thread of its own (ticket 0291, `watch/aside.rs`), one at a time: a timed
pass that comes due while one runs is left out, the look at the host never.
What a pass journals ends the wait once the pass is over, and each of its
notes is said once a watcher.

- Each of its git calls that reaches no remote has `command_secs`. One past
  it is stopped with what it started, and is a note; a later pass tries
  again.
- A watcher that ends, on news or for another, stops its pass: no call
  starts any more, and the one that runs is stopped with what it started (a
  fetch has 5 s to end by itself, so it leaves no ref locked). What the pass
  deletes on `origin` or writes to the journal is finished first. Nothing is
  journaled of what a stopped pass read, but how commits merge is kept.

`watch --once`, `watch --now` and a `watch` with no `--until-event` listen to
nothing, and run their pass as before.

### When a pass holds the lock

A pass takes the store's lock for short reads and writes only (ticket
0127), so `course`, `journal` and `step` never wait for its fetch or its
merges, however many live branches there are:

1. **Without it**, `--fetch` fetches. The sweep of gone runs then takes
   it as [above](#a-run-that-is-gone) says.
2. **Under it**, the pass reads the live runs and the journal's last
   event number.
3. **Without it**, it reads the runs' worktrees and merges every pair,
   the `resources` command and the reads that mark a path mechanical
   included.
4. **Under it again**, it reads the runs and each pair's last state anew,
   and writes its events: the `cleared` of the pairs with a gone side,
   the conflicts, then the overlaps.

What step 3 found may be stale by step 4, so there:

- a run that ended meanwhile gets no `conflict` or `overlap`: its pairs
  in conflict are cleared, as those of any run that is no longer live;
- a run started meanwhile, on a new branch or on that of one that ended,
  is left to the next pass;
- a pair another writer journaled since step 2 is left as that writer
  has it, whose reading may be the newer one, and the next pass merges
  it again. So two passes at once journal each state of a pair once, and
  never an older state over a newer.

### Overlaps before a commit

A merge of the tips sees only what is committed; a session of
uncommitted work is invisible to it (ticket 0126). So each pass also
reads, for each live run with a worktree in this clone, the paths it
changes now: committed since its fork with the base (`git diff
--name-status <fork> HEAD`), and staged, unstaged and untracked, not
ignored (`git status --porcelain -z --untracked-files=all`). A file a
commit changed and a later one put back changes nothing; one a commit of
the range touched (`git log --name-only <fork>..HEAD`) counts as
committed even when its last change is uncommitted. A run whose
worktree isn't a folder here is left out; one that git can't read (its
fork with the base included, but for git's documented "no common
commit"), whose worktree is on another branch, or whose `resources`
command fails, is a note, and its pairs keep their state: a run's files
alone would read an overlap on a listed resource as gone. The worktrees
are read without the store's lock ([above](#when-a-pass-holds-the-lock)).
The paths are mapped to resources by the project's `resources` command,
as a claim's are: each path is its own `path:<path>`, and a listed
resource counts for a run only when one of its `paths` is one of the
run's (a command that lists a resource whatever it is given names none
of them). A `work-report.json` at a worktree's root, where a brief
before ticket 0137 had each worker write its report, and a nested
repository are left out.

While a merge is in progress (`MERGE_HEAD` exists), a path staged as the
merged branch has it, its content and its file mode, and not changed
since in the worktree, isn't one of the run's changes (ticket 0201), as
it isn't one the commit claims: a run stopped on a conflict overlaps
nobody on what the merge brought in. Its own change on top of the merge,
staged or not, a path merged from both sides and one still in conflict
count.

Two runs changing one resource is an `overlap` event naming both
branches and the shared `resources`; of them, `uncommitted` lists those
one side changes only uncommitted (no commit of its range touches its
paths in it), `add_add` those holding a path both sides added (absent at
the fork, present in both: a tracked file deleted and written again is
not one), and `mechanical` those only `regenerated` on both sides and
deleted by neither, which `land` rewrites; each left out when empty. One
event per pair state, as for `conflict`: a pass that sees the same
state writes nothing. When the pair no longer shares a resource, an
`overlap-cleared` follows; when a side is no longer a live run, its
`why` says which. A sub-agent's branch and its parent are one run, never
a pair. A state journaled before a side's open start (a run that
ended, and a new one on its branch) is no state of these runs, so the
pair is journaled anew. A pair another pass journaled after this pass
read the worktrees is left to that pass, so two passes at once never
write two states of one pair from readings out of order; the next pass
reads again. Nothing is claimed or refused: this only tells. Another clone's
working trees are never read, only its pushed branches, as above.

An `overlap` ends no `watch --until-event` (ticket 0263, below) but for a branch that claims with no start; it is counted at the next end. Two runs at work agree an owner of the shared file before either commits it
([`journal-events.md`](../studio/skills/conduct/references/journal-events.md)).
An `overlap-cleared` wakes no one.

The watcher only reports. Pausing a run on a conflict is the
conductor's (3708), which reads the event.

`--until-event --after E<n>` is how the watcher reaches a conductor
(ticket 3708): `E<n>` is the conductor's last handled event, and the
watcher exits 0 at the first pass after which the journal holds an
event with a later id that holds something for the conductor (below), of a kind the conduct skill acts on (`conflict`,
`cleared`, `overlap`, `finish`, `outcome-unknown`, `problem`, `resolved`,
`rework`, `refused`, `detached-finish`, `pull-requests`), whoever wrote it: its own pass, a
`watch --once` the user or another session ran, a second watcher, a
run. A `conflict`, `cleared` or `overlap` counts only where one side is a run of
the course in force, a branch a start of one of its items was on, or,
with no course, a branch a run of this clone has held (ticket 0121):
another session's run against an old branch, or anything between
branches outside the course, is journaled and wakes nobody; the stop
hook's unhandled events are counted the same way. It prints those
events, a line each, or, past 40 of them, one line with a count per
kind, the first and the last id, and that each is in `shuyi-crew
journal`, and then the step's line as always. An event already there when
it starts ends it at its first pass; a pass that writes none doesn't.
A harness that notifies on a background command's exit runs it so, and
the conductor starts it again with its new cursor once it has handled
them.

**What it passes over** (ticket 0263). `watch --until-event`, `watch
--now` and the `Stop` hook ask one question of the events since the last
one handled and of the step's answer: is there something for the conductor
to do or tell? There is for:

- a step with a landing, a launch, a run to resume, an unlaunched or
  refused start, something to ask, a detached landing that ended, a
  promise that is due, or an error;
- a session that ended, but for one that only waits for its merge: that
  one is told with its pull request's verdict, or alone once none came in
  2 minutes, or at once where nobody says one. Ended again with its pull
  request still ready, as the conductor was told, it is no news;
- a pull request that merged or closed, or whose verdict isn't the one
  the conductor was last told, by an event or by the step. A `needs a fix`
  for another reason is another verdict; a first `waiting` is none. A read
  that failed never takes the place of the verdict told before;
- a conflict of a run or its pull request with the base when no worker is
  on it, unless it was settled since; and a `cleared` with a paused run on
  a side. A `conflict` or an `overlap` between two runs is none, because
  their workers settle it at `land`, and two that only wait have nobody to
  tell;
- all checks of a pull request finished, unless the conductor was told
  already that it is ready or needs a fix, and that stands;
- every other event the conduct skill acts on, one of a kind this Shuyi
  Crew doesn't know, and a branch that claims with no start to read.

The rest is passed over: it ends no wait, continues no turn, and
`handled` doesn't move past it. A step runs once for it, not at each
pass. The next end prints a line that counts it, `Passed over since E<n>:
4 overlaps, 1 cleared`, and then, where the prose bound has room, a line
each; a watcher started again with the same `--after` counts what an
earlier one passed over. The store's `told.json` holds what the conductor
was last told; a verdict the journal has after it is newer, and wins.

### The course's open pull requests

Where the project names `land.pr_ready`
([`shuyi-crew-ron.md`](shuyi-crew-ron.md#the-verdict-of-a-pull-request),
ticket 0185), or `origin` is on `github.com` (ticket 0254), each pass of `watch --until-event` also reads the base's tip
on `origin`, the pull requests into it that ended, whoever's they are, and
the verdict of each open pull request of the course. It journals a
`pull-requests` event, and ends on it, when:

- a pull request into the base merged or closed, or the base moved with
  none known: one line for **every** open pull request of the course,
  still ready or not, under a head line (`#161 merged`, `the base moved`).
  A base that moved and changed no verdict ends no watcher (ticket 0263);
- a verdict went from ready to not ready, or back: that line alone. A
  pull request not seen before counts as not ready. A read that failed is
  no verdict (ticket 0263): the last one stands, and it is read again at
  each pass. After 10 minutes of failures one line says so, once, and once
  more for a later 10 minutes. A merge or a moved base that finds none of
  them readable is journaled once one is, or once that line is due.

After a merge the host needs a while to work out what still merges. A
verdict that waits only on that says so in its line, and its settled answer
is one more event: the watcher never holds a merge back for it (ticket
0255), and reads it again every 5 s for up to 90 s, then on time. `watch
--now`, which looks only once, waits those 90 s; another merge meanwhile
starts them anew, and one event names both. A base that moved waits 15 s for its pull request to be
listed.

The event is written before it is printed, under the store's lock, which
is held for nothing else here; a second watcher that read at the same time
finds it and writes none. It keeps the base's tip and when the last pull
request seen ended, so a watcher that starts later reports at once what
happened while none ran, and `--after` prints a report that was journaled
and never read. One with no line (the first look, or a merge with no
other pull request open) wakes nobody. `step` and `status` say every line
again at each call, but for the step a watcher runs after such an event.

### One look: `watch --now`

`shuyi-crew watch --now [--after E<n>] [--fetch] [--prose]` (ticket 0097)
is for a conductor that runs no watcher, whose workers are chats of the
desktop app ([`course.md`](course.md), *Where workers are chats of their
own*). It makes one pass (the branches, the host's `land.pr_state` for
each run, or GitHub's answer, the open pull requests' verdicts), keeps no listener, and
prints what `--until-event` prints: every event the conduct skill acts on
since the last one handled, then the step's answer. It keeps that last
event itself (`handled`), up to the first one it didn't print, so a call
needs no number; `--after E<n>` prints them again.

With nothing new, or only what is passed over (above), it is one line and starts nothing. A step still runs
then when it may have something to do: a start with no handle (a launch
the app refused), a run to offer again, a course nobody is at work on, or
a project by pull request that names no `land.pr_state` and isn't on
`github.com`.

A step that fails leaves the events unhandled, so the next call says them
again and tries it again. A pull request the host calls merged, whose merge
can't be proven yet, is looked at four times more, 5 s apart, as nothing
else would look again.

It waits for no event, but after a merge it gives the host the same time
to settle the other pull requests as the watcher does (90 s, at most 300).

`shuyi-crew pr <item> --wait` is the worker's half: it blocks until the
item's pull request merged or closed, by `land.pr_state` (else by GitHub) and
`land.pr_wait`, prints which, and journals nothing. The next look does
the landing, on proof.

### A merge heard by the watcher

Where the project names `land.pr_state` (ticket 0134;
[`shuyi-crew-ron.md`](shuyi-crew-ron.md#hearing-a-merge)), or `origin` is
on `github.com`, where Shuyi Crew reads it itself (ticket 0254), `watch
--until-event` also listens for the pull request of each of the course's
runs that hasn't landed, whatever its session's state: at work, ended,
capped, or its start closed with another outcome. With no course, that is
each open start of this clone, and a closed one while `origin` has its
branch.

- **When it looks**: as it starts, so a merge made while no watcher ran is
  seen at once; at each timed pass; and at each exit of a `land.pr_wait`,
  one kept running beside each open pull request. An exit has the verdicts
  above read at once too. On GitHub, with no command named, Shuyi Crew's own
  listeners say when (below).
- **A host may still say `open` just after it told of the merge.** After
  each exit the state is read again every 5 s for 90 s, with a new listener
  already beside it, so neither a late answer nor a second event is missed.
- **On `merged`** it writes the one `finish landed` of ticket 0183, on the
  same proof, also for a run whose start was closed with another outcome;
  releases the branch's claims and their refs on `origin`; frees the land
  lock where that push holds it; and ends, `step` run first: the worktree,
  the branch, `land.landed`, the plan and the next launches. The step says
  the landing in one line of at most 300 bytes (`landed`): the item, the
  pull request, the commit, what started next.
- **Merges close together are one wake** (ticket 0255): after the first news
  it goes on looking until 3 s pass with nothing new, 10 s at most, whatever
  hangs: no call then has longer but those that finish a landing. The other
  open pull requests' verdicts are read once with it: one the host hasn't
  settled says so, and is told again in a later wake.
- **On `closed`** it writes `pull-request-closed` and ends: nothing is
  released, since whether to reopen, work on or drop the item is a
  decision. Once per tip since it was last seen open.

**On GitHub it hears them itself** (ticket 0255), with no `land.pr_*` named.
Beside each open pull request it keeps one `gh event listen`, 32 at most, as
long as the watcher lives. A pull request is found by its run's branch, or by
its head commit where it was pushed under another name. A listener's line says
only "look now", and so does each time it attaches, so a merge made while it
didn't listen is told too. One that ends is started again after 1, 5 and 30 s.
Beside a merge and a close, the watcher then writes `pull-request-changed`,
once for a head commit and a change:

- `conflict`: it conflicts with its base;
- `check-failed`: a check failed, the first one, with others still running.
  GitHub tells only of a whole suite that ended, so GitHub is read every 15 s
  while a check runs;
- `checks-finished`: every check has ended, and none was added in the 10 s
  after. It is written again where checks run again on that commit end
  otherwise.

Right before it is written, the branch's commit is read again: nothing is said
of one that isn't the head any more.

**It asks GitHub for a few at a time** (ticket 0294), as GitHub gives up on a
query after about ten seconds and the checks take most of that:

- The pull requests are found by branch without their checks, at most 25 a
  call. Then the open ones are read by number with theirs, at most 15 a call.
  Four calls go at once. What only asks where one stands (a merge, the `Stop`
  hook) reads no checks.
- A call that fails is asked again at once in two halves, and what still fails
  15 s later, apart from the others. It says nothing of any other pull request.
- One whose checks weren't read is still open, merged or closed. It is never
  `ready` and never failed: its verdict couldn't be read, unless it needs a fix
  whatever they say (a conflict, or a review that asks for changes).
- One that wasn't read is listened for by the URL that `watcher.json` has,
  also the last watcher's, until a read says it ended.
- A look every 15 s asks only for those not heard live, not read, with a check
  at work, or whose checks GitHub gave for an older commit, by number. One with
  more checks than GitHub gives at once isn't asked for again for that.

On 2026-12-31, 52 open pull requests took 5.6 s and 11 of GitHub's 5,000
points an hour to find and read, and 3.1 s and 4 points by number: 960 points
for an hour of looks every 15 s.

**The main chat's own pull requests join by themselves** (ticket 0295), its
sub-agents' too. The hook before `git commit` and `git push` notes each branch
its session works on ([`studio-hooks.md`](studio-hooks.md#the-rails)). The
watcher, as it starts and at each timed pass, `watch --now` and the main
chat's `Stop` hook ask GitHub for the open pull request of each noted branch,
and put it on the course as `pr --add` does. So it is found however it was
opened, and whether or not a watcher ran.

- Never by itself: an item's branch, one that was taken off with `pr --drop`,
  a fork's, and a branch that only another chat worked on.
- A note goes once its pull request ended or the course did.
- Once it is ready, its line says that every check is green and to tell the
  user that it is theirs to merge: once for each head commit, and again only
  after it needed a fix. Beside other news it says that the user was told.

**A pull request with no item** (ticket 0256) that this can't know, such as
one opened in another chat, joins the course by its number:

```text
shuyi-crew pr --add <number>     its URL works too
shuyi-crew pr --drop <number>
```

- `--add` journals `pull-request-added`, with its title and branch. A
  watcher at work takes it up within 5 s and hears it as any other; its
  lines start with `#<number>` and its title. One the course has already
  writes nothing and says so.
- It is refused with no course in force, for a number that is no pull
  request's, for one of another repository or a fork, for one that isn't
  open, and where pull requests aren't read by number: on another host, or
  with `land.pr_state` named, which takes a branch.
- A merge or a close journals `pull-request-dropped` and wakes the conductor
  with one line. Nothing else is done: it has no run to finish, no claim, no
  worktree and no step. Without `gh` it isn't heard at all.
- `--drop` takes it off, and so does `course --end`; a course set anew keeps
  it.
- An item that takes up its branch hides it only where the item's own pull
  request is that number: another one of the branch, into another base, stays.
- `shuyi-crew pr <number>` answers for any pull request of the repository. A
  number that is also an item's id, on the course or listed by the project, is
  the item; `"#<number>"`, quoted for the shell, is always the pull request.
  An open one of a fork is always `waiting`: its branch isn't read here.

**Where it can't hear them live**, it says so in one line, once for each
reason, on standard error and as a `watching` event, reads them every 15 s
instead, and tries again every 10 minutes. That it is live again is said once
too.

| `why` | What | Then |
|---|---|---|
| `no-gh` | `gh` can't be started | `origin` is read with git: a merge commit is seen, but no squash, close, conflict or check |
| `signed-out` | `gh` isn't signed in to `github.com` | the same |
| `too-old` | `gh` is older than 2.105.0 | GitHub is read |
| `not-enabled` | GitHub hasn't enabled live events for the account | GitHub is read |
| `limit` | the account has as many subscriptions as it may | GitHub is read for the pull requests named |
| `too-many` | more than 32 pull requests are open | the same |
| `stream` | a pull request's stream failed three times in a row | the same |
| `no-watcher` | no watcher ran as the conductor's turn ended (ticket 0257), said by the `Stop` hook | nothing is read until one runs |

GitHub keeps a subscription for a day, also after its pull request ended, and
an account has a limited number of them, shared by every session, project and
clone. So the watcher deletes each one of an ended pull request of this
repository, whoever made it and whatever it hears (ticket 0276):

- GitHub says, right before, that the pull request merged or closed 2 minutes
  ago or more: whoever listens has the event by then. One reopened later gets
  a new listener, as any open one does.
- It looks as it starts, once a pull request it watched ended, once those 2
  minutes are over, and before a listener refused for the limit is tried once
  more. A look takes 10 s at most, and 3 s while something waits to be told;
  the deletions it has no time for are left for the next one, 15 s later. A
  deletion that failed is tried again after 10 minutes at the latest; a list
  or a read that failed at the first pass after 10 minutes, or as soon as
  another pull request ends or a listener is refused for the limit.
- Where the project names `land.pr_state` or `land.pr_wait` too, with `origin`
  on `github.com`. Without a `gh` that can, nothing is done and nothing said.
- Never one of an open pull request, of another repository, or of a pull
  request GitHub didn't answer for.

**One watcher a clone.** `watch --until-event` holds `watcher.lock` while it
lives. A second one takes over: the first ends with one line that says so.
`watcher.json` beside it says which session started it, when it last looked
(as it starts, that it did: each pull request it knows of is `starting`),
and for each open pull request whether it is heard `live` (also where its last
read failed), `polled` and why, or `no`, not at all; without the lock held, it is what the last watcher said.
It says when the watcher `began` too, and for each pull request not heard
live, `since` when: a watcher that starts takes that over from the one
before, and one that ends notes it for those it heard (0260).

While the watcher waits for a call of its own between two looks (a verdict,
the step's `footprint`), the record's `at` says `what` it is and `until` when
its deadline lets it run (0291). A watcher counts as running while it looked
less than 3 minutes ago or that time hasn't come. Of calls side by side the
one that may take longest counts. Each call sets it anew and
no timer does, so one that hangs counts as stopped once its call's own time is
over.
It stays after the last call ended, until the next call or look: between two
calls of one step a watcher is at work too, and one that stalls there counts
as stopped at that same time.

#### Beside a course of chats

There Shuyi Crew starts the watcher itself (ticket 0258, `beside.rs`):
`course … --chats`, `course --add` and each `watch --now` do, where a run or
a pull request of the course is open, its host can be read, and no watcher
of it is alive. It is a process of its own that holds none of the caller's
streams, started as `land --detach`'s supervisor is, with no window. It has
the lock, the record, the listeners, the limits and the fallbacks above, a
timed pass every 60 s with `--fetch`, and these differences:

- It never ends on news. It journals, does a merge's bookkeeping, and goes
  on. It moves no `handled` and runs no step: the conductor's next `watch
  --now` tells what came and starts what is next.
- `watcher.json` names its `course` and no session. It is that course's
  conductor's, whoever's call started it.
- It ends within seconds of its course ending, or another being set; once no
  run and no pull request of the course is open; when its worktree is gone;
  and after 12 hours with no `course … --chats`, `course --add` or `watch
  --now` (`watcher.called`). `watcher.ended` keeps why. The next `watch --now`
  starts another.
- `pr <item> --wait` waits on the journal while a watcher hears its pull
  request live, and listens itself, as before, once none does.

No lock of the store is held while a command runs or between looks. The
listeners are stopped as the watcher ends. A project by pull request that
names no `land.pr_state`, on another host, is told once on standard error that nothing
listens, and is watched as before.

`step` needs no `--harness` once the course keeps one, nor does the watcher
where its pull requests are read: a `course --harness` or the first
`step --harness` of a course journals it, and one given later replaces it.
Where nobody reads them, a watcher given none runs no step, as before.

## Exit codes

Shuyi Crew exits with one of four codes (ticket 0029), so an agent tells
"refused, here is the recovery" from "broken":

| Code | Meaning |
|---|---|
| 0 | done |
| 1 | an error: a file, git, or a project command or its output broke |
| 2 | bad usage: an unknown subcommand, flag or value (an outcome `finish` doesn't take), with the help |
| 3 | refused: the call did nothing because the state says no, and the refusal's last line names what to do instead |

The refusals are: a claim of what another run holds, a release of a
live run (or one whose liveness can't be read), a `journal start` while
the branch has another item's start open or the item's start is in
another worktree, a `journal finish` with no such open start, whose
run has its outcome already, or that ends a session of a run that isn't
open, a `problem` written from another item's run, a `problem
--resolve` while its `--ref` question has no answer, and a refused
`--ack` ([`charter.md`](charter.md)). Their text starts `refused:` (an
`--ack` refusal's `ack-refused:`). So are `land`'s holds (ticket
0031): a landing queued while another holds the land lock (with or
past its `--wait`), an item that changes `shuyi-crew.ron` landing on a
local `main`, and `push-main` with no answer it accepts. None of them
changed anything.

A call that timed out (ticket 0024) is an error, exit 1, never a
refusal, whatever its text (ticket 0062): what the state says is
unknown, so it can't say no.
