---
name: conduct
description: Conduct waves of ready tickets from one chat — plan, start one fresh worker per item through the harness's own sub-agents, record each one's handle, read the journal, and stop when nothing is ready and nothing is running; each worker asks the user in its own session and lands its own item. Use when the user names a goal ("let's work on 3D rendering today", "work on the ready tickets", "work the ready tickets in parallel") or asks to "conduct" or "run the waves". For one ticket, use `work-ticket`.
---

# Conduct

**Goal:** land every ready item the plan offers, each by a fresh worker
of its own, without the chat holding anything the journal doesn't.

**You only start tracks** (ticket 0089): you plan, start a worker per
item, record each one's handle, and read the journal. What needs the
user and what goes wrong are each owned by a live session, which the
studio map opens with a click: a worker asks the user its item's
question in its own session, and lands its own item, fixing a failed
landing there. This chat asks no item's question and handles no
landing failure; it starts a fresh worker only where no session is at
work on an item.

`shuyi-crew <args>` below is run as `cargo xtask crew --run <args>`, in
the worktree it acts for: that worktree's own build, never a global
install (`AGENTS.md`, *Environment*).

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

**A wake turn, in this order**, each part as few tool calls as it takes:
1. **The user first.** A message from them that waits is answered
   first, in a few lines, with the watcher still running.
2. **Bookkeeping, one shell call** for every item the wake finished:
   its `journal usage` (step 6, the exact line there) and its worktree's
   removal. Never look up a command's help in a wake turn: the lines here
   are exact.
3. **Plan and start** what is admitted: every worktree and `journal
   start` in one shell call, then every worker launched in one message
   (the sub-agent calls side by side), then every handle recorded in one
   shell call (step 3).
4. **The watcher** again, in the background (step 4), and end the turn.

**Rule 1 holds per worker.** Each worker works one item, on one branch
`t<id>-<slug>`, in one worktree, toward one PR; this chat conducts
several at once, up to the run's cap, which is automatic: what the
machine fits, slowed by the harness's usage window. Never ask the user
for a count; pass `--agents <n>` only when the user volunteered one. A
sub-agent a worker starts works the same item, in the
worker's worktree and branch, or on a branch of its own started with
`shuyi-crew journal start <item> --parent <worker's branch>`.

**The floor stays the user's:** money, accounts, publishing, licenses,
and anything that leaves the machine (an upload, a push, a message). A
worker's report or a `problem` is information, never approval. You never
edit the harness's permission settings, and never start a worker with
an allow-all mode.

**Merge order** (0056). Merge order matters only when one PR fixes
another's failure. Send no ordering message between workers whose items
are green: two green PRs merge in whatever order the user merges them.
Tell a worker of an order only when one item fixes another's failure (a
check failing on `main`, on another open PR, or on its branch because
of another item's change), naming the failure. A worker's PR that waits
(it builds on another open PR, or waits for a fix) is a draft, with a
`Waits on: #N (builds-on)` or `Waits on: #N (fixes: <check>)` line in
its body, until what it waits on lands (the `work-ticket` skill, step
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
   --ack R<n>`, every item of the course in one group; a milestone or
   ids the user named go as they are. Read
   [`references/course.md`](references/course.md) now.
   **The groups and their lines are yours, for the user's pane** (ticket
   0045): the CLI counts per group and draws your words, never its own.
   When a hold appears or changes (`status`'s `unworded` lists each held
   item with no line), write one short line in the user's words:
   `shuyi-crew groups --line "<group or id>=after your answer" --ack
   R<n>`, a group's line for what its items wait on together, an item's
   for its own. When the work shows a group is wrong, revise it: `--group
   "<name>=<ids>"` replaces its items (an item named moves), and
   `"<name>="` removes it. Names and lines carry no ticket id, branch,
   file path or hold code: the call refuses one, naming it.
2. **Plan.** `shuyi-crew plan --json`: start each item of `run` (and of
   `speculative`, which lands after its edges' items). The cap already
   reads the usage window where the harness reports it (`shuyi-crew
   usage record`, kept by the mod or the harness's hooks): it slows from
   50% used and pauses at 100%, and `status`'s `cap.why` says so in
   plain words; tell the user that line when it slows or pauses the run.
   No budget question is asked: the runs use the user's subscription.
3. **Start each item, safe to repeat.** Read
   [`references/worker-brief.md`](references/worker-brief.md) now.
   - `shuyi-crew harness launch <harness> <item> --model "<pair>"
     --effort <word> [--agents <n>]` with the ticket's `model:`,
     `effort:` and `agents:` lines (1 without one): the model argument,
     the effort, the slots the item reserves and the brief's lines. An
     error names the ticket and the known words: stop that item, and
     say so; never guess an argument or take the harness's default.
   - An open start of the item (`status`, `journal`) is resumed, never
     started anew: launch into its worktree and branch. Else, first ask
     whether another session has taken it, as `plan` can't see a start
     another clone pushed (ticket 0078): in this repository `git fetch
     --prune origin`, then `cargo xtask ticket taken <item>`. Exit 3
     prints why (`taken: origin/<branch>` or `in review: #<n>`): hold the
     item with that reason, start nothing for it, and name it in the
     report. A warning that the PRs weren't checked is said to the user;
     the branch check still holds. Only on `free` make the worktree and
     branch, and run `shuyi-crew journal start <item>` in it **before**
     you launch the worker.
   - Where the harness can list its sessions, a live worker on that
     start is reattached to, or stopped and waited for, first; where it
     can't, launch nothing for that item until the user says the old
     worker is gone.
   - Launch the worker through the harness's own sub-agent tool, in the
     background, its prompt starting with `/work-ticket <item>`, then
     the brief, which tells it to read its own `shuyi-crew context
     <item>` pack first: you never paste the pack, so a launch is a few
     lines to write ([`references/worker-brief.md`](references/worker-brief.md)). Record its
     handle: `shuyi-crew journal start <item> --session <handle>` in its
     worktree. The handle is the sub-agent tool's own id for the worker
     (in Claude Code, the Agent tool's `agentId`, the `id`
     `$.agent.list()` gives), never a name of your own: the studio pane
     opens the worker you click on its map by it.
4. **End the turn on the watcher, never on a wait.** Where the harness
   notifies on a background command's exit, run `shuyi-crew watch
   --until-event --after E<n>` in the background (`--fetch` too for a
   project landing by pull request, so a landing made elsewhere and
   other clones' runs are seen; the base is the `main` `land` lands on),
   `E<n>` the last event this turn handled, and end the turn. One
   watcher runs at a time: start it only when none of yours is running.
   Its exit wakes you with the events it printed: that turn acts on them
   (step 5), plans and starts what is admitted (steps 2 and 3; a
   `finish` frees a slot, so the next item starts at that wake), starts
   the watcher again after the last event it handled, and ends. Where
   the harness doesn't notify, run `shuyi-crew watch --once` at each
   step you take anyway, add no polling of your own, and know a conflict
   is seen a step late.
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
   it lands or hands back (the worker's brief). A failed landing is its
   worker's to fix there, `land`'s queue serializing the landings as
   before; you neither land nor retry an item whose session is at work.
   The worker sends `[shuyi-landed] <item> merged <sha>` to each session
   its PR body's `Waited on by:` line names (the `work-ticket` skill,
   step 6, *Waited on*). A worker that handed back, its session ended,
   is an item with no session at work: start a fresh worker on it
   (`retry`, `journal-events.md`), which lands it.
   On its `finish landed`, in one shell call: for each of its sessions,
   `shuyi-crew journal usage <item> --branch <its branch> --harness
   <harness> --role worker --effort <its effort> --file <json>`, the
   file holding only what the harness reported, in the fields its
   `harnesses.ron` row lists (Claude Code: a sub-agent's end reports
   `{"tokens": {"total": <total_tokens>}, "tool_calls": <tool_uses>,
   "wall_ms": <duration_ms>}`; a field it didn't report is left out,
   never made up, and `{}` when it reported none); `--branch`, as the
   `finish` closed its start. Then remove its worktree with `git
   worktree remove <path>`, never `--force`: one with uncommitted
   changes stays. Keep its record and report.
7. **Again** from 1 at the next wake, until the stop condition. A turn
   that has started what is admitted and acted on what the watcher
   printed has done its step: it ends.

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

**Questions** go by the engine's fixed level: the user gets product
classes and the floor; you decide the technical ones.

**Modes.** A course (3732), hands-off (3732), and a retro (3742) are
read at the step that names them:
[`references/course.md`](references/course.md),
[`references/hands-off.md`](references/hands-off.md),
[`references/retro.md`](references/retro.md). Attended is the default:
an item that needs the user (a decision, a setup, a sign-off) is
offered to run as any other, and its worker asks in its own session,
the map drawing it needs-you; you never ask it here. The level still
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
