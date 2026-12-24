---
id: "0185"
title: "One command says in one line whether a run's pull request can be merged (ready, waiting on what, or needs what fix), the conductor says a PR is ready only on that verdict, taken right before saying it, and each time any pull request merges or closes it is woken with one line for every other open one of the course, still ready or not and why, without being asked"
type: bug
milestone: "0.3.1"
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: done
blocked_by: []
nick_input: none
completed: 2026-12-24
---

# 0185 — One line says whether a run's PR can merge

## Context

2026-12-21: the conductor told Nick that PR #140 was ready to merge
(all checks green, mergeable) while its worker was still running.
Minutes later the worker asked for a CodeRabbit review, which showed
as a pending commit status, and the conductor went on asking Nick to
merge. Nick had to correct it:

> 140 is waiting for a coderabbit review

> we should ensure this info is surfaced to u in a context minimal way
> just so I don't manually have to correct u again.....

He had also said that memory is not a guardrail: it must be built in.
"Ready" was the conductor's own reading of the checks, taken once, and
nothing told it that the answer had changed.

**2026-12-23, the other half: nobody says "still ready".** The
conductor told Nick that #161 and #159 could merge in either order. He
merged #161. Nothing read #159 again, and the conductor said nothing
until he asked:

> 161 merged, why arent u telling me if 159 can be merged safely after

It promised to remember, and he answered:

> I thought this was an enforced rule with github event streams, not
> some flaky memory that gets wiped with compaction

A wake only when a verdict flips would have stayed silent here too:
#159 was ready before and after. So a merge or a close is itself the
event, and every other open pull request of the course is answered for,
by Shuyi Crew. A promise in the chat, or a sentence in a skill alone, is
not the fix (`AGENTS.md` rule 14).

**An answer can come too early.** Earlier that day a listener woke 1 s
after #158 merged, GitHub still answered `OPEN`, and the listener slept
again: the merge went unheard for six minutes. The same holds for
mergeability, which GitHub works out in the background after the base
moves: until then it says `UNKNOWN`, and may still give the answer for
the old base. A pull request's `baseRefOid` doesn't tell which: read on
2026-12-23, #157's was not `main`'s tip.

**Do checks that ran before the new base count?** Yes: `ready`, with the
line saying so. This repository's ruleset doesn't ask for an up-to-date
branch, and running every open pull request's checks again at each merge
would make the user wait after each one, against Nick's rule that the
faster way wins where the merge is clean. A clean merge can still break
`main`, so the line never hides it. Where the host does ask for an
up-to-date branch, it is not ready until the branch takes the base in.

**Builds on.** 0131 defines `land.pr_ready`, the project's command that
answers `ready`, `pending` or `not-ready` with a reason. This ticket
uses the same command, not a second one, and adds what only Shuyi Crew
knows (the run's worker) and a way to ask without merging: the user
merges here, and `land.merge` is off by default. It doesn't wait for
0131 (a feature, for 0.4.0), and 0131 doesn't wait for it. Whichever lands first adds the field; the second reuses it, and once
both are in, `land`'s merge step merges only on this verdict's `ready`.
0132 has this repository's `pr_ready` command in its Scope too, and the
same rule holds. 0122 (landed) bounds what reaches the conductor, and
0134's watcher hears merges, not a check or a review changing on an
open pull request.

**0134's listener can feed this too.** Its `land.pr_wait` runs
`gh event listen` on each open pull request, and its exit only says
"look now". The same command can listen for more (its help, gh 2.108.0,
read 2026-12-21): merged, closed, draft or ready
(`pull_request.state.changed`), a push (`head.changed`), a conflict
(`merge_conflict`), a finished check suite
(`check_suite.status.changed`), a review (`review.submitted`) and a
comment (`comment.created`). It has no event for a commit status, which
is how CodeRabbit reports, for a check that starts, or for a review
thread being resolved. So the listener makes a change heard sooner, and
the timed read stays for the rest. 0134 is no blocker: without it the
timed read alone does the job, and whichever lands second joins the two.
Reading a state that hasn't changed yet again for about 90 s after an
event, before the listener sleeps, is 0134's: a journal `problem`
already carries it there. The settling below is this ticket's own.

## Nick input

None.

## Scope

**Touches:** `crates/shuyi-crew/src/ready.rs`, `crates/shuyi-crew/src/main.rs`, `crates/shuyi-crew/src/config.rs`, `crates/shuyi-crew/src/watch.rs`, `crates/shuyi-crew/src/others.rs`, `crates/shuyi-crew/src/store.rs`, `crates/shuyi-crew/src/step.rs`, `crates/shuyi-crew/src/status.rs`, `crates/shuyi-crew/src/prose.rs`, `crates/shuyi-crew-plan/src/status.rs`, `crates/shuyi-crew/schemas/journal-event.v1.json`, `crates/shuyi-crew/schemas/step.v1.json`, `crates/shuyi-crew/schemas/status.v1.json`, `crates/shuyi-crew/tests/ready.rs`, `crates/shuyi-crew/tests/watch.rs`, `crates/shuyi-crew/tests/conduct.rs`, `crates/shuyi-crew/tests/status.rs`, `xtask/src/tickets.rs`, `xtask/src/tickets/ready.rs`, `xtask/src/tickets/wait.rs`, `shuyi-crew.ron`, `docs/shuyi-crew-ron.md`, `docs/land.md`, `docs/status.md`, `docs/live-state.md`, `studio/skills/conduct/SKILL.md`, `studio/skills/conduct/references/journal-events.md`, `xtask/tests/skills.rs`

**In:**
- **`land.pr_ready`** (0131's field, `{branch}`): one word on the first
  line, `ready`, `pending` or `not-ready`, then a reason (after `ready`,
  a note to pass on, or nothing). The verdict is only ever the
  project's command's (`AGENTS.md` rule 4).
- **`shuyi-crew pr <item>`** prints one line, at most 300 bytes: the
  item, the pull request and `ready` (with the command's note, if any),
  `waiting: <on what>` (`pending`)
  or `needs a fix: <what>` (`not-ready`). It reads the host afresh at
  each call. A run whose worker is still active, or has not handed
  back (the journal), is `waiting: its worker`, whatever the command
  says. No command named, a failed or timed-out command, or an answer
  it can't read is never `ready`: `waiting`, saying why.
- **This repository's command** (`cargo xtask tickets`, over `gh`).
  `ready` only when all of these hold: the pull request is open, not a
  draft and has no conflict; every check run and every **commit
  status** (CodeRabbit reports as one) has succeeded or was skipped,
  and at least one has reported; every `@coderabbitai review` asked for
  has its review delivered (the request counts before any status
  shows); and no review thread is unresolved. A failed check or
  status, a conflict or an unresolved thread is `not-ready`; a pending
  one, a draft or an undelivered review is `pending`.
- **Read against the base as it is now.** `UNKNOWN` mergeability is
  `pending`, never `ready`. So is a mergeable answer the host worked out
  for an older base: the command compares the first parent of the pull
  request's test merge commit (GraphQL `potentialMergeCommit`) with the
  base's tip on `origin`, and never trusts `baseRefOid`. The
  implementer checks on a real merge that this parent follows the base,
  and writes in the completion notes what was seen; if it doesn't, the
  command needs another proof, not a guess.
- **Checks from before the base moved** count: `ready`, with the note
  `no conflict; its checks ran before #161 merged and did not run
  again` (past two such merges, the newest and a count). Where the host
  asks for an up-to-date branch (`BEHIND`), it is `not-ready`: `take in
  the base`.
- **Any merge or close into the base is answered for, unasked.** When a
  pull request into the base merges or closes, whoever's it is (the
  course's, another session's, another clone's, a person's), the watcher
  reads the verdict of every other open pull request of the course
  afresh and always wakes the conductor, with a head line (`#161
  merged`) and one line per pull request, `pr`'s own: still ready, or
  not ready and why. With no other one open, it adds nothing and wakes
  nobody for this.
  - **How it hears:** at each timed read, from the base's tip on
    `origin` and the ended pull requests `others.rs` already lists,
    kept to those into the base; sooner for the course's own, from
    0134's listener. A base that moved with no pull request known (a
    direct push, or a host that can't be listed) counts too, and the
    head line says `the base moved`.
  - **It waits for the host to settle:** a verdict that is `waiting`
    only on mergeability is read again every few seconds for up to 90 s,
    no store lock held. Still unsettled then, its line says so
    (`waiting: the host hasn't worked out yet whether it merges`), and
    its settled answer, ready or not, wakes the conductor once more.
    Another merge meanwhile starts the reads again on the new base, and
    one report names both.
  - **It outlives the watcher:** the report is one journal event (the
    base's tip, what merged or closed, the lines), written before it is
    printed, of a kind that `watch --until-event --after E<n>` ends on.
    A watcher that starts and finds the base or the ended pull requests
    past the last such event reports at once. Two watchers write one
    event.
- **`step` and `status` say it again, each time.** Both print the open
  course pull requests' verdicts, read afresh, one line each, in prose
  and JSON, so the first call after a compaction or a restart has them
  and none needs to know that it is the first. The reads run side by
  side under one deadline; one that runs out is `waiting`, saying so.
  `status`'s budget never cuts these lines before the wave's. On a
  merge's wake they are printed once, under the head line, not again by
  the watcher's step. `status --pane` stays the store's alone.
- **The change is heard.** `watch --until-event` reads the verdict of
  each course item's open pull request every `--every` seconds, holding
  no store lock while the command runs. When it goes from ready to not
  ready, or back, it prints that one line and wakes the conductor. A
  change that stays on the not-ready side wakes nobody, but for the
  settled answer above.
- **Sooner, with 0134's listener.** Where the project names
  `land.pr_wait`, each of its exits also makes the watcher read the
  verdict at once, by the one listener 0134 runs per pull request, never
  a second one (GitHub limits an account's subscriptions). This
  repository's command then listens for the six event types above. The
  timed read goes on beside it, and is all there is without
  `land.pr_wait` or when the listener fails. If this ticket lands before
  0134, 0134's session adds this.
- **The conduct skill:** the conductor tells the user a pull request is
  ready only on `shuyi-crew pr <item>` saying `ready`, run in the same
  turn right before the message, never from checks, comments or reviews
  it read itself, or from an earlier answer. When the verdict turns
  back, it withdraws the ask in one line. On a merge's or a close's
  lines it tells the user each one **in the same turn**, "still ready"
  too, without being asked: those lines are a fresh verdict, so it runs
  no `pr` for them. After a compaction or a restart it does the same
  with the lines of its first `status` or `step`. For old checks it
  says, in plain words: "#159 can still be merged: no conflict with
  #161. Its checks ran before #161 and did not run again." This joins
  the four things of *Silent unless it is the user's*, and
  `journal-events.md` gains the event's row.

**Out (do not do):**
- Merging: 0131, 0132.
- The review level that decides which green pull requests need the
  user: 0054.
- The listener itself, and what a merge or a close does: 0134.
- Requesting, retrying or answering a review.
- Running a pull request's checks again, or taking the base into its
  branch, because another merged.

## Implementation steps

1. `config.rs` and `ready.rs`: the field, the verdict, `pr`.
2. This repository's command and profile.
3. The watcher's read and its line on a change; the read on the
   listener's exit, if 0134 is in.
4. The journal event, then the watcher's report on a merge or a close
   with its settling; the event first, as the restart relies on it.
5. The lines in `step` and `status`.
6. The skill and docs.

## Acceptance criteria

- [x] `shuyi-crew pr` never says `ready` with any of these open, each
      saying what: a failed check run, a failed commit status, a
      pending check run, a pending commit status, a review asked for
      and not delivered, an unresolved review thread, a draft, a
      conflict, no check reported yet, a worker still active, a worker
      that has not handed back, a command that failed (a test each).
- [x] With all of them closed it says `ready`.
- [x] The 2026-12-21 case as one test: green and handed back says
      `ready`; a review is then asked for, with no status showing yet,
      and the next call says `waiting`, as does the call with the
      status pending; the watcher prints one line for the change.
- [x] The line is at most 300 bytes; with no merge, close or move of
      the base, the watcher adds one line per change between ready and
      not ready and none otherwise.
- [x] **The 2026-12-23 case as one test:** two ready pull requests of
      the course, one merges, the other's verdict stays `ready`: the
      watcher ends by itself with the head line and `ready` for the
      other, and no other command is run.
- [x] The same when what merged is no item of the course, when a pull
      request closes unmerged, and when the base moves with none known
      (a test each); with no other course pull request open, no wake.
- [x] A pull request that now conflicts is reported as `needs a fix`,
      naming the conflict, beside one that is still ready: one line each.
- [x] A verdict read while mergeability is `UNKNOWN`, or worked out for
      the older base, is never `ready`. One that settles within 90 s is
      reported once, settled; one that doesn't is reported as `waiting`,
      and its settled answer wakes once more, also when it is not ready
      (a test each, on a fake clock).
- [x] Two merges close together give one report, on the newer base,
      naming both.
- [x] **A conductor restarted between the merge and the report:** the
      watcher is stopped after the merge, before it printed. The first
      `status`, and the first `step`, each print the other pull
      request's fresh verdict; a new watcher reports the merge at once;
      and a report journaled but never printed is printed by the next
      `watch --until-event --after E<n>` (a test each). Two watchers
      write one event.
- [x] Checks older than the base's tip, with no conflict, give `ready`
      with the note naming the merge; with checks run since, no note;
      where the host says `BEHIND`, `needs a fix` (a test each).
- [x] No store lock is held while the verdicts are read or settle.
- [ ] ~~With 0134 in: an exit of a fake `land.pr_wait` makes the watcher
      read the verdict before the next `--every`, with one listener per
      pull request; a change the listener never reports is still heard at
      the next timed read.~~ (not done: moved to 0134, which isn't in)
- [x] The conduct skill says the rules above, the relay in the same
      turn and the first call after a compaction among them;
      `xtask/tests/skills.rs` pins each.
- [x] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- `crates/shuyi-crew/tests/ready.rs`: the worker cases and the word
  mapping, with a stand-in command.
- `xtask`: this repository's command with a fake `gh`, one case each,
  `UNKNOWN`, an older base's answer, old checks and `BEHIND` included.
- `crates/shuyi-crew/tests/watch.rs`: ready to not ready and back, and
  the first incident; the second one; a merge off the course; a close; a
  moved base; the settling, in time and late; two merges; a watcher
  started after the merge; two watchers.
- `crates/shuyi-crew/tests/conduct.rs` and `status.rs`: the restart
  between the merge and the report, by `step` and by `status`; the
  lines under `status`'s smallest budget.

## Completion notes

Done as the Scope says: `land.pr_ready`, `shuyi-crew pr <item>`, this
repository's `cargo xtask tickets pr-ready <branch>`, the watcher's
`pull-requests` event, the lines in `step` and `status`, and the skill.

What a reader wouldn't expect:

- **A second line, `settling`**, in `land.pr_ready`'s answer: Shuyi Crew
  can't tell from a reason that a `pending` waits only on the host.
- **Naming `land.pr_ready` turns all of it on.** A project without it gets
  no lines, no event and no new wake.
- **Git settles a conflict, not GitHub.** On 2026-12-23 GitHub called #165
  a conflict twice when git merged it cleanly, so an answer of GitHub's
  that isn't for the base's tip, or is `CONFLICTING`, is checked by a
  merge in memory: a conflict is a fix at once, a clean merge `settling`.
- **A review refused at CodeRabbit's limit counts as answered**, since
  `AGENTS.md` rule 10 forbids asking again, also after a push writes
  "skipped" over that word (seen on this pull request). A skipped CodeRabbit check
  alone is not "a check reported": it shows before the code's own.
- **The first `ready` of a pull request wakes the conductor too**: one
  never seen counts as not ready.
- **The first look journals an event with no line**, which wakes nobody,
  so the next watcher has a base to compare with.
- The pull requests' lines have a bound of their own beside the step's
  prose, so launches never push them out.
- The integration tests are all in `tests/ready.rs`, on one fixture with a
  stand-in `gh` (`SHUYI_CREW_GH`); the settling is tested on a fake clock
  in `src/ready.rs`.

**What the test merge follows.** On 2026-12-24, with `main` at
`ddde643e`, the open #172 and #173 both had a test merge commit whose
first parent was `ddde643e`. No pull request merged while this was
worked, so the parent moving after a real merge is not seen yet. If it
didn't move, the verdict would stay `settling`: a false wait, never a
false `ready`.

Follow-ups: 0134 (its listener makes the verdicts read sooner: the
criterion is there now).

Guard: `a_merge_ends_the_watcher_with_a_line_for_the_other_pull_request`
and `a_restart_between_the_merge_and_the_report_loses_nothing`
(`crates/shuyi-crew/tests/ready.rs`), `a_review_asked_for_is_waited_for_until_it_is_delivered`
(`xtask/src/tickets/ready.rs`), and the skill's phrases in
`xtask/tests/skills.rs`.
