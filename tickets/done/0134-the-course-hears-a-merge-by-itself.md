---
id: "0134"
title: "The course hears each merge by itself: its watcher listens on the host's event stream for every open pull request of its items, whoever merges it and whether or not the worker's session is alive, and on a merge it does the whole of a landing's bookkeeping in the background (the finish, the claims, the worktree and branch, the stale ticket copy, the next step), a hook journals each worker's usage, and the conductor is woken with at most one short line and types none of it"
type: bug
milestone: "0.3.1"
model: opus-5.6 / gpt-6.1-sol
effort: high
status: done
blocked_by: []
nick_input: none
completed: 2026-12-24
---

# 0134 — The course hears a merge by itself

## Context

On 2026-12-20, in a course run from a conductor chat, the worker of
0124 (branch `t0124-a-course-run-finds-its-peers-in-the-journal`)
opened pull request #121, could not merge it itself (the harness
refused `gh pr merge`), journaled `finish 0124 ended-unfinished` (E942)
and ended its session. Nick merged #121 on GitHub by hand. Nothing told
the conductor: no event, no wake. It learned of the merge from Nick,
ran `shuyi-crew journal finish 0124 landed` by hand (E943), and `plan`
still held the next items "apart from `branch:t0124-…`" until it ran
`shuyi-crew release --holder t0124-…` by hand (13 claims).

**The same day, after the compaction of the conductor's chat**, the
next landing went the same way and worse. The conductor did the
bookkeeping by hand from what it remembered, and fumbled each call:

- `shuyi-crew journal finish <item> landed` with both `--branch` and
  `--start`: refused (the two are alternatives);
- `shuyi-crew release --holder <branch>`: refused while the merged
  branch's worktree was still there;
- `shuyi-crew step`: refused without `--harness`, which it had given
  when the course started and no longer knew;
- it forgot to journal the ended worker's usage (`journal sessions
  --usage <handle> --tokens …`), numbers it has to copy by hand from
  the harness's result;
- an uncommitted copy of the landed ticket was still in
  `tickets/open/` of the conductor's checkout (written there by the
  sub-agent that wrote the ticket, 0122), so the project's `items`
  command still listed the item and `step` would have started it
  again.

Nick, 2026-12-20: "ensure all these things are fixed with some
deterministic measures filed as tickets added to course to work after
sev0". So this ticket's merge path is the whole of a landing's
bookkeeping, one path in code with a test for each part, and no part
of it is a command the conductor has to remember. A sentence in the
conduct skill is not the fix (`AGENTS.md` rule 14).

Nick: "merged, but u should know that, why didnt GH event streams tell
u that", and then: "I think this shouldn't be a one time fix, it should
always be a GH event stream listens for merges, we already had this
wiring decision laid out forever ago, and tickets were worked for it,
why isn't it yet working".

**Why 0113's fix didn't hold.** 0113 decided the wake: `gh event listen
--resource <pr url> --event com.github.pull_request.state.changed.v1`,
which prints one JSON line when the pull request's state changes and
exits. But it wired it in one place only, and that place wasn't there:

1. **The listener lives in the worker's session, as prose.** 0113 added
   `cargo xtask tickets watch-own <id>` and a line in the `work-ticket`
   skill (step 6) and the announce step: the session that opened the
   pull request runs the watch in its own background. It dies with that
   session. A worker that hands back (`ended-unfinished`), is capped,
   errors or crashes before the merge leaves no listener, and that is
   when the user merges by hand. The conductor's worker brief
   (`studio/skills/conduct/references/worker-brief.md`) doesn't name
   the watch at all.
2. **Its answer goes to peer sessions, not to the journal.** On
   `landed <sha>` the worker sends `[shuyi-landed]` messages and is to
   write `journal finish <item> landed` itself. The course reads only
   the journal (`step.rs`, `landed`), and nothing but a worker or a
   hand writes that `finish`.
3. **Nothing of the course watches the host.** `watch.rs` has no look
   at a pull request's state: `--fetch` (`others.rs`) lists other
   clones' open pull requests to merge their branches for conflicts,
   and never reads one of the course's own as merged. So dropping
   `--fetch` (0127's 10-minute lock) lost nothing here: with it the
   merge would not have been seen either. `land` looks
   (`land.pr_state`, or `origin` alone) only when someone runs `land`
   again, and its own refusal says so: "nothing of Shuyi Crew's watches
   the host" (`land.rs`). This repository's `shuyi-crew.ron` names no
   `land.pr_state`.
4. **A `finish landed` doesn't free the branch's claims.** A branch
   that holds claims with no open start is a run of its own,
   `branch:<branch>` (`plan.rs`, `live_runs`), and holds every item
   that touches what it claimed. Only `sweep` lets go of it, once the
   branch or its worktree is gone, and `step` removes a landed
   worktree but runs no sweep before it plans, and removes only a
   worktree whose start it made.

**What has landed since (2026-12-21 and 22), and what is left.** 0183
has `course`, `step`, `status` and `plan` read the host and write
`finish <item> landed` for a run whose pull request merged at its
branch's tip (`merged.rs`), so points 2 and 3 hold only between two such
calls: nothing hears the merge itself, and nobody makes the next call
while every session idles. The closed run's claims stay (point 4). 0182
never offers a landed item again. 0195 gives a run that only waits for
its merge no worker slot. 0193 keeps the user's worker limit with the
course. This ticket's merge path uses `merged.rs`'s proof of the tip and
its one `finish`, never a second rule: a merge without the branch's tip
stays a run.

The class (`AGENTS.md` rule 14): every way a course item's pull request
can change state on the host without a live session of that item to
hear it: merged by the user, merged by another session's `land`
(0131's `merge-done`), closed unmerged, with its worker ended, capped,
crashed or never having run the watch. And, since 2026-12-20's second
incident, every step of a landing's bookkeeping that today is a
command typed by the conductor: the finish, the release, the worktree
and the branch, the stale ticket copy, the usage, and `step`'s
`--harness`.

**What open tickets cover, and what they don't.**
- 3752 writes a `landed { item, pr, commit, base, title }` event
  however an item lands, addressed to the runs that wait on it. Its
  writers are `land` and "the next call or hook that sees the merge"
  after a fetch: no listener, and no call runs while every session
  idles. It releases no claims and frees no slot. It is milestone
  "Engine: studio", so it isn't coming in a 0.3 patch.
- 0131 and 0132 have `land` merge a green pull request itself, with a
  plain merge in the worker's own `land` call (amended 2026-12-20:
  never GitHub's auto-merge). That worker journals its own landing.
  A pull request `land` held (a draft, a sign-off, checks pending
  when the worker ended) is still merged later by someone nobody
  hears.
- 0120 (done) adds a ticket to a running course and reads an item from its
  branch. It doesn't say what becomes of the uncommitted copy in the
  conductor's checkout once the item has landed: this ticket does.
- 0122 (done) keeps the conductor's chat small. It bounds what commands
  print; it doesn't take the landing's commands, or the usage
  numbers, out of the conductor's hands: this ticket does.
- 0121 (done) keeps the watcher from waking the conductor for conflicts
  outside the course, and bounds its output. 0127 (done) keeps a pass from
  holding the store's lock through its fetch and merges. Neither looks
  at a pull request.
- 0055 has a follow-up join the course on 3752's `landed`; 0125 tells
  a peer on `finish … landed`. Both read the fact this ticket makes
  true without a hand.

**It stays off the conductor's thread.** Nick, 2026-12-20: "probably it
shouldn't fall to the main session for this bc it will clog context,
just the minimal amount u need to be aware of". So the listening and
everything done on a merge run in Shuyi Crew's own background process
(the watcher, as ticket 0102's bookkeeping does), never as tool calls
or output in the conductor's chat. This is 0122's rule (the conductor
keeps its context small) applied to merges, and it keeps 0121's bound
on the watcher's output: a merge adds at most one short line, and wakes
the conductor only when there is something for it to do.

**A wake turn with nothing for Nick still prints something.** 0122
(done) has the conduct skill end such a turn "with no message at all",
but the harness asks for some visible text, so the conductor answers
with a single "·". Claude Code has a tool named `NoReplyNeeded`, but it
is probably not for a normal chat: the installed program (2.1.354)
describes it as "End your turn without posting anything. Use it when,
for this turn, you have no work left and nothing to tell the thread",
beside the tools of its team-chat threads, and a desktop session on
2.1.353 neither had it nor found it. So nothing is built on it here.

**No host API in Shuyi Crew** (`AGENTS.md` rule 4, as 0131): the wait
and the state are the project's commands in `shuyi-crew.ron`, beside
`land.pr_state`. This repository's is 0113's `watch-own`.

**Size.** The second incident's parts roughly add 400 lines to the
900 first estimated. `tickets/README.md`'s *Splitting* holds: the
watcher's merge path with the claims is the core, and the usage hook
is the part that stands best alone.

`effort: high`: it releases claims and writes the land lock's release,
where a bug corrupts state (`AGENTS.md` rule 10's list).

**Ready on landing:** it was written during the course and held, at
Nick's word of 2026-12-20, only until the coordination fixes 0125 and
0126 landed, which they have; it builds on neither.

**Moved to 0182 (2026-12-21).** "A landed item is never started
again" was a bullet here. The recorded run on Shuyi Engine (0143) met
it again, with the end report calling landed items "ready to run", and
Nick made it a 0.3.0 blocker ("All six block"). It is 0182 now, and
done; this ticket's second-incident test relies on it.

**Neither 0131 nor 3752 blocks this.** The listener follows 0127's rule
(below: it holds no lock while it waits). If 0131 is done, `land.pr_state`'s `draft` reads as `open`
here. If 3752 is done, the watcher is one more writer of its `landed`
event, written with the `finish`; if not, this ticket writes no
`landed` event of its own, only the `finish … landed` that `step`,
`plan` and 0125 read today.

## Nick input

None. The decision is 0113's (GitHub's event stream is the wake), and
Nick's words above say where it runs and how little reaches the
conductor.

## Scope

**Touches:** `crates/shuyi-crew/src/watch.rs`, `crates/shuyi-crew/src/hosted.rs`, `crates/shuyi-crew/src/merged.rs`, `crates/shuyi-crew/src/config.rs`, `crates/shuyi-crew/src/step.rs`, `crates/shuyi-crew/src/course.rs`, `crates/shuyi-crew/src/claim.rs`, `crates/shuyi-crew/src/live.rs`, `crates/shuyi-crew/harnesses.ron`, `crates/shuyi-crew/src/harness.rs`, `crates/shuyi-crew/schemas/step.v1.json`, `crates/shuyi-crew/schemas/journal-event.v1.json`, `crates/shuyi-crew/tests/watch.rs`, `crates/shuyi-crew/tests/conduct.rs`, `crates/shuyi-crew/tests/live.rs`, `crates/shuyi-crew/tests/mcp.rs`, `studio/hooks/register.tsx`, `studio/tests/usage.test.tsx`, `xtask/src/tickets.rs`, `xtask/src/tickets/wait.rs`, `xtask/src/tickets/wait/tests.rs`, `xtask/tests/skills.rs`, `shuyi-crew.ron`, `docs/live-state.md`, `docs/land.md`, `docs/shuyi-crew-ron.md`, `docs/announce.md`, `studio/skills/conduct/SKILL.md`, `studio/skills/conduct/references/journal-events.md`, `studio/skills/conduct/references/worker-brief.md`, `.claude/skills/work-ticket/SKILL.md`, `changelog/0134.md`

**In:**
- **`land.pr_wait: Option<String>`** in `shuyi-crew.ron`, with
  `{branch}` (and `{item}` if it wants it): a command that blocks until
  the pull request of that branch changes state, or its own timeout,
  then exits. Its output isn't read; its exit only says "look now".
  `shuyi-crew check` refuses it under `LocalMain`, without `{branch}`,
  or without `land.pr_state`. Read from the target's `shuyi-crew.ron`,
  as `land` reads its commands.
- **The watcher listens for the course** (`watch --until-event`, a new
  module `hosted.rs`). For every item of the course (with no course,
  every run of this clone) that isn't landed and whose branch is pushed
  for a pull request, whatever its session's state (at work, idle after
  `ended-unfinished`, `capped`, `errored`, or its start already closed
  some other way), it:
  1. reads the state once when it starts (`land.pr_state`), so a merge
     made while no watcher ran, or between two watchers, is seen at
     once: the event stream replays nothing from before it attached
     (0113's completion notes);
  2. then runs `land.pr_wait` as a child process, one per open pull
     request, and reads the state again at each exit, listening again
     while it is `open`;
  3. without `land.pr_wait`, reads `land.pr_state` every `--every`
     seconds; without `land.pr_state` either, says once on standard
     error that this project's merges are seen only by `land`, and
     listens for nothing: today's behaviour, byte for byte.
  It holds no lock of the store while a child runs or between reads,
  and it needs no `--fetch` of other clones' runs. A child is stopped
  when the watcher ends, and a child that fails 3 times in a row falls
  back to the interval read, with one note.
- **On `merged`**, in the watcher's process, under the store's lock
  only to write, once per item even with two watchers at once (the
  second finds the `finish` and writes nothing):
  - `finish <item> landed` on the item's branch, closing its open
    start if it has one, with the merge's commit where `land.pr_state`'s
    look gives it, and a `why` that says the host merged it and the
    watcher saw it;
  - the branch's claims released, here and their refs on `origin`,
    by the watcher itself: the item is landed, so its run is over
    whether or not its worktree is still there. This is no `release
    --holder` of a live run and never `--force`: a branch whose pull
    request is `open` is never released by this path;
  - the land lock freed by its merged rule, where this item's push
    holds it (`land-released`, as the next `land` would have written);
  - then `step`, as the watcher runs it today: it removes the landed
    worktree (also one whose start `step` didn't make, when its item
    landed this way and it has no uncommitted change; never forced),
    plans with the claims gone, and starts what is admitted.
- **The landed branch goes with its worktree.** Once the worktree is
  removed, `step` deletes the item's local branch, when every commit
  of it was pushed (its tip is the tip `origin` had for it, or the
  one the pull request merged). A squash merge leaves the branch
  unmerged in git's eyes, so `git branch -d` alone would refuse: the
  pushed tip is the test, and a branch with a commit that was never
  pushed is kept and named in `kept` with why. The step's answer
  counts the branches removed.
- **The stale copy is cleaned by the project's own command.**
  `land.landed: Option<String>` in `shuyi-crew.ron`, with `{item}`
  (and `{branch}`): run once per landed item, by `step`, in the
  conductor's checkout, after the `finish`. Its output isn't read and
  its failure is a note, never a refusal. Shuyi Crew knows no ticket
  file (`AGENTS.md` rule 4). This repository's is `cargo xtask tickets
  landed {item}`: it removes `tickets/open/<id>-*.md` from that
  checkout only when the file is untracked there and the same ticket
  is in `tickets/done/` on `origin/main`; a tracked or modified file
  is left and named.
- **`step` remembers the course's harness**, as the course already
  keeps the user's worker limit (0193, done: nothing to do here for
  `--agents`). `course --harness <h>` and the first `step --harness <h>`
  of a course journal the harness with the course. `step` with no `--harness` uses
  the course's. With no course and none given, the refusal stays and
  names both ways. A `--harness` that differs from the course's is
  used for that call and journaled as the course's from then on.
- **`journal finish` takes what it is given when it agrees.** `journal
  finish <item> <outcome> --branch <b> --start E<n>` is accepted when
  the start is that item's open start on that branch, and refused,
  naming the mismatch, when it isn't. A `finish landed` for an item
  already finished `landed` writes nothing and says so, exit 0.
- **`release --holder` on a landed branch isn't needed and isn't
  refused.** With every start of the branch closed by `finish landed`,
  it lets go of what is left, worktree or not, or says there is
  nothing to release, exit 0.
- **A worker's usage is journaled by the mod, never typed.** On Claude
  Code, Shuyi Studio's mod (`studio/hooks/register.tsx`) hears
  `turn.complete`, whose input carries `agentId` (absent on the main
  loop), `usage` (the turn's token counts) and `durationMs`, and whose
  notes say every hook hears a sub-agent's end (Claude Code 2.1.353's
  types, read 2026-12-21; not yet seen in a real run). `SubagentStop`'s
  input has none of the numbers. The mod runs `journal sessions --usage`
  for the start whose handle that `agentId` is. One end is one turn,
  and a worker that waits and goes on has several, while a session's
  usage is journaled once: the mod sums its turns and writes the sum
  once, when its run has a `finish`. The event has no count of tool
  calls: that number is left out unless the mod counts them itself.
  `harnesses.ron` gains the row `ReportsWorkerUsageToHook`, `Known`
  with its date and source once a real worker's end was seen to carry
  the numbers. Where the mod's `agent.spawn` event names the launch
  (its prompt has the brief file `step` wrote), the mod journals the
  handle too, so `journal sessions --handle` isn't typed either. The
  mod fails open (`AGENTS.md` rule 6) and prints
  nothing into the session.
- **Where nothing carries the numbers** (the row is `No` or
  `ToVerify`: Codex, Grok Build, `bare-mcp` until checked; or the mod
  isn't running): `journal sessions --usage` by hand stays the way,
  and the step's answer counts the ended sessions with no usage
  journaled ("usage missing: 2"), so a forgotten one is seen at every
  step until it is given.
- **`step` lets go of a landed item's claims before it plans**,
  whoever wrote the `finish landed` (a worker, a hand, the watcher): a
  branch whose every start is closed by `finish landed` holds nothing
  in that `plan`. So a `finish landed` alone frees the slot and the
  files, with no `release --holder`.
- **On `closed`** (unmerged): nothing is journaled as landed, nothing
  is released, and the conductor is woken with one line naming the item
  and the pull request: whether to reopen, retry or drop it is a
  decision, and `journal-events.md` gains its row.
- **What reaches the conductor.** A merge prints one line, at most 300
  bytes: the item, the pull request, the commit's short id, and what
  the step started next (ids only). It is one field of the step's
  answer (`step.v1.json`), not an event line beside it. The watcher
  ends, and so wakes the conductor, on a merge only when the step's
  answer has something for it: a launch, a `resume`, a `not_started`,
  a `kept`, or nothing left to run (the course's stop condition).
  Otherwise it journals, releases, and keeps listening.
- **A wake turn with nothing for the user:** the conduct skill (*Silent
  unless it is the user's*) says of the harness's own no-reply tool: use
  it if the session ever offers it, else the shortest reply.
- **This repository's profile**: `shuyi-crew.ron` gains `land.pr_state`
  and `land.pr_wait`, each an `xtask tickets` command over 0113's
  `watch-own` code (`gh event listen --resource <url> --event
  com.github.pull_request.state.changed.v1` with its 15-minute timeout,
  the poll where `gh` has no `event listen`), with a comment naming
  0113 and this ticket. If 0132 has landed, its `land.pr_state` is the
  one used.
- **The skills and docs say who listens.** The conduct skill and
  `journal-events.md`: a merge on the host needs nothing of the
  conductor, and it never runs `journal finish … landed`, `release
  --holder`, `git worktree remove`, `git branch -d` or `gh pr view`
  for one, never deletes a ticket file, and on a harness whose
  `ReportsWorkerUsageToHook` is `Known` never types a `--usage`. The
  skill's `step` call has no `--harness` after the course's first. The worker's brief and
  `work-ticket` step 6: a worker that hands back or ends leaves its
  pull request to the course's watcher; `watch-own` stays for a session
  with no conductor (0113's case, unchanged). `docs/live-state.md`,
  `docs/land.md` (its "nothing of Shuyi Crew's watches the host" line),
  `docs/shuyi-crew-ron.md` and `docs/announce.md` say the same.

**Out (do not do):**
- 3752's `landed` event, its `waits`, its addressing and its wake of a
  waiting run.
- Merging a pull request: 0131, 0132, 0054.
- What the conductor owes the user after a landing (a report it
  promised): 0136.
- `land`'s own refusal of a worktree with the worker's report in it:
  0137.
- Which conflicts wake the conductor and the bound on their output:
  0121. How long a pass holds the lock for its merges: 0127.
- A follow-up joining the course on a landing: 0055.
- The desktop app's own merge notice and its timing (`AGENTS.md`
  rule 12).
- Any call to a host's API from `crates/shuyi-crew`: the wait and the
  state are the project's commands.
- `[shuyi-landed]` messages between sessions: 0113's, unchanged.
- A landed item never started again, and the end report's counts:
  0182.
- A merged run started off the course, by another session, closed at
  plan time: 0183.

## Implementation steps

A suggested plan; say where order matters and why.

1. `land.pr_wait` in `config.rs` and `check`; the `xtask tickets`
   commands for this repository's profile, over `watch-own`'s code.
2. `step`: a landed branch's claims are let go of before the plan
   (`claim.rs`), with its test. First, because the watcher's merge
   path relies on it and it fixes the hand `release` on its own.
3. `hosted.rs`: the set of pull requests to listen for, read from the
   journal; the first read, the children, the re-read; the write on
   `merged` and `closed`. The commands are a seam, so tests drive fake
   ones, as `tests/land.rs` does for `land.pr_state`.
4. The watcher's exit rule and the one line in the step's answer.
5. The rest of a landing in `step`: the branch, `land.landed` and this
   repository's `tickets landed`.
6. `step`'s remembered harness; `journal finish`'s and `release
   --holder`'s answers.
7. The usage hook in the mod (`turn.complete`); the
   `harnesses.ron` row; the missing-usage count.
8. The prose, naming the commands as they shipped.

## Acceptance criteria

- [x] With a fake `land.pr_wait` and `land.pr_state`, a running `watch
      --until-event` whose course has an item with a pushed branch and
      an `ended-unfinished` session: when the state turns `merged`, the
      journal gains one `finish <item> landed` with the commit, the
      branch holds no claim here or on `origin`, the land lock is free,
      and the step's answer starts the next item, with no other command
      run by anyone.
- [x] The same with the item's session still at work, and with its
      start already closed by a hand `finish`.
- [x] A pull request merged before the watcher started is handled at
      the watcher's start, without waiting for an event.
- [x] Two watchers at once write one `finish landed` and release once.
- [x] A `finish landed` written by hand, with the branch's claims and
      worktree still there: the next `step` plans the items that touch
      those claims, with no `release --holder`.
- [x] A branch whose pull request is `open` keeps its claims through
      any number of listener exits.
- [x] `closed` journals no `finish landed`, releases nothing, and
      wakes the conductor with one line.
- [ ] ~~What a merge adds to the watcher's output is one line of at most
      300 bytes, for an item id, branch and title each at their longest
      allowed; a merge whose step has no launch, `resume`,
      `not_started` or `kept`, with runs still at work, doesn't end the
      watcher.~~ (not done: dropped, a silent merge
      would leave a run that waits for it waiting for good; the 300-byte
      line is done, the rest in the notes)
- [x] The watcher holds no lock of the store while a `land.pr_wait`
      child runs: `course` and `journal sessions` answer at once
      meanwhile.
- [x] A project without `land.pr_wait` and `land.pr_state` gets today's
      output and exit codes, byte for byte, and one note on standard
      error.
- [x] This repository's `shuyi-crew.ron` names both commands, and
      `shuyi-crew check` passes on it.
- [x] **The second incident, as one test** (`tests/conduct.rs`, fake
      commands): a course started with `--harness`; a worker's pull
      request is squash-merged on the host; an untracked copy of its
      ticket is in the conductor's checkout and the fake `items`
      command still lists the item. With only the watcher running and
      no command typed: the journal has one `finish <item> landed`,
      the branch holds no claim, its worktree and its local branch
      are gone, `land.landed` ran once for the item, the item is not
      started again, and the next item is launched.
- [x] After a squash merge, a local branch whose tip was pushed is
      deleted; one with a commit never pushed is kept and named in
      `kept` (a test each).
- [x] `land.landed` runs once per landed item, in the conductor's
      checkout, also when `step` is run twice; a `land.landed` that
      exits 1 is a note and the step goes on (tests).
- [x] This repository's `cargo xtask tickets landed <id>` removes an
      untracked `tickets/open/<id>-*.md` when the ticket is in
      `tickets/done/` on `origin/main`, and leaves a tracked one, a
      modified one, and one whose ticket isn't done yet, naming each
      (a test each); `shuyi-crew.ron` names it as `land.landed`.
- [x] `step` with no `--harness`, in a course started with one, runs
      with the course's; after `step --harness <other>`, the next bare
      `step` uses the other; with no course and no `--harness` the
      refusal names both ways (a test each).
- [x] `journal finish <item> landed --branch <b> --start E<n>` is
      accepted when they agree and refused naming the mismatch when
      they don't; a second `finish landed` writes nothing, exit 0
      (tests).
- [x] `release --holder <branch>` on a branch whose starts are all
      `finish landed`, its worktree still there, exits 0 and leaves no
      claim (a test).
- [ ] ~~The mod, given `turn.complete` for a sub-agent whose handle is on
      a start: the journal gains that session's usage on that start,
      once and summed over its turns, also when the `finish` came
      first; a main-loop turn and an unknown `agentId` journal nothing;
      the conductor's session gets no output; without a
      `shuyi-crew.ron` it does nothing (a test each). The completion
      notes give one real worker's numbers beside the harness's own.~~ (not done: moved to 0217)
- [ ] ~~`harnesses.ron` has `ReportsWorkerUsageToHook` for each harness;
      on one whose cell isn't `Known`, a step after a session ended
      without usage says "usage missing: 1", and no longer once it is
      journaled (a test).~~ (not done: moved to 0217)
- [x] Moved here from 0185: where `land.pr_wait` is named, each exit of
      it also makes the watcher read the pull requests' verdicts at once
      (`Watching::pass` in `crates/shuyi-crew/src/ready.rs`), before the
      next `--every`, with one listener per pull request; a change the
      listener never reports (a commit status) is still heard at the next
      timed read (a test each). This repository's `land.pr_wait` listens
      for the six event types 0185's Context lists.
- [x] The conduct skill, its `journal-events.md`, the worker's brief
      and `work-ticket` step 6 say the course's watcher hears a merge
      and the conductor runs nothing for one; `xtask/tests/skills.rs`
      pins the phrases, and fails if the conduct skill tells the
      conductor to run `journal finish … landed`, `release --holder`,
      `git worktree remove` or `git branch -d` after a merge (its
      `FORBIDDEN` list).
- [x] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- `crates/shuyi-crew/tests/watch.rs`: merged with the session ended,
  at work, and start closed by hand; merged before the watcher
  started; two watchers; `open` after an event (a draft made ready);
  `closed`; a `land.pr_wait` that fails 3 times; no `land.pr_wait`
  (the interval read); neither command; the 300-byte bound; no wake
  without something to do; no lock held while a child runs.
- `crates/shuyi-crew/tests/conduct.rs`: the incident's own course, end
  to end with fake commands: a worker hands back with its pull request
  open, the host merges, the next item is launched, and the journal
  holds no event written by the conductor between the two.
- `step`'s test for a landed branch's claims let go before the plan.
- `tests/conduct.rs`: the second incident as one test; the branch
  after a squash merge; `land.landed` once; the remembered harness.
- `tests/live.rs`: `journal finish` with both flags; the second
  `finish landed`; `release --holder` on a landed branch.
- `studio/tests/usage.test.tsx`: the usage hook over `turn.complete`,
  once, several turns, late or early, silent, failing open.
- `tests/conduct.rs`: the missing-usage count.
- `xtask` tests for `tickets landed`: untracked and done, tracked,
  modified, not done.
- `xtask` tests for this repository's `pr_state` and `pr_wait`
  commands, with a fake `gh` as `watch_own_*`'s.
- `xtask/tests/skills.rs`: the skills' new phrases.

**Estimated size:** about 1,300 lines, more than half of them tests.

## Completion notes

The watcher listens (`crates/shuyi-crew/src/hosted.rs`), and `step` does
the rest of a landing (`landing.rs`).

**What had landed before and is only built on.** 0183 and 0215 prove which
merge closes a run: that proof stays the only one, now also asked for a run
whose start was closed with another outcome. 0215 says when a worktree may
go. 0185 answers for every other open pull request after a merge or a
close, and wakes once when one turns `ready`, its worker done: unchanged,
but read at once at a listener's exit. 0205's rule on waiting runs holds.
With 0211's side-by-side landings there is no land lock to free here; the
lock's release is for a project without `land.host_checks`.

**Journal problem E2797** (a listener woken 1 s after the merge, the host
still answering `open`): after each exit a new listener starts at once and
the state is read again every 5 s for 90 s.

**What differs from the Scope:**
- **Every merge of a course item wakes the conductor**, in one line. The
  Scope wanted silence when the step had nothing for it. Since 0175 the
  conductor sends the `[shuyi-landed]` lines, so a silent merge would leave
  a run that ended its turn to wait for that item waiting for good; and
  Nick wants to be told of a merge at once.
- `closed` is a journal event, `pull-request-closed`: a state read from
  the journal survives a restart of the watcher.
- `watch` too steps in the course's harness when given none, where the
  project names `land.pr_state`.
- The tests are in a file of their own, `tests/hosted.rs`.
- A listener that runs an hour is stopped and started again, and one that
  hears something within 2 s three times in a row waits for the next timed
  pass, so a broken `land.pr_wait` costs little.
- `xtask tickets pr-wait` gives its own running program a second name on
  Windows, as 0209 found: without it, a listener of 15 minutes would keep
  cargo from rebuilding `xtask` in the conductor's checkout. Tried by hand:
  a rebuild while it listened succeeded.
- The branch is deleted only on a project that lands by pull request.
- The usage hook is 0217: its proof needs the installed mod to hear a real
  worker's end. It is in 0.3.2: usage typed by hand still works, so it
  holds no release.

**Not seen yet:** a real merge heard by a real course's watcher. The
commands were run on this repository's pull requests by hand, and the whole
path on fixture projects.

Guard: `crates/shuyi-crew/tests/hosted.rs`, the second incident as one test
(`a_merge_on_the_host_is_a_whole_landing_with_no_command_typed`), the stale
first answer
(`a_merge_the_host_still_calls_open_is_heard_soon_after`) and each way a
session can be gone; `xtask/tests/skills.rs` refuses a skill that has the
conductor type a part of a landing.

Coordinated: told 0209 and 0214 before the first edit.
Coordinated: 0214 (owns `studio/skills/conduct/SKILL.md` and
`xtask/tests/skills.rs`, and lands first; 0134 writes against it and lands
second).
Coordinated: 0209 (`land.rs`, `docs/land.md`, `docs/shuyi-crew-ron.md`,
other places in each; it lands first, 0134 second).

Follow-ups: 0217, 0218
