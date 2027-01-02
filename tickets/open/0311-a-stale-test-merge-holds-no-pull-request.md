---
id: "0311"
title: "A green pull request is called ready after another one merges, though GitHub keeps its test merge on the base of before: git's own merge decides, and one that waits on GitHub for 10 minutes is said as a problem"
type: bug
change: fix
milestone: "0.4.2"
model: opus-5.6 / gpt-6.1-sol
effort: high
status: todo
blocked_by: []
nick_input: none
completed:
---

# 0311 — A stale test merge holds no pull request

## Context

Seen on 2027-01-02. #270 merged at 01:05:07Z and moved `main` from
`9f702655` to `afaced62`. #269 was green and `ready` before. From then on
`shuyi-crew step` said of it "waiting: the host hasn't worked out yet whether
it merges", and `cargo xtask tickets pr-ready` said `pending` and `settling`.
So `land` may not merge such a pull request, and the user isn't told that it
is theirs to merge.

**The cause.** Both judges believe GitHub's `MERGEABLE` only when the parents
of the pull request's test merge commit (`potentialMergeCommit`) are the base's
tip and the head: `is_current` in `xtask/src/tickets/ready.rs`, and `fresh` in
`merges` of `crates/shuyi-crew/src/github.rs`. Otherwise git merges the two in
memory, and a **clean** merge still counts only as "not worked out yet". GitHub
doesn't always make a new test merge when the base moves, so the wait has no
end. 0185 named this risk in its completion notes ("If it didn't move, the
verdict would stay `settling`") and had not seen a merge.

It isn't `baseRefOid`: neither judge reads it. It is as old, though.

**Read on GitHub, read-only, 2027-01-02 at 01:38Z**, 33 minutes after the merge:

| | #269 | #271 |
|---|---|---|
| `mergeable`, `mergeStateStatus` | `MERGEABLE`, `CLEAN` | `MERGEABLE`, `UNSTABLE` |
| `baseRef.target` | `afaced62` | `afaced62` |
| test merge made at | 00:11:21Z | 00:54:40Z |
| its first parent | `9f702655` | `9f702655` |
| `git merge-tree` with `afaced62` | clean | clean |

Both test merges were made within seconds of CI starting on the last push, and
not since, though both were read many times over REST and GraphQL. `UNKNOWN`
was not seen: GitHub didn't say that it had anything to work out.
#271's line names its worker, at work, first; its state underneath is the same.

**Did it settle after other merges?** The journal's `pull-requests` events:

- Once, surely: #217 merged on 2026-12-27 at 18:38:26Z, and 19 s later (E4813)
  #216, not pushed since 05:50Z, was past this check ("take in the base" is
  said only of a `ready`). So GitHub does remake it sometimes.
- Of the lines journaled as `settling` since (#231, #227, #235, #246, #268 and
  #269), none is followed by a settled verdict of the same head on the same
  base. Each ended with a push (#231 in E5471, #227 in E5632, #269 in E6694) or
  with its merge (#235, #246, #268). #268 merged 58 minutes after #255, with no
  settled line between.
- #267 and #253 tell nothing: #255's line named its worker, and it was pushed
  two minutes later (`ba990125`). #268 had not been opened.

Others report the same: a test merge not remade for over an hour on 2026-11-18
([shubhodeep1/coding-workflows#9727](https://github.com/shubhodeep1/coding-workflows/pull/9727)),
and one that only closing and reopening renewed, not reading it
([frostney/known-good-route#317](https://github.com/frostney/known-good-route/issues/317)).
When GitHub remakes one isn't known, and nothing here may rest on it.

**Why nobody was told.** A line that waits only on the host is read again for
90 s (`SETTLE`), then journaled once as `waiting`. Nothing says later that it
never ended. 0263 has such a bound, of 10 minutes, for a read that fails
(`unread_since`, `UNREAD_LONG`); this wait has none.

**Decided: git's answer stands in.** When GitHub's test merge isn't for the
base's tip, a clean `git merge-tree` of that tip and the head, both read from
`origin`, means that it merges. That is the question GitHub was asked, and git
is believed for a conflict already. It is safe:

- `land.merge` has `--match-head-commit`, and GitHub does its own merge then: a
  conflict or a rule git can't see is refused, never merged wrongly;
- a merge that changed what the checks rest on still sends the item round
  again (`on_the_base`, 0212), which looks at every `ready`. Until now a stale
  test merge kept it from being asked.

**What is still waited for:** `mergeable` or `mergeStateStatus` `UNKNOWN` (GitHub
says itself that it isn't done), a `CONFLICTING` where git merges cleanly (seen
on 2026-12-23, 0185), a word not known here, and a branch or a check list that
GitHub has yet to catch up with. These are what the bound is for.

**Beside 0297 and 0298**, which change `ready.rs` too: neither is a blocker.
0297 has `step` land what is `ready`, so it needs this to work after a merge.

**Ready on landing:** nothing has to come before it.

`effort: high`: it widens what `land` merges with no person in between.

## Nick input

None.

## Scope

**Touches:** `xtask/src/tickets/ready.rs`, `crates/shuyi-crew/src/github.rs`, `crates/shuyi-crew/src/rerun.rs`, `crates/shuyi-crew/src/ready.rs`, `crates/shuyi-crew/src/hosted.rs`, `crates/shuyi-crew/tests/ready.rs`, `crates/shuyi-crew/tests/hosted.rs`, `docs/shuyi-crew-ron.md`, `docs/live-state.md`, `changelog/0311.md`

**In:**
- **Both judges, one rule.** An open pull request whose `mergeable` is
  `MERGEABLE`, whose test merge is missing or has another base than the tip,
  and which git merges cleanly onto the tip, counts as one that merges. The
  rest of the verdict is as for a fresh answer: checks, reviews, a draft, and
  `mergeStateStatus`, where `BLOCKED` waits, `BEHIND` is a fix and `UNKNOWN`
  still waits on the host.
- **The head is the branch's tip on `origin`** in both, as `merges` has it
  already; `pr-ready` reads it with the base's in its `ls-remote`. A branch
  pushed since is never `ready` by what was read before.
- **Git must have answered.** A clean merge, a conflict and a merge that
  couldn't be tried are three answers, in `rerun::conflicts` too, which gives
  `false` for the last two today. One that couldn't be tried waits and says
  why; it is never `ready`.
- **0212's look follows** for each such `ready`, as for any.
- **A bound on every wait on the host.** A line that has been `settling` for 10
  minutes without a break, on one head and one base, is said once as a problem:
  that GitHub hasn't answered for that long, what it was asked, and that a push
  of the branch has it asked again. It wakes the main chat once, and its
  settled verdict once more. The count is kept in the store, as `unread.json`
  is, so a watcher that starts anew doesn't start it again. It holds for
  `land.pr_ready`'s `settling` of any project and for Crew's own reading.
- **Every place that decides it** is looked at and named in the completion
  notes: `judge` in both files, `github::conflicts` and its caller in
  `hosted.rs`, `ready::now` for `land`, `stays_as_pushed` and the preview, and
  `settle`, `Watching::again` and `Watching::changed`.
- The docs of the verdict say what stands in for a stale test merge, and the
  bound. So do the module's notes in `xtask/src/tickets/ready.rs`.

**Out (do not do):**
- Any write to GitHub to have the test merge remade: no push, no closing and
  reopening, no change of the base.
- `ready` from git alone where GitHub says `UNKNOWN` or `CONFLICTING`.
- What the checks, the reviews or `land.rerun_on` ask.

**Estimated size:** about 300 lines, over half of them tests.

## Implementation steps

1. Turn round the tests that hold the bug in place: the older base in
   `an_unknown_answer_or_one_for_an_older_base_only_settles` (`xtask`), and the
   `old` case in `crates/shuyi-crew/tests/ready.rs`.
2. Git's three answers in `rerun.rs`, then `merges` and `judge` in `github.rs`.
3. `judge` in `xtask`, with the head's tip.
4. The bound, beside `unread_since`, on the fake clock of `src/ready.rs`.
5. On this repository, after a real merge, read what both judges say of another
   open green pull request, with its test merge's first parent, and write both
   in the completion notes.

## Acceptance criteria

- [ ] With the answer GitHub gave for #269 (`MERGEABLE`, `CLEAN`, a test merge
      on the base of before) and a clean merge in git, `pr-ready` and Crew's own
      reading both say `ready`, and `land` merges it (tests).
- [ ] The same with a conflict in git is `needs a fix`; with a git that fails, or
      a branch pushed since, it waits and is never `ready` (tests, both judges).
- [ ] The same where what merged changed a file the pull request changed, or a
      `land.rerun_on` path, is `take in the base` (a test).
- [ ] `UNKNOWN`, and `CONFLICTING` that git merges cleanly, still wait, in both.
- [ ] After a merge, the watcher's event has the other green pull request
      `ready` at once, with no 90 s of reading again (a test).
- [ ] One that stays `settling` for 10 minutes wakes the main chat once with the
      problem, also across a restart of the watcher, and not again until it
      settles; a new head or base starts the count anew (tests, fake clock).
- [ ] The completion notes have step 5's reading and the list of places.
- [ ] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- Those named, in the unit tests of `xtask/src/tickets/ready.rs`,
  `github.rs` and `ready.rs`, and in `tests/ready.rs` and `tests/hosted.rs`
  on the stand-in `gh`.

**Guard (planned):** the first test, one for each judge, fails once a stale test
merge holds a pull request again; the bound's test fails once any wait on the
host can last unsaid.

## Completion notes

*(Filled in by the session that completes the ticket.)*
