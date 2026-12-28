# Messages: runs talk while they work

Ticket 3730. Two items the planner lets run together can still turn out
to share an area. Today that shows at the merge, as a conflict,
duplicated work or two ways of doing one thing. So a run says what it
starts on and why, the runs on the same resources hear it and answer,
and the line stays open while both work. The messages are live state:
lines of the journal ([`live-state.md`](live-state.md)), addressed by
the resources the claims use, and they never leave the clone.

## The messages

Five journal kinds (the schema's v1.2), each written by one command
(three more tell of a landing, *A landing reaches the runs that wait*):

| Kind | Command | What it says |
|---|---|---|
| `intent` | `shuyi-crew say <path\|resource>... [--resource <id>]... --why <text>` | This run starts on these, and why. |
| `reply` | `shuyi-crew reply E<n> --kind overlap\|tell-me\|concern\|ack [--on <resource>]... --why <text>` | Me too; send me your choice; a concern; an ack. `--on` is the part of E<n>'s resources it is about, all of them when not given. |
| `choice` | `shuyi-crew choice <resource>... --what <text> [--thread E<n>]` | This run's decision, for those who asked `tell-me` in the thread. |
| `agree` | `shuyi-crew agree E<n> --owner <run> --shape <text> --ack R<n>` | `<run>` builds the shared piece of E<n>'s thread; its shape (a signature, a file, a name). |
| `note` | `shuyi-crew post [--on <path\|resource>]... [--re E<n>] [--tag <word>]... [--to <run>]... <text>` | Anything else: progress, a hand-off, a problem that blocks nothing. |

A word with a `:` is a resource id (`path:a.rs`, `registry:x`), and any
other word a path, mapped to its resources as a claim maps it; a
project's id with no `:` (`journal-schema`) is given with `--resource
<id>` (`say`, `choice`, `post`). A reply's `--on` matches the answered
event's own resources first, so it takes such an id as it is, and
`journal --on` finds an id or a path's resource.

A reply's kind is its `answer` field (the event's own `kind` is
`reply`). `why`, `what`, `shape` and `text` are at most 2,048 bytes
each, a limit sized to a real explanation: a longer one is refused,
naming the limit, and never cut. Each is checked for a credential's
shape first (ticket 0028), so a refused text writes nothing.

`say`, `reply`, `choice` and `post` change no item, so they quote no
read id, as `claim --staged` quotes none. `agree` changes who builds a
shared piece, so it quotes one (`--ack R<n>`, [`charter.md`](charter.md)).

A run is a live run of this clone: its branch, with its item when it
has an open start. `--as <run>` takes its branch or its item, or `main`
for the conductor; left out, it is the worktree's own run (a
sub-agent's branch speaks as its parent's). A run speaks only for
itself: a command that names another run is refused, naming the
worktree that holds it. Only the conductor, in a worktree with no run
of its own, reads another run's inbox, with `--peek`. This guards
against mistakes, as the charter's read ids do, not against a session
of the same user set on harm.

## Who hears what: addressing is computed

Nobody picks the addressees ([`address.rs`](../crates/shuyi-crew/src/address.rs),
pure, its orders by event id, then resource, then run). An event
reaches every other live run that, when it was written:

- holds a claim on one of its resources;
- has a predicted footprint (the project's `footprint` command) that
  names one of them: a `path:` resource by a file, a folder or a glob of
  its paths, any other by its id;
- said it starts on one of them (an `intent`);
- or takes part in its thread: a reply reaches the author of the event
  it answers and the thread's author, a `choice` those who asked
  `tell-me` in the thread before it, an `agree` its owner and the
  thread's runs.

Each event is judged by the journal as it was when it was written: the
claims, intents and thread a run had then, never what came after. An
intent counts for its run only: one an earlier run on the same branch
said reaches nothing for the next. A sub-agent's message is its
parent's run's (its `run`), whichever branch wrote it.

`--to <run>` adds a run by hand. A `note` with no resources reaches
only its `--to` runs and the conductor; every note stays readable to any
run through `journal`. A run's own events never reach it, and an event
written before its run started never does, but for an open fix claim.

A `fix` event (v1.3, ticket 0168), which `fix claim` and `fix release`
write ([`fix.md`](fix.md)), reaches every live run, whatever its
resources, and never the conductor, which is no run. A claim is a standing
fact, so a check's last `fix` event reaches a run that starts after it too
when it is a claim that still stands. That is read when it is delivered,
as `fix who` reads it: one released, given up, landed or gone stale
reaches no run that starts afterwards. The reading asks the remote and the
pull request's host, so a command does it only for a claim from before the
run's start that the run hasn't read; one that can't be read is left out
with a warning, and stays unread. A run with claims and no start hears the
claims that stand, and nothing else of `fix`. The pane asks no remote, so
its counts leave out a claim from before a run's start.

The watcher's `conflict` and `cleared` name branches, so they reach the
live runs of their two branches. A synthesized `overlap` (below) reaches
both runs of its pair. A `refused` reaches the run that holds what was
refused.

The writer's answer names each run it reached and why (`to 0042
(t0042-…): shares path:a.rs`).

### The first claim is the start signal

A run that never calls `say` is still heard, at its first commit: the
pre-commit hook's `claim --staged` writes a `claim` event for each
resource the run claims first, and addressing reads it as the run's
start on that resource, with its item's id and title (from the
project's `graph`). `claim --staged` writes no `intent`; an `intent`
comes only from `say` (or a harness hook that says it, ticket 3731).

## Reading: the inbox and the journal

`shuyi-crew inbox [--since E<n>] [--budget <bytes>] [--peek] [--json]`
prints the unread events addressed to the run, by thread, oldest first,
one line each that starts with its ref (`E512 [E500] reply concern by
…`), within the budget (8,192 bytes by default). What it prints is
marked read once printed (under `<git common dir>/shuyi-crew/inbox/`); what it cut
stays unread, and its last line says how many and from which ref (`12
more unread from E512: shuyi-crew inbox`). `--peek` marks nothing, so
two peeks of one journal print the same bytes.

`shuyi-crew journal [--for <run>] [--since E<n>] [--on <resource>]
[--kind <k>] [--tag <word>]` prints the journal's lines that match every
filter, as they were written. `journal.jsonl` stays plain JSONL, for
`jq` and `grep` too.

### The piggyback

Every answer of these commands ends with the run's unread count and
oldest ref (`inbox: 3 unread from E512: shuyi-crew inbox`, or `"inbox":
{"unread", "oldest"}` with `--json`), so a bare client with no hook sees
there is mail. A session reads its inbox when there is mail, not at
every step.

`shuyi-crew status` says the same of its worktree's run, with each
thread and the other run in it, and the pane's snapshot has each pair of
live runs with its unread count ([`status.md`](status.md), ticket 0167).
All three read the marks through one function. The pane runs no project
command, so every command that reads an item's footprint (`plan` and
`announce` before a run starts, a message's writer for every live run)
keeps a copy in `inbox/footprints/`, and the pane reads that. Where a
footprint can't be read or its copy can't be written, the command warns,
and the pane goes by the older copy, or by none: it may then miss what
only the footprint addresses, which `inbox` and `status` still count.

## A landing reaches the runs that wait

Ticket 3752. A run that needs another's item says so, and hears when it
is on `main`, however it got there: `land`, a merge on the host, another
clone.

- **`wait-for <item|#PR> --why <text> [--reason fixes|builds-on]`**
  writes `waits`. A reply says the same of the answered run's item:
  `reply E<n> --kind waits --why <text>`. `fixes`: the item fixes a
  failure of this run's. `builds-on`, the default: this run needs its
  code. The item's own run hears it. A wait ends when the item lands, or
  with the run; one on an item already on `main` is refused.
- **Some waits need no word:** the run's item waits for the landed one in
  the project's `graph`, or a claim of the run's was refused for what the
  item held (`fixes`); the run agreed that the item's run builds a shared
  piece, or its open pull request says `Waits on: #<n>` (`builds-on`,
  unless the line says `(fixes: <check>)`).
- **`landed`** is written once an item, by the first call that sees it:
  every command here, and `plan`, `step`, `status` and the watcher, look
  first. `land` on a local main writes its own. An item is in when the
  project's `commands.done` names it and didn't before, or when a run of
  it was journaled `landed`. The last look is kept in `landed.json` in the
  store; with nothing new a look reads that file and `main`'s ref, and one
  that fails is a warning, never the command's failure. Nothing polls: the
  clone learns of a merge from a fetch, or from the host's answer.
- **Its readers are decided when it is written** and kept in it (`to`):
  each run that waits, and each that works on something the item changed
  (`shares`). The inbox line says what landed, why the run hears it, and
  what to do: merge `main` and run the project's checks now; after a
  `builds-on` wait, then mark the draft ready.
- **A waiter whose session is idle is woken.** `shuyi-crew woke`, and
  `status`, list the waiters that haven't read the line, each with its
  session's handle from its `start`; the watcher wakes the conductor for
  one. Before a push, `woke E<n> --to <run>` takes it, under the store's
  lock, and prints the address and the message: of senders at once, one
  gets it, the others exit 3. After it, `--sent`, or `--failed`, which
  leaves the wake to the next sender, as 60 seconds with neither do. The
  waiter's own `inbox` ends it too. A waiter with no handle in the journal
  is listed as unreachable: it reads the line at its next call. A run that
  only shares something is never woken.

Its limits: a wait is on an item, so one landed twice (started again
after it landed) is told of twice; `commit` and `base` are `null` where
several commits came in and none names the item; and events stay in
their clone.

## The commit guard: a concern holds a commit

Where a project's pre-commit hook runs `claim --staged`, it refuses a
commit that writes a resource on which a `concern` addressed to the
run has no `ack` (`reply <concern> --kind ack`) or `agree` (on its
thread) from it, naming the thread, the sender and the reply to write.
Only a concern holds a commit: `overlap` and `tell-me` never do. The
hook reads the concerns when it runs: one written after holds the next
commit, not the one already admitted. Where the tracked hooks run no
Shuyi Crew (Shuyi Engine's, ADR-0210), the harness's hooks are the guard
(ticket 3731).

## Agreements: ownership, never order

An `agree` records that its owner builds the shared piece for the rest
of the run. It writes no planner edge (the plan reads only a `refused`
as a discovered edge): either run may land first, once green (0052 adds
the order an agreement naming a failure needs).

The agreement closes when the owner's item is done: landed by the
journal, or no longer open in the project's `graph`. When the owner's
claims are let go of (`release`, or the sweep of a run that is gone)
before that, exactly one non-owner becomes the owner: the live one
whose `agree` on the thread came first. The next work command writes
the hand-over: a `choice` with `owner` and `from`, which reaches the new
owner alone, and one `choice` for each other non-owner, saying its
agreement moves to it.

What the journal can lose: its files may be rebuilt or lost without
harm to the repository (engine ADR-0187 §1). A lost journal loses its
waiting concerns, so a commit then goes through: a concern is advice,
and its guard makes sure it is read, not that it is never lost.
Agreements outlive it in each PR body's `Coordinated:` line. After a
lost journal, the runs and the old thread's ref are gone too, so each
run is re-established first: `shuyi-crew journal start <item>` in its
own worktree, then `shuyi-crew charter` there for a fresh read id. The
owner then says again what it builds (`say`), which starts a new
thread, and each non-owner records its agreement on that new ref from
its `Coordinated:` line (`agree <the new E<n>> --owner <run> --shape
<text> --ack R<n>`).

## Missed pairs: the synthesized overlap

An overlap between two runs the planner let run together is a fact the
conflict weights read as a missed pair, so it is computed, not only
replied. When a run's claim takes, or is refused on, a resource another
live run holds, and that resource is outside at least one of the two
runs' predicted footprints, the claim writes a `reply` with `answer`
`overlap` and `with` the other run (and `with_item`), once a pair and
resource. A refused claim takes nothing, and an exclusive resource is
the likeliest missed pair, so the refusal counts. A resource both
footprints name was allowed on purpose, and is none.

A holder in another clone (a claim ref on `origin`) has no run in this
clone's journal: the refused run alone gets the overlap, naming the
holder's item (its ref's `Item:` line) or, without one, its branch,
counted as outside the holder's footprint. Messages never cross clones:
the holder never hears of the refusal its claim caused.

`shuyi-crew inbox --pr-lines` prints one line per overlap thread of the
run, typed or synthesized, `Overlap: <other item> on <resources>`, for
the PR body beside `Coordinated:`: the journal stays in its clone, and
the PR body is how the evidence reaches the engine's learner.

## Advice, never instructions

A message is advice: it never changes an item's scope, and it never
assigns work. Work is assigned only by `plan` and the conductor
(Nick's decision of 2026-12-02). A note's tags are the run's own words,
and no code acts on them; a blocking problem is a `problem` event, never
a note.

The conductor pauses on no overlap, typed or synthesized, nor on an
`agree`: they are evidence and advice. A watcher `conflict` still
pauses as before. A worker with unread events gets from its conductor
only a pointer stated as a fact, never a peer's text and never worded
as an order: `shuyi-crew inbox --as <run> --peek --pointer` prints it
(the count, the refs and kinds, then `shuyi-crew inbox`).

## Messaging a running session, by harness

The journal is the channel; each harness only delivers the push
(ticket 3731):

| Harness | How a running session hears there is mail |
|---|---|
| Claude Code | `SendMessage` between local sessions; agent teams' mailbox |
| Codex | `codex queue` to a known session |
| Cursor | to verify |
| A bare MCP client | the piggyback on every answer, and the commit guard's refusal |

This extends engine ADR-0187 §1 (live state that may be lost without
harm) with messages, and §6 (one store, no server of its own) with
their addressing; no engine ADR is edited.
