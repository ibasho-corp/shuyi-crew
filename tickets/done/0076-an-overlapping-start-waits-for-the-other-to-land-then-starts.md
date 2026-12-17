---
id: "0076"
title: "An overlapping start waits on its own: the waiting session subscribes to the ticket it waits on, that ticket's session tells each waiter when its PR lands, and the waiter then fetches, checks again, starts from the new `main` and announces again"
type: feature
milestone: "0.3.0"
model: opus-5.5 / gpt-6.1-sol
effort: high
status: done
blocked_by: []
nick_input: none
completed: 2026-12-17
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
- **Hearing back** has nothing. Nick asked for it to be publish and
  subscribe, not polling: the session whose PR lands knows who waits on
  it and tells them. Two facts shape how:
  - **Who waits is known to the publisher only if the waiter says so.**
    0065's replies have `me too`, `tell me` and `concern`, no "I wait
    for yours". So the waiter subscribes: it messages the session of the
    ticket it waits on.
  - **The publisher is asleep when the event happens.** Nick merges
    every PR here on GitHub (`main`'s committer is GitHub on each one),
    when the PR's session is idle, and Claude Code wakes a session for
    CI, conflicts and review comments, not for a merge (3752's Context,
    checked on the engine's #809). GitHub's own push, a webhook, needs a
    server, which ADR-0187 §8 rules out. So someone has to look at
    GitHub to see the merge; the design keeps that look to one place,
    the publisher, never one per waiter. The harness wakes a session
    when a command it ran in the background exits, so a command that
    returns when its own PR merges wakes the publisher, which then
    sends one message per subscriber.
- 3752 is the full channel, a `landed` event in the journal written by
  whatever first sees the merge, with a wake per waiter, but it waits on
  3730 and the journal, and a single-ticket session here has neither.
  This ticket is the interim over the harness's messaging, as 0065 was
  the interim announce (0066 vends it); it keeps 3752's words (`waits`, `landed`) so
  3752 replaces it without a new protocol.
- **A false start** is a session that announced, or edited, before it
  learned it has to wait. Its peers were told it starts now; after the
  wait, its files and its base have changed, so it announces again.

## Nick input

None.

## Scope

**Touches:** `xtask/src/tickets.rs`, `xtask/src/tickets/wait.rs`, `xtask/src/main.rs`, `xtask/tests/wait.rs`, `xtask/tests/fixtures/wait/`, `.claude/skills/work-ticket/SKILL.md`, `.claude/skills/conduct/SKILL.md`

**In:**
- **Subscribe**: a session that must wait sends the waited ticket's
  session (the `address` `shuyi-crew announce` gives for it)
  `[shuyi-reply] <me> → <them>: waits for yours to land`, and the PR
  body's line `Waited on by:` is how the publisher keeps it: the
  publisher adds the subscriber's ticket and address to its own PR body
  (or, before it has a PR, to its notes, carried into the body), so the
  list survives a context compaction and is there for whoever lands.
  It answers `[shuyi-reply] <them> → <me>: ack waits`.
- **Publish**: when a PR with a `Waited on by:` line lands, its
  session sends each subscriber
  `[shuyi-landed] <id> merged <sha>` (or `[shuyi-landed] <id> dropped`
  when its PR closes unmerged), then clears the line. To be awake for
  the merge, a session whose PR has subscribers runs `cargo xtask
  tickets wait-landed <own id>` in the background once its PR is open;
  its exit wakes the session to publish. A landing a session does itself
  (`shuyi-crew land`, a conductor) publishes at once.
- **`cargo xtask tickets wait-landed <NNNN>... [--interval <secs>]
  [--timeout <secs>] [--json]`**, the one look at GitHub: returns when
  each named ticket is **landed** (its file in `tickets/done/` on
  `origin/main`, or its PR merged), **dropped** (its PR closed unmerged
  and no other open PR on its branch), or **unknown** (`gh` or `git
  fetch` failed three times in a row). It reuses the PR and
  `origin/main` reading `tickets sessions` already has (its `Runner`,
  `xtask/src/tickets/sessions.rs`), so tests
  drive it with a fake runner and no network. Interval default 120 s,
  never below 30 s. Exit 0 when all landed or dropped, 3 on unknown, 4
  on `--timeout`; with `--json`, each id, its state, its PR and merge
  commit.
- **Waiting**, `work-ticket` step 1, for a named ticket that overlaps
  one in flight: instead of asking, the session says in one line what it
  overlaps and that it waits for it, subscribes, and ends its turn. It
  doesn't poll, and it doesn't ask the user to tell it.
  1. **On `[shuyi-landed] … merged`** (and `dropped`): fetch, run the
     overlap check again on the ticket's fresh `Touches:` and the
     branches now in flight (a new overlap waits again, the same way),
     then start from the new `origin/main` (step 2). A branch it had
     already made is rebased on `origin/main`; a conflict it resolves,
     it names in the PR body.
  2. **A publisher that can't publish**: no `ack` (the waited session
     is gone, archived, or another clone's), or the waited ticket has
     no session at all. Then, and only then, the waiter runs
     `wait-landed <ids> --interval 900` in the background itself, as
     the fallback.
  3. **Exit 3 or 4** of either command: say what failed in one line
     and ask, as today.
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
  against it and lands after" subscribes the same way and makes its
  rebase and its PR's last push on `[shuyi-landed]`, rather than
  waiting to be told by the user.
- **`conduct`**: a worker that reports it waits on an overlap isn't
  counted as running work to babysit; the conductor reads its wait in
  the report and doesn't start a second worker on that ticket.
- The skill text says this is the interim that 3752 replaces, as
  0065's step named 0066.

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
3. `work-ticket`: subscribe and wait (step 1), the `Waited on by:` line
   and publish (step 6, after the PR opens), the second announce, and
   the `waits`, `ack waits` and `[shuyi-landed]` shapes beside 0065's;
   `conduct`'s reading of a waiting worker.

## Acceptance criteria

- [x] `wait-landed` on fixtures settles landed (done on `origin/main`), landed (PR merged, done file not yet fetched), dropped, and unknown, each with its exit code, and keeps waiting on an open PR.
- [x] `--interval` below 30 s is refused; `--timeout` exits 4.
- [x] `work-ticket` step 1 no longer asks on a named overlap: it subscribes and waits idle, and on `[shuyi-landed]` checks again, starts from the new `origin/main`, and announces again; it watches GitHub itself only when no publisher acks, and asks only on exit 3 or 4.
- [x] A session whose PR has subscribers keeps them in its `Waited on by:` line, watches its own PR, and messages each one when it lands or is dropped.
- [x] A false start re-announces: the skill says so, and a test over the skill text (as `xtask/tests/sessions.rs` checks the announce step) keeps the wait and the second announce in it.
- [ ] Shown on a real overlap: a session started on a ticket overlapping one in flight subscribed, was told by the other's session when that landed, started on its own, and told its peers again (on this ticket's PR or the first one after it). (not done here: shown in part, see the notes; the subscribe and the publish show on the first overlap after this lands, as the criterion allows)
- [x] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- Unit: the settle rule, one case per state; the interval floor; the
  timeout with a fake clock.
- Integration: `wait-landed` with a fake runner whose PR turns merged on
  the third poll exits 0 after three polls.
- Skill: the subscribe, the publish, the fallback and the second
  announce stay in `work-ticket`.

## Completion notes

`cargo xtask tickets wait-landed <NNNN>... [--interval <secs>]
[--timeout <secs>] [--json]` (`xtask/src/tickets/wait.rs`): a pure
settle rule (`settle`) over `origin/main`'s tickets and the PRs, and a
loop over the `Runner` of `tickets sessions` and an injectable `Clock`,
so the tests fake `git`, `gh` and time and never sleep. Exit 0 when
every id has landed or been dropped, 3 after three failed polls in a
row, 4 on `--timeout`; usage error (2) for an `--interval` below 30 s.
`work-ticket` step 1 now waits on a named overlap instead of asking
(*Waiting on an overlap*: subscribe, wait idle, on `[shuyi-landed]`
fetch, check again, start from the new `origin/main` and announce again;
the `wait-landed --interval 900` fallback only when no publisher acks;
ask only on exit 3 or 4; a false start's `waits on` line and second
announce). Step 3's **me too** subscribes the same way. Step 6 has the
publisher's half (*Waited on*: the `Waited on by:` line, watching its
own PR with `wait-landed`, `[shuyi-landed]` to each subscriber).
`conduct` leaves a waiting worker alone and publishes when it lands an
item with subscribers.

Choices a reader wouldn't expect:
- A ticket's PRs are those titled `[NNNN] …` or on its branch
  `t<NNNN>-…`; a `Ticket NNNN: …` PR (the one that wrote the ticket, as
  #70 wrote this one) is not its landing.
- `wait-landed` reads the PRs with its own `gh api` query, which adds
  `merge_commit_sha` (kept only for a merged PR, since GitHub gives an
  open one a test merge's), rather than `tickets sessions`' read.
- The `waits`, `ack waits` and `[shuyi-landed]` shapes are in
  `work-ticket`, not in Crew's vended announce step (`shuyi-crew
  announce --step`, 0066): they are this repository's interim, and
  `wait-landed` is its own xtask. 0066's guard in
  `xtask/tests/sessions.rs` refused any `[shuyi-reply]` in
  `work-ticket`; it now refuses the announce step's own reply words
  (`me too:`, `tell me <what>`, `concern <what>`), which a copy would
  carry, so the wait's replies pass and a copy still fails.
- A publisher whose `wait-landed` exits 3 sends `[shuyi-landed] <id>
  unknown: <what failed>`, which the waiter reads as its own exit 3; the
  ticket's Scope named no shape for it.
- The skill guard is in `xtask/tests/skills.rs` (0067's phrase list),
  not a new file.

Shown on a real overlap, in part: this session, started on 0076 while
0045 (#75) was in flight, waited instead of starting; when 0045 landed
it fetched, checked again, found a new overlap with 0067 (#80) and
waited again on its own, then started from the new `origin/main` once
0067 landed and told its peers (0025, 0077). It watched GitHub itself
(the fallback), since no publisher had the skill yet; the subscribe and
the publish show on the first overlap after this lands.

Coordinated: told 0025 (`local_7cede036-33a9-427a-9097-ad29bbed6ada`) and 0077 (`local_bab599c1-f4e6-49cc-b2e1-4fd724bcea04`) after the claim; no overlap with either
Coordinated: waited for 0045 to land (merged a497e113229a19b9f64aa959aa0db12a2ea49b14) and 0067 (merged c51ccf007bd0ac7cef11897700e3d8c68112ffc8)

Follow-ups: none
