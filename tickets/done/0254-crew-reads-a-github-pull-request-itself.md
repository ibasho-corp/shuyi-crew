---
id: "0254"
title: "On a GitHub project that lands by pull request, Shuyi Crew reads a pull request's state, head and checks from the host itself, with no project command named, and `pr <item>` and every ready line read it fresh, so a merged one is never offered again"
type: feature
change: feature
milestone: "0.4.0"
model: opus-5.6 / gpt-6.1-sol
effort: high
status: done
blocked_by: []
nick_input: none
completed: 2026-12-28
---

# 0254 — Crew reads a GitHub pull request itself

## Context

Nick asked for live watching of every pull request of a course on
2026-12-28, and said the same day: "I want it in 0.4.0." The work is
0254 (this one, the reading), 0255 (the one watcher), 0256 (pull requests
with no item), 0257 (the enforcement), 0258 (courses of chats), 0259 (the
conduct skill), 0260 (Studio's line) and 0261 (this repository's own
commands go). His request, word for word; the other tickets quote their
parts of it:

> Make Shuyi Crew watch every open pull request of a course live, by
> default, and enforce it.
>
> Problem
> - Live merge watching exists (crew#0134) but is opt-in: a project must
>   name both `land.pr_state` and `land.pr_wait`. Nothing warns when they
>   are missing.
> - Seen in shuyi-engine on 2026-12-28 (names neither; pins 0.3.0):
>   `watch --fetch` noticed six merges 90 to 150 seconds late (PRs 1170,
>   1171, 1172, 1175, 1176, 1179; `finish landed` E1866 to E1871).
>   Meanwhile the conductor kept telling the user to merge pull requests
>   that were already merged.
> - Pull requests with no course item (ones that only add tickets: 1168,
>   1173, 1174) are not watched at all.
>
> What I want
> 1. On by default. For a project on GitHub that lands by pull request,
>    Crew watches with no project commands. `land.pr_state` and
>    `land.pr_wait` stay as overrides for other hosts.
> 2. One watcher. `shuyi-crew watch` covers all of the course's open pull
>    requests, starting and stopping a listener per pull request itself as
>    they open and close. No agent starts or tracks listeners.
> 3. Every pull request of the course: each item's, found from its branch
>    however it was pushed (`land` or plain git), plus any the conductor
>    registers with a new command, for pull requests with no item.
> 4. Wake the conductor within seconds on: merged, closed, merge conflict
>    with main, a failed check, and all checks finished. Merges close
>    together make one wake. Never report an old commit's checks as the
>    current commit's.
> 5. Enforced, not only written in a skill:
>    - `step`, `status` and `status --pane` name any open pull request of
>      the course that is not being watched live, and why.
>    - Where the harness has a Stop hook, it does not let the conductor's
>      turn end while a course pull request is open and no live watcher
>      runs.
>    - If live watching can't work (no `gh`, not signed in, `gh` too old,
>      stream refused), say so once in plain words and fall back to a short
>      poll. Never fall back silently.
> 6. `shuyi-crew pr <item>` and every "ready to merge" line read the pull
>    request's state fresh from the host, so a merged one is never offered
>    again.
>
> How GitHub's stream behaves
> - `gh event listen --resource <pr url> --event <types>` takes one pull
>   request per process. Useful types:
>   `com.github.pull_request.state.changed.v1`, `...head.changed.v1`,
>   `...merge_conflict.v1`, `...check_suite.status.changed.v1`.
> - It doesn't replay earlier events, and events during a reconnect are
>   lost. Read the pull request's state after the listener attaches and
>   after every restart.
> - An event can arrive twice. `--timeout` exits with status 8.
>   Subscriptions expire after 24 hours, and an account can only have a
>   limited number at once. Check that limit against a course with many
>   open pull requests.
> - One check suite completing doesn't mean all checks are done, so read
>   the checks after each event.
>
> Tests that must fail without this
> - A pull request pushed with plain git is watched.
> - A merge that happens before the listener attaches, or during a
>   reconnect, is still reported.
> - A killed listener is restarted, and a killed watcher shows up in
>   `status`.
> - The Stop hook refuses to end a turn with an open, unwatched pull
>   request.
> - A project with no `land.pr_*` settings still gets live merges on
>   GitHub.
>
> Update the `conduct` skill to match: the conductor runs the one watcher
> and writes no listener scripts of its own.

**Rule 4 changes by his word.** `AGENTS.md` rule 4 reaches a project only
through the commands its `shuyi-crew.ron` names, and `docs/land.md` says
"Shuyi Crew calls no host's API itself". Knowing the host GitHub, through
`gh`, is what he now asks for. It is still true of the project: Crew learns
nothing of its files, its tickets or its checks' meaning. And `others.rs`
and `merged.rs` already read `gh pr list` where `origin` is on GitHub.

**Where the field is missing today.** `land.pr_state` has readers in
`hosted.rs`, `merged.rs`, `ready.rs`, `land.rs`, `land/merge.rs`,
`fix_cmd.rs`, `now.rs` and `live.rs`, and each has its own answer for a
project that names none. `pr <item>` then answers "waiting: shuyi-crew.ron
names no `land.pr_ready` to ask", and `status` has no lines at all. This
ticket gives them one reader, so 0255 builds on one answer. It is useful
alone: a project that names nothing gets `pr`, the ready lines and the
proof of a merge.

0134, 0185, 0132, 0212 and 0252 decided what these readings mean, and all
of it holds: a merge closes a run only on proof of its tip (0183), git
settles a conflict (0185), a merged answer names its head (0252).

**Side by side:** nothing else of the eight can start before this one.
0236 (0.4.1) touches `merged.rs` and `others.rs` too; whichever is second
merges the other in.

## Nick input

None. The decision above is made; the rest is technical.

## Scope

**Touches:** `crates/shuyi-crew/src/github.rs`, `crates/shuyi-crew/src/main.rs`, `crates/shuyi-crew/src/ready.rs`, `crates/shuyi-crew/src/hosted.rs`, `crates/shuyi-crew/src/merged.rs`, `crates/shuyi-crew/src/others.rs`, `crates/shuyi-crew/src/land.rs`, `crates/shuyi-crew/src/land/merge.rs`, `crates/shuyi-crew/src/fix_cmd.rs`, `crates/shuyi-crew/src/now.rs`, `crates/shuyi-crew/src/live.rs`, `crates/shuyi-crew/src/config.rs`, `crates/shuyi-crew/tests/ready.rs`, `crates/shuyi-crew/tests/hosted.rs`, `crates/shuyi-crew/tests/land.rs`, `docs/land.md`, `docs/shuyi-crew-ron.md`, `docs/live-state.md`, `docs/decisions.md`, `AGENTS.md`, `changelog/0254.md`

**In:**
- **Which project it is.** Crew reads the host itself when `land.to` is
  `PullRequest` and the host of `origin`'s URL, as `git remote get-url`
  gives it, is `github.com` (https, ssh and scp forms, `ssh.github.com`
  too), read as a host and not as a part of the text. Any other host,
  GitHub Enterprise Server and GHE.com included, keeps the overrides:
  `gh`'s events exist "only for pull requests on `github.com`" (its help,
  2.108.0). A project there that names no `land.pr_state` is told that its
  pull requests aren't watched, and which field would do it.
- **An override wins.** A project that names `land.pr_state` or
  `land.pr_ready` is read by it, on GitHub too: it may know more, as this
  repository's `pr-ready` knows its reviewer.
- **One reading** (a new module, `github.rs`), one `gh` call for all the
  pull requests asked for: number, URL, state, draft or not, head branch
  and commit, merge commit and time, whether it merges, the review
  decision, and the checks **of that head commit**. The commit and its
  checks come from the same answer and stay together in one value, so no
  caller can put one commit's checks on another. A fork's pull request of
  the same branch name is never the item's.
- **Every reader of `land.pr_state` listed in Context goes through one
  function**: the override where named, else this reading, else "not
  known". It gives what a `land.pr_state` may give today, `draft` and
  `head <commit>` included, so `land`'s lock is freed as with 0252's.
- **The verdict without `land.pr_ready`.** `ready` only when the pull
  request is open, no draft, merges (0185's rule: GitHub's answer counts
  only for the base's current tip, else git merges the two in memory),
  has every check of its head finished with none failed, and GitHub calls
  it neither blocked nor behind, nor asks for a review. `not-ready` names
  the failed check or the conflict. No check reported is `waiting`, "no
  check has reported yet", for the first two minutes after the head was
  pushed; after that a project without checks is `ready`, its line
  saying that none ran. `land.merge` still needs `land.pr_ready` named: Crew
  merges nothing on a verdict of its own. It no longer needs
  `land.pr_state` where Crew reads the state itself; since only a call
  that knows `origin` can tell, `check` and `land` refuse it elsewhere,
  not the reading of the file.
- **Fresh, everywhere a pull request is called ready.** `pr <item>`, the
  lines of `step` and `status`, and the watcher's read the state in the
  same call that prints the line, before the verdict. `pr <item>` on a
  merged one says `merged` and its commit, on a closed one `closed`, never
  `ready` nor `waiting`; with an override for the verdict too, the state
  is read first. A state that can't be read is `waiting: couldn't read it
  (<why>)`, never `ready`. A line kept in the journal from before is never
  printed as today's verdict without a new read.
- **The documents.** `docs/land.md`'s sentence "Shuyi Crew calls no host's
  API itself: what a pull request is, the project says by the command it
  names" is replaced: on `github.com` Crew reads it through `gh` (Nick,
  2026-12-28), elsewhere the project's command says it. `AGENTS.md` rule 4
  gains that one exception, naming the host and `gh`, not the project.
  `docs/decisions.md` gains the decision, dated 2026-12-28, with his words.

**Out (do not do):**
- Listening, wakes and the poll: 0255.
- Pull requests with no item: 0256.
- Any change to this repository's `shuyi-crew.ron`: `land` leaves such a
  change to Nick to merge, so it is in 0261 alone.
- Calling GitHub without `gh`, or knowing a second host.

## Implementation steps

1. `github.rs`: the host's name from a URL, the one call, the parse, with
   the stand-in `gh` the tests use (`SHUYI_CREW_GH`).
2. The one function over the override and the reading; move each reader
   to it. `land.rs` last, as it writes git state.
3. The verdict, with git's in-memory merge from `rerun.rs`.
4. `pr`, `step` and `status`; then the documents.

## Acceptance criteria

- [x] On a fixture whose `origin` is on `github.com` and whose
      `shuyi-crew.ron` names no `land.pr_*`, `pr <item>` answers from the
      stand-in `gh`: `ready`, `waiting` and `needs a fix`, each with its
      reason (a test each: a draft, a conflict, a failed check, a check
      still running, no check, a review asked for).
- [x] A pull request that merged since the last `ready` is never offered
      again: the next `pr`, `step` and `status` say `merged` or leave it
      out, and none prints `ready` for it (a test each).
- [x] A push between two readings never shows the old head's checks: with
      the new head's checks not started, the answer is `waiting` though
      the old head's were green (a test).
- [x] A merge is proven and its run closed with no `land.pr_state`, a
      squash of a later push frees the land lock (0252's cases, run on the
      built-in reading).
- [x] The host is told apart for the https, ssh and scp forms, and
      `github.com.example.org` or a folder named `github.com` isn't GitHub.
- [x] A project that names the fields gets today's answers, and one on
      another host without them is told once that nothing watches there.
- [x] `land.merge` with `land.pr_ready` and no `land.pr_state` merges on
      GitHub, never a draft, and is refused on another host (a test each).
- [x] No source file but the one function reads `config.land.pr_state` to
      learn a pull request's state (a test that fails on a new reader).
- [x] `docs/land.md` no longer has the old sentence; `AGENTS.md` rule 4
      and `docs/decisions.md` have the new one with its date.
- [x] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- The ones named above, in `tests/ready.rs`, `tests/hosted.rs` and
  `tests/land.rs`, on the stand-in `gh`, never on GitHub.

**Estimated size:** large, about 700 lines of code and as many of tests.

## Completion notes

**Done:**
- `github.rs` reads every branch asked for in one `gh api graphql` call and
  judges an open pull request. A commit without checks costs one call more,
  for when it was pushed.
- The one function the readers go through is a module of its own,
  `pull.rs` (`Reader`: the project's command, GitHub, or nobody). It
  answers in the words of a `land.pr_state`, so each caller's parser is
  unchanged.
- `pr <item>` asks a named `land.pr_state` before `land.pr_ready` too, so
  this repository's calls run one command more.
- A closed pull request frees a land lock on the built-in reading only
  when its head has the recorded push: a push after the close isn't its.
- `checks` and `land` refuse `land.merge` where nobody reads the state;
  the file's reading no longer does.
- A pull request that ended before its run started is an earlier run's:
  `pr <item>` says `its branch has no pull request`.
- Read against GitHub itself once by hand, in a scratch clone with no
  `land.pr_*`: three open pull requests, each as GitHub shows it.

- The open pull requests of a branch are asked for apart from its newest,
  so one older than five others is still found.
- A failed check too counts only once `origin`'s branch is read to be at
  the commit it ran on.
- After review, 0255's two timings, 0258's blockers (0256 too) and 0259's
  words on other hosts were corrected here.

Touched beyond **Touches**: `pull.rs`, `rerun.rs` (a base's and a branch's
tips, for the in-memory merge), `docs/fix.md`, `docs/status.md`, and the
tests' `on_github/mod.rs`, `course.rs` and `landed.rs`. Their `origin` was a
folder named `github.com`, which no longer passes for GitHub: it is now
`git@github.com:o/r.git`, reached by a stand-in `ssh`.

Guard: `pull.rs`'s `nothing_else_reads_the_projects_command_or_guesses_the_host`,
and `tests/ready.rs`'s `one_that_merged_since_is_never_offered_again` and
`a_push_between_two_readings_never_shows_the_old_heads_checks`.

Follow-ups: none
