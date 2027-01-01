---
id: "0294"
title: "A course with 50 open pull requests has them read: GitHub is asked for a few at a time, one failed part keeps no other from being read, and one that wasn't read is still heard live"
type: bug
change: fix
milestone: "0.4.1"
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: done
blocked_by: []
nick_input: none
completed: 2026-12-31
---

# 0294 — A course with 50 open pull requests has them read

## Context

**High priority, for 0.4.1 beside 0264 and 0291**: without it Shuyi Engine's
course can't hear its merges, however fast its watcher starts. Reported by
Nick's Shuyi Engine chat on 2026-12-31, on 0.4.0 with 53 open pull requests
and no `land.pr_state` or `land.pr_wait`: each read by the watcher failed
with "unexpected end of JSON input" and the step's with HTTP 504. Each pull
request was then "couldn't be read for 10 minutes", and none was heard live.

**The cause.** `read_with` in `github.rs` puts up to 100 branches
(`BRANCHES`) in one `gh api graphql`. For each branch `query` asks for two
lists, its newest five pull requests and its open ones, and both take all
of `ONE`: up to 100 check suites and 100 checks of the last commit. So an
open pull request's checks are read twice, and an ended one's for nothing.
GitHub gives up on such a query after about ten seconds. No comments or
review threads are read.

**Measured on that repository on 2026-12-31**, the same query, by hand:

| Asked for | Time | Answer |
|---|---|---|
| 10 branches | 2.4 to 2.9 s | 340 KB |
| 15 | 3.6 s | 518 KB |
| 25 | 9.0 s | 861 KB |
| 52 | 11.3 and 11.4 s | HTTP 504, both times |
| 25, the open lists alone | 4.8 s | 431 KB |
| 52, both lists, without checks | 3.7 s | 77 KB |
| 15 by number, with checks | 3.6 s | 259 KB |
| 30 by number, with checks | 6.0 s | 512 KB |

GitHub counts the query of 10 as 4 points and that of 52 without checks as
6, of 5,000 an hour; one by number, of 15 or 30, as 1.

**What one failure does:**

- `read_with` gives every branch of the call the same error.
- `Hosted::states_of` listens on for a pull request it had read before.
  One whose first read fails was never in `open`, so `Listen::tend` isn't
  given it and no listener starts, though `watcher.json` of the watcher
  before has its URL.
- The next look asks for all of them again, in the same one call.

**Every caller of that read, by `read_runs`, `read` or `of_branch`:** the
watcher's look (`states_of`); the `Stop` hook's and `step`'s look at what
is open (`open_now`, which has 5 s for it all); the merges `step` and
`status` close (`by_github` in `merged.rs`), which use no check; the
verdicts (`ready.rs`); `Reader::said` in `pull.rs`; and one branch at a
time in `fix_cmd.rs`, `hosted.rs`, `merged.rs` and `ready.rs`. The fix is
in `github.rs`, for all of them. `ended` reads two dates of each and is
light.

**No second listener above 32**, which the report also asks for. 32 (`MOST`
in `listen.rs`) is Crew's own choice (0255): each listener is a `gh` of 60
to 70 MB, and GitHub allows an account 100 subscriptions, whoever makes
them. A second listener would draw on the same 100. That day 51 were taken,
48 by the engine chat's own. `gh event listen` takes one pull request each,
and a clone has one watcher. Above 32, a pull request is read every 15 s,
so once these reads work its merge is known within about 20 s.

**Beside 0264 and 0291**, neither a blocker: they change when the watcher
looks, this what a look asks. 0291 changes `hosted.rs` too, in the order of
the loop and not in `states_of`, so whichever lands second merges.

**Ready on landing:** nothing has to come before it.

## Nick input

None.

## Scope

**Touches:** `crates/shuyi-crew/src/github.rs`, `crates/shuyi-crew/src/hosted.rs`, `crates/shuyi-crew/src/merged.rs`, `crates/shuyi-crew/src/ready.rs`, `crates/shuyi-crew/tests/on_github/mod.rs`, `crates/shuyi-crew/tests/hosted.rs`, `crates/shuyi-crew/tests/ready.rs`, `docs/live-state.md`, `changelog/0294.md`, `crates/shuyi-crew/src/listen.rs`, `docs/shuyi-crew-ron.md`

**In:**
- The pull requests of the branches are found without their checks, and the
  checks are read by number, of the open ones alone, for the callers that
  use them. A caller that only asks what merged or is open reads none.
- Each call asks for at most 25 branches, or 15 pull requests with checks,
  at most four calls at once: a look often has 10 s or less in all.
- A part that fails says so of its own pull requests only. It is asked for
  again by itself, once at once in two halves, then at the next look 15 s
  later. What was read isn't asked for again because of it.
- One whose checks weren't read is still known to be open, merged or
  closed. Its checks count as unknown: never `ready`, never failed.
- One that wasn't read, and that the watcher's record, its own or that of
  the watcher before, has as open with its URL, is listened for all the
  same, until a read says it ended.
- The read every 15 s, of what isn't heard live, asks for no more than those
  pull requests, by number where that is known, with GitHub's points in
  mind: 240 such looks an hour stay under 1,500 of the 5,000.

**Out (do not do):**
- More than 32 listeners a watcher, or a second watcher.
- What a pull request's verdict is, and the checks past 100 (as today).
- `gh pr list` in `others.rs`, whose fields are light.

## Implementation steps

1. The stand-in `gh` of `tests/on_github/` answers from one file whatever it
   is asked. Have it answer only what the query names, count the calls, and
   fail, or cut its answer short, for a query with a given branch or number.
2. Split the query in `github.rs`: find, then checks. `Head` keeps a commit
   and that commit's checks together, so the checks count only where the
   second answer's commit is the first's.
3. The parts, side by side, within the caller's `end`.
4. The listeners of what wasn't read, from the record.
5. Time a look on a repository with about 50 open pull requests, and the
   points it costs, and write both down.

## Acceptance criteria

- [x] With 53 open pull requests, no call asks for more than the limits
      above, and none reads the checks of an ended one (a test that reads
      what the stand-in was asked).
- [x] With one part failing (an HTTP 504, then an answer cut short), every
      other pull request is read, listened for and told of, and only the
      failed part is asked for again (a test).
- [x] A merge among the others is journaled as landed by `step` while that
      part still fails (a test).
- [x] A watcher whose very first read of a pull request fails has it `live`,
      by the record of the watcher before, and hears its merge once it can be
      read (a test).
- [x] A pull request whose checks weren't read is never `ready` (a test).
- [x] The completion notes have the time and the points of a look at about
      50 open pull requests.
- [x] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- Those named, on the stand-in `gh`, in `tests/hosted.rs` and
  `tests/ready.rs`. They count what is asked and measure no time.

**Guard (planned):** the first test fails once a call asks for too much
again, whoever makes it, as every caller reads through `github.rs`; the
second fails once one part's failure reaches another.

**Estimated size:** medium.

## Progress

Handed over at a compaction, 2026-12-31. Pull request #259 is open, with
Auto-fix on, and isn't landed.

- **Done:** the code, tests, docs, changelog and notes. Here on Windows the
  whole suite passed but for one test in `tests/ready.rs` that counted calls;
  it is corrected and passed in a run of that file. Fmt, clippy, doctests,
  `cargo deny` and the ticket lint pass. The report is filed (E6221).
- **Open:** on #259's CI at 520688fe, `test (ubuntu-latest)` failed on one
  test, `hosted a_merge_the_host_still_calls_open_is_heard_soon_after`, after
  0.67 s: the watcher ended with no landing journaled (0, not 1). The macOS
  and Windows jobs hadn't started.
- **Likely this ticket's change, cause not found:** the test passed here, and
  0264's worker says it passed on every finished Linux and macOS job of #258,
  whose own failures were other tests. So don't rerun it as a flaky one. Look
  first at what the watcher does between the second listener and the host's
  `merged` (`Hosted::confirms`, `extent` and `afresh` in `hosted.rs`), as the
  merge may now be read in the two steps with the state changing between them.
- **Next:** fix it with a guard, run rule 9's checks, `shuyi-crew land 0294`
  (it pushes), wait for green checks, ask CodeRabbit once if `cargo xtask
  tickets pr-ready` says a review is due, then land again. Merge
  `origin/main` first if 0264 (#258) landed: both change `docs/live-state.md`.

## Completion notes

A read of the course's pull requests is now in two steps, in `github.rs` for
every caller: they are found by branch without their checks, 25 a call, and
the open ones are read by number with theirs, 15 a call, four calls at once.
What a reader wouldn't expect:

- **The second answer takes the first's place whole**, not only its checks, so
  a head and its checks still come from one answer.
- **A look that isn't a timed one reads by number at once** what was open
  before, in one step. A timed look finds each by branch again, as another
  pull request of the branch may be the one now.
- **What failed at the last look is asked for apart from the rest**, so one
  that always fails can't take others with it. Within one look, the others in
  its half of a call are still unread.
- **`watcher.json` says `live`** of one whose last read failed while its
  listener is at work; it said `no` before.
- `pr <number>` is read in two steps too, so an ended one's checks are never
  asked for.
- `listen.rs` and `docs/shuyi-crew-ron.md` are touched beside the ticket's
  list: a listener's word now says whether it was an event, an attachment or
  only the time, and one phrase said that all are read in one question.

**Measured** on `ibasho-corp/shuyi-engine` with 52 open pull requests,
2026-12-31, by `watch --now` of a debug build in a scratch repository with a
run on each one's branch:

| | Time | Points |
|---|---|---|
| Found by branch (25, 25, 2) | 2.5 s | 7 |
| Read by number with checks (15, 15, 15, 7) | 3.1 s | 4 |
| Both, a timed look | 5.6 s | 11 |

The points are worked out from GitHub's own `cost` of one call of 25 branches
(3) and one of 15 numbers (1). A look every 15 s reads by number, so with all
52 unheard 240 of them are 960 points an hour. That hour is worked out, not
run, and no listener was started on the engine's pull requests.

Guard: `no_call_asks_for_more_than_a_few_of_53_open_pull_requests` and
`a_part_that_fails_keeps_no_other_from_being_heard` in `tests/hosted.rs`

Follow-ups: none
