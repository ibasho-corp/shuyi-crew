---
id: "3752"
title: "A run that waits on another hears when it lands, however it lands: a waits reply, a landed event the clone writes once when it first sees the merge, and a wake for each waiter"
type: feature
milestone: "Engine: studio"
tier: 2
model: opus-5.6 / gpt-6.1-sol
effort: high
status: done
blocked_by: ["3730", "engine#3758"]
nick_input: none
completed: 2026-12-26
---

# 3752 — A landing reaches the runs that wait on it

> Moved from Shuyi Engine on 2026-12-12 (engine ticket 3758). `shuyi work`
> reads `shuyi-crew`; `crates/work` reads `crates/shuyi-crew-plan`; an
> engine ticket is `engine#NNNN`. In the text below, a bare id that is
> neither a moved 37xx ticket nor one of this repository's is the
> engine's, and so is an `ADR-NNNN`.

## Context

On 2026-12-03 two sessions waited on a third, and nobody told them it
had landed. 3351's PR #803 turned `main` red. The session working 2789
found it, told the 3351 session, and said its PR (#805) waited on the
fix and would merge `main` once it landed. The 3351 session wrote the
fix (3597, #809), answered, and went idle. Nick merged #809 on GitHub.
Nothing told the waiting sessions: the session that wrote #809 wasn't
running when it merged, and the waiting sessions weren't either. Nick
had to tell them by hand:

> "I noticed 809 merged and you didnt alert the waiting sessions about
> that. … I had to manually alert them that the work they were waiting
> for got completed"

What exists, and what it lacks:

- The `work-ticket` skill's protocol (3729: `[shuyi-intent]`,
  `[shuyi-reply]` through the harness's messaging) has no way to say "I
  wait for yours to land", and no message when a PR lands. Even with
  one, the PR's own session isn't running when it merges: Claude Code's
  Auto-fix wakes a session for CI failures, conflicts and review
  comments, not for a merge (checked 2026-12-03, on #809: no event and
  no notification when it merged).
- 3730 gives `intent`, `reply` (`overlap`, `tell_me`, `concern`, `ack`),
  `choice` and `agree`. An `agree` is met when the owner's item is done
  on `main` (it wrote a `Discovered` edge until 3730's amendment of
  2026-12-15), silently: nothing tells the non-owner.
  No reply kind says "waits".
- 3751 sends "the landing event of an item on the course (3704)" to the
  runs on that course. 3704's `land` writes it only for an item that
  lands through `land`. A PR merged on GitHub, as #809 was, has no
  landing event, and a run off the course (2789 waited on a bug fix, on
  no course) is never addressed.
- 3731 delivers a line through hooks at a session's next action, and
  wakes an idle one with a one-line push through the harness's
  messaging. Something has to write the line first.

So the missing piece is a `landed` event written however the item
lands, addressed to the runs that said they wait, with 3731's push to
wake them.

**On the move from the engine (3758):** two parts stayed there. The
`reference-transaction` git hook this ticket planned in the engine's
`scripts/git-hooks/` is cut, since no engine hook may run Shuyi Crew
(engine ADR-0210 §2): a `landed` event is written by the next
`shuyi work` call or Shuyi Studio hook that sees the merge. And the
engine's skill text is the engine's: the `Waits on: #N` line in a PR
body and a session's own wait for it are `engine#3760`, and the `waits`
reply in the `work-ticket` skill's §3 is `engine#3769`. This ticket
reads what they write and edits no engine file.

**Amended on 2026-12-13** after "Unhobbling agent harnesses" (claude.dev
blog, 2026-12-08), which warns against narrow coordination tools that
enforce no real boundary. This ticket had a delivery protocol each
session drove step by step: a `wake` event, a `wakes --take` verb, a
60-second `sending` lease and a refused second take. Yet a duplicate
wake is harmless (the pointer only says "read your inbox"), and the
lease could still send twice. So pending wakes are derived from the
journal, and the lease and the taker are gone. `woke` stays: the waiter
is idle, so its read mark doesn't move until it wakes, and without a
record of the push every other session's hooks would resend it on each
call. `seen` stays too: a session's address can change when it resumes.
A second pass the same day, against the post's prompt-audit and
keep-list findings, narrowed this. A worker busy on its own item had
another run's wake pasted after its tool calls, again on every call
until someone sent it: a reminder in tool results that isn't its task
(H3). Wakes now go to the conductor and `status`, and without a
conductor a session is pointed at a given wake once. That a duplicate
send is harmless was asserted, not shown, and a single-brief eval round
can't exercise a race between concurrent senders, so the lease's
removal is checked by a deterministic test instead. Dropping `shuyi
work wakes` left `status` (3705's) as the only list of pending and
unreachable waiters with no clause on 3705, so a minimal list stays
until 3705 is done. And a `landed` line that reaches a run through a
shared resource now asks for the project's checks at once, so a
semantic conflict (a clean merge that breaks the checks) is found while
the run can still change course, not at its own `land`.

**3704 is done** without this ticket: its `land` writes no `landed`
event (its `land-lock` `release` `landed` is the lock's own record), so
this ticket makes `land` write `landed` when it merges, in place of an
event of its own for the same fact.

**Either order with 0031:** if 0031 is done, an open `land-queued` is
an implied wait (below), and its `land-released` reaches the runs with
an open `land-queued` behind that item, addressed and woken as `landed`
is; if not, nothing to do (0031 does both).

**Either order with 3731:** if 3731 is done, a `landed` line addressed
to an idle run is sent with its push, the one-line pointer through the
harness's messaging; if not, nothing to do (3731 pushes it as it pushes
every addressed line).

**Either order with 3705:** if 3705 is done, `status` lists the pending
wakes and the `unreachable` waiters; if not, this ticket keeps a
minimal `shuyi work wakes [--json]` that lists both, and 3705 takes the
list into `status` when it lands (the command then stays as an alias).

**Either order with 3751:** if 3751 is done, its course addressing
reads this ticket's `landed` event (so an item merged on GitHub reaches
the course too) instead of the one from 3704 alone; if not, nothing to
do (3751 reads `landed`).

**Amended on 2026-12-15** after Nick's merge-order note ("features -->
why should this matter? if the CI is green, I merge what I want", Nick,
2026-12-15). Order is kept only where one item fixes another's failure
(0052); a run that only wants to see another's code before its own
merges keeps its pull request a draft until that one lands (0053). So a
`waits` event now carries `reason`, `fixes` or `builds-on`, and the
`landed` line's next step depends on it: after a `fixes` wait, merge
`main` and run the checks (the fix should turn them green); after a
`builds-on` wait, merge `main`, run the checks, and mark the draft
ready, which 0053 makes `land`'s step. A `Waits on: #N` line is a
`builds-on` wait. The default reason is `builds-on`, so a wait said
with no reason never holds another item's landing.

**To 0052 and 0053 (both blocked by this ticket):** this ticket adds
`reason` to `waits` and `--reason fixes|builds-on` to `wait-for` and
`reply --kind waits`, with no planner meaning, and words each `landed`
line by it. 0052 adds a `fixes` wait's `failure` and its refusal
without one, the reason of each implied wait, and the hold on landing;
0053 adds the draft and the step that marks it ready.

## Nick input

None.

## Scope

**Touches:** `crates/shuyi-crew/src/store.rs`, `crates/shuyi-crew/schemas/journal-event.v1.json`, `crates/shuyi-crew/src/work.rs`, `crates/shuyi-crew/src/address.rs`, `crates/shuyi-crew/src/landed.rs`, `crates/shuyi-crew/src/land.rs`, `crates/shuyi-crew/src/git.rs`, `crates/shuyi-crew/src/status.rs`, `studio/skills/conduct/SKILL.md`, `studio/skills/conduct/references/journal-events.md`, `docs/messages.md`, `docs/live-state.md`, `crates/shuyi-crew/tests/work.rs`

**In:**
- **A run says what it waits on.** 3730's `reply` gains the kind
  `waits` (`shuyi work reply E<n> --kind waits --why <text> [--reason
  fixes|builds-on]`), and `shuyi work wait-for <item|PR> --why <text>
  [--reason fixes|builds-on] [--as <run>]` says it with no thread to
  answer: a journal `waits { run, on, why, reason }` event. `reason` is
  `fixes` (the waiter needs `on` to fix a failure it names in `why`) or
  `builds-on` (the waiter reads or reuses `on`'s code), `builds-on` when
  left out; the schema reads a `waits` written without it as
  `builds-on`. `on` is
  an item id, or a PR number that the run resolves to its item from the
  PR's title or branch (`tickets/README.md`, *Pull requests*). A run's
  `waits` is closed by the matching `landed` event, or by the run's own
  `release`.
- **Implied waits.** A run also waits, without saying so, on each item
  its own item's `blocked_by` names that is live, on the owner of each
  of its open `agree`s (3730's; an agreement writes no planner edge
  since 3730's amendment of 2026-12-15), on the holder's item of each
  of its `Discovered` edges (0016's refused claim, where done), and on
  the item its open `land-queued` (0031's) names as `behind`. Here an
  implied wait's line is a `fixes` wait's (below), except a
  `land-queued`'s, which is 0031's (run `land` again), and an
  `agree`'s and a `Waits on: #N` line's, which are `builds-on`'s; 0052
  then makes an `agree --fixes` a `fixes` wait, and the line follows
  it.
- **`landed { item, pr, commit, base, title }`**, written once per item, by
  the first writer that sees the item done on `origin/main` (the
  done-on-`main` rule of 3572 and ADR-0187 §2). `base` is `main` just
  before the item came in: the commit `land` rebased it onto, else
  `commit`'s first parent, so the item's own commits are `main`'s
  first-parent history from `base` to `commit`. Its writers:
  - `land` (3704), when it merges;
  - any `shuyi work` call, which checks `origin/main` against the
    journal's last `landed` commit before it answers, and so 3731's
    hooks, which call it at each step of a session of the clone. The
    check is quiet, fails open (a merge seen later is written then), and
    takes under a second on a merge of `main` with no new done tickets.
  Writing it twice for one item is refused by the journal's lock, so
  two writers at once leave one event.
- **Addressing:** a `landed` event reaches every live run with an open
  `waits` on that item (said or implied), and the runs 3730 already
  addresses by shared resources. The line names the item, its title,
  its PR and the merge's commit, and says what the waiter does next,
  by the wait's `reason`:
  - `fixes`: merge `main` into its branch (the `work-ticket` skill's
    §6), run the project's `checks` now, and carry on;
  - `builds-on`: merge `main`, run the `checks`, then mark its pull
    request ready: `shuyi work land <item>` again, the step 0053 adds,
    which marks the draft ready only after the checks pass on the
    rebased branch; before 0053 is done, the line says to mark it ready
    by the project's own means once the checks pass.
  A line that reaches a run by a shared resource (not by a wait)
  also says to run the project's `checks` after that merge, now. A check
  that fails at any of these steps is run again in two fresh scratch worktrees, one at
  the merge commit and one at its first parent (the branch before the
  merge), never in the run's own worktree, so neither side has the
  run's uncommitted or ignored files (an edit git kept through the
  merge, a stale file under `target/`). Only if it fails at the merge
  and passes at the first parent, and the merge brought in exactly one
  landed item, is the failure journaled as `rework --caused-by <that
  item>` (it is not a defect of the run's own, and 3732 doesn't count
  it). "Exactly one" means the merge brought in that item's own commits
  and nothing else: the merged `main` is that item's `landed` commit,
  and its `base` is an ancestor of the first parent (`git merge-base
  --is-ancestor`), so every commit of `git rev-list --first-parent
  <first parent>..<merged main>` is one of the item's, however many it
  has (`land` moves `main` to the item's rebased branch), and the item
  is not blamed for a change on `main` with no done item that came in
  with it. A check that passes in the scratch worktree at the merge (it
  failed only through the run's own files), a merge that brought in
  several landed items or any other commit of `main`, an item merged
  on GitHub as several commits (a rebase merge: its `base` is only its
  last commit's parent), or a check that fails on both commits (it may
  fail more after the merge: an exit status can't tell, and comparing
  test names would mean reading a check's output, which has no format
  a project's `shuyi-crew.ron` defines), leaves the cause undetermined:
  nothing is attributed (*Out*).
- **The waits a project's PRs record.** A project's own skill may
  record a wait in a PR body as a `Waits on: #N` line (the engine's
  `work-ticket` skill does, `engine#3760`, after a `waits` reply,
  `engine#3769`). `shuyi work` reads those lines of the open PRs as
  implied waits too, so a lost journal can rebuild the waits from the
  open PRs; such a wait is `builds-on` (a `fixes` wait rebuilt from a
  PR body loses its reason, a documented limit: it still holds the
  waiter's own pull request as a draft, 0053). The step after a
  `landed` line, in Shuyi Crew's own `conduct` skill (3708), is: merge
  `main` into the branch and run the checks; after a `builds-on` wait,
  then `land` the item again, which marks its draft ready (0053).
- **Who wakes an idle waiter.** 3731's push is a step of the session
  that writes a message, and a `landed` event written by a `shuyi work` call
  from a terminal has no session behind it. So a *pending wake* is
  derived, never written: a `landed` line, or a `land-released` line
  (0031's, addressed as `landed` is), addressed to a run that has
  not read it and has no `woke { line: E<n>, to: run, by }` for it that
  still counts (*recorded after sending*, below):
  - pending wakes and their count appear only in the conductor's
    answers (`--as main`) and in `status` (or `wakes`, above), each with
    the harness's address of its run's session (3731's matching by
    branch); a worker's answers don't carry another run's wakes;
  - when a conductor runs, it sends each pointer it can reach (below)
    through its harness's messaging (3731's one-line push). Without a
    conductor, a session's hooks (3731's) point at a given pending wake
    at most once per session, on any hook event, recorded in that
    session's read marks; the session may then send it. A session that
    is pointed and sends nothing is not pointed again (a documented
    limit, *Out*): the wake stays pending, listed by `status` (or
    `wakes`), pointed at by each session that starts later, and read by
    the waiter at its own next action. A withdrawn
    `woke` (`--failed`, or unaccepted after 60 seconds, below), whoever
    wrote it, re-arms the wake for every session: a mark written before
    the withdrawal no longer counts, so each session's next hook points
    at the wake once more. A worker's `PostToolUse` never repeats
    another run's wake otherwise;
  - **where a run's harness is recorded.** Neither 3572's claim (a ref
    whose commit names `<owner>/<repo>:<branch>`) nor 3730's run (an item
    id and a branch) says which harness a run's session is in, so this
    ticket adds a journal event `seen { run, harness, address }`, written
    by the first `shuyi work` call or Shuyi Studio hook (3731) of a run
    that finds a harness in its environment, and again only when a call finds
    a different harness or address there. A call with no harness in its
    environment (a plain terminal)
    writes nothing and keeps the run's last `seen`. A call writes `seen`
    only for the run it acts for: the run whose claim holds its
    worktree's branch (3730's rule, *a run speaks only for itself*);
    `--as` naming another run writes none, and `wait-for` and `reply
    --kind waits` with `--as` naming another worktree's run are refused,
    naming that worktree, as 3730 refuses `ack` and `agree`. `harness` is read from the environment the
    harness gives its tools (Claude Code's and Codex's variables, checked
    on the day and listed in the ADR's matrix row), else `unknown`;
    `address` is what the harness's messaging takes (the session's id,
    or `codex queue`'s thread). Every way a run starts goes through one
    of the two (an engine ticket's claim, a game item's `claims.ron`
    entry, a conductor's worker), so every run gets one; a run with no
    `seen`, or with `unknown`, gets no push;
  - **a session sends only what its harness reaches.** Each wake names
    its waiter's harness (its run's `seen`); `status` and the hooks list
    to a session only the wakes its own harness, or a command line on
    the machine (below), can deliver. A Claude Code session never takes
    a Codex waiter's wake, and the other way round; such a wake stays
    pending for a session of the waiter's harness, or for the waiter's
    own hooks when it next acts;
  - **recorded after sending.** A session that sends the pointer then
    runs `shuyi work woke E<n> --to <run>`, which writes `woke` once the
    harness accepted the message (Claude Code's `SendMessage` answer,
    `codex queue`'s exit code). Two sessions that send at once both
    send, and the journal keeps the first `woke`. A deterministic test
    measures how many pushes reach the waiter from N concurrent
    senders; if it can be more than one, a sender checks for a `woke`
    and records its own under the journal's lock before it sends
    (check-then-send), rather than taking back the full lease. A `woke`
    recorded before the send is `accepted: false` until the sender
    records `accepted: true` once the harness accepted the pointer; one
    still unaccepted 60 seconds after it was written no longer counts,
    and `woke E<n> --to <run> --failed` (the send failed) withdraws it at
    once, so a sender that fails or exits mid-send leaves the wake
    pending for the next sender. A wake is never lost: it stays pending
    until a session of the clone acts and sends it, or the waiter acts
    and reads its own line;
  - **a waiter no push reaches** (its harness has no messaging that
    wakes an idle session, like Codex's desktop app, or no session of
    its harness is running, or its `seen` is `unknown`) reads its
    `landed` line at its own next action, through 3730's piggyback and
    3731's hooks. Until then `shuyi work status` lists it under
    `unreachable`, naming the run and the item that landed, so
    the user or the conductor sees who is still waiting without being
    told;
  - where a harness has a command line that sends into a session
    (Codex's `codex queue`, checked on the day), the `shuyi work`
    call that writes the `landed` event sends it itself and records
    `woke`;
  - with no agent session running and no such command, the wakes wait
    for the next session to start, which sends them first; a waiter
    that acts sooner reads its own `landed` line through 3730's
    piggyback and 3731's hooks, and its own reading closes its wake.
- **Who keeps the line open in a harness without a wake** (Codex's
  desktop app, a bare MCP client): 3730's piggyback (`inbox: { unread }`
  on every answer) carries it; nothing more here.

**Out (do not do):**
- The push that wakes an idle session: 3731.
- A course's landings to every run on it: 3751.
- Polling GitHub from a schedule or a loop: the clone learns of a merge
  when something fetches, never on a timer of Shuyi's (ADR-0187 §8).
- A `landed` event sent between clones or machines: it stays in the
  clone's journal, as 3730's events do.
- Re-pointing a session that was pointed at a wake and sent nothing,
  with no conductor running: repeating it is the reminder in tool
  results this ticket removed (H3). A documented limit: the wake stays
  pending, a later session is pointed at it, and the conductor (3708)
  is the path that sends every reachable wake.
- Isolating which landed item broke a run's checks when one merge
  brought in several, or a landed item with other commits of `main`,
  which of a GitHub rebase merge's several commits are the item's,
  whether a merge made an already failing check worse, or whether a
  run's own uncommitted or ignored files and the merge together broke a
  check: a documented limit; the cause stays undetermined and no
  `rework --caused-by` is written.

**Estimated size:** about 950 lines (code 380, tests 420, docs and
skills 150).

## Implementation steps

1. The `waits` (with `reason`) and `landed` events in the journal's
   schema (3703's), a new minor version.
2. `reply --kind waits` and `wait-for`, with `--reason` and the
   PR-to-item resolution.
3. `shuyi work landed --since <old> <new>`: the done items between two
   commits, the events, the addressing; pure where it can be, with unit
   tests.
4. The check on every `shuyi work` answer.
5. `land`'s event.
6. The open PRs' `Waits on: #N` lines read as implied `builds-on`
   waits; the `conduct` skill's step after a `landed` line, by reason.
7. A trial: two sessions, one waiting on the other's PR, merged on
   GitHub; the waiting one hears it at the next `shuyi work` call of any
   session of the clone after a fetch, with no message from the user.

## Acceptance criteria

- [x] Run B says `wait-for` A's PR. A's PR is merged on the remote, a
      `git fetch` runs in a third worktree of the clone, and the next
      `shuyi work` call there writes one `landed` event, which B's inbox
      holds; a second call writes nothing.
- [x] A run whose item's `blocked_by` names A gets the `landed` line
      without saying `waits`; a run with neither a wait nor a shared
      resource gets nothing.
- [x] An open PR whose body has `Waits on: #N` makes its run wait on
      #N's item with no `wait-for`.
- [x] Two writers at once (`shuyi work` calls in two worktrees) leave
      one `landed` event for the item.
- [x] A merge of `main` that brings no done item writes nothing, and the
      check takes under a second on it.
- [ ] ~~A `landed` event written by a `shuyi work` call from a plain
      terminal, with run B idle and run C active, both Claude Code local
      sessions (a harness whose messaging wakes an idle session): C's
      next hook adds B's pending wake, C sends it and records `woke`,
      and B is woken with no message from the user. After the `woke`, no
      session's hook lists that wake again; no `wake` or `sending` event
      exists in the journal.~~ (not done: moved to 3731)
- [ ] ~~A Codex waiter's wake is never listed to a Claude Code session,
      and the other way round.~~ (not done: dropped, the Claude desktop
      app comes first (0164), and only it is served)
- [ ] ~~A waiter no push reaches (its run's `seen` is `unknown`, or its
      harness has no wake) is listed under `unreachable` by `status`,
      and reads its `landed` line at its own next `shuyi work` call or
      hook.~~ (not done: dropped, done with the start's session handle
      in place of `seen`: a waiter with none is listed as unreachable
      and reads its line at its next call)
- [ ] ~~A run's first `shuyi work` call writes its `seen` event, with
      the harness read from the environment (each harness's variables
      faked in the test), and writes none on later calls while nothing
      changed. A later call from a plain terminal (no harness variables)
      leaves the run's `seen` as it was; a call from another harness or
      session address writes a new one. A call in run C's worktree never
      writes run B's `seen`, and `wait-for --as B` there is refused,
      naming B's worktree.~~ (not done: dropped, the journal already
      holds each run's session handle (0087, 0124); `wait-for --as`
      another run is refused, naming its worktree)
- [x] A `waits` reply is closed by its `landed` event, and `inbox` no
      longer lists it open.
- [x] `wait-for A --reason fixes` and `wait-for A` (no reason) write
      `waits` with `fixes` and `builds-on`; a `waits` read from a
      journal written before `reason` existed reads as `builds-on`.
      When A lands, the `fixes` waiter's line says to merge `main` and
      run the checks, and the `builds-on` waiter's line says that and
      to mark its pull request ready (`land` again, with 0053 done). A
      run waiting through an open PR's `Waits on: #N` line gets the
      `builds-on` line.
- [ ] ~~The trial's waiting session hears the merge with no message from
      the user; the completion notes give the journal's events.~~ (not
      done: moved to 3731)
- [x] N concurrent senders (N = 10, 0003's cap on Nick's machine) on one
      pending wake: an integration test counts the pushes that reach
      the waiter, and with check-then-send under the lock it is one.
- [ ] ~~With check-then-send, a sender killed after its `woke` and
      before the harness accepts, or one that runs `woke --failed`: the
      wake is pending again (after 60 seconds, or at once), and the next
      session's hook lists it and that session sends it.~~ (not done:
      moved to 3731)
- [ ] ~~With a conductor running, a worker's hooks never show another
      run's wake. With none, a session is pointed at a given pending
      wake once, on its first hook event of any kind (`PostToolUse`
      included), and no later `PostToolUse` repeats it.~~ (not done:
      moved to 3731)
- [ ] ~~With no conductor, a session pointed at a wake that sends
      nothing is not pointed at it again; `status` (or `wakes`) still
      lists the wake, and a session started later is pointed at it
      once.~~ (not done: moved to 3731)
- [ ] ~~With no conductor and one session: pointed at a wake, it sends,
      the send fails and it runs `woke --failed`; its next hook points
      at the wake once more, and it sends it.~~ (not done: moved to
      3731)
- [ ] ~~With no conductor, sessions B and C both pointed at one wake: C
      records its `woke` under check-then-send and exits before the
      harness accepts. After 60 seconds, B's next hook points at the
      wake once more (its earlier mark no longer counts), and B sends
      it.~~ (not done: moved to 3731)
- [ ] ~~With 0031 done, a `land-released` line addressed to a run with
      an open `land-queued` is a pending wake as a `landed` line is:
      listed, sent, and closed by `woke` or the run's read. This holds
      when the line comes from a `land` run in a terminal that released
      the lock without a merge (a failed step, or the PR closed
      unmerged), with no session behind it: the next session's hook
      points at it and that session sends it.~~ (not done: dropped, the
      conductor's step looks at the lock and offers the queue's first
      run again (0195, 0211), so no wake is needed)
- [x] With 3705 not done, `shuyi work wakes` lists pending and
      `unreachable` waiters.
- [ ] ~~Two fixture items whose merge is clean but whose combined checks
      fail: the second run's checks fail at its `landed` step, before
      its own `land`, and the journal has `rework --caused-by` the
      first; so does it when the first landed through `land` as several
      commits. A run whose check already fails before it merges `main`,
      whose merge brings in two landed items or one landed item and a
      commit on `main` with no done item, or whose check fails only
      through its own worktree's files (an uncommitted edit, or an
      ignored file under `target/` the check reads), gets no `rework
      --caused-by`.~~ (not done: moved to 0242)
- [x] `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`,
      `cargo test --workspace` and `cargo deny check` pass.

*(On the move from the engine: its criteria for the engine's book, skill
pack and guides were dropped, as Shuyi Crew has none of them, and its
`run-gates` line became Shuyi Crew's checks.)*

## Tests required

- Unit: the done items between two commits; addressing by `waits`,
  `blocked_by`, `agree`s and `Discovered` edges; the line's next step by
  `reason` and by kind of implied wait; PR-to-item resolution; the
  derived pending wakes (pending until `woke` or the waiter's read;
  `land-released` lines too; a withdrawn `woke` re-arms every
  session's pointer, the sender's and the others');
  the pending list filtered by harness.
- Integration: a temporary repository with a bare remote and three
  worktrees: a merge pushed to the remote, a fetch, a call, the events;
  two writers at once.

## Progress

Everything in Scope that stays here is built, archived and pushed as pull
request #213 at `ad2b3a3d`; its report is journaled and `land` pushed it.
The commit that adds this section is local only, so CI goes on for
`ad2b3a3d`.

Next, for the session that takes it over:

1. `gh pr checks 213 --watch`. A failure on macOS of
   `two_watchers_write_one_landing_and_release_once` alone is 0240's:
   rerun only that job. Fix any other on the branch and land again.
2. 0130 (#212) conflicts in `crates/shuyi-crew/src/main.rs`: whichever
   merges second takes `origin/main`.
3. With the checks green and no push left, one `@coderabbitai review` on
   #213 (1,562 changed lines of source); its comments get one round.
4. `shuyi-crew journal finish 3752 ended-unfinished --waits merge`, and
   the hand-back. Nick merges.

## Completion notes

A run says what it waits for (`wait-for`, `reply --kind waits`), and one
`landed` event an item, written by the first call that sees it on `main`,
reaches the runs that wait, said or not, and those that work on what it
changed. `woke` and `status` list the waiters that haven't heard, and
`woke` gives each push to one sender.

What a reader wouldn't expect:

- **No `seen` event, and nothing for Codex.** Since this ticket was
  written, a run's `start` got its session's handle (0087, 0124), which is
  the address a push needs. Only Claude Code is served (0164).
- **No wake for a freed land lock:** the step offers a queued run again
  by itself (0195, 0211).
- **The readers are in the event** (`to`, with the reason), decided when
  it is written, so no reader runs `gh` or a project's command for it.
- **What the clone saw last is a store file** (`landed.json`: `main`'s
  tip, the done items, what each open item waits for), not the last
  `landed` commit: a merge with no done item must not be read again.
  An item is in by the project's `commands.done`, or by a run's `finish
  landed`, which the host's answer gives before any fetch.
- **A run that only shares something is never woken**, only told in its
  inbox: a push would start a session that waits for nothing.
- **A `Waits on:` line that says `(fixes: …)`** keeps its reason; the
  Scope took it as lost.
- `shuyi-crew woke` with no event is the list the Scope named `wakes`.
- A wait ends with its run, not with a `release`, which may be partial.

Split: the hooks that point a session at a pending wake, and the trial of
two live sessions, are 3731's, which builds these hooks; naming the
landing that broke a run's checks is 0242.

Follow-ups: 3731 (the hooks and the trial), 0242, 0243 (a claim of
`2>/dev/null`, seen here)
