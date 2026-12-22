---
id: "0196"
title: "Shuyi Crew asks git each thing once: a landing, a hook, status and a read of the journal start far fewer git processes, and no commit or branch is reused past a step that can move it"
type: bug
milestone: "0.3.0"
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: done
blocked_by: []
nick_input: none
completed: 2026-12-22
---

# 0196 — Shuyi Crew starts fewer git processes

## Context

Nick, 2026-12-22: "I was diagnosing high cpu usage in another session
and found it's highly correlated to Crew. Here's the analysis, and I
want this to be a 0.3.0 blocker". The analysis he pasted:

> shuyi-crew spawns too many git processes: 8,871 across the 44 `land` tests.
> 1. Find the helper that runs `symbolic-ref --quiet` then `rev-parse --verify` (~1,490 each). Resolve once per run and pass it down. Never reuse a SHA or current branch across a fetch, merge, commit, checkout or push.
> 2. Cache `rev-parse --path-format=absolute` results per process, keyed by working directory (979 calls).
> 3. In the test harness only, set maintenance.auto=false and gc.auto=0 for all test repos (456 `maintenance run` calls).
> Add a test that asserts a maximum git call count for one simple landing. Report the GIT_TRACE count before and after.

**Measured on 2026-12-22**, at 686d84de, in a small project outside the
tests (one item adding one file, one check that runs no git). Processes
Crew starts itself; the suite's 8,871 was not measured again.

| Call | git processes | The pair in point 1 | `--git-common-dir` |
|---|---|---|---|
| `land`, onto a local `main` | 48 | 7 pairs, and 2 of each alone | 3 |
| `land`, by pull request | 52, and 22 that git starts | 8 of each | 3 |
| `charter`, before each `land` | 4 | 1 pair, 1 `symbolic-ref` alone | 1 |
| `journal`, which only reads | 3 | 1 pair | 1 |
| `status` | 8 | none | 6 |
| hook, an edit | 5 | 1 pair | 1 |
| hook, a `git commit` | 11 | 2 pairs | 2 |
| hook, a shell call with no commit | 1 | none | 0 |

With other workers building, each process took about 0.25 s: the edit's
hook 1.6 s, the commit's 4.0 s, the landing 12 s.

**Point 1's helper is `Writer::here`** (`store.rs`): `git::current_branch`,
then `git::head`, for the `branch` and `head` every journal event
carries. Its callers:

- `land.rs`: `note`, so every event of a landing, and five other places;
- `live::run`, before it knows the call: a plain `journal`, which only
  reads, pays the pair and uses neither answer. The `land` tests read the
  journal this way all the time (`events`, `wait_for`);
- `hook.rs` (`check_in`, `shell_in`, `ceiling`, `lifecycle`);
- `charter`, `course`, `detach`, `groups`, `problem`, `rehydrate`,
  `report`, `step`, `work`.

**"Once per run" is not safe for `land`, and wouldn't gain most.** Nearly
every event of a landing follows something that can move `HEAD`: the wait
for the lock, the rebase or merge, a project command, the push. The gain
is in asking both in **one process**, probed on Git 2.55:

`git rev-parse --path-format=absolute --git-common-dir --show-toplevel HEAD --symbolic-full-name HEAD`

prints the common dir, the worktree's root, the commit and
`refs/heads/<branch>` (`HEAD` when detached). It is as fresh as today's
two calls. On a branch with no commit it exits 128.

**Point 2's helper is `git::common_dir`**, through `Store::open`,
`stderr::folder`, `Call::same_clone` and others. A cache helps a call
that asks several times (`status` 6, `land` 3). It can't remove the
first one of each process, so many of the 979 will stay.

**Point 3 is git's own work.** The test repositories' `commit`, `push`
and `fetch` start `maintenance run --auto`, and so do Crew's own
`fetch` and `push`, in the tests and for a user. Probed: the settings
given by `GIT_CONFIG_COUNT` don't reach the bare `origin` of a push,
since git clears them for the other repository; a file named by
`GIT_CONFIG_GLOBAL` does (3 runs without, 1 and 0 with).

**A user pays for points 1 and 2** at every edit, every commit, every
agent start, and in `status`, `step` and `land`. Not at every tool
call: Claude Code's hooks match edits, `git` shell calls and agents
(`studio/hooks/claude-code.json`).

**Found on the way: the watcher keeps a stale writer.** `live::run`
reads the writer once and `watch` writes with it for as long as it
runs, past each pass's fetch: what the rule in point 1 forbids.

## Nick input

None.

## Scope

**Touches:** `crates/shuyi-crew/src/git.rs`, `crates/shuyi-crew/src/store.rs`, `crates/shuyi-crew/src/land.rs`, `crates/shuyi-crew/src/hook.rs`, `crates/shuyi-crew/src/live.rs`, `crates/shuyi-crew/tests/land.rs`, `crates/shuyi-crew/tests/hook.rs`, `crates/shuyi-crew/tests/live.rs`, `.config/nextest.toml`, `xtask/src/main.rs`, `CHANGELOG.md`

Overlap with the bugs worked just before it: none with 0127 or 0192
but `CHANGELOG.md`. 0195 changes `store.rs`, `land.rs` and `live.rs`, and 0193 `store.rs` and
`live.rs`: other functions there (the journal's kinds, the look at the
lock, the runs), so expect small textual conflicts. The planner holds the
three apart anyway: `store.rs` counts as the journal's schema, which this
ticket doesn't change. Changing `Writer::here` inside keeps its other
callers' files untouched.

**In:**
- **One process for the writer.** `Writer::here` asks branch and commit
  in one call. When that call fails, today's two calls decide, so a
  branch with no commit, a detached `HEAD` and a git that can't answer
  stay three different answers (ticket 0013).
- **Asked only when used.** A call that writes no event and needs no
  branch (`journal`) doesn't ask.
- **Passed down where nothing can move it**: a writer may serve several
  events only when nothing in the list below is between them.
- **The edit's and the commit's hook** ask for the root, the common dir
  and the writer together where they can.
- **The common dir is kept per process**, by the folder asked about.
- **`watch` reads its writer at each pass, after its fetch.**
- **Allowed too, since it can't go stale:** in one landing, an answer to
  a question that names only full commit ids (`merge-base` of two,
  `shuyi-crew.ron` at one) is asked once.
- **The test repositories run no maintenance**, a bare `origin`
  included: a nextest setup script that gives the tests a
  `GIT_CONFIG_GLOBAL` file with `maintenance.auto=false` and
  `gc.auto=0`. If setup scripts don't serve (check nextest's docs), set
  it in the helpers of `tests/land.rs` and write a ticket for the other
  test files. Never set through `.cargo/config.toml`'s `[env]`: that
  would reach `cargo xtask` on real repositories.
- **The count test**, below.

**What may be kept, for how long, and what ends it:**

| Answer | Kept | Ended by |
|---|---|---|
| The current branch, `HEAD`'s commit, any ref's commit | Passed as a value, never in a `static` or a cache | A git command that writes (`fetch`, `merge`, `rebase`, `commit`, `checkout`, `switch`, `reset`, `read-tree`, `update-ref`, `push`), a project command, a wait (a lock, a poll, a sleep), the end of the call |
| The common dir | For the process, by absolute folder; only a success | The end of the process |
| The worktree's root, `--git-dir`, `--git-path` | Not in the cache: a folder that becomes a worktree changes its answer | |
| An answer about full commit ids only | For one landing; only a success | The end of the landing |

**The checks that protect a landing always ask git again**, never an
answer kept from before: the branch and commit once the lock is held,
the commit after the rebase or merge, the commit to publish, the branch
in a failure's cleanup, and the main worktree's `HEAD` around
`read-tree` and `update-ref`.

**Out (do not do):**
- A git library in place of the `git` program.
- Turning maintenance off for a user's repositories or in Crew's own
  git calls.
- Dropping or merging any of a landing's safety checks.
- How often the watcher, `step` or the hooks run, and the git calls of
  `plan`, `watch::pass` and the claims.

## Implementation steps

1. Count first: the numbers "before", with the same method as after.
   Count processes, not trace lines: `GIT_TRACE` writes two lines or
   more for each. `GIT_TRACE2_EVENT`'s `start` events give one each, and
   a `/` in `sid` marks one that another git started.
2. The count test, failing at today's number.
3. `Writer::here`, then `journal` and `watch`, then the common dir, the
   hooks and the landing's own repeats.
4. The tests' git settings, last, so their gain is reported apart.

## Acceptance criteria

- [x] One simple landing on a local `main`, the count test's, starts at
      most 40 git processes of Crew's own (48 today). The test's limit is
      the number reached, with no room to spare, and a failure prints the
      commands (the guard).
- [x] The hook of an edit starts at most 3 (5 today), `journal` 1 (3
      today), and `status` asks for the common dir once (6 today): tests
      that count.
- [x] A check that commits during a landing: the next event's `head` is
      the new commit, and what is published is what the checks above
      accept, as today.
- [x] A commit made, and a branch switched, while a landing waits for
      the lock still stop it.
- [x] A folder asked about before it is a repository, then after, gets
      the right common dir; two clones asked about in one process each
      get their own.
- [x] A watcher whose worktree gets a new commit between two passes
      journals the second pass's events with the new `head`.
- [x] No branch or commit is held in a `static` or a cache.
- [x] Under `cargo nextest run`, a landing by pull request in the tests
      starts no `git maintenance run`, on `origin`'s side either (a
      test).
- [x] The completion notes give the process counts before and after, by
      command: the simple landing, the 44 `land` tests, one edit's hook
      and one commit's hook; and say how much of the 44 tests' gain is
      point 3's.
- [x] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- `tests/land.rs`: the count, over a project whose check runs no git (the
  fixture's own steps and hook run some), with the trace set on the
  `land` call alone. It counts processes, never seconds. The commit made
  by a check. The existing tests of a commit made while waiting and of
  the killed landers stay as they are.
- `git.rs`: the one call against the two, for a branch, a detached
  `HEAD`, a branch with no commit and a folder in no repository; the
  common dir's cache.
- `tests/hook.rs` and `tests/live.rs`: their counts, and the watcher's
  second pass.
- While other workers build on the machine, run the 44 tests for the
  counts once before and once after, not more.

## Completion notes

Done as Scope says. Git processes, counted by `GIT_TRACE2_EVENT` into a
folder (one file and one `start` event a process, never `GIT_TRACE`'s
lines), one run each:

| Call | Before | After |
|---|---|---|
| A simple landing on a local `main` | 48 | 35 |
| An edit's hook | 5 | 2 |
| A commit's hook | 10 | 5 |
| `status` | 8 | 3 |
| `journal` | 3 | 1 |
| The 44 `land` tests, the fixtures' own git included | 10,811 | 8,429 |

Of the 44 tests' 2,382 fewer, 540 are point 3's: every `maintenance run`
(540 before, 0 after). The rest is the one process for branch and commit,
the common directory's cache and `land`'s repeats, give or take the polls
of the tests that wait. The hooks, `status` and `journal` are counted in
a project with no `origin` and no `resources` command; with an `origin`
a check also fetches its claims, as before, and with a `resources`
command the hook asks for its writer again after that command.

What a reader might not expect:
- The one call is `rev-parse HEAD --abbrev-ref=loose HEAD`, not the
  Context's `--symbolic-full-name`: `loose` shortens a branch exactly as
  `symbolic-ref --short` does, also one that shares a tag's name.
- The count tests ask for the exact number: a gain fails them too, so the
  limit always is the number reached.
- `journal start|finish|usage|rework|ask` and the never-run push of
  `push-main` now read their writer once the lock is held, at no extra
  call. `claim` still passes its writer through its own wait for the
  lock, as before: the claims' calls are out of Scope.
- After 0127, a watcher's pass merges and runs the project's `resources`
  command between its two locks: it reads its writer again under the
  second (`watch.rs`), or a commit made meanwhile would journal an old
  `head` (`a_commit_made_during_a_pass_is_the_head_of_the_events_it_writes`).
- CodeRabbit found three reuses not shown safe, all fixed: the commit's
  hook asks for its writer after `git status`, which runs a configured
  `core.fsmonitor`; an edit of two worktrees asks for the second's after
  the first's command; and the MCP server, which runs for hours, forgets
  the common directories before each answer.
- A kept common directory that is gone is asked for again.
- `cargo xtask nextest-git-config` is nextest's setup script (a feature
  nextest calls experimental). The tests no longer read the user's own
  global git configuration under nextest; under `cargo test` they do.

Guard: `a_simple_landing_starts_no_more_git_processes_than_its_limit`
(`tests/land.rs`), `an_edits_and_a_commits_hook_start_no_more_git_processes_than_their_limits`
(`tests/hook.rs`), `journal_and_status_ask_git_each_thing_once` and
`a_watchers_later_pass_journals_the_commit_its_worktree_is_at_then`
(`tests/live.rs`), `no_static_keeps_an_answer_of_gits_but_the_common_dirs`
(`git.rs`), and `under_nextest_a_landing_by_pull_request_starts_no_maintenance`.

Coordinated: told 0127, 0143 and 0192 before the first edit; 0127 and
0192 share `CHANGELOG.md` alone, and both bullets stay.

Follow-ups: none.
