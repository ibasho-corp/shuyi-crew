# Pausing a run, or the whole course

Read when the user says to pause a worker or the course, or to go on
with one, and when a `conflict` row of
[`journal-events.md`](journal-events.md) pauses a run (ticket 0130). A
pause is journaled as one, never as a `finish`: `ended-unfinished` ends
the session and has the next step offer the item to another worker.

A paused run keeps its start, its worktree, its claims and its worker
slot. The map and the band draw it waiting, with your why, its worker at
its desk so that a click still opens it. No step starts a worker for it,
no `announce` writes to it, and the end report counts it as paused.
Only `journal resume` ends a pause.

## Pausing

For each run at work the user means (one that only waits for its merge
is done: leave it):

1. **Tell its worker**, by its handle, as a message: "The run is paused:
   commit what you have on your branch, push nothing, write no `journal
   finish`, and end your turn. You are told when it goes on." A
   sub-agent gets it through the sub-agent tool's message, a chat of its
   own (`local_…`) through the app's message to a session. Never stop the
   worker's process or session: that is the user's to do.
2. **Journal it**: `shuyi-crew journal pause <item> --why "<the user's
   reason, in plain words>" --ack R<n>`. The user reads the why on the
   map: no ticket id, branch or path, or the map says only "paused".
   Again is safe, and a new why replaces the old.

Its session then returns with no `finish`: that is the pause, not the
table's row for a returned session. Record its usage, and launch nothing.

**The whole course**: do both for each run at work, and start nothing
new. Stop your own watcher (its step fills a slot that frees up) and run
no `step` and no `watch --now` until the user says to go on. Say in one
line that the course is paused.

**To let one item go first**, pause nothing: `shuyi-crew course --next
<id or group> --harness <h> --prose --ack R<n>` gives it the next free
worker ([`course.md`](course.md), *Its order of priority*). Where none is
free, tell the user, who may give a higher count (`shuyi-crew step
--agents <n>`).

## Resuming

On the user's word (or the `cleared` that ends a conflict's pause), for
each paused run:

1. `shuyi-crew journal resume <item> --ack R<n>`: the map draws it at
   work again. Again is safe.
2. **Send its worker on**, by the same handle: "The run goes on: merge
   what landed meanwhile if your files changed, then continue." Before
   it, the pass and the overlaps the skill's step 3 names (`resume`). A
   worker whose session is gone, or can't be messaged: `shuyi-crew
   journal finish <item> ended-unfinished --branch <branch> --why "its
   session was gone after a pause"`, and the next step offers it under
   `resume`.

Then the watcher again (a course of chats: `watch --now --prose`), as
the loop has it. After a compaction, each step's notes name the runs that
are still paused.
