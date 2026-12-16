---
id: "0024"
title: "A call that never returns times out: network git calls and project commands run under a deadline, and the store's lock waits up to a bound and names its holder"
type: bug
milestone: First release
model: opus-5.5 / gpt-6.1-sol
effort: high
status: done
blocked_by: ["0013"]
nick_input: none
completed: 2026-12-15
---

# 0024 — A call that never returns times out

## Context

Found by the review of 2026-12-13 against Anthropic's shared skills
(`anthropics/skills`, commit c82f95b:
`claude-api/shared/managed-agents-events.md`, read timeouts and a hard
deadline at the loop's level; `claude-api/shared/managed-agents-overview.md`,
HTTP timeouts; `claude-api/shared/managed-agents-self-hosted-sandboxes.md`,
lease reclaim after a stall). Shuyi Crew has no wall-clock deadline
anywhere.

- **One stalled push freezes the clone.** `claim --staged` runs before
  every commit. `claim()` (`crates/shuyi-crew/src/claim.rs`) takes the
  clone-wide store lock, then runs network git (`push_refs`, `repush`,
  `refs::holder`'s fetch) with only `GIT_TERMINAL_PROMPT=0`, which
  stops a prompt but not a stalled connection. `Store::lock()`
  (`store.rs`) is a blocking `file.lock()` with no bound, and every
  writer and reader takes it: `journal`, `claim`, `watch`, and `plan`'s
  read of live runs. So one stalled push stops every session's
  commits, journal writes and plans in the clone, with no message.
- **A hung project command stalls `plan` and the watcher.** `run.rs`'s
  `output_with()` and `status()` wait with no deadline, so a project
  command (`items`, `footprint`, `conflicts`, `checks`) that never
  returns stalls `plan` and every watcher pass.

3708 adds a deadline only for the `land` and `done` calls a conductor
makes, and 0013 makes a probe that fails an error; neither covers a
call that never returns. This is a sibling of 0013: a timeout is in its
"git can't answer" class.

## Nick input

None.

## Scope

**In:**
- **A deadline on network git and project commands.** Every network git
  call (`push`, `fetch`, `ls-remote`) and every project command runs
  under a wall-clock deadline. Past it the child is killed and a typed
  error is returned: "timed out after Ns: <command>". That error is in
  0013's "can't answer" class: never read as "absent" or "gone", never
  a release, and a `claim` that times out refuses the commit (it fails
  closed). In `plan`, an `items` or `conflicts` command that times out
  fails the plan; a `footprint` command that times out is a footprint
  command that failed, so it holds only its own item. **Either order
  with 0018:** if 0018 is done, a footprint timeout takes its
  `no-footprint` hold, the timeout error as the why; if not, 0018 holds
  it so, and until then the timeout fails `plan`.
- **The lock waits up to a bound.** `Store::lock()` waits up to a bound,
  then fails naming the lock holder's pid and when it took the lock,
  which the holder writes into the lock file once it holds it. It never
  blocks forever.
- **Values with provenance.** The deadlines and the lock's bound are set
  in `shuyi-crew.ron` with defaults. The defaults are sized from
  measured durations of these calls on this repository and the engine,
  and each carries its provenance (who measured it, on what, when), as
  3768 asks of fixed numbers. No value is set before it is measured.
- `docs/live-state.md` and `docs/shuyi-crew-ron.md` say what times out
  and what the error means.

**Out (do not do):**
- Moving network I/O out of the store lock: a follow-up ticket, which
  must show that the local race of two sessions claiming one resource
  stays closed.
- The deadlines of 3708's `land` and `done` calls: 3708's.

## Implementation steps

A suggested plan.

1. Measure the durations of the network git calls and the engine's and
   this repository's project commands; record them.
2. A child-process wait with a deadline in `run.rs` and `git.rs`, and
   the typed timeout error in 0013's class.
3. The lock's bounded wait and its holder record.
4. Docs.

## Acceptance criteria

- [x] With a fake `git` on `PATH` that sleeps forever on `push`, `claim
      --staged` returns the timeout error naming the command, and the
      commit is refused. (A stalled `origin` stands in for the fake
      `git`: see the notes.)
- [x] While that `claim` holds the lock, a `journal` call in another
      worktree of the clone either succeeds or returns the bounded-wait
      error naming the holder's pid and lock time; it never hangs.
- [x] An `items` command that sleeps forever makes `plan` fail with the
      timeout error naming the command, and a watcher pass's project
      command the same. (A watcher pass runs no project command: see the
      notes.)
- [ ] ~~With 0018 done, three ready items and one `footprint` command
      that sleeps forever: `plan` holds that item with `no-footprint`,
      the timeout error as its why, and plans the other two.~~ (not
      done: 0018 isn't done; until it is, a footprint timeout fails
      `plan`, which is tested. 0018 holds it so.)
- [x] A timed-out probe in the sweep releases nothing and journals no
      `outcome-unknown`.
- [x] Each default deadline and the lock's bound name their measured
      source in the docs.
- [x] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- Integration: a fake `git` that sleeps forever, run by `claim`, with a
  concurrent `journal` in a second worktree; a project command that
  sleeps forever, run by `plan` and `watch --once`.
- Unit: the timeout error's class; the lock file's holder record.

## Completion notes

`shuyi_crew::deadline` (new) holds the deadlines, set once per process
from `shuyi-crew.ron`'s new `deadlines` section (`network_git_secs` 60,
`command_secs` 600, `checks_secs` 3600, `lock_wait_secs` 120; each at
least 1), the typed error `timed out after <n>s: <command>`, and
`is_timed_out`, which finds it wherever it was wrapped (and not curl's
own "timed out after 300 milliseconds"). `output`/`collect`/`wait` run a
child under a deadline; past it `stop` kills the child and every process
whose parent chain leads to it (sysinfo, already a dependency), so no
grandchild keeps a pipe or a connection, and a reader still blocked is
let go of.

- **Network git.** `git::finish` is the one place a git ends: a call
  `is_network` says reaches a remote (`push`, `fetch`, `ls-remote`,
  `pull`, `clone`, `remote update|prune|show`) runs under
  `network_git_secs`. `git::run`, `land`'s `with_index` and `rebase`, and
  `refs::commit_with` go through it, so every network call of `claim`,
  `release`, the sweep, `land` and `id` is covered, not only the three
  the ticket names.
- **Fails closed.** A claim whose push (or the read behind it) timed out
  is refused, exit 1, so the commit is; the refs it pushed are taken
  back, the timed-out one too (leased on our own commit: that push may
  have landed). `repush` the same. `release` returns the timeout before
  changing anything; the sweep keeps such a run whole (no `release`, no
  `outcome-unknown`) with a warning. `land`'s push that timed out goes
  through its "may or may not have reached origin" path instead of
  failing as if refused.
- **Project commands.** `run.rs` runs every command under its field's
  deadline: `builds` (`commands.checks[i]`, `land.renumber`,
  `land.regenerate`, `land.bless`, `land.checks`) under `checks_secs`,
  any other under `command_secs`. `land::capture`, which ran its steps
  with no limit, now falls back to the field's deadline (the typed
  error); `land.pr_state` keeps its own `--wait` limit and message.
- **The lock.** `Store::lock` polls `try_lock` up to `lock_wait_secs`,
  then fails naming the holder's pid and when it took the lock.
  Deviation: the holder writes its record to `lock.holder`, beside
  `lock`, not into it: a lock on Windows keeps every other reader out of
  the locked file. The record is emptied when the lock is let go of.
- **Measured.** Each default's measurements and provenance are in
  `docs/shuyi-crew-ron.md`, *Deadlines* (network git on this repository
  and Shuyi Engine to GitHub, the engine's `tickets` commands and its
  gates and CI times, and a `claim`'s hold of the lock), all on Nick's
  machine on 2026-12-15.

Deviation: the tests stall git with an `origin` of `git://127.0.0.1:<port>`
whose listener never accepts, not a fake `git` on `PATH`: Windows starts
only an `.exe` named `git`, and this stalls the real git where a network
does, on all three CI systems. The command that never ends is the test
binary's own ignored fixture, as `ids_git`'s are.

The watcher criterion: a `watch` pass runs no project command (it
sweeps and runs `git merge-tree`, which is local), so it has none to time
out; its network calls are the sweep's releases, whose timeout is
tested with `watch --once`.

`cargo nextest` reports `ids_git`'s
`an_ids_command_that_leaves_its_output_open_is_an_error_after_the_grace`
as leaky; it is on `main` too (its fixture leaves a child holding the
output on purpose).

Guard: `deadline::tests::no_child_is_waited_for_without_a_deadline`
(no `.output()`, `.status()`, `.wait()` or `wait_with_output` outside
`git.rs` and `deadline.rs`, and `.spawn()` only where the child is then
waited for under a deadline), `git::tests::only_a_call_that_reaches_a_remote_is_a_network_call`,
`deadline::tests::a_timeout_is_told_from_any_other_error_wherever_it_is_wrapped`,
`store::tests::the_lock_names_its_holder_and_a_waiter_gives_up_naming_it`,
and `tests/deadline.rs` (a stalled claim refused; a `journal` while it
holds the lock gives up naming it; a stalled sweep releases nothing; an
`items`, a `footprint` and a check that never end).
Follow-ups: 0059 (the network calls leave the store's lock, which this
ticket's *Out* names).
