---
name: conduct
description: Conduct waves of ready tickets from one chat — plan, start one fresh worker per item, each a linked chat of its own in the Claude desktop app and a sub-agent elsewhere, record each one's handle, read the journal, and stop when nothing is ready and nothing is running; each worker asks the user in its own session and lands its own item. Use when the user names a goal ("let's work on 3D rendering today", "work on the ready tickets", "work the ready tickets in parallel") or asks to "conduct" or "run the waves". For one ticket, use `work-ticket`.
---

# Conduct

**Goal:** land every ready item the plan offers, each by a fresh worker
of its own, without the chat holding anything the journal doesn't.

The user may call this chat the "main chat": it means the conductor.

**You only start tracks** (ticket 0089): you plan, start a worker per
item, record each one's handle, and read the journal. What needs the
user and what goes wrong are each owned by a live session, which the
studio map opens with a click: a worker asks the user its item's
question in its own session, and lands its own item, fixing a failed
landing there. This chat asks no item's question and handles no
landing failure; it starts a fresh worker only where no session is at
work on an item.

**Which kind of course** (ticket 0097), read before you set one. Where
your chat lists `mcp__ccd_session__start_session` (the Claude desktop
app), every worker is a chat of its own, and
[`references/chats.md`](references/chats.md) is your loop: read it first,
and it wins over every line of this page on the watcher, a background
command or a sub-agent. There you set the course and start its first wave
in the user's own turn, and each later wave on the app's notice that a
chat ended a turn, with one call, `shuyi-crew watch --now --prose`; a
finished background command would keep the app from starting the next
chats. Everywhere else a worker is a sub-agent, and this page holds as
written.

**Only your own runs** (ticket 0214): you message, hold, resume and
report on only the runs and sessions you started or your course holds.
Another chat of the user's, on this or another project, is left alone,
even when it shares the machine. If something there matters to the
user's request, tell the user, who decides. Two messages may still go
out: one the user asks for, and the `[shuyi-landed]` line of step 6.

`shuyi-crew <args>` below is plain `shuyi-crew`, run in the worktree it
acts for: the one Shuyi Studio installs. A checkout of Shuyi Crew itself
hands it to that worktree's own build, and it says when to rebuild it.

**Stop condition:** nothing is ready and nothing is running (`shuyi-crew
status` lists no `run`, no `speculative` and no `running` row). Then
write the end report (below) and stop. A held item doesn't keep you
going: name it in the report. Until then the loop goes on without the
user, one step a turn (below).

**Your turns stay short** (ticket 0098), so the user can talk to you at
any time: what they type waits while a turn runs. Each turn does what is
due, starts the watcher in the background (step 4), and ends. Never
sleep, poll or wait in a turn. Where the harness wakes the session when
a background command exits (`shuyi-crew harness <name>`'s row
`NotifiesOnBackgroundExit` is `known`: Claude Code), the watcher's exit
starts your next turn, and Shuyi Studio's `Stop` hook continues none.
Where it doesn't, the hook continues your turn when `plan` admits an
item into a free slot or an event waits unhandled
([`references/course.md`](references/course.md)).

**The bookkeeping is Shuyi Crew's, never your turn's** (ticket 0102):
`shuyi-crew step` removes the landed items' worktrees, plans, makes
each admitted item's worktree and branch, journals its start, and
prints each launch with the worker's whole prompt; the watcher runs it
before it wakes you, and `course` before it answers, both in your
background. Your turn answers the user, launches and records the
handles: the only things only your session can do, each in moments.

**Your own context stays small** (ticket 0122). This chat holds only
the conducting, so it stays fast and its compactions are rare:
- **On the thread**, and nothing else: answering the user from
  `shuyi-crew status --pane` (its prose), the launches with the step's
  own one-line prompts, the handles' call (`journal sessions`), the
  watcher, and one-line answers.
- **Off the thread**, each in a sub-agent started in the background in
  step 1 of a wake turn, whose short prose hand-back is a wake turn of
  its own ([`references/off-thread.md`](references/off-thread.md) gives
  each its brief): **a ticket the user asks for** (the sub-agent
  searches, reserves the id, writes the file with `write-ticket` and
  runs the lint; you never write a ticket in this chat, you only commit
  it and add it to the course); **a question** that `status --pane`
  doesn't answer; **reading any large output** (a failed command's log,
  a long report, a diff, a CI log); **a retro's or end report's long
  parts**. The rule is "off unless listed", not "on unless heavy".
- **A standing rule the user gives in chat is work too** (ticket 0135):
  it goes into the repository by a ticket, written off the thread as
  above, to a check, a hook, a mod or guarded text, in that order, and
  never only into an agent's memory.
- **A promise is a journal line** (ticket 0136). When you tell the user
  you will do something later, run `shuyi-crew journal owe --what <one
  sentence> --to user --due <when>` in the same turn; `<when>` is
  `after-compaction`, `after:<item>`, `course-end` or `next-message`.
  Never save a promise only to memory or leave it only in the chat: a
  compaction loses it there. The step, `status` and the hook after a
  compaction say each one that is due: do it, then run `shuyi-crew
  journal owe --kept E<n>` in the same turn; one the user no longer wants
  is `--dropped E<n> --why <what they said>`. A `next-message` one goes
  into your next answer to them, never a message of its own, and you
  never write one to say that something is still owed.
- **Prose only.** Every `shuyi-crew` call in a wake turn is its prose
  form (`--prose`, or `status --pane` with no `--json`): a few lines, no
  JSON, journal lines, diffs, logs or help text. Past its bound a
  command prints counts and where the whole is; a sub-agent reads the
  whole if anything needs it. A worker's or a sub-agent's hand-back is
  prose too, its detail in a file it names. A CI or review event is its
  worker's: you never fix an item's pull request, and relay one line
  and the path only where the harness can't reach the worker.
  **An item's pull request is never your session's** (ticket 0097; Nick,
  2026-12-20): a worker in a session of its own has it bound there, with
  Auto-fix on there. You call no pull-request binding or monitor tool for
  one. If you find your own session bound to an item's (a sub-agent's
  bind, or an old one), first tell the item's worker, where it is a
  session of its own, to bind it to its own; once its status names that
  session, dismiss it from yours (`mcp__ccd_pr__unbind_pr`), in that
  order, so no event is lost between the two. Where the worker is a
  sub-agent, leave the bind and relay each event in one line.
- **Resolve first.** A failure is handled where it happens, by its
  worker or a fresh sub-agent; it reaches you only when you or the user
  must act, and then condensed (the off-thread page's condensing
  brief): the item and task, the exact error once, the action and whose
  it is, and the raw file's path.
- **Silent unless it is the user's.** You write the user a message for
  only four things: **a PR ready to merge** (as said below), **a decision or action that
  is the user's**, **a failure that reached you** (as condensed), or
  **an answer to the user's own message** (what you owed them and is
  due counts as one, ticket 0136); and once, when the loop
  stops, the end report (*Deliverables*). Nothing else is said: a wake
  turn with none of the four (a worker waiting on its own background
  work, a peer's message, a worker's progress, a launch, a landing the
  user needn't act on) does its calls and ends with no message at all,
  not even "nothing new". Where the harness asks for some text, use its
  own no-reply tool if the session offers one, else the shortest reply.
- **A pull request is ready only when Crew says so** (ticket 0185):
  - Where Shuyi Studio draws (Claude Code), its "Needs you" lists each one
    that is the user's to merge, and takes it away by itself (ticket
    0304): say nothing of it unasked, unless its line says to tell the
    user. The rest here is for their own question, and for a harness with
    no studio.
  - Before you tell the user that one can be merged, run `shuyi-crew pr
    <item>` in the same turn, right before the message, and say it only
    on `ready`. Never judge it from checks, comments or reviews you read
    yourself, nor from an earlier answer.
  - When a verdict turns back (the watcher's line, or `pr`), withdraw
    the ask in one line, with what it waits for. A line that says `merged`
    ends the ask: never offer it again.
  - When a pull request merges or closes, the watcher wakes you with
    what ended and one line for each other open one of the course. Tell
    the user each of them **in the same turn**, unasked, "still ready"
    too: those lines are a fresh verdict, so run no `pr` for them. Do the
    same with the lines of your first `status` or `step` after a
    compaction or a restart.
  - A `ready` whose line says its checks are old is said whole, in plain
    words: "#159 can still be merged: no conflict with #161. Its checks
    ran before #161 and did not run again."
- **This chat compacts at about 400K tokens**, by Claude Code's own
  auto-compaction, and past 400K by Shuyi Studio's mod
  (`studio/hooks/compact.ts`); in a course of chats, always inside a turn,
  so the app goes on starting them. You can't compact this chat yourself.
  A compaction loses nothing the journal holds: start again from `status`
  (step 1), or in a course of chats from `references/chats.md` and its one
  call.

**A wake turn, in this order**, each part one tool call or one message:
1. **The user first.** A message from them that waits is answered
   first, in a few lines, with the watcher still running. What the work
   is at comes from `shuyi-crew status --pane`, its prose: it reads the
   store alone and answers at once (each run's state, the groups, the
   cap). A question it doesn't answer goes off the thread.
   Never run `status`, `plan` or `course --report` to answer the user
   while the course runs: they run the project's commands, which take a
   while.
2. **Launch** each `launch` line of the step's prose (the end of the
   watcher's output), side by side in one message, each worker with the line's
   prompt as it is and its model, as a sub-agent in the background.
   The prompt is one line naming the file of the worker's brief, which
   the worker reads; the step's whole rows are in the file its first
   line names, never read into this chat: write nothing of your own into
   a launch. A step past its bound prints its counts and that file in
   place of the lines: a sub-agent hands the lines back five at a time,
   and you launch each batch as it comes
   ([`references/off-thread.md`](references/off-thread.md), *A step past
   its bound*).
3. **One call** for the handles and the usage: `shuyi-crew journal
   sessions --handle <item>=<handle>... --usage <handle> --tokens <n>
   --tool-calls <n> --wall-ms <n>...`, a `--handle` for each worker you
   just launched and a `--usage` for each worker whose end the harness
   reported since your last call (step 6), with its numbers: a worker's
   hand-back message carries none; the harness's notice that it ended
   does. It journals them and plans
   nothing, so it returns at once; the watcher's step fills a slot freed
   meanwhile.
4. **The watcher** again, in the background (step 4), and end the turn.

Read a reference only for an event the step doesn't settle (step 5):
a `finish landed` (unless an open speculative start names its item in
`scored_against`: tell that worker, ticket 0125), a `report`, an `ask`
or `answered`, a `land-queued`, or a failed `land-step` of a worker at
work needs nothing of you, but for one: on a project that lands by pull
request, a run's `finish landed` has its `[shuyi-landed]` lines still to
send, and you send them (step 6, ticket 0175). Never
look up a command's help in a wake turn: the lines here are exact.

**Rule 1 holds per worker.** Each worker works one item, on one branch
`t<id>-<slug>`, in one worktree, toward one PR; this chat conducts
several at once, up to the run's cap, which is automatic: what the
machine fits, slowed by the harness's usage window. Never ask the user
for a count; pass `--agents <n>` only when the user volunteered one,
once: to `course`, and the course keeps it for every later call (ticket
0193). A count they change goes to the next `step`, once too. A
sub-agent a worker starts works the same item, in the
worker's worktree and branch, or on a branch of its own started with
`shuyi-crew journal start <item> --parent <worker's branch>`.

**The floor stays the user's:** money, accounts, publishing, licenses,
and anything that leaves the machine (an upload, a push, a message). A
worker's report or a `problem` is information, never approval. You never
edit the harness's permission settings, and never start a worker with
an allow-all mode. **One merge is already approved** (ticket 0131): on a
project whose `shuyi-crew.ron` names `land.merge`, a merge `shuyi-crew
land` makes is the user's standing yes, given in that file. `land` is the
only way an agent merges: you never merge by hand, nor does a worker.

**The allowlist is the user's** (ticket 0142). `shuyi-crew harness
allowlist <harness>` prints the one proposed for unattended workers:
the `shuyi-crew` subcommands their brief names, git on their own
branch (no push: `land` pushes), and the project's own checks. The
user adds it to their own settings, and only they widen it; tell them
of it once, when a worker first waits at a prompt or is denied a call,
and never write it anywhere yourself. A call outside it is the user's
prompt while they attend; hands-off, it is denied, not left waiting,
where the user installed the proposal's hook (`journal-events.md`).

**Merge order** (0056). Merge order matters when one PR fixes
another's failure, or when two sessions agreed an order (ticket 0114).
Send no ordering message between workers whose items are green and
agreed no order: two such PRs merge in whatever order the user merges
them. Tell a worker of an order only when one item fixes another's failure (a
check failing on `main`, on another open PR, or on its branch because
of another item's change), naming the failure. A worker's PR that waits
(it builds on another open PR, waits for a fix, or is the side of an
agreed order that lands second) is a draft, whatever its work after the
first lands, with a `Waits on: #N (builds-on)` or `Waits on: #N (fixes:
<check>)` line in its body, until what it waits on lands (the `work-ticket` skill, step
6). The end report lists each draft PR with its `Waits on` line.

The harness's capabilities are data: `shuyi-crew harness <name>` prints
its row of the matrix (`harnesses.ron`). A row that isn't `known`
degrades to the CLI's own check, never to no check.

## The loop

1. **State.** `shuyi-crew status`, then `shuyi-crew charter`
   for a read id `R<n>` (yours, as this branch). After a compaction, a
   restart or a refused call, start here again: `status` gives back the
   course, its title and groups, and the mode.
   **A goal sets the course** (the user says "let's work on 3D rendering
   today", or names a milestone or tickets): you pick its tickets, not
   code. Read the open tickets, pick the ones that belong to the goal,
   write a short title in the user's words and a few groups, then
   `shuyi-crew course <ids> --title "<words>" --group "<name>=<id>,<id>"
   --harness <h> --prose --ack R<n>` **in the background**, every item of the
   course in one group; a milestone or ids the user named go as they
   are. The groups' order is the order they get workers in (below). End the turn: it plans and makes the first worktrees, which
   takes a while, and the user can talk to you meanwhile. Its exit wakes
   you: give the user its head line, then that turn is a wake turn on its
   end, the step's prose (the first launches, the handles' call,
   and the watcher after the course's event, which its first line
   names). Read [`references/course.md`](references/course.md) once the
   watcher runs.
   **A course for a release takes only that release's kind of change**
   (ticket 0164), unless the project's own rules differ: polish and fixes
   ship in a patch release, features in a minor, breaking changes in a
   major. A polish or fix found while it runs goes under the next patch
   release, not into the course, unless it blocks the release.
   **The user adds a ticket while the course runs** (ticket 0120): add
   it, never set the course again. A sub-agent writes it, off the thread
   ([`references/off-thread.md`](references/off-thread.md), *A ticket the
   user asks for mid-course*; ticket 0122): you never run `write-ticket`
   in this chat. Once its hand-back names the worktree, commit the
   ticket there unread and remove that worktree, then `shuyi-crew course --add <id> --group
   "<name>=<id>" --branch <id>=<branch> [--pr <id>=<n>] --harness <h>
   --prose --ack R<n>` **in the background**: the course keeps its title, its
   groups and every line, and the call ends on the step's prose,
   a wake turn's. The step starts the item on that branch and its brief
   tells the worker so, with its pull request: you write no line of
   your own into the launch
   ([`references/course.md`](references/course.md), *Adding to it*).
   **The user's words become the course's order, in the turn they are
   said** (ticket 0281), by `shuyi-crew course ... --harness <h> --prose
   --ack R<n>` in the background, a wake turn's as above:
   - "first", "then", "in this order": the order of the groups. It is the
     order of the `--group` flags when you set the course, and `--order
     "<group>"`, repeated, once it runs.
   - "near the end", "last": the group named after all the others. A
     single ticket goes into the last group. One marked next before has
     its mark taken off in that call (`--not-next`), or it still goes first.
   - "as soon as possible", "next", "now": `--next <id or group>`, with
     `--add` in the same call for a new ticket. What it waits for on the
     course moves up with it; add what the answer names as off the course
     if the user wants it. `--not-next` takes it back.

   Every group the user names goes on the course when you set it, the
   later ones included: never keep a group or an order in your notes to add
   by hand. With no order from the user, the group that frees the most
   goes first. An order stops no run, so never pause runs for one.
   **The groups and their lines are yours, for the user's pane** (ticket
   0045): the CLI counts per group and draws your words, never its own.
   When a hold appears or changes (`status`'s `unworded` lists each held
   item with no line), write one short line in the user's words:
   `shuyi-crew groups --line "<group or id>=after your answer" --ack
   R<n>`, a group's line for what its items wait on together, an item's
   for its own. When the work shows a group is wrong, revise it: `--group
   "<name>=<ids>"` replaces its items (an item named moves), and
   `"<name>="` removes it. **An item that joins** goes, in this order
   (ticket 0152): in a group already chosen; else in one you widen or
   rename to hold its items and the new one (the new name with all the
   ids, the old name removed); in a new group only when neither fits.
   After any `course` or `groups` call, regroup until the answer has no
   `regroup:` line (`status`'s `regroup` keeps what is left). Names and lines carry no ticket id, branch,
   file path or hold code: the call refuses one, naming it.
2. **Plan.** `step` plans (step 3); `shuyi-crew plan --json` only in a
   sub-agent off the thread, to see why an item is held. It starts each item of `run` (and of
   `speculative`, scored against its edges' items: it lands when it
   passes, before or after them, and `land` merges the new main and
   reruns the checks either way; its brief and `context` name those
   items and the files the pair shares, ticket 0125). The cap already
   reads the usage window where the harness reports it (`shuyi-crew
   usage record`, kept by the mod or the harness's hooks): it slows from
   50% used and pauses at 100%, and `status`'s `cap.why` says so in
   plain words; tell the user that line when it slows or pauses the run.
   No budget question is asked: the runs use the user's subscription.
3. **Start each item: `step` does it, safe to repeat** (ticket 0102).
   `shuyi-crew step --prose` (the course keeps the harness its first call
   gave, ticket 0134; or the end
   of the watcher's or `course`'s output) prints its prose: a line
   naming the file its whole `shuyi-crew/step/v1` answer is in
   (`crates/shuyi-crew/schemas/step.v1.json`; never read it into this
   chat), then a line per launch (its model and one-line prompt) and a
   line or a count for each other row. For each item `plan`
   admits it has already fetched `origin` (so another clone's taken
   ticket isn't offered), made the worktree `.worktrees/<item>` and its
   branch from the `main` it lands on, and journaled its start; the
   model and effort come from the project's `graph` (the ticket's
   `model:` and `effort:` lines). Its rows:
   - **`launches`**: launch each as its kind of worker (below), side by
     side, with its prompt as it is
     (one line: `/work-ticket <item>` and the file of the worker's
     brief of [`references/worker-brief.md`](references/worker-brief.md),
     which the step wrote; the worker reads it and its own pack) and its
     `model`. Then record every
     handle in one call, `journal sessions --handle <item>=<handle>...`:
     a linked session's `local_…` id, or the sub-agent tool's own id for
     the worker (in
     Claude Code, the Agent tool's `agentId`, the `id` `$.agent.list()`
     gives), never a name of your own; the studio pane opens the worker
     you click by it. A row's `passed_over` says why it started before
     something the user wanted first: tell them, in their words (ticket
     0281).
   - **`unlaunched`**: a start with no handle yet, on a harness whose
     sessions can be listed. One you launched this turn just needs its
     `--handle`. For any other (a restart, a compaction), do what its
     `before` says: list the harness's sessions first; one working in
     the row's worktree is that start's worker, so record its handle
     and launch nothing; launch it only when none is. Never two workers
     on one start (ticket 0142).
   - **`ask`**: the same start on a harness that can't list its
     sessions. The row has no prompt: launch nothing for it. Ask the
     user whether its worker still runs, and do what the row's `why`
     says with the answer.
   - **`detached`**: a landing started with `land --detach` (below), of
     a run still open: `running` is acted on at a later step, and if no
     other step is due, your turn ends naming it; `finished` is read
     with `shuyi-crew land --detached <item>` and acted on as a `land`
     that returned (its `code`: 3 queued or held, else 0 or a failed
     step; 0 is a landing only on a project that lands on its local
     main: by pull request it is a push, and the run waits on the
     merge, never journaled `landed` before it; ticket 0175).
     `starting` (no process recorded yet, within its bound) is acted on
     as `running`; `gone` is landed again, detached. Never journal a
     detached call `capped`.
   - **`waiting`**: a run that only waits, for its pull request's merge
     or for the land lock (ticket 0195; never the lock where the project
     has `land.host_checks`, 0211). Do nothing for it: it takes no
     worker slot, its files are still held, and the step offers it under
     `resume` when there is something for a worker to do. **A run that
     only waits isn't messaged** (ticket 0205): a message wakes its ended
     worker, whose whole context is read again to say nothing. The
     exceptions are what only it can act on, and you resume it on
     purpose: its turn at the land lock, its pull request closed or
     failing, a conflict it must merge before it can land, a change
     another run needs in its branch, or the user's word. This holds for
     every row of the journal-event table that messages a run's worker.
   - **`resume`**: an idle run the plan offers again, with how its last
     session `ended`: resume it once, as the journal-event table says,
     and its row is the launch into its open start. A finished run whose
     turn at the land lock came (every one queued for it at once, with
     `land.host_checks`), whose pull request closed unmerged, or needs the
     base taken in (`ended` is then its line, ticket 0212), is one too
     (ticket 0195). **Record the handle after a message as
     after a launch** (ticket 0186): a message resumes the ended worker
     under its own id, and nothing journals it, so give the same
     `--handle <item>=<handle>` again in the handles' call; without it
     the map shows no one at its desk and the step offers the item to a
     second worker. A note asking whether you messaged an item's worker
     is this call forgotten: if you did, run the call it names and
     resume nothing. A run you
     paused and now resume (a launch, or a message to its handle) is
     resumed after one watcher pass (`shuyi-crew watch --once`), and so
     is a run that only waited (ticket 0205): it is
     told of each overlap still open that names it, from the journal
     (`shuyi-crew journal`: a pair's last `overlap` with no
     `overlap-cleared` after it, whether this pass wrote it or an
     earlier one: the peer, the resources, which are uncommitted and
     which add/add; ticket 0126),
     and in one line: before its next edit, announce again with the
     fixed command, `shuyi-crew announce <item> --json` (its peers from
     the journal, its own address from its start: ticket 0124), and
     replace a `Coordinated: no peers` it already wrote (its ticket's
     `## Progress`, its pull request's body) with the new lines, their
     `before the first edit` written `before its next edit`. A
     speculative run (its start's `scored_against`) is told too: what it
     was scored against (its `context` prints it again), and, if one of
     those items has landed, to merge main first. Being speculative
     holds nothing: it waits for none of them and lands when it passes
     (ticket 0125).
   - **`not_started`**: an item not started, with why (no model or effort
     in the graph, a word the harness doesn't know, git's refusal): stop
     that item, and say so; never guess an argument or take the
     harness's default.
   - **`kept`**: a landed item's worktree git wouldn't remove, which the
     next step tries again, or its branch, when a commit on it was never
     pushed: note it for the end report.
   Where the harness can list its sessions, a live worker on an open
   start is reattached to first; where it can't, launch nothing for that
   item until the user says the old worker is gone.
   **Which kind of worker** (ticket 0097): a sub-agent in the background,
   but in the desktop app, where [`references/chats.md`](references/chats.md)
   says how a chat is started, at which model and effort, and what a
   refused start asks for. Hands-off changes neither: a worker of either
   kind has its permission prompt denied, not left waiting, while nobody
   answers (0142, 0226). An ended turn is never a finished item, of either kind:
   what the journal says is.
   **One wave as a script.** Where the harness runs workflow scripts
   (`harnesses.ron`, waves as a script), a wave you wait on with the
   user there can be launched by [`scripts/wave.js`](scripts/wave.js),
   an example: it takes the step's answer, launches the `launches` rows
   with their prompts as they are, and returns what each worker said
   last. A script is given no handle of its workers, so none is
   recorded: launch through the sub-agent tool for anything else.
4. **End the turn on the watcher, never on a wait.** Where the harness
   notifies on a background command's exit, run `shuyi-crew watch
   --until-event --after E<n> --harness <h> --prose` in the background
   (`--fetch` too for a project landing by pull request, so other clones'
   runs are seen; the base is the `main` `land` lands on),
   `E<n>` the last event this turn handled, and end the turn. One
   watcher runs at a time: start it only when none of yours is running.
   **That one watcher hears every open pull request of the course by
   itself**: on `github.com` with nothing to name, on another host only
   what `land.pr_state` and `land.pr_wait` tell it (with neither named,
   none there is watched). You and your workers never run `gh event
   listen`, `gh pr checks --watch` or a loop of your own for a course's
   merge, and never count listeners. A worker still waits for its own
   checks before it hands back.
   **A pull request with no item** (one that only adds tickets) joins in
   the turn it is opened: `shuyi-crew pr --add <number>`.
   **When the `Stop` hook holds your turn**, run the command it gives, and
   nothing else.
   Before the watcher exits it runs `step`: it wakes you with the events, one
   prose line each (or their counts), the next `--after`, and the
   step's prose at the end (a `finish`
   frees a slot, so the next item's launch is there). A step line that
   says it failed: run `step` yourself once; if that fails too, tell the
   user in its words. Where
   the harness doesn't notify, run `shuyi-crew watch --once` at each
   step you take anyway, add no polling of your own, and know a conflict
   is seen a step late.
   **The user pauses a worker or the course, or goes on with one**
   (ticket 0130): [`references/pause.md`](references/pause.md). A pause is
   `shuyi-crew journal pause <item>`, its end `journal resume <item>`,
   never a `finish`.
5. **Act on each event and each return** by
   [`references/journal-events.md`](references/journal-events.md), read
   at the step. A worker's session returning is never the item being
   done: done is read from the journal and the branch.
   **A worker that waits on an overlap** (ticket 0076): its report says
   it waits for `<ids>` to land, subscribed to their sessions (the
   `work-ticket` skill, step 1, *Waiting on an overlap*). It isn't
   running work to babysit: don't nudge it, don't stop it, and don't
   start a second worker on its item. Its
   waited ticket's session wakes it; name the wait in the end report if
   it still holds then.
6. **Its worker lands it** (ticket 0089): the worker runs `shuyi-crew
   report`, then `shuyi-crew land`, in its own session, and stays until
   it lands or hands back (the worker's brief). On a project that lands
   by pull request, `land`'s exit 0 is a push, not a landing (ticket
   0175): the worker stays until the pull request's checks are green,
   then ends with `ended-unfinished --waits merge`, takes no worker slot
   from there (ticket 0195), and never journals `landed`. **The course's
   watcher hears the merge, and you run nothing for one** (ticket 0134):
   whoever merges it, it journals the `finish landed` on proof that the
   branch's tip is what merged (0183), lets go of the claims, and its
   step does the rest and wakes you with one line. A worker's session
   needn't be alive for it. Where the project names `land.merge`, the
   worker's `land` merges the pull request once it is ready. On another
   host with no `land.pr_state`, the next `step` or `status` does the
   same. Never write that `finish`
   from the pull request's state alone (`journal-events.md`). A failed landing is its
   worker's to fix there; you neither land nor retry an item whose
   session is at work.
   **Finished items run their CI side by side: never hold a finished item
   back for another's pull request** (ticket 0211). Where the project's
   host runs its checks (`land.host_checks`), `land` pushes each as soon
   as it is reported and only the merge keeps an order; without that
   field, `land`'s own queue lands them one at a time, and you add no
   other wait.
   **A merge sends an item round again only on its line `needs a fix: take
   in the base`, or a conflict, never by your own reading of what merged**
   (ticket 0212). The step offers that run under `resume`; every other
   item keeps its checks, and nothing runs for it.
   **A landing longer than a call** (ticket 0142): where the harness
   ends a long call and doesn't say when a background one exits
   (`harnesses.ron`, the longest foreground call and the notice on a
   background exit), `shuyi-crew land <item> --detach --ack R<n>`
   returns once its `detached-start` is journaled; the landing runs on
   and journals its own `detached-finish`, which the next step's
   `detached` row reads. A `land` the harness cut off past the bound is
   refused, its item held by a blocking `tool` problem
   (`journal-events.md`).
   The worker sends `[shuyi-landed] <item> merged <sha>` to each session
   its PR body's `Waited on by:` line names (the `work-ticket` skill,
   step 6, *Waited on*). By pull request its session ended before the
   merge, so you send them, once, on the run's `finish landed`, whoever
   wrote it: to each session still at work that its `Waited on by:` and
   `Coordinated: told` lines name. A run of this clone that said it
   waits (`wait-for`), or waits by its ticket, is told by the journal
   instead (ticket 3752): the watcher prints a `landed` line, and you push
   what `shuyi-crew woke` gives you (`journal-events.md`). A worker that handed back, its session ended,
   is an item with no session at work: start a fresh worker on it
   (`retry`, `journal-events.md`), which lands it.
   On its `finish landed`, the step has removed its worktree (never
   forced: one with uncommitted changes is `kept`) and its branch, run
   the project's `land.landed`, and started the next item.
   **Each ended session's usage** goes in the handles' call, before or
   after the `finish`: `--usage <handle>` with only what the harness
   reported (Claude Code: `--tokens <total_tokens> --tool-calls
   <tool_uses> --wall-ms <duration_ms>`), bare when it reported none.
7. **Again** from 1 at the next wake, until the stop condition.

When the environment or the ticket, not the code, is what's wrong,
report it (`shuyi-crew problem <item> --kind env|tool|ticket|other
--what <text>`), and carry on with what doesn't depend on it, unless it
is blocking (`--blocking --ack R<n>`), which stops its worker at its
next checkpoint. A problem that needs the user (an account, a
credential) is asked by the worker of its item, in its own session, not
settled here.

**`release --holder --force` is the user's.** You never pass `--force`
to `release`, nor offer it to a worker: it frees a run the user says is
abandoned, and only they can tell a crashed chat from a working one. A
claim refused because another run holds what it needs is worked around
(commit the rest, a blocking `problem`, or wait); a run you think is
abandoned is a question to the user, who runs `--force --why` themself.

**A scope change the user types for a running item** (ticket 0158) goes to
its worker through the journal, with the user's authority: `shuyi-crew
scope amend <item> --words <text> --ack R<n>`, `<text>` the user's whole
message or one whole paragraph of it, exactly as typed, then the
`[shuyi-scope]` line it prints, to the worker by its handle, and nothing
else. Which item it is for is your reading, which no check can prove: ask
when two running items fit, and tell the user in one line which work took
the change, so a wrong pick is seen. Never paraphrase it, and never ask for a change in your own words:
the worker is right to refuse that. This chat is the only route: never
send the user to a worker's session for it. Refused (exit 3), or for an
item that isn't running, it is a ticket.

**Questions** go by the engine's fixed level: the user gets product
classes and the floor; you decide the technical ones.

**Modes.** A course (3732), hands-off (3732), and a retro (3742) are
read at the step that names them:
[`references/course.md`](references/course.md),
[`references/hands-off.md`](references/hands-off.md),
[`references/retro.md`](references/retro.md). Attended is the default:
an item that needs the user (a decision, a setup, a sign-off) is
offered to run as any other, and its worker asks in its own session,
the map drawing it needs-you; you never ask it here. A sign-off is the
one answered here: `land` shows the user the change itself, and you say
one line, "Needs you: <its title>", never a checklist (`course.md`, *What the user
looks at*). The level still
rules what the worker asks: never less than it says. A parked ticket
isn't started: whether to unpark it is the user's call, named in the
end report.

## Deliverables

- Each landed item: its PR or its merge, its `report` and `usage`
  events, its worktree removed.
- **The end report**, when the loop stops: `shuyi-crew course
  --report` writes it in the user's words (an outcome sentence first,
  then what they must do, one action each), and you give it as it is,
  then add what it doesn't hold: what landed (each with its
  PR or commit); what is held, each with its why and what frees it;
  every open problem (ref, kind, blocking or not); every kept worktree
  (a failed, capped, held or problem-holding item's, with its disk use),
  kept until the user asks to remove it; every open detached step; and
  the wave's wall-clock time beside its workers' summed time.
