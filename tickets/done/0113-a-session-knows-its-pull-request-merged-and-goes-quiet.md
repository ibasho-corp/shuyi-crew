---
id: "0113"
title: "A session knows when its pull request merges, tells its peers it landed and answers no more intents, and a peer stops telling a session whose item landed"
type: bug
milestone: "0.3.0"
model: opus-5.5 / gpt-6.1-sol
effort: medium
status: done
blocked_by: []
nick_input: none
completed: 2026-12-19
---

# 0113 — A session knows its pull request merged, and goes quiet

## Context

On 2026-12-19 Nick merged #109 (0110) at 20:28:34Z. 0110's session and
0109's session had agreed an order earlier, at 20:16Z: 0110 lands
first, 0109 second, with no draft because neither side had work left
after the other landed. Then:

- At 21:10:35Z, 42 minutes after the merge, 0109's session sent 0110's
  session a new `[shuyi-intent]` naming a file it had added
  (`studio/types/index.d.ts`). The announce step says to tell the
  sessions already told about a file the opening message didn't name.
- At 21:10:38Z 0110's session answered it with an ack. The file didn't
  overlap 0110's, so the step needed no answer even before the merge.
- 0110's session learned of the merge only at Nick's next turn, from
  the desktop app's reminder. Nick: "your pr is already merged..... why
  are you still trying to respond to other sessions...... I thought we
  fixed this zombie session problem already".

**Why 0084's fix didn't hold.** 0084 added *A landed session stays
done* to the announce step (`announce_step.md`) and `work-ticket` step
6. That rule starts at "once your item has landed and its
`[shuyi-landed]` lines are sent", and nothing tells a session that its
item landed:

1. **The session never watches its own merge.** `work-ticket` step 6
   (*Waited on*) watches a pull request (`cargo xtask tickets
   wait-landed`) only when it has a `Waited on by:` line. A PR with no
   waiter, like #109, isn't watched. Nick merges on GitHub, and nothing
   wakes the session: it keeps acting as a live peer until the user's
   next turn.
2. **The rule covers requests for work, not messages.** It tells a
   landed session to take no fix, ticket or branch, and to answer a
   request in one line. An `[shuyi-intent]` follow-up asks for nothing,
   but the session answered it anyway. A landed session should answer
   none.
3. **The peer keeps telling a landed session.** `announce` leaves out a
   session whose pull request merged, but only when it picks the peers,
   at a ticket's start. Later follow-ups go to the sessions told then,
   and no step drops one whose item has landed since. 0109's session
   got no `[shuyi-landed]` from 0110 (0110 had no waiter), and it didn't
   check.

The class (`AGENTS.md` rule 14): every message a session sends or
answers after its own pull request merged, and every message a session
sends to a peer whose item landed.

**GitHub's event stream is the wake.** `gh event listen --resource
<pr url> --event com.github.pull_request.state.changed.v1` blocks until
the PR's state changes (merged or closed) and exits, with no polling.
`gh pr create` prints exactly that line as its hint. Run in the
background, its exit wakes the session at the merge, as `wait-landed`'s
exit does, without `wait-landed`'s 15-minute polling interval. Where
`gh event listen` isn't available (an older `gh`, another host),
`wait-landed` stays the fallback.

**Out of reach here:** the desktop app's own merge notice arrives only
on the user's next turn. That is the app's behaviour and isn't changed
here (`AGENTS.md` rule 12).

## Nick input

None: the decision is 0084's ("a landed session stays done"), and this
ticket makes it hold.

## Scope

**Touches:** `crates/shuyi-crew/src/announce_step.md`, `crates/shuyi-crew/src/announce/tests.rs`, `.claude/skills/work-ticket/SKILL.md`, `xtask/src/tickets/wait.rs`, `xtask/src/tickets.rs`, `docs/announce.md`, `CHANGELOG.md`

**In:**
- **Every session watches its own pull request once it opens it**,
  waiter or not (`work-ticket` step 6 and the announce step): `gh event
  listen --resource <its url> --event
  com.github.pull_request.state.changed.v1` in the background, and on
  its exit it reads the PR's state (`gh pr view --json
  state,mergeCommit`). Without `gh event listen` (it exits with an
  unknown-command error), `cargo xtask tickets wait-landed <id>` is the
  fallback. A neutral way to run either is a new `cargo xtask tickets
  watch-own <id>` that tries the event stream first, then polls, and
  prints `landed <sha>`, `dropped` or `open` (a state change that wasn't
  a merge or a close: it listens again).
- **On the merge**, the session sends `[shuyi-landed] <item> merged
  <sha>` to every session it told (its announce's `tell` list and every
  peer it agreed with), not only its `Waited on by:` ones, then stays
  done.
- **A landed session answers no `[shuyi-intent]`** and no `[shuyi-reply]`
  that asks nothing. It answers only a request for work, with 0084's one
  line. The announce step's *A landed session stays done* says so.
- **A peer drops a session whose item landed**: on `[shuyi-landed]`,
  the session takes that peer off the list it keeps telling. Before any
  follow-up `[shuyi-intent]`, it checks the peer's item is still open
  (`announce`'s row state, or `gh pr view` of the peer's PR), and sends
  nothing to one that merged.
- **The announce step stops asking for an answer that isn't needed**:
  an `[shuyi-intent]` whose files don't overlap yours gets no answer,
  before or after a landing.
- `docs/announce.md` says the above; `CHANGELOG.md` names 0113.

**Out (do not do):**
- The desktop app's merge reminder and its timing.
- Auto-archiving a session after its merge: Nick keeps it off (0084).
- 3752's `landed` journal event, which a session reads from the journal
  without GitHub. When it lands, `watch-own` may read it first.
- Changing the merge order or draft rules (0084, 0053).

## Implementation steps

A suggested plan; say where order matters and why.

1. `watch-own` in `xtask/src/tickets/wait.rs`: the `gh event listen`
   call, its fallback to `wait-landed`'s poll, and the state read. The
   command is a seam, so tests drive a fake `gh`, as `wait-landed`'s do.
2. The prose (announce step, `work-ticket` step 6), naming the command
   as it shipped. Write it after step 1, so it names a command that
   exists.
3. The announce step's test, which pins each new rule by its message
   shape.

## Acceptance criteria

- [x] `cargo xtask tickets watch-own <id>` with a fake `gh` that
      supports `event listen`: it waits on the event, then prints
      `landed <sha>` for a merged PR, `dropped` for one closed unmerged,
      and listens again on a change that is neither.
- [x] With a `gh` that has no `event listen`, it falls back to polling
      and prints the same answers.
- [x] `announce --step` and `work-ticket` step 6 say: every session runs
      `watch-own` once its PR is open; on `landed` it sends
      `[shuyi-landed]` to every session it told; a landed session
      answers no `[shuyi-intent]`; a peer drops a session on its
      `[shuyi-landed]` and checks a peer's item before a follow-up; a
      non-overlapping `[shuyi-intent]` gets no answer.
- [x] A test pins each of those rules by its command and message shape,
      so a step that drops one fails.
- [x] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- `xtask` tests for `watch-own`: merged, closed, a change that is
  neither, the fallback without `event listen`, and `gh`'s failure
  (exit 3, as `wait-landed`'s).
- `announce/tests.rs`: the step's new rules, pinned by shape.

**Estimated size:** about 350 lines, half of them tests and prose.

## Completion notes

`cargo xtask tickets watch-own <NNNN> [--interval <secs>]`
(`xtask/src/tickets/wait.rs`) finds the ticket's own pull request as
`wait-landed` does (one already merged or closed answers at once), waits
on `gh event listen --resource <url> --event
com.github.pull_request.state.changed.v1`, reads the state with `gh pr
view --json state,mergeCommit` after each exit, and listens again while
the PR is open (at most once every 30 s). It prints `landed <sha>` or
`dropped` (exit 0), or `unknown: <why>` (exit 3) after 3 failed tries in
a row or when there is no PR. Where `gh` answers `event listen` with
`unknown command`, it falls back to `wait-landed`'s poll.

Choices a reader wouldn't expect:
- Each listen carries `--timeout 900s`, and its timeout exit (8) reads
  the state like an event. `gh event listen` replays no event from
  before its stream attached, so a merge between the first state read
  and the attach would otherwise be missed until the subscription
  expires (24 h); the timeout bounds that gap to 15 minutes.
- A change that leaves the PR open (ready for review, made a draft) is a
  warning on standard error, `open: PR #N is OPEN, listening again`,
  not a printed `open`: the command exits only on an answer the session
  acts on.
- `Ran` (`xtask/src/tickets/sessions.rs`) gained the exit `code`, to tell
  gh's timeout from a failure; its other builders and tests set it.
- `xtask/src/main.rs` carries the command and its usage line.

The announce step and `work-ticket` step 6 now say: every session runs
the watch once its PR is open; on the merge it sends `[shuyi-landed]` to
every session it told; a landed session answers no `[shuyi-intent]` and
no `[shuyi-reply]` that asks nothing; a peer drops a session on its
`[shuyi-landed]` and checks a peer's item before a follow-up; a
non-overlapping `[shuyi-intent]` gets no answer.

Guard: `the_step_watches_its_own_pr_and_a_landed_session_goes_quiet`
(`crates/shuyi-crew/src/announce/tests.rs`) pins each rule of the step by
its command and message shape, and the `watch_own_*` tests in
`xtask/src/tickets/wait/tests.rs` pin the watch: merged, closed, a change
that is neither, a listen that times out, the fallback without `event
listen`, an already merged PR, no PR, and gh's failure (exit 3).
`xtask/tests/skills.rs` keeps `work-ticket`'s new phrases (the watch on
every PR, `[shuyi-landed]` to every session told, the silence of a
landed session, a peer dropped on its `[shuyi-landed]`), in place of its
phrase for the old waiter-only `wait-landed <your id>` watch.

Follow-ups: none.

