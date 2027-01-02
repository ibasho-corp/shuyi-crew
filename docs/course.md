# A course, the user's attention and the retry bound

Ticket 3732. The conductor's loop runs without the user: it doesn't end
while anything is ready, it follows a course the user set, and it asks
the user only what their level says to. This page is the design; the
`conduct` skill (`studio/skills/conduct/`) is how a conductor uses it.

It departs from Shuyi Engine's ADR-0187 in two places, said where they
come: §2's planner gains a course, holds for the user and a retry bound
(*The planner's inputs*), and §5's levels gain a mode beside them,
hands-off (*Hands-off beside the levels*). No engine ADR is edited.

## A course

`shuyi-crew course <goal>... [--fill] [--title <words>] [--group
<name>=<id>,<id>...]... --ack R<n>` sets the course. It is live state (a
`course` event in the journal, [`live-state.md`](live-state.md)), so it
quotes a fresh read id like every state-changing call
([`charter.md`](charter.md)).

- **The goal** is what the user named, or the ids the conductor chose
  for what they said: a milestone (`3D`, any case), an id, ids `a,b`, or
  a range `a-b` of ids written in digits alike. A phrase ("let's work
  on 3D rendering today") is the conductor's to read: it reads the open
  tickets, picks the ones that belong to the goal, and passes their ids.
  No code matches words to tickets, and Shuyi Crew parses no ticket
  file (`AGENTS.md`, rule 4).
- **It unfolds** through the project's `graph` command
  ([`shuyi-crew-ron.md`](shuyi-crew-ron.md)): the goal's items and every
  open item they wait on through `waits_for`, transitively, as one
  graph, each in a wave (1 for an item that waits on nothing on the
  course, else one more than the latest it waits on). A course whose
  items wait on each other in a cycle is refused, naming it. An id an
  item waits on that the listing doesn't hold (another repository's, or
  one the project couldn't read) is kept as `outside`: never planned
  here, and what waits on it stays blocked.
- **`plan` takes the course's items first**, in the course's order of
  priority ([below](#the-order-of-priority-0281)), then orders them as
  ADR-0187 §2 orders any items: rank, then critical-path length, so a
  top-level blocker comes first. Without `--fill`, a ready item off the
  course is held with code `off-course`, and a slot the course can't use
  stays idle; with it, the slot takes the item after the course's own.
- **Planning reads only the course** without `--fill` (ticket 0192):
  the project's `footprint` runs for the ready items on the course and
  for those a live run works, on the course or off it, and `conflicts`
  is given those alone. So a call's time follows the course's size, not
  the number of ready items. The others are listed with their titles,
  held `off-course`, their footprints unread. With `--fill`, every ready
  item is read, as any could take a slot.
- **The title and the groups** are the conductor's words, in the user's
  terms: a short title ("3D rendering") and a few groups ("lighting",
  "shadows"), each with its items, which must be on the course. They
  are recorded in the event, so a compacted or restarted chat reads them
  back from `status`, and the pane shows the title as today's goal
  (0045, 0046). Groups out of balance are reported, never refused: the
  answer has a `regroup:` line for each item in no group (a blocker the
  unfolding pulled in, say), each group of one, each crowded group, and
  more than six groups ([`live-state.md`](live-state.md#groups-out-of-balance),
  ticket 0152).
- **Its answer** lists the whole course, not only what runs: each item
  with its wave and what the plan does with it now (runs, or held with
  its code and why), the ids outside the listing, and the parked items.
- `course --end --ack R<n>` ends it: `plan` offers every ready item
  again. A new `course` replaces the one before, with its groups, its
  lines and its given branches.
- **It grows by `--add`** (ticket 0120), never by setting it again:
  *Adding to a course*, below. 0055 grows it the same way with the
  follow-up tickets its workers write, once each parent lands.

A part of a goal no open ticket covers, as the conductor judges it, goes
to 3737's plan step, which writes the tickets; `course` lists what it
found and writes none.

### The user's limit

Ticket 0193. The user may say how many workers run at once. The course
keeps that count, so no later call has to be told it again, a compacted
conductor's included.

- **A count on a call that starts work changes the kept limit:**
  `--agents <n>` on `course`, `course --add`, `step` or `watch
  --until-event`. The first two write it in their own event; the others
  write a `course-added` with only `agents`, before they plan, and
  nothing when it is the kept limit already. A watcher writes it as it
  starts, and its step at the end reads the limit kept then, so an old
  watcher never puts back a limit changed since.
- **A count on a call that only reads is for that call:** `plan`,
  `status` and `cap`.
- **Every plan uses it:** those calls without `--agents`, the stop hook
  and `course --report` too. `status` and the pane show it in their
  `cap` (`agents`, and `bound` when it is what binds).
- **The lower wins:** the machine's number and the usage window still
  bound it. Lowering it ends no worker at work: none starts until enough
  have ended.
- **A new `course` keeps none** unless given one, as does a journal
  written before this. With no course in force, a count is for its call.

### Adding to a course

Ticket 0120. The user adds a ticket while the course runs ("add this
one, and work it in its pull request"). Setting the course again would
restate every id, the title and each group, and a slip drops one.

```text
shuyi-crew course --add <id>... [--group <name>=<id>,<id>...]...
    [--branch <item>=<branch>]... [--pr <item>=<n>]...
    [--harness <h>] [--agents <n>] --ack R<n>
shuyi-crew course --branch <item>=<branch> [--pr <item>=<n>] ... --ack R<n>
```

- **It adds, and keeps the rest.** The ids join the course in force,
  each with every open item it waits on that the course doesn't hold,
  unfolded as a goal is. It writes a `course-added` event, never a new
  `course`: the goal, the title, `--fill`, the other groups and every
  line stand, and `status`, the pane and the end report count the added
  items with the rest. A `--group` puts its ids in that group, beside
  the items it holds (a new name adds a group, and an item named moves
  to it): adding never drops an item from a group, where `groups
  --group` replaces a group whole. It names only items on the course or
  added by the call. `--title` and `--fill` are refused: they are a new
  course's.
- **It refuses, writing nothing,** with no course in force, an id the
  listing doesn't hold, a cycle, a group or a branch naming an item off
  the course, or nothing new to write (a changed `--agents` is
  something to write).
- **Its answer** names the event, what it added and how many items the
  course holds now, the groups with their counts, a `regroup:` line for
  what is out of balance in them (an item added with no `--group`, or
  alone in a new one; ticket 0152), each added item's wave and what the
  plan does with it, and each branch given. With `--harness` it runs
  `step` and prints its answer as the last line, as `course` does, so
  the added item's launch is in that call.
- **An item that already has a branch** is given it with `--branch
  <item>=<branch>`, on `--add` or alone for an item on the course, and
  `--pr <item>=<n>` names that branch's open pull request. The number
  is given, never looked up. The call makes the item's worktree,
  `.worktrees/<item>`, on that branch at once: this clone's branch, or
  else `origin`'s, tracked; never a new branch from `main`. A branch in
  neither place is refused: fetch it first. `step` starts the item
  there and journals its start on that branch, and the worker's brief
  says the branch was given: work, commit and push on it, and with a
  pull request, open no other. The last branch given for an item
  stands.
- **A branch checked out in another checkout** can't have a second
  worktree: git refuses, and the call says to switch that checkout off
  it (`git switch --detach`). The conductor's own checkout is the usual
  one, after it opened the ticket's pull request from there.
- **An item only its branch carries** (its ticket isn't on `main`, or
  in the conductor's checkout, yet) is planned and started. For a
  course item with a given branch that the checkout's `graph` doesn't
  list, the project's `graph`, `items` and `footprint` are run in that
  item's worktree, which is why the worktree is made first. The
  checkout's `conflicts` doesn't know the item, so it is left out of
  that call and held apart on its footprint alone. Shuyi Crew still
  parses no ticket file (`AGENTS.md`, rule 4): it runs the project's
  own commands where the item is. A worktree whose `graph` fails, or
  doesn't list the item, is said on standard error and the item is not
  planned.

### The order of priority (0281)

Which item gets the next free slot. The user says what they want first,
and the course keeps it, so no conductor holds it in its notes.

```text
shuyi-crew course [--order "<group>"]... [--next <id or group>]...
    [--not-next <id or group>]... [--harness <h>] --ack R<n>
```

- **`--order`** puts the named groups first, in the order given; the
  others follow in the order they had. A course that is set takes the
  order of its `--group` flags.
- **`--next`** marks a ticket or a whole group to go ahead of everything
  else, and `--not-next` takes the mark off. The last call's marks go
  first, those of one call in the order given.
- **With `--add`** they go in one call: the ticket joins, is grouped and
  is marked under one lock, before the step `--harness` runs. Setting a
  course takes none of the three.
- **The order**: what is marked, then each group, then the course's items
  in no group, then with `--fill` what is off the course; inside each,
  rank, critical path and id. A slot goes to the first of these with an
  item that can start, a speculative start included, so none stays empty
  for an item that has to wait. With no group and no mark the plan is
  what it was without an order.
- **What a marked item waits for moves up with it**: every open blocker
  on the course, through all levels, just ahead of it. A blocker off the
  course is named with the `course --add` that puts it on, and one the
  project doesn't list as another project's. A plain group order moves no
  blocker.
- **Nothing that runs is touched**: an order never stops, pauses or
  replaces a run. It chooses what starts next.
- **A mark lasts** until its item landed, or all the items its group held
  when it was marked. One that joins the group later isn't marked.
- **A group keeps its place** when `groups --group` changes its items. A
  new one goes last. A rename (the new name with all the items, and the
  old one removed with `"<old name>="`, in one call) keeps the place and
  the mark.
- **Its answer** lists the groups in their order, then each marked ticket
  or group with what the plan does with it now, and its blockers. A
  ticket that runs or landed needs no mark: the answer says so.
- **It refuses, writing nothing,** with no course in force, a group that
  isn't in force (naming those that are) or an item off the course
  (naming `course --add <id> --next <id>`).
- **A later one started**: where an item starts while a mark or an
  earlier group still has one that hasn't, `plan --json` says so under
  `passed_over`, and the launch's row in the step's answer, its prose and
  `shuyi-crew next` have it in one line of at most 160 bytes: "3616
  started: everything in the docs group overlaps with running work". Where
  the reasons differ it counts them.

The order is the journal's (`course-ordered`, below), folded like the
groups, so a compaction or a restart loses nothing.

### Follow-ups join it

A worker that finds work outside its Scope writes a ticket and names it
in its report's `proposed`, the ticket's id first (ticket 0055). Once
the worker's own item is on `main`, those tickets join the course, so
nobody closes them out by hand:

- **When.** The first call that plans (`plan`, `status`, `step`, the end
  report) after the item's `landed` ([`messages.md`](messages.md), ticket
  3752) reads its last report and writes one `course-grown`: the parent,
  the items added, the ones held as they joined, and the entries that
  name no item. The journal's lock keeps it to one for a course and a
  parent, whoever calls. It takes no read id: it follows from a course
  the user set, and a landing and a report already in the journal.
- **Not before the landing**, as the ticket's file is on the worker's
  branch until then. While the project's `graph` still lists the landed
  item as open, the checkout it reads is behind, and the next call looks
  again. So it does when a report names an id `graph` doesn't list and
  the checkout lacks the landing's commit, and when the report can't be
  read or the event can't be written. Meanwhile the course isn't over:
  what was owed at its end isn't due, and the end report and `status`
  name the landed item.
- **Whose report.** The last one of the run that landed, when two runs
  worked the item.
- **What joins.** Each entry whose first word is an id `graph` lists,
  with every open item it waits on, unfolded as a goal is. They are
  planned as any item of the course, with or without `--fill`. An entry
  that names none is an idea nobody ticketed: nothing runs for it, and
  the end report says so.
- **What stays off** (ticket 0248): a follow-up whose `milestone` in
  `graph` is none of the course's, which are the ones of the items the
  goal itself names, recorded on the `course` event as it is set. What
  the goal only unfolds to, and what `--add` puts on it, adds none.
  Milestones are compared whole, in any case; Crew reads no order in
  them. A follow-up with no milestone joins, so does every one where the
  goal's items have none, and so does an open item that something on the
  course, or a follow-up that joins, waits for. `course-grown` names each
  one left out with its milestone, and `status` and the end report say
  it; it doesn't keep the course from being over. `shuyi-crew course
  --add <id> --ack R<n>` takes it in, at generation 0.
- **What comes off.** An item that joined on a landing and that this rule
  would leave out (the course grew before the rule, or the item was
  planned anew since) leaves the course by the next call that plans,
  written as one more `course-grown` of its parent with nothing `added`.
  One that a run works stays, and so does one that something on the
  course waits for or that the user added.
- **A course set before 0248** has no milestones recorded: they are read
  from its `course` event's items that `graph` still lists, and with none
  left every follow-up joins.
- **Held as any item:** a parked one with code `parked`, one that needs
  the user with `hands-off` while they are away (attended, it runs and
  its worker asks), one past its bound with `failed`.
- **Generations.** A follow-up of an item the goal unfolded to is
  generation 1, a follow-up's own follow-up one more, and what joins
  because one waits on it has the same. Past
  `course.follow_up_generations` in `shuyi-crew.ron` (2 by default) an
  item is held with code `follow-up-depth`, so work that writes work
  can't feed itself without end. Naming it frees it, with what it waits
  on: `shuyi-crew course --add <id> --ack R<n>` puts it at generation 0.

A session that works a ticket outside any course grows nothing.

## What needs the user

The project says what each item needs of the user, in its `graph`
answer's `human`: `decision`, `setup` or `sign-off` (an engine ticket's
`nick_input`; a game's open `AskBlocking` question or floor class,
3712), and `parked`. `plan` reads them whether a course is set or not.

Attended, a `decision`, a `setup` or a `sign-off` item isn't held: it
runs as any other, and its worker asks the user in its own session
(`journal ask`, then `journal answered`), which the studio map draws
needs-you and opens with a click (ticket 0089). The conductor only
starts tracks; it asks no item's question. A sign-off is not asked there
where `land` can show the change itself
([`land.md`](land.md#the-users-look), ticket 0166): the user looks at it
and says yes or no in the conductor's chat, which records it (`shuyi-crew
sign-off`, or `preview --decline`). Hands-off, nothing is asked, and each
is held:

| Need | Held, hands-off | Code | Freed by |
|---|---|---|---|
| `decision` | before its work starts | `hands-off` | the mode back to attended, or the user's answer: the project no longer says it needs one |
| `setup` | before its work starts | `hands-off` | the mode back to attended, or the user's steps, done: likewise |
| `sign-off` | once worked (its run wrote its report), before it lands, its slot free | `hands-off` | the mode back to attended, or `shuyi-crew sign-off <item> --ack R<n>`, at its patch now |
| parked | always, in either mode; never started | `parked` | the user unparks it (`AGENTS.md` rule 3) |

A hold for the user comes after an item's blockers: `blocked` is its
code until it would otherwise run. A parked item's code is `parked`
first, blocked or not. The rest of the graph runs meanwhile. A plan
written before ticket 0089 may hold an item with code `human`, which no
plan writes now.

### The sign-off and the patch's identity

`land` refuses a `sign-off` item (exit 3) unless the journal holds the
user's sign-off for its patch now (`docs/decisions.md`, 2026-12-03),
whatever it lands on. An item whose diff changes `shuyi-crew.ron`,
landing on a local `main`, is a sign-off item too: 0031 held it with no
answer that unlocks it, and the sign-off is that unlock. By pull
request, where the project names `land.pr_ready`, `land` pushes a
sign-off item and holds only what comes after its checks
([`land.md`](land.md#the-users-look), ticket 0166).

The patch's identity is the SHA-256 of `git diff --no-color
--no-ext-diff -U0 --binary` from the branch's merge base with the main
it lands on (`origin/<main>` by pull request) to its head, with:

- each hunk header's line numbers (and its section text) dropped;
- each text file's `index` line dropped, since its blob ids change when
  the main changes other lines of the file; a binary change keeps its
  whole content;
- each hunk tagged with its place in the base file without a line
  number: how many earlier places in that file hold the same text as
  its removed lines, or, for a pure insertion, as the line above it.

So a rebase that moves the change, or changes only the lines around it,
keeps the sign-off (no context line is in the patch), and lines added
or removed elsewhere don't move a tag; two patches making one change at
two places that read alike differ; and any change to the patch makes
the sign-off stale, whitespace included (`git patch-id` would ignore
whitespace), so a resumed run or a direct call can't land a result the
user never saw.

## Hands-off beside the levels

`shuyi-crew mode hands-off|attended --ack R<n>` (live state, a `mode`
event). Attended is the default.

- **Hands-off** holds every item that needs the user with code
  `hands-off`, asks nothing, never assumes the answer of a design
  decision and never crosses the floor. A parked item stays `parked`.
  The end report lists what waits on the user.
- **Back to attended**, the held questions are asked, three at a time.
- **It differs from `one-shot`** (3712): one-shot assumes and tells;
  hands-off holds.
- **The level still rules what is asked** (ADR-0187 §5): the loop
  never asks less than the level says, and an `engineer` level is asked
  every edge the planner adds or doubts. The engine keeps its fixed
  profile. ADR-0187 §5 has levels only; hands-off is a mode beside
  them, which decides *when* the user is asked, never *what*.
- **The review level** (0054) is another switch: it decides which
  worked items need the user's look before they land, and makes those
  `sign-off`; the mode decides when the user is asked. Hands-off holds
  a `sign-off` whatever its source, never lowers the review level, and a
  review level never answers a `decision` or a `setup` or crosses the
  floor. A sign-off this page requires itself (a diff changing
  `shuyi-crew.ron` landing on a local `main`) and 3737's batch sign-off
  stand at every review level, `one-shot` included.

## The retry bound

Verification earns its cost as one completion check, specific failures
sent back, and bounded retries ("Unhobbling agent harnesses", 2026-12-08).
An item whose failure is environmental (a broken command in
`shuyi-crew.ron`, a flaky replay) would otherwise be retried as long as
the autopilot runs. The bound stops one item from cycling; it doesn't
stop the loop.

- **A failure** is an item's failed landing step (`land-step`, `ok:
  false`), its refused `done` (`done-refused`, which 3714's `done`
  writes) or a blocking validator finding (3714's `validated`, which
  joins the count when 3714 adds it).
- **Failures count per execution:** the item's first run, and each
  retry the conductor hands out with `shuyi-crew retry <item> --ack
  R<n>`, which writes `retry { item, attempt, after }` naming the
  failure it answers. However many failures one execution reports (a
  resumed `done` on the same commit, one result read twice), they count
  once; each execution that fails counts, whether or not its head moved,
  so a broken check that fails without the commit changing still reaches
  the bound.
- **Not attempts:** a `capped` session, an `errored` or
  `ended-unfinished` one (3708, each with its own bound there), a held
  push and a `land-queued` (0031's, exit 3). `rework` events are never
  counted: they record a redo another item caused, not a defect of the
  item's own; the end report shows them beside the count.
- **The bound** is `retry.bound` in `shuyi-crew.ron`, 2 fix attempts by
  default. Past it (more failed executions than the first run and the
  bound's retries), `plan` holds the item with code `failed`, naming its
  last failing event, and the rest of the graph keeps running.
- **A retry's brief** carries the failing run (`retry` prints the
  failure and where its output is) and says once: "attempt n of N; past
  N the item is held with this failure and the rest of the course goes
  on". A worker can see the bound it works under.
- **Clearing it** is the user's, once its cause is fixed: `shuyi-crew
  clear-failed <item> --ack R<n>` writes `failed-cleared { item, after
  }`, naming the last failing event; attempts count from after it, the
  failure events stay, and the item is ready again. The conduct skill
  runs it only on the user's word. It is a stop for a cycling item, not
  the floor, so nothing beyond that and the fresh read guards it.

## The planner's inputs

ADR-0187 §2's planner takes a graph, the running items and its
parameters. `shuyi-crew-plan` (pure, `no_std`, `AGENTS.md` rule 7) adds:

- on an `Item`: `human: Option<Human>` (`Decision`, `Setup`, `SignOff`)
  and `parked`;
- in `Params`: the `course` (its items, `fill`, its follow-ups'
  `generations` and the last that runs), the user's
  `attention` (`Attended`, `HandsOff`), the items past their bound
  (`failed`, each with its last failing event and its attempts), the
  sign-off items `worked` and those `signed_off` at their patch now, and
  the items the project says `not_ready` for a reason the graph doesn't
  hold;
- the codes `hands-off`, `parked`, `failed`, `off-course` and
  `follow-up-depth` (and
  `human`, read in a plan written before ticket 0089, written by none),
  pure data in plan/v1 ([`schemas/plan.v1.json`](schemas/plan.v1.json));
- `unfold`, the course's closure, which refuses a cycle.

The program reads the journal for these (the last `course` or
`course-ended` and each `course-added` and `course-grown` after it, the last `mode`, the
failures, `retry`,
`failed-cleared` and `sign-off` events) and the project's `graph`
answer, and adds the course's items that aren't ready to the graph, each
waiting for what the project says, so the plan names every course item
with its hold.

A sign-off item worked and waiting for the user frees its slot: its
worker is done, so its run isn't counted against the cap.

## The loop doesn't end while anything is ready

The conduct skill's loop goes on after each wave until `plan` has
nothing to run and nothing runs, one step a turn, so the user can talk
to the conductor at any time (0098): each turn does what is due (launch
what the step admitted, record the handles, act on the events the
watcher printed), starts `watch --until-event --after E<n>` again in the
background, and ends; it never sleeps, polls or waits in the turn.

Where the harness wakes the session when a background command exits
(`harnesses.ron`'s `NotifiesOnBackgroundExit` row is `Known`: Claude
Code), the watcher's exit starts the next turn, and the `Stop` hook
below continues none while that watcher runs. Nothing is missed: a `finish` that frees a slot is
an event `--until-event` ends on, so the item `plan` then admits starts
at that wake.

### Where workers are chats of their own (0097)

In the Claude desktop app a worker is a session linked to the
conductor's. The app lets a chat start others only on a turn the user's
own message opened, or on one its notice that such a chat ended a turn
opened, right after one of those; it refuses on any other (seen in the
app 2026-12-25: three notices in a row could start chats, the turn a
finished background command opened could not). So a conductor of chats
runs no watcher and nothing else in its background, nor a sub-agent, and
Shuyi Crew watches the course itself (0258, below):

- the course is set, and its first wave started, in the foreground of the
  user's own turn;
- the app's notice opens each later turn, and `shuyi-crew watch --now
  --prose` is its one call ([`live-state.md`](live-state.md), *One look*):
  every end, merge and piece of news since the last call, then the step,
  so a wave starts there with no click;
- each worker's chat waits for its own checks and its own merge
  (`shuyi-crew pr <item> --wait`, in its own background), and its ending
  turn is that notice;
- a start the app refuses is said to the user in one line, whose one word
  restores the chain: the next call offers it again;
- a chat that handed in takes the next item itself where its place would
  stay empty, below.

**Its watcher is a process of Shuyi Crew's own (0258)**, outside the
conductor's chat, so its end is no turn. `course … --chats`, `course --add`
and each `watch --now` start one where a pull request of the course may be
open and none is alive. It is the watcher of
[`live-state.md`](live-state.md#beside-a-course-of-chats), but it never ends
on news: a merge, a conflict or a failed check is in the journal within
seconds, and Studio and `status` are right at once.

**It can't wake the conductor's chat.** Only the app's notice that a chat
ended its turn does, and nothing stands in for it. An item's merge still
does so through the worker's own chat. One with no such chat (it is gone, or
the pull request has no item) is told at the conductor's next turn, whoever
opens it. That is the one part of "wake the conductor within seconds" (Nick,
2026-12-28) that can't be had in the desktop app.

**Seen in the app** (0279, 2026-12-31, Claude Code 2.1.358 on Windows): a
course of three chats, one at a time, in a scratch project whose own
commands stood in for the host, so GitHub's listener had no part in it. The
watcher had each merge in the journal within 3 s and opened no turn of the
conductor's chat, which was idle then. The app's notice that the worker's
chat ended its turn came 14 and 17 s after the merge, and on that turn the
app let the conductor start the next chat, both times, with no word of the
user's. The watcher ended by itself about 10 s after the last merge, with
nothing open. The user saw no window.

`watch --until-event` is refused (exit 3) while a chat the conductor
started works an item of the course. The skill's `references/chats.md`
is the loop, hands-off too; on every other harness, workers are
sub-agents and the watcher stays.

### A chat takes its next item itself (0238)

The app's notice comes once no chat the conductor started is at work. A
chat that finishes beside a long one would leave its place empty until
then, where a course of sub-agents refills it at once. So its last call is
`shuyi-crew next <item>`, `<item>` the one it handed in:

- **The same answer as a step's**, under the step's lock: its plan, planned
  from the conductor's worktree, its cap, order and holds. So two chats that
  ask at once, or a chat beside `watch --now`, never get one item twice.
- **Only for a place that would stay empty**: another chat of the course is
  at work, not asking, paused or waiting for a landing (`wait-for`).
  Otherwise it says `None`, the chat ends its turn, and the conductor
  starts fresh ones.
- **Not** while a run of that chat is at work, asks, is paused or was handed
  back undone; and never an item of another model or effort than the chat's
  own (a start's `model` and `effort`), which it looks past. An item whose
  change the user looks at (0166) holds no chat: they answer in the
  conductor's, which sends the chat back to it, as a failed check would.
- **A pull request that needs the base taken in comes first** (0212): one of
  the chat's own is named instead of an item, and another chat's takes its
  place in the course's count, as in a step.
- It makes the worktree beside the app's, `.claude/worktrees/crew-<item>` of
  the clone's checkout, since Claude Code lets a session in a worktree
  switch only to one of those. Crew removes it after the landing, once the
  chat has taken another item or the course is over: another is set, or this
  one is ended (0246 is to let a chat's last folder go sooner).

**Between the two items the chat is compacted.** It ends its turn on the
answer. Shuyi Studio's hook, with the pane open or closed, then asks Crew
once (`next <item> --go-on`) for what the summary keeps and drops and for
the words to go on with, runs `/compact` with the first and submits the
second as the plugin's own message, which says it is the plugin and not the
user. A compaction that fails keeps no item waiting. After the person's
Stop it waits for the end of a later turn. A chat that hasn't gone on ten
minutes later is a line of the conductor's `watch --now`; one whose hook
never asked is so after 30 seconds, as Studio isn't at work in that chat.

### The bookkeeping runs off the turn (0102)

What only the conductor's session can do is small: answer the user,
launch a sub-agent, and say which handle it got. The rest is
deterministic, and is `shuyi-crew step`'s, one command safe to repeat,
run in the conductor's background (the course keeps the `--harness` its
first call gave, ticket 0134):

1. For a project that lands by pull request it fetches `origin`
   (`--prune`), so the project's `items` sees what another clone has
   taken.
2. It removes the worktree of each start it made whose item landed,
   with `git worktree remove`, never forced: one git won't remove
   (uncommitted changes, a process in it) is `kept`, with git's reason,
   and tried again at the next step. Before that it lets go of the claims
   of every landed run, and after it deletes the run's local branch once
   its tip is out, and runs the project's `land.landed` once
   (ticket 0134, [`live-state.md`](live-state.md)). Last, once the
   launches are known, it moves the build folders of finished runs away,
   which a process in the background deletes (ticket 0274,
   [`live-state.md`](live-state.md), *When a finished run's build folders
   go*): work that comes back builds once from nothing.
3. It plans, and for each item admitted makes its worktree,
   `.worktrees/<item>` in the conductor's checkout (the folder ignores
   itself), on the branch the project's `graph` names (`crew/<id>`
   without one), made from the `main` the item lands on unless it
   exists, or on the branch the course was given for it (*Adding to a
   course*), never made from `main`; and journals its start there, with
   the harness and the
   effort it is launched at. The model and effort come from the graph
   (`docs/shuyi-crew-ron.md`); an item without them isn't started, and
   is in `not_started` with why.
4. It prints `shuyi-crew/step/v1` on one line
   (`crates/shuyi-crew/schemas/step.v1.json`), or with `--prose` the
   conductor's few lines naming the file that JSON is in (the store's
   `steps/<last event>-<n>.json`, ticket 0122): each launch ready to
   send: a prompt of one line (`/work-ticket <item>` and the file of the
   worker's brief, which it writes to the store's `briefs/<start>.md`,
   the data line its first line after the command), so the conductor
   writes nothing of its own into a launch, and little; the idle runs the plan offers again (`resume`), the runs that only wait
   (`waiting`, ticket 0195), the starts
   it made that have no handle yet (`unlaunched`), and what it removed,
   kept or didn't start.

**One worker on a start** (ticket 0142). A conductor that is killed
and started again finds its starts in the journal, never makes a second
one, and must not launch a second worker on one. A start with a handle
on it is offered to nobody. One with none is `unlaunched`, its row's
`before` saying to list the harness's sessions first: a session working
in the row's worktree is that start's worker, reattached by recording
its handle, and only with none is the row launched. On a harness that
can't list its sessions (its `harnesses.ron` row), the start is under
`ask` instead, with no prompt at all: nothing is launched for it until
the user says whether its worker still runs. A step also names each
open detached landing (`detached`, [`land.md`](land.md)).

**A fresh worker after a compaction** (ticket 0142). A conductor's
worker whose chat the harness compacts is told by the hook to go on
only to its next checkpoint (a commit, its ticket's `## Progress`),
then end its session with `journal finish <item> capped:context`. The
run is then idle, its start open, and the next step offers it under
`resume`, in the same worktree and branch; its brief says the fresh
worker takes the run over and reads the progress note and the branch
first. Recording the new handle is a `session` event on the same start.
Nothing is released and no `outcome-unknown` is written in between, and
no hook gives a budget or usage figure.

Two steps never run at once in a clone (a lock in the store), so one
item is never started twice. `watch --until-event --harness <h>` runs
the step before it exits and prints its answer after the events, as its
last line, so the session wakes with the launches ready; `course
--harness <h>`, run in the background, runs it and answers with its
plan, so the start is that call and the launches (in the foreground of
the user's own turn where workers are chats, below). A step that fails
there is a line with `error`, never a silence.

`shuyi-crew journal sessions` is the one call the turn makes itself,
and it plans nothing, so it returns at once: it journals each sub-agent
handle it is given (`--handle <item>=<handle>`, a `session` event on the
item's open start), and each ended session's usage (`--usage <handle>`
with `--tokens`, `--tool-calls` and `--wall-ms`, only what the harness
reported), keyed to the start that handle is on, open or closed: a
usage that comes in after its `finish` is still that start's, and one
session's is journaled once (an empty one, given before the harness
reported, gives way to the numbers that come later). A handle no start has, or a number the
harness's `harnesses.ron` row doesn't report, refuses the call, and
nothing of it is journaled.

A wake turn is then: the user's message, the launches, `journal
sessions` with their handles and the usage the harness reported, and
the watcher again.

Where it doesn't (every other harness today), the turn is continued by
the `Stop` hook, so a harness with no wake still runs the loop. Where
the harness has a `Stop` hook,
Shuyi Studio's plugin registers `shuyi-crew hook claude-code|codex Stop` (0044;
`stop-hook` is its old name, kept as an alias) on the conductor's
own chat (in the mod, never a project's tracked settings, ADR-0210). It
reads the hook's JSON on its standard input (`session_id`, `cwd`,
`stop_hook_active`) and, on a harness with no wake, continues the turn
with the next action only when:

- `plan` admits an item into a free slot now: ready items a full cap
  holds are no reason, so the turn ends, and the harness's own
  notification of a worker's end resumes the conductor (3708's
  `harnesses.ron` says which harness has one; where none does, the loop
  lives in the workflow script, and no text promises a notification); or
- the journal has an event the conduct skill's table acts on after the
  conductor's last handled one: the `--after E<n>` it last gave `watch
  --until-event`, or the last `watch --now` told it of, which the store
  keeps (`handled`).

A user's interrupt runs no `Stop` hook (Claude Code runs `Interrupt`
instead), and `stop_hook_active` says only that a stop hook already
continued the turn, so the hook doesn't end the turn on it alone. It
keeps, in the store (`stop-hook.json`), every reason it has continued
for (each event, each item admitted) since it last ran without
`stop_hook_active`, which clears the set, and with `stop_hook_active`
set continues again only for a reason not in the set. A reason the
conductor doesn't act on then ends the turn instead of looping, and two
such reasons can't take turns; Claude Code's cap of eight continuations
in a row is a backstop, not the guard.

One turn it does continue in Claude Code (0097): a worker's own chat that
ends a turn on anything but its waiting line while its question to the
user is open. The app quotes a chat's last message in the conductor's,
which holds no more of a question than its card. It is held once a turn, and only where
the conductor started that chat.

#### An open pull request nobody watches (0257)

The other turn it continues, in Claude Code as in Codex: the conductor's,
while a pull request of the course is open and no watcher runs that would
wake it. The reason it gives is the watcher's command, ready to run. In a
course of chats that is `shuyi-crew watch --now --prose`, in the foreground:
it starts the watcher beside the course (0258), and no background command is
ever asked for there.

- A watcher that only polls is a running one: what it can't hear live,
  `status` says ([`status.md`](status.md#pull-requests-that-arent-watched-live-0257)).
- With one alive, the answer is read from its lock and its record alone.
  With none, the host is asked once, for 5 s at most, which pull requests
  are open, and a watcher just started has 3 s to take its lock.
- It holds a turn three times at most. Then the turn ends, with one line to
  the user, "These pull requests aren't watched: #12, #14.", which the
  journal keeps (a `watching` event, `no-watcher`) and the end report
  repeats. The next turn starts anew. Hands-off changes nothing of this.
- It holds only the chat whose session is noted as the conductor's, never
  another one in the same folder, a worker's or a sub-agent. Codex gives
  `step` no session to note: there any chat in the conductor's folder is
  held, and one that ends its turn starts the others' three times anew.
- It holds nothing with no course in force, while every open run of the
  course is paused, or when its own check fails.

For the conductor it acts only while a course is set, and only on the chat of the
conductor that set it (the course event's `worktree`). It fails open
(`AGENTS.md` rule 6): without a `shuyi-crew.ron`, or on any error, it
prints nothing and exits 0, and the turn ends. A harness with no `Stop`
hook loops in its workflow script or skill only.

### Notices that need nothing

Some notices start a turn of the conductor's chat with nothing to do in
it, and each such turn reads the whole chat again to answer "·". In the chat
that conducts, while a course has a title or a run is open, Shuyi Studio's
mod holds back three of them (ticket 0262,
`studio/hooks/notices.ts`):

- `worker-waits`: Claude Code's notice that an agent "is waiting on its own
  background work". The agent's report, when it comes, gets through.
- `worker-reported`: Claude Code's notice that an agent stopped, when all it
  says is that the agent's report came as a message before it. One that
  tells of a refused second report, or of a message that came too late,
  gets through. Claude Code writes most of these to the chat with no turn;
  the mod holds, and counts, only one that would start a turn: of an agent
  that stopped with work still running, or once more after its report.
- `no-review`: the desktop app's event for CodeRabbit's comment that it
  won't review a pull request, when that comment is all the event tells of.
  The chat shows one line, `CodeRabbit won't review #228.`

Each is known by its whole text, so anything else gets through: a report,
a failure, a question, a failed check, a conflict, any other comment, a
person's message. Before it holds one, the mod counts it with `shuyi-crew
journal held <kind> --from <agent id or #pull request>`, a `notice-held`
event that ends no watcher and continues no turn; if that fails or takes
over 10 seconds, the notice gets through. Crew is told (`--by`) to stop
counting a second before that, so a notice is counted only when it was
held, but for a write to disk that itself takes longer than that second. What was held goes to the model
beside the next prompt that enters, one line for each event and one for
the workers that wait. `shuyi-crew journal held` prints how
many of each kind were held since the course began.

Why one of the three got through is kept with the chat and drawn nowhere:
the mod's state `letThrough`, the latest 20, each with its time (`at`),
`kind`, `from`, `why` (`no-crew`, `not-conductor`, `no-course`, `no-room`,
`refused`, `too-slow` or `failed`) and what Crew or the system `said`. Each
write is a `state:kept` row of the chat's transcript, so `grep letThrough`
there finds them.

The chat that conducts is the one that ran the conduct skill since the mod
loaded, or the one whose session last ran `shuyi-crew step`, which the
pane's answer names ([`status.md`](status.md), `conductor`). The second
holds after a resume, a compaction, a restart of the app and an update of
the mod.

A reply that is only "·" or "." is drawn as nothing in that chat in the
desktop app; the message stays in the chat's record.

## The conductor's own context (0122)

The conductor's chat holds only the conducting, so it stays fast and
compacts rarely.

- **Prose, bounded.** In a wake turn the conductor runs each command's
  prose form: `watch --until-event ... --prose`, `step --prose`,
  `course ... --harness <h> --prose`, `journal sessions` and `status
  --pane` (no `--json`). Each prints a few lines of prose, never JSON, a
  journal line, a diff or help text, and at most 1,536 bytes
  (`PROSE_BYTES` in `crates/shuyi-crew/src/prose.rs`, shared by them
  all); past it, a count per kind and the file or command that has the
  whole. The step's whole answer goes to the store's `steps/` folder,
  and its prose gives each launch its model and one-line prompt.
  `status --pane --json`, the mod's snapshot, is bounded at 64 KiB
  (`PANE_JSON_BYTES`), past which it prints its counts and the file the
  whole is in, the store's `pane.json`; the mod passes `--whole`.
- **No wake for a worker's own progress.** `watch --until-event` ends
  on what the conductor acts on, never on a worker's `report`, its
  landing's steps or queue, its `ask` or `answered`, or a problem that
  holds nothing: a worker fixes its own failures, and only a `finish`, a
  blocking problem or a conflict with the base that no worker is on
  reaches the conductor.
  Nor does it end on one of those that leaves nothing to do or tell
  (ticket 0263; [`live-state.md`](live-state.md), *What it passes over*).
- **Off the thread.** The conduct skill lists the jobs that run in a
  sub-agent with a prose hand-back of a few lines
  (`studio/skills/conduct/references/off-thread.md`): a ticket the user
  asks for mid-course, a question, reading a large output, a retro's
  long parts, and the condensing of a failure that must reach the
  conductor (the item and task, the exact error once, the action and
  whose it is, the raw file's path).
- **Silent unless it is the user's.** The conductor writes the user a
  message only for a PR ready to merge, a decision or action that is
  theirs, a failure that reached it, or an answer to their own message.
- **It compacts at about 400K tokens, by Claude Code's own
  auto-compaction.** On its `auto` window (400K on today's 1M models)
  Claude Code compacts the chat by itself a little before that. A user
  who set a larger window (`/autocompact 1M`) types `/compact` in the
  conductor's chat at about 400K.
- **The mod also compacts it at 400K, in the Claude desktop app too.**
  `CONDUCTOR_COMPACT_TOKENS` in `studio/hooks/compact.ts` is the one
  place of the figure. The mod marks a session that ran the `conduct`
  skill, and at the end of a turn of its main loop with 400K tokens or
  more in context it calls `$.session.compact()`, `/compact`'s call, on
  the main conversation alone, never on a worker, a sub-agent or
  another session. The desktop app refuses that call ("not available in a
  headless (-p / SDK) session yet": Claude Code 2.1.354, 2026-12-22,
  ticket 0143), so there the mod runs `/compact` itself, with the same
  instructions (`$.command.run`, ticket 0244). The mark stays
  with the chat: a resumed conductor's chat still has it, and `/clear`
  drops it. Every window setting Claude Code offers is
  the session's, inherited by its sub-agents, so none is set in a course
  of sub-agents (`harnesses.ron`'s `ConductorCompactPoint` row, which names Codex's
  and Grok Build's as to verify). 0042's hooks still write the handoff
  before it and re-inject the state after it.
- **In a course of chats it compacts inside a turn (0244).** The app
  starts chats only on a turn the user opened, or on its own notice right
  after one or after another such notice. Claude Code reports a `/compact` the mod ran to the
  app as a turn of its own, whose origin is the plugin (seen in `claude -p`
  with the app's stream of messages, 2.1.353, 2026-12-28), so by that rule
  the next start would be refused. So where `status --pane` says `chats`,
  or doesn't answer, the mod runs no `/compact`. Where it says `chats`,
  the mod sets `CLAUDE_CODE_AUTO_COMPACT_WINDOW` to 400K for the
  conductor's own process (`$.env.set`) while that course is set, and puts
  it back after. Claude Code then compacts near 367K, in the turn under
  way, before its next request: no turn is added, and the turn keeps its
  origin (seen in `claude -p` with the app's stream of messages, 2.1.358,
  2026-12-30), and the app starts the next chat after one (seen there the
  same day, with the variable set by a folder's settings). The workers are
  other processes, so their window stays the user's, and so does a lower
  one the user set for this chat. The mod's `session.compact` hook tells
  Claude Code's summary what `/compact` would be told, and to read
  `references/chats.md` again.
- **Where the mod can't compact, the band says so (0190).** Above the
  prompt the user sees one line, "This chat is past 400K tokens. Type
  /compact to shorten it.", with *Hide*. It comes at the end of the turn
  where the mod has no way to compact, or once compacting failed at two
  turns' ends in a row. It goes when the chat is compacted, by the user or
  by Claude Code, or is under 400K again. Nothing is
  written into the chat.

## The end report

`shuyi-crew course --report` writes it for the user, who reads no code
and wants no technical question (`AGENTS.md`). Its form:

1. **One outcome sentence:** landed N of M; what is open and why (how
   many wait on the user, failed too often, wait on other work, are
   being worked on, are ready to run). Each item is counted once: one
   the journal says landed is landed, though the checkout still lists it.
2. **What the user must do,** one plain sentence and one action each,
   the one that frees the most items first: a decision to answer, a
   setup checklist to follow, a result to look at and sign off, a parked
   item to start or not, a failed item whose cause to fix before it is
   cleared, a follow-up too far from the goal to add or not.
3. **The follow-ups** (ticket 0055): the ones taken on, each with the
   item it came from and where it stands; the ones held, each with why
   and what frees it; the ones left for another milestone, each with how
   to take it in; the ideas proposed and not ticketed. `status`
   prints the same lines.
4. **The problems** the runs reported, not yet resolved (every open
   one, not only those on failed items), and the items redone because
   other work changed under them, beside their failed attempts.
5. **What was assumed or turned on,** each with how to turn it off:
   hands-off, `--fill`, the retry bound, work waiting outside the
   listing.
6. **Where the details are:** `status` and the journal.

No hold code or ref appears without a plain clause saying what it
means: a journal event is "journal event E12, the record of …".

## The events

Each in [`../crates/shuyi-crew/schemas/journal-event.v1.json`](../crates/shuyi-crew/schemas/journal-event.v1.json):

| Kind | Written by | Says |
|---|---|---|
| `course` | `course` | the goal, its items, `fill`, the title, the groups, `outside`, the conductor's worktree, the `milestones` of the items the goal names |
| `course-added` | `course --add`, `course --branch` | the items added to the course in force, the groups it names, `outside`, each item's given branch with its pull request, and `agents`, the user's limit when given (alone, from `step` or `watch`: ticket 0193) |
| `course-ordered` | `course --order`, `--next`, `--not-next` | the names of the groups that go first (`order`); what is marked next (`next`) and what no more (`not_next`), each a list of objects with an `item` or a `group` (ticket 0281) |
| `course-grown` | the first call that plans after a course item's `landed` | the `course` event, the landed item (`from`), the items `added` (each with its `generation`, and `blocks`, the follow-up that waits on it when it joined only for that), those `held` with their code, the `unknown` entries that name no item, `outside`, and those `left_out` with their milestone |
| `course-ended` | `course --end` | no course now |
| `pull-request-added`, `pull-request-dropped` | `pr --add`, `pr --drop`, the watcher | a pull request with no item joined the course, or left it, merged, closed or dropped ([`live-state.md`](live-state.md#a-merge-heard-by-the-watcher)) |
| `mode` | `mode` | `attended` or `hands-off` |
| `sign-off` | `sign-off` | the item and its patch's identity, `sha256:<hex>` |
| `notice-held` | `journal held`, which Shuyi Studio calls | a notice kept from the conductor's chat ([above](#notices-that-need-nothing)): which (`notice`), and the agent or `#<pull request>` it came `from` |
| `preview` | `land`, `preview`, `plan`, the watcher | what became of showing a sign-off item to the user ([`land.md`](land.md#the-users-look)) |
| `retry` | `retry` | the item, which fix attempt, the failing event it answers |
| `failed-cleared` | `clear-failed` | the item and its last failing event |
| `done-refused` | 3714's `done` | a refused `done`: a failure the bound counts |
