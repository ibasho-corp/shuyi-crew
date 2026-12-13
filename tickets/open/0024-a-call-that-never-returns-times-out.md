---
id: "0024"
title: "A call that never returns times out: network git calls and project commands run under a deadline, and the store's lock waits up to a bound and names its holder"
type: bug
milestone: First release
model: opus-5.5 / gpt-6.1-sol
effort: high
status: todo
blocked_by: ["0013"]
nick_input: none
completed:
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

- [ ] With a fake `git` on `PATH` that sleeps forever on `push`, `claim
      --staged` returns the timeout error naming the command, and the
      commit is refused.
- [ ] While that `claim` holds the lock, a `journal` call in another
      worktree of the clone either succeeds or returns the bounded-wait
      error naming the holder's pid and lock time; it never hangs.
- [ ] An `items` command that sleeps forever makes `plan` fail with the
      timeout error naming the command, and a watcher pass's project
      command the same.
- [ ] With 0018 done, three ready items and one `footprint` command
      that sleeps forever: `plan` holds that item with `no-footprint`,
      the timeout error as its why, and plans the other two.
- [ ] A timed-out probe in the sweep releases nothing and journals no
      `outcome-unknown`.
- [ ] Each default deadline and the lock's bound name their measured
      source in the docs.
- [ ] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- Integration: a fake `git` that sleeps forever, run by `claim`, with a
  concurrent `journal` in a second worktree; a project command that
  sleeps forever, run by `plan` and `watch --once`.
- Unit: the timeout error's class; the lock file's holder record.

## Completion notes
