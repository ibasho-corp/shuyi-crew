---
id: "0291"
title: "The watcher hears a merge within seconds of its start, however long its conflict pass takes, and one at work isn't called stopped"
type: bug
change: fix
milestone: "0.4.1"
model: opus-5.6 / gpt-6.1-sol
effort: high
status: in-progress
blocked_by: ["0264"]
nick_input: none
completed:
---

# 0291 — A merge is heard while the watcher works

## Context

**High priority, right after 0264.** Reported by Nick's Shuyi Engine chat
on 2026-12-31, on 0.4.0, with about 50 open runs and 48 open pull requests.
0264 makes the conflict pass short. This one makes its length not matter,
nor that of whatever else the watcher does between two looks.

**What was seen**, checked in that clone's store and journal:

- The watcher began, and looked at GitHub first 821 s later. It then found
  15 changes of pull requests at once.
- Its record still had all 48 pull requests `polled`, `starting`: it had
  news to tell, so it put its listeners off, as it is to end. The next
  watcher starts the pass anew. So while each first look has news, none
  listens.
- Then it ran the step before telling, which asked the project's
  `footprint` for one item after another. More than 6 minutes after its
  only look it was still at it, and counted as stopped again.
- Meanwhile the `Stop` hook held the conductor's turn.

**The causes:**

- `watch` in `live.rs` runs `watch_pass` before `Hosted::pass`, on the one
  thread that listens, and so does `watch_on` in `beside.rs`. So every
  timed pass, not only the first, leaves GitHub unheard while it runs.
- `looked` in `watcher.json` is written by `hosted::begin` and at the end of
  `Hosted::pass` alone. `judged` in `unwatched.rs` calls a watcher whose
  `looked` is 180 s old stopped, though it holds its lock and works.
- The hook's command (`Unwatched::action`) then can't help: a second
  watcher asks for the first one's place, which only `Hosted::wait` sees.
  While the first is in a pass, the second gives up after 180 s
  (`TAKE_OVER` in `store.rs`) and says to end that process. So it doesn't
  run beside the first, as the report has it.

The hook does let go, after three holds in one turn (`HOLDS` in
`stophook.rs`); the next turn is held anew.

**High effort**, as it puts work that writes the journal and deletes refs
beside the thread that ends the process.

**After 0264**, whose code it moves. And a watcher that ends on news stops
the pass it is in: without the kept answers, a course with a merge every
few minutes would never have its conflicts found.

## Nick input

None.

## Scope

**Touches:** `crates/shuyi-crew/src/live.rs`, `crates/shuyi-crew/src/beside.rs`, `crates/shuyi-crew/src/hosted.rs`, `crates/shuyi-crew/src/unwatched.rs`, `crates/shuyi-crew/src/stophook.rs`, `crates/shuyi-crew/src/store.rs`, `crates/shuyi-crew/src/watch.rs`, `crates/shuyi-crew/src/deadline.rs`, `crates/shuyi-crew/tests/hosted.rs`, `docs/live-state.md`, `changelog/0291.md`

**In:**
- Both watchers look at the host first. The branches' pass then runs beside
  the listening, one at a time, and what it journals wakes as before.
- `looked` stays the last look at the host, and keeps coming every 60 s
  while a pass runs.
- For what the listening thread itself does between two looks (the
  verdicts, the step), `watcher.json` says what the watcher is at and until
  when that may take: the deadline of the one call it is in. A watcher
  counts as running while its last look is under 180 s old, or that time
  hasn't come. A new call sets it; no timer does, so one that hangs is
  called stopped once its call's own deadline is over.
- A pass that hangs holds up no listening. Its git calls get a deadline:
  one past it is stopped with what it started, said once, and the next pass
  tries again.
- Another watcher that takes over, or news to tell, stops the pass between
  two git calls and is not kept waiting by it. What the pass deletes on
  `origin` or writes to the journal is finished first.
- The `Stop` hook, `step`, `status` and the pane read all this through
  `unwatched::watcher`, so none asks for a second watcher meanwhile.

**Out (do not do):**
- The speed of the pass (0264), or of a project's `footprint`.
- More than 32 listeners a watcher.
- `watch --now` and `watch --once`, which listen to nothing.

## Implementation steps

1. The record and `judged` first, with the step's calls: small, and what
   ends the wrong holds.
2. The host's look before the pass, in both loops.
3. The pass on a thread of its own. `deadline::share` holds for the whole
   process today, so the 10 s in which news is gathered would cut the
   pass's calls short, and `alone` would lift them: it must hold for its own
   thread, and for the threads that one starts to read side by side.

## Acceptance criteria

- [ ] With a merge of two branches held open (`slow_merges` in
      `tests/watch.rs`), a watcher just started has its listeners up, and a
      merged pull request ends its wait, while that pass is still held (a
      test).
- [ ] The same in the watcher beside a course of chats, which journals the
      landing (a test).
- [ ] With the pass held and the last look old by the clock given to
      `judged`, a watcher within its call's time is running and one past it
      isn't (a test with no waiting).
- [ ] While the watcher is in a long step, the `Stop` hook holds no turn; a
      watcher whose call is past its time does have it held (tests).
- [ ] A second watcher takes over from one whose pass is held, and the first
      leaves no process behind (a test).
- [ ] A git call of the pass that never ends is stopped, said once, and the
      next pass runs (a test with a short deadline).
- [ ] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- Those named. Each waits for a state, with something held until the test
  lets it go, and none measures a time: a loaded computer makes it slow, not
  red.

**Guard (planned):** the first two tests fail once anything runs before the
first look or keeps the listening waiting; the `judged` test fails once a
watcher at work reads as stopped, or a hung one as running.

**Estimated size:** medium to large; step 1 can land alone if it grows.

## Completion notes

*(Filled in by the session that completes the ticket.)*
