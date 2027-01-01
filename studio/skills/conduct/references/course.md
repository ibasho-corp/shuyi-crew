# A course

Read at the step that names it. A course is the loop over the items of
a goal the user set and every item they wait on, run until nothing is
ready, asking the user only what their level says to
([`docs/course.md`](../../../../docs/course.md), ticket 3732).

The data line of [`worker-brief.md`](worker-brief.md) goes in every
brief a course writes.

**Where workers are chats of their own** (the desktop app, ticket 0097),
[`chats.md`](chats.md) says how a course is set, runs and grows: nothing
below that says background, watcher or sub-agent holds there.

## Setting it

- **You pick its tickets.** A goal the user says ("let's work on 3D
  rendering today") is your judgment: read the open tickets, pick the
  ones that belong to it, and pass their ids. A milestone (`3D`), a
  range (`0040-0049`) or ids the user named go as they are. Nothing in
  Shuyi Crew matches words to tickets.
- **Write a title and a few groups**, in the user's terms: a short,
  accurate title ("3D rendering") and groups ("lighting", "shadows",
  "materials", "tests"), each with its share of the course's items: at
  most six, of about even size. Each `regroup:` line of the answer
  (ticket 0152) names an item in no group (a blocker the goal pulled in),
  a group of one, a crowded one or too many groups: regroup with
  `shuyi-crew groups --group "<name>=<ids>" ... --ack R<n>` until the
  answer has no `regroup:` line.
- **The groups' order is the order they get workers in** (ticket 0281):
  give the `--group` flags in the order the user said, all of them, the
  ones for later included. With no order from them, the group that frees
  the most goes first.
- `shuyi-crew course <ids or milestone> --title "<words>" --group
  "<name>=<id>,<id>" ... --harness <h> --ack R<n>`, in the background
  (ticket 0102): the user can talk to you while it runs. It unfolds the goal
  with every item it waits on and prints the whole course: each item's
  wave, or its hold and why, the later waves and the blocked items
  included; its last line is the step's answer, the first launches
  (ticket 0102). Give the user its head line and what waits on them.
- **No `--fill`** unless the user asks for spare capacity to take other
  ready work; without it an idle slot stays idle.
- **A part of the goal no open ticket covers** goes to 3737's plan
  step, which writes the tickets; a goal whose tickets exist never sends
  the whole of it there.
- **The cap** is the machine's fit, slowed by the usage window: never
  ask the user for a count.

## Running it

- **The loop doesn't end while anything is ready.** After each wave,
  plan again; stop only when `plan` has nothing to run and nothing runs.
- **One step a turn** (ticket 0098): launch what the step admitted,
  record the handles in one call, act on the events the watcher printed,
  start `watch --until-event --after E<n> --harness <h>` again in the
  background, and end the turn, so the user can talk to you between
  turns. The watcher runs `step` before it exits (ticket 0102). Where the harness wakes the session on
  a background exit (Claude Code), the watcher's exit starts the next
  turn, a `finish` that frees a slot among the events it ends on, and
  the stop hook continues no turn.
- **The stop hook** (Shuyi Studio's mod, `shuyi-crew hook <harness>
  Stop`), where the harness has no such wake, continues your turn
  when `plan` admits an item into a free slot, or an event the
  journal-event table acts on comes after the one you last handled (the
  `--after E<n>` you gave `watch --until-event`). With the cap full, it
  lets your turn end: the harness's notification of a worker's end
  resumes you. It continues once per reason, so a reason you don't act
  on ends the turn; act on what it names. With such a wake too, it holds
  your turn while a pull request of the course is open and no watcher
  runs (ticket 0257): run the command it gives, and nothing else.
- **What needs the user**, attended (ticket 0089): `plan` offers the
  item to run, and you start it as any other. Its worker asks in its
  own session, which the map draws needs-you and opens with a click: a
  decision in `ask-nick`'s shape; a setup as a checklist run in order,
  each step with what it produces and how to confirm it (the worker
  never runs it). You ask none of these here. A
  parked ticket (code `parked`) isn't started: the end report names it,
  and unparking is the user's.
- **What the user looks at** (a sign-off item; ticket 0166): once its
  pull request is green, `land` shows them the change itself, one item
  at a time: a change of the studio is loaded in your chat's own pane,
  any other is a private link. The `preview` event wakes you, and the
  pane has its line. Say one line, "Needs you: <its title>", with the
  link where there is one, and nothing else: no checklist, no pull request,
  no list of what changed. The answer is what they type in this chat:
  - **yes**: `shuyi-crew sign-off <item> --ack R<n>`, which puts the pane
    back; then its worker lands it (continue its session with "<item>
    is signed off: land it", as a chat may be on its next item, or start a fresh one on the item). Where `land`
    merges, never ask them to merge it.
  - **no**: `shuyi-crew preview --decline <item> --why <their words>`,
    which puts the pane back and holds the item until it changes; then
    its worker gets their words and changes it.

  The next one that waits is shown by itself. Never copy a branch's files
  into the mod's folder by hand.
- **A failure** (a landing step that failed, a refused `done`) is its
  worker's, which fixes it in its own session and lands again. Only when
  its session has ended (the run idle): `shuyi-crew retry <item> --ack
  R<n>` before you start a fresh worker on it; it prints the lines the
  retry's brief carries ([`worker-brief.md`](worker-brief.md), *A
  retry's brief*). Past the bound it refuses, and `plan` holds the item
  with code `failed` while the rest goes on. Clear a `failed` hold only
  on the user's word, once its cause is fixed: `shuyi-crew clear-failed
  <item> --ack R<n>`.
- **The course grows by `--add`** (*Adding to it*, below), never by
  setting it again: a new `course` replaces it, with its groups, lines
  and given branches, and `course --end` ends it.

- **It also grows on each landing** (ticket 0055): the tickets a landed
  item's worker wrote join by themselves, the first call that plans
  after it writing `course-grown`, and a later wave runs them. You
  neither add nor drop one by hand, and put each in a group as any item
  that joins (`status`'s `regroup` names it). One held `follow-up-depth` is too
  far from the goal to run unasked: the end report names it, and on the
  user's word you add it (`shuyi-crew course --add <id> --ack R<n>`). One
  planned for another milestone than the goal's items stays off, unless
  something on the course waits for it, and comes off if it had joined
  (ticket 0248): the end report names it, and the same call takes it in
  on the user's word. An
  idea with no ticket is only reported: ticket it if the user asks.

## Its order of priority

A free worker goes to the first group with a ticket that can start
(ticket 0281). When the user says what they want first, tell Crew in the
same turn; the journal keeps it through a compaction, so it is never in
your notes.

| The user says | The call, with `--harness <h> --prose --ack R<n>` |
|---|---|
| "first", "then", "in this order" | `shuyi-crew course --order "<group>" --order "<group>"`; the others follow as they were |
| "near the end", "last" | the group is the last one: `--order` with all the others, and `--not-next "<group>"` in the same call if it was marked next. A single ticket goes into the last group, its own mark taken off the same way |
| "as soon as possible", "next", "now" | `shuyi-crew course --next <id or group>`; for a new ticket, `--next <id>` on its `--add` call |
| "not that urgent after all" | `shuyi-crew course --not-next <id or group>` |

What a marked ticket waits for on the course moves up with it, and the
answer names what is off the course. No run is stopped, and a slot is
never kept empty: where the first group has nothing that can start, the
next one gets the worker, and the step's answer says why in one line.
Tell the user that in their words.

## Adding to it

The user asks for a ticket to be worked now, while the course runs
(ticket 0120).

1. **The ticket is committed on a branch first**: the branch its
   worker will use, or the branch of the pull request the user wants it
   worked in. A sub-agent writes it, never this chat (ticket 0122):
   [`off-thread.md`](off-thread.md), *A ticket the user asks for
   mid-course*, gives its brief (it searches, reserves the id, writes the
   file with the project's `write-ticket` skill in a worktree of its own
   on that branch, runs the lint, and commits nothing). You then commit
   it there unread and remove that worktree, in one call. Never leave it
   uncommitted: a worker's worktree is made from a branch, so the worker
   would start without its own ticket. Your checkout must not stay on
   that branch: git gives a branch one worktree.
2. **One call, in the background:** `shuyi-crew course --add <id>
   --group "<name>=<id>" --branch <id>=<branch> [--pr <id>=<n>]
   --harness <h> --prose --ack R<n>`.
   - **`--add`** joins the item, and every open item it waits on, to
     the course. The goal, the title, the other groups and every line
     stay as they are: restate none of them.
   - **`--group`** puts the item in a group, beside the items the group
     holds; a new name makes a group. Every added item goes in one, the
     ones it brought with it too (the answer lists them). In this order
     (ticket 0152): a group already chosen that it fits; else one you
     widen or rename so it holds its items and the new one, `shuyi-crew
     groups --group "<new name>=<all the ids>" --group "<old name>="
     --ack R<n>`; a new group only when neither fits. Then regroup until
     the answer has no `regroup:` line.
   - **`--next <id>`** when the user wants it as soon as possible: it
     gets the next free worker, ahead of every group.
   - **`--branch`** names the branch that carries the ticket. The call
     makes the item's worktree there, never a new branch from `main`,
     and reads the item from it when your checkout doesn't have the
     ticket. Leave it out for a ticket already on `main`: the step
     makes its branch as for any item.
   - **`--pr`** is the number of that branch's open pull request, when
     it has one. You give it; nothing looks it up.
   - Its answer names what it added, the groups now, each added item's
     wave or hold, and the branch; its last line is the step's answer,
     so its exit is a wake turn: launch what it lists and record the
     handles.
3. **Write nothing of your own into the launch.** The step's brief
   tells the worker its branch was given: to work and push there, and,
   with a pull request, to open no other. Never move a worker's branch
   by hand, and never add "push to that branch" to a prompt.
4. **An item already on the course** whose branch you learn later (a
   pull request the user opened for it): `shuyi-crew course --branch
   <id>=<branch> [--pr <id>=<n>] --ack R<n>`, before the step starts
   it. A run already started stays on the branch it has.
5. **A refusal writes nothing:** no course in force (set one), an id the
   project doesn't list (is the ticket on the branch you named?), a
   branch neither in this clone nor on `origin` (fetch it), or a branch
   checked out in your own checkout (switch off it, then call again).

## The end report

`shuyi-crew course --report`, when the loop stops. Give it as it is: it
opens with the outcome sentence (landed N of M, what is open and why),
then what the user must do, one plain sentence and one action each, the
one that frees the most first, then the problems, the redone items, and
what was assumed or turned on with how to turn it off. Add a line only
for what it doesn't hold (a pull request's link), in the same plain
words: no hold code or ref without a clause saying what it means.
