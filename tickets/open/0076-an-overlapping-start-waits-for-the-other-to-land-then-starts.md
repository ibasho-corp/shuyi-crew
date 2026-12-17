---
id: "0076"
title: "An overlapping start waits on its own: `cargo xtask tickets wait-landed` blocks until the overlapping tickets land, and `work-ticket` runs it in the background, then fetches, checks again, starts from the new `main` and announces again"
type: feature
milestone: "0.3.0"
model: opus-5.5 / gpt-6.1-sol
effort: high
status: todo
blocked_by: []
nick_input: none
completed:
---

# 0076 — An overlapping start waits, then starts

## Context

Nick, 2026-12-17: several sessions he started on named tickets found,
in `work-ticket` step 1, that their ticket overlapped one in flight
(0071's), and each asked whether to go ahead, as step 1 says ("A ticket
the user named isn't skipped: say what it overlaps, and ask"). He
answered "wait until 0071 lands", and every one of them answered by
asking him to tell it when 0071 landed. His words: the detection is a
good first step, but "if an overlap is detected, the wait, merge, hear
back, rebase, and start should be automatic... and then after starting
after a false start the broadcast should happen again".

What exists and what is missing:

- **Detection** is `cargo xtask tickets overlaps` (step 1) and the
  `[shuyi-intent]` messages of 0065 (steps 2 and 3). Both stop at
  telling a human.
- **Hearing back** has nothing. The landing session isn't running when
  its PR merges, and Claude Code wakes a session for CI, conflicts and
  review comments, not for a merge (3752's Context, checked on the
  engine's #809). 3752 is the real channel, a `landed` event in the
  journal with a wake per waiter, but it waits on 3730 and the journal,
  and a single-ticket session here has neither.
- **The harness can wake a session**: a command a Claude Code session
  runs in the background re-invokes it when it exits. So a command that
  blocks until a ticket lands is the wake, with no message server and
  no journal. This ticket is that interim, as 0065 is the interim
  announce; 3752 and 0066 replace the parts they cover when they land.
- **A false start** is a session that announced, or edited, before it
  learned it has to wait. Its peers were told it starts now; after the
  wait, its files and its base have changed, so it announces again.

## Nick input

None.

## Scope

**Touches:** `xtask/src/tickets.rs`, `xtask/src/tickets/wait.rs`, `xtask/src/main.rs`, `xtask/tests/wait.rs`, `xtask/tests/fixtures/wait/`, `.claude/skills/work-ticket/SKILL.md`, `.claude/skills/conduct/SKILL.md`

**In:**
- **`cargo xtask tickets wait-landed <NNNN>... [--interval <secs>]
  [--timeout <secs>] [--json]`**: blocks until every named ticket is
  settled, then exits. Settled, per ticket: **landed** (its file is in
  `tickets/done/` on `origin/main`, or its PR is merged), **dropped**
  (its PR is closed unmerged and its `origin/t<NNNN>-*` branch is gone
  or has no open PR), or **unknown** (`gh` or `git fetch` failed three
  times in a row). It fetches `origin` and asks `gh` once per interval
  (default 120 s, never below 30 s, so it costs no rate limit), and
  reuses the PR and `origin/main` reading `peers` already has (its
  `Runner`), so tests drive it with a fake runner and no network. Exit
  0 when all landed or dropped, 3 on unknown, 4 on `--timeout` (default
  none). It prints one line per ticket as it settles, and with `--json`
  a final summary (each id, its state, its PR and merge commit).
- **`work-ticket` step 1**, for a named ticket that overlaps one in
  flight: instead of asking, the session says in one line what it
  overlaps and that it waits for it to land, then:
  1. In Claude Code, runs `cargo xtask tickets wait-landed <ids>` in the
     background (`run_in_background`) and ends its turn; the exit
     re-invokes it. In Codex, which has no background wake, it runs the
     command in the foreground. It doesn't poll by hand, and it doesn't
     ask the user to tell it.
  2. When the command exits 0: fetch, run the overlap check again on
     the ticket's fresh `Touches:` and the branches now in flight (a new
     overlap waits again, with the same steps), then start from the new
     `origin/main` (step 2). A branch it had already made is rebased on
     `origin/main`; a conflict it resolves, it names in the PR body.
  3. Exit 3 or 4: say what failed in one line and ask, as today.
  The user may still say "start anyway": then it starts, and the
  overlap goes in the PR body as today.
- **The broadcast again**: a session that told its peers (step 2)
  before it learned it must wait sends one `[shuyi-intent]` line to the
  same peers saying it waits on `<ids>`, and after the wait it runs step
  2's *Tell the other sessions* again in full (peers picked anew, as the
  live sessions have changed), with the files of its rebased plan. The
  PR body's `Coordinated:` lines name the wait:
  `Coordinated: waited for 0071 to land (merged <sha>), told the peers again`.
- **Mid-work agreements** (step 3, **me too**): the side that "writes
  against it and lands after" runs the same `wait-landed` in the
  background before its rebase and its PR's last push, rather than
  waiting to be told.
- **`conduct`**: a worker that reports it waits on an overlap isn't
  counted as running work to babysit; the conductor reads its wait in
  the report and doesn't start a second worker on that ticket.
- The skill text says this is the interim wake that 3752 replaces, as
  0065's step names 0066.

**Out (do not do):**
- A `shuyi-crew` command, the journal's `landed` event, or hooks (3752,
  3730, 3731).
- Unnamed tickets: step 1 keeps skipping an overlapping one for the next
  ready one, as today.
- Merging or landing the other ticket's PR, or nudging its session to.
- A message server, a scheduled task, or a cloud trigger (ADR-0187 §8).

## Implementation steps

A suggested plan.

1. `wait.rs`: the pure settle rule over (ticket, PR states, `origin/main`
   tickets) first, with its unit tests, then the loop over a `Runner`
   with an injectable clock so tests don't sleep.
2. The `tickets wait-landed` arm and its help line.
3. `work-ticket` steps 1, 2 and 3 and the PR-body line; `conduct`'s
   reading of a waiting worker.

## Acceptance criteria

- [ ] `wait-landed` on fixtures settles landed (done on `origin/main`), landed (PR merged, done file not yet fetched), dropped, and unknown, each with its exit code, and keeps waiting on an open PR.
- [ ] `--interval` below 30 s is refused; `--timeout` exits 4.
- [ ] `work-ticket` step 1 no longer asks on a named overlap: it waits in the background, checks again, starts from the new `origin/main`, and announces again; it asks only on exit 3 or 4.
- [ ] A false start re-announces: the skill says so, and a test over the skill text (as `xtask/tests/peers.rs` checks 0065's steps) keeps the wait and the second announce in it.
- [ ] Shown on a real overlap: a session started on a ticket overlapping one in flight waited, started on its own when that landed, and told its peers again (on this ticket's PR or the first one after it).
- [ ] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- Unit: the settle rule, one case per state; the interval floor; the
  timeout with a fake clock.
- Integration: `wait-landed` with a fake runner whose PR turns merged on
  the third poll exits 0 after three polls.
- Skill: the wait and the second announce stay in `work-ticket`.

## Completion notes

*(Filled in by the session that completes the ticket: what was done,
the choices a reader wouldn't expect (an interface or a format that
differs from what Scope names, a split), notes for Nick, and always a `Follow-ups:` line naming the
tickets it leaves or saying `Follow-ups: none`. A `bug` adds a `Guard:`
line: what now fails if the problem comes back, or `Guard: none, <why>`.
A criterion that wasn't done stays unticked, `- [ ] ~~…~~ (not done:
moved to NNNN)` or `(not done: dropped, <why>)`.)*
