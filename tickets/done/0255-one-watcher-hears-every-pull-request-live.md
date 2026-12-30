---
id: "0255"
title: "`shuyi-crew watch` hears every open pull request of the course live by default on GitHub: it keeps one listener per pull request itself, wakes the conductor within seconds on a merge, a close, a conflict, a failed check and all checks finished, and says so once when it can only poll"
type: feature
change: feature
milestone: "0.4.0"
model: opus-5.6 / gpt-6.1-sol
effort: high
status: done
blocked_by: ["0254"]
nick_input: none
completed: 2026-12-28
---

# 0255 — One watcher hears every pull request live

## Context

The core of Nick's request of 2026-12-28 (whole in 0254; "I want it in
0.4.0."). This ticket's parts of it:

> 1. On by default. For a project on GitHub that lands by pull request,
>    Crew watches with no project commands. `land.pr_state` and
>    `land.pr_wait` stay as overrides for other hosts.
> 2. One watcher. `shuyi-crew watch` covers all of the course's open pull
>    requests, starting and stopping a listener per pull request itself as
>    they open and close. No agent starts or tracks listeners.
> 3. Every pull request of the course: each item's, found from its branch
>    however it was pushed (`land` or plain git) […]
> 4. Wake the conductor within seconds on: merged, closed, merge conflict
>    with main, a failed check, and all checks finished. Merges close
>    together make one wake. Never report an old commit's checks as the
>    current commit's.

> If live watching can't work (no `gh`, not signed in, `gh` too old,
> stream refused), say so once in plain words and fall back to a short
> poll. Never fall back silently.

What he saw: in Shuyi Engine, which names no `land.pr_*`, six merges were
noticed 90 to 150 seconds late.

**What is there** (0134, 0185): `hosted.rs` keeps one `land.pr_wait` beside
each open pull request and reads the state at each exit; `ready.rs`
journals verdicts. Both do nothing without the fields. Two more things
keep a wake from being quick even with them: `live.rs` runs
`ready.rs`'s pass before it tells of a merge, and after a merge that pass
waits up to 90 s, at most 300, for the host to settle the *other* pull
requests; and only a turn between ready and not ready is news, so a check
that fails on a pull request that was never ready wakes nobody.

**GitHub's stream, looked up on 2026-12-28.**
- *The version.* `gh event listen` came with **`gh` 2.105.0** (2026-11-17,
  its release notes), with the state, head, merge conflict, check suite
  and review events. The comment event came with 2.108.0. (The words "none
  of its versions before 2.108 can" in `xtask/src/tickets/hosted.rs` are
  wrong.)
- *The limit.* GitHub's page
  ([Using GitHub Event Streams](https://docs.github.com/en/integrations/how-tos/using-github-event-streams))
  gives each user token up to **100 active subscriptions**, one pull
  request each; one more is refused with 422, "Subscription limit
  exceeded". `gh`'s help gives no number, and it is a preview whose limits
  "may change", so Crew never counts on 100: it goes by the refusal.
- *What uses it up.* A subscription lives 24 hours, also after its pull
  request merged and its listener ended, and `gh` reuses one only for the
  same pull request and the same event types. Nick's account had 25 that
  afternoon, most for merged pull requests, #1170 of the engine twice. So
  the count is the pull requests opened in a day, not those open now. `gh
  event subscription delete <id>` frees one.
- *The account.* It is a preview behind a wait list: 403, "Event
  subscriptions are not enabled for this account". Nick's is enabled.
- *Attaching.* `gh` prints "Listening for events." on standard error each
  time the stream is attached, after its own reconnects too. That line is
  the moment to read the state.

**What a listener costs, measured on Nick's computer** that afternoon, six
`gh event listen` processes 1 to 5 minutes old: 42 to 45 MB resident, 62
to 65 MB private, 0.08 to 0.28 s of CPU since their start. So memory is the
cost, not CPU: ten are about 650 MB.

**Side by side:** after 0254, alone. 0256, 0257 and 0261 can start once it
has landed. 0236 (0.4.1) also touches `hosted.rs` and `watch.rs`.

## Nick input

None.

## Scope

**Touches:** `crates/shuyi-crew/src/hosted.rs`, `crates/shuyi-crew/src/listen.rs`, `crates/shuyi-crew/src/github.rs`, `crates/shuyi-crew/src/ready.rs`, `crates/shuyi-crew/src/watch.rs`, `crates/shuyi-crew/src/live.rs`, `crates/shuyi-crew/src/main.rs`, `crates/shuyi-crew/src/store.rs`, `crates/shuyi-crew/src/process.rs`, `crates/shuyi-crew/schemas/journal-event.v1.json`, `crates/shuyi-crew/tests/hosted.rs`, `crates/shuyi-crew/tests/ready.rs`, `crates/shuyi-crew/tests/watch.rs`, `docs/live-state.md`, `docs/shuyi-crew-ron.md`, `studio/skills/conduct/references/journal-events.md`, `changelog/0255.md`

**In:**
- **On by default.** `watch --until-event` listens on every project 0254
  reads by itself. `land.pr_wait`, where named, is used in place of Crew's
  listener, and the two never run for one pull request.
- **Which pull requests.** Those `hosted.rs` counts today (each item's last
  run, whatever its session's state), found on the host by its branch,
  whoever pushed it and however; and, where the pushed name differs from
  the local one, by a head that is the run's own tip. No journal event of
  `land` is needed. The list is read again at each look, so one opened a
  minute ago gets its listener without anyone asking, and one that ended
  loses it.
- **Crew's listener** (`listen.rs`): one `gh event listen --resource <url>
  --event <types> --follow --timeout 30m` per open pull request, for the
  four types Nick names. Where the project names `land.pr_ready`, whose
  verdict may hang on a review or a comment, those two types are added,
  the comment one from `gh` 2.108.0. The list's order is fixed, so `gh`
  reuses one subscription.
  - A line on standard output, whatever it says, means "look now". An
    event is never the fact itself, so one that arrives twice, late or out
    of order says nothing wrong.
  - A line on standard error saying it attached means "look now" too, at
    the first attach and after each reconnect, and so does every restart.
  - Any exit starts it again: exit 8, its time ran out, at once; another
    after 1, 5 and 30 s. The 30 minutes are for a listener whose watcher
    was killed: it ends by itself, and holds nothing.
- **What wakes the conductor**, each read from the host after the event
  and journaled before it is printed: merged and closed (their events as
  today), a conflict with the base, a failed check, and all checks
  finished. The last three are one new kind, `pull-request-changed`, with
  the pull request, the item, the **head commit**, and what changed. Once
  per head commit and change, across restarts and watchers.
  - *A failed check* wakes at the first one, with the others still
    running. *All finished* means every check of the head has ended and a
    second read 10 s later finds no other; at least one must exist. A
    check run again on the same commit may be told once more.
  - The commit is compared with the head read again right before the event
    is written. If it moved, nothing is written of the old one.
- **Quick.** The conductor is woken within 10 s of the event reaching the
  listener; for all checks finished, within 10 s of the second read that
  confirms it. The merge or close is told first. The other pull requests'
  verdicts (0185) are read once with it: one the host hasn't settled says
  so, and is told again, in a later wake, when it settles. The 90 s of
  waiting never delay a merge. A host that still says `open` right after
  is read again every 5 s for 90 s, as today (E2797).
- **Merges close together are one wake**: after the first news the watcher
  goes on looking until 3 s pass with nothing new, 10 s at most.
- **One watcher per clone.** It holds a file lock in the store while it
  lives, which the system lets go of when it dies, and keeps a small
  record beside it: its session's id, its last look, and for each pull
  request whether it is heard `live`, `polled` and why, or not at all. A
  second `watch --until-event` takes over: the first ends with one line
  saying that it did and that nothing is to be done. Taking over, not
  refusing, because a watcher left by a closed chat would else keep every
  later one out while waking nobody.
- **When it can't be live**, one plain line once per reason, in the
  watcher's output, in the journal and in the record:
  | Why | How Crew tells | Then |
  | --- | --- | --- |
  | no `gh` | it can't be started | polls `origin` with git: a merge is seen by its proof, not a close, a conflict or a check, and the line says so |
  | not signed in | `gh auth status` for `github.com` fails | the same |
  | `gh` too old | `gh --version` below 2.105.0, or `event listen` is an unknown command | polls the host; the line names `gh`'s update |
  | the account isn't enabled | 403 | polls the host |
  | the limit is reached | 422, "Subscription limit exceeded" | below |
  | the stream fails three times in a row | any other exit | polls that pull request |

  The poll is every 15 s, one `gh` call for all polled pull requests (240
  an hour of the 5,000 allowed). Every 10 minutes what failed is tried
  again, and going back to live is said once too.
- **Above the limit.** A listener that runs is never stopped for another,
  so the pull requests opened last are the ones polled, each named. Before
  that, Crew deletes its own subscriptions (the pull request of its
  project, its own list of types) whose pull request has ended, and tries
  once more. It also deletes one as its pull request ends, so a day of
  many merges doesn't fill the account. It never deletes another's.
- **At most 32 listeners at once**, about 2 GB: the memory above decides
  it, and it leaves two thirds of the account's 100 to other clones and
  sessions. The rest are polled and named, as above the limit.
- **The budget, idle, with ten open pull requests:** the watcher and its
  listeners together under 1% of one core over ten minutes, and at most
  70 MB private each listener. The watcher waits on its children's output
  and on a timer, not in a loop that wakes five times a second. No console
  window shows: on Windows every process it starts is started without one,
  by one function.

**Out (do not do):**
- Pull requests with no item: 0256. What `step`, `status` and the Stop
  hook say: 0257. A course of chats, where `--until-event` is refused:
  0258, and that refusal stays here.
- One process for many pull requests, or Crew's own client of the stream:
  `gh` takes one, and signs in by itself.
- A setting for the numbers above.

## Implementation steps

1. The lock and the record, with the take-over: 0257 reads them.
2. `listen.rs` over a stand-in `gh` that prints, reconnects, exits and
   refuses at a test's word.
3. The set of pull requests and the look after each signal.
4. The new event, the order of telling, the quiet time.
5. The fallbacks, each with its line; the subscriptions.
6. Measure, and write the numbers into the completion notes.

## Acceptance criteria

- [x] `a_project_with_no_land_pr_settings_still_gets_live_merges_on_github`
      (Nick's test): with no `land.pr_*` named, a merge ends the watcher
      with its `finish landed` journaled, well before `--every`.
- [x] `a_pull_request_pushed_with_plain_git_is_watched` (Nick's test): one
      pushed with `git push` and opened with no `land` call gets a
      listener, also when it opens after the watcher started.
- [x] `a_merge_before_the_listener_attaches_or_during_a_reconnect_is_still_reported`
      (Nick's test): both halves, with no event ever printed for it.
- [x] `a_killed_listener_is_restarted` (the first half of Nick's third
      test): its process is killed, a new one runs within 5 s, and a merge
      made in between is told.
- [x] A conflict, a failed check and all checks finished each wake once,
      naming the pull request; the same event twice wakes once; one suite
      finished with another running isn't "all finished" (a test each).
- [x] A push while the checks are read: nothing is told of the old commit
      (a test).
- [x] Three merges, each within 3 s of the one before, make one wake that
      names all three; a merge
      wakes within 10 s while another pull request stays unsettled (a test
      each).
- [x] Each row of the table: its line once, the poll in use, a merge still
      told, and the way back to live (a test each).
- [x] At the limit, Crew's subscriptions of ended pull requests are
      deleted, no other's is, and what stays refused is polled and named
      (a test on the stand-in; no subscription is opened on GitHub to try
      it).
- [x] A second watcher takes over, and the first says so and ends.
- [x] A test fails when a process of the watcher is started on Windows
      without the no-window flag. The completion notes have the measured
      CPU and memory with ten listeners, against the budget.
- [x] `land.pr_wait`, where named, is still what listens, and another host
      without it gets 0254's line.
- [x] The checks in `AGENTS.md` rule 9 pass. (Before the review, a
      `test-touched` run was stopped after 538 of 1,413 tests by one whose
      `git fetch` took over 10 s on a full computer; with the review's fixes
      and `main` merged, all 1,425 it chose passed here on 2026-12-30.)

## Tests required

- The named ones, in `tests/hosted.rs` and `tests/ready.rs`, on stand-ins.
- One real merge heard by a real course's watcher, with the seconds from
  GitHub's `mergedAt` to the wake, in the completion notes.

**Estimated size:** the largest of the eight, about 1,000 lines of code and
more of tests.

## Completion notes

**Done:**
- `listen.rs` keeps the listeners and their subscriptions; `hosted.rs` reads
  GitHub after each signal and writes what changed; `store.rs` has the
  watcher's lock, its record (`watcher.json`) and the take-over.
- Two new journal kinds: `pull-request-changed` wakes the conductor;
  `watching` holds each line that live watching stopped or is back, so a
  later watcher doesn't say it again. It wakes nobody.
- A listener ends with its watcher by a Windows job of its own, elsewhere by
  a small `sh` beside it that a closed pipe wakes. The 30 minutes are only
  the last resort.
- Every process of Shuyi Crew, not only the watcher's, starts through
  `process::command`; `every_process_is_started_without_a_window` holds it.
- Where the project names `land.pr_state` and no `land.pr_wait`, nothing
  listens, as before: only the timed read.
- "All checks finished" isn't a line of its own where the same wake says the
  pull request is `ready`.
- In `watch --until-event` a base that moved, or a merge, no longer waits for
  the host to settle; `watch --now` still does.

**Measured on Nick's computer, 2026-12-28** (a debug build, `gh` 2.108.0,
two real listeners on #227 and #230 for ten minutes; ten real ones would
have needed eight more of the account's subscriptions, so ten is reckoned
from two):

| | Measured | Ten listeners | Budget |
|---|---|---|---|
| private memory, a listener | 63 to 65 MB | the same each | 70 MB |
| CPU, a listener, ten minutes | 0.00 and 0.06 s | 0.6 s at most | |
| CPU, the watcher's own process, ten minutes | 1.6 s (2.7 MB) | about the same | |
| those together | 0.27% of a core | about 0.4% | 1% |

The pass every 60 s starts `git` and `gh` 48 times a minute, which those rows
leave out. With every process counted, two runs cost 2.7% of a core, over the
budget; without that pass (`--every 600`) 0.03%, and no process at all. Most
of it is the older merge of every pair of branches: 0264.

**Tried for real**, read-only, in a scratch clone with no `land.pr_*`, on #227
and #230: both listeners attached within seconds of the start, one wake named
both pull requests' finished checks and #230's failed one, and a watcher that
was stopped took both listeners with it.

While a check of an open pull request runs, GitHub is read every 15 s, as it
sends no event for a single check: with that, about 78 processes and 2.7 s of
CPU a minute, 4.5% of a core, on 2026-12-30 while other work filled the
computer.

**Found by the pull request's own CI and by the trial, and fixed:**
- A listener that attached and whose pull request ended between two passes was
  dropped before its subscription was noted, so nothing deleted it. Guard:
  `a_merge_before_the_listener_attaches_or_during_a_reconnect_is_still_reported`.
- A watcher that ended while its listener still attached left that
  subscription unnoted, and the next one took it for another's. Guard:
  `a_subscription_made_as_its_watcher_ends_is_still_deleted`.
- CodeRabbit's review of the pull request: with git alone, a run still at the
  commit it started at landed with another's merge; a merge into another
  branch than main counted as a landing; with no run left and a retry due, the
  watcher looked again without a wait; and five smaller ones about reads and
  subscriptions that fail or hang. Guard: a test each, `tests/hosted.rs` and
  the unit tests of `merged.rs`, `github.rs` and `listen.rs`.
- What was found could wait for a call that hangs, up to a minute each. While
  something waits to be told, one deadline is now shared by every process
  waited for (`deadline::share`, 10 s to gather, 15 s for the ready lines),
  finishing a landing excepted, and what was cut short is never believed.
  Guard: `no_child_is_waited_for_without_a_deadline` refuses a wait past
  it, `a_shared_deadline_ends_every_call_that_hangs` hangs each kind in turn,
  and `a_remote_that_hangs_holds_up_nothing_already_found`.
- A failed check was told only at the timed pass. Guard:
  `a_check_that_fails_while_others_run_is_told_with_no_event`.

**One real merge heard**, 2026-12-30, #230, by a watcher in that scratch clone
(not the running course's own): GitHub's `mergedAt` 07:14:56 UTC, the event
here 07:14:58, the wake 07:15:05, so 9 s, with the computer's CPU full. The
watcher then deleted #230's subscription itself. "All checks finished" took
29 s from its event that day, 10 of them the wait that no other check begins;
an earlier one took 76 s, with the event 0.5 s after the check ended: on a
full computer the timed pass holds the rest up (0264).

Touched beyond **Touches**: `merged.rs` (a merge proven with git alone, and by
a head commit), `scope.rs`, the files whose processes now start through
`process::command` (`deadline.rs`, `detach.rs`, `git.rs`, `handoff.rs`,
`others.rs`, `pinned.rs`, `run.rs`, `share.rs`) and the tests'
`on_github/mod.rs`.

Follow-ups: 0264 (the watcher's timed pass costs next to nothing while nothing
changed), 0266 (a remote that hangs in the step before a wake).
