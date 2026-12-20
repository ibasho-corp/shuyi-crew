---
id: "0149"
title: "cargo xtask ticket start and claim work a ticket that only its branch carries: a branch the course was given, whatever its name, with the ticket not on main yet"
type: feature
milestone: "0.3.0"
model: opus-5.5 / gpt-6.1-sol
effort: medium
status: todo
blocked_by: []
nick_input: none
completed:
---

# 0149 — `ticket start` works a ticket only its branch carries

## Context

0120 lets the user add a ticket to a running course on the branch that
already carries it (`shuyi-crew course --add <id> --branch
<id>=<branch> --pr <id>=<n>`): `step` makes the worker's worktree on
that branch, and the ticket need not be on `main`. The worker then
follows `work-ticket`, whose step 2 is `cargo xtask ticket start <id>`
and `cargo xtask ticket claim <id>`. Both still assume the old world:

- `start` finds the ticket through `origin/main` (`file_on_main`,
  `xtask/src/ticket.rs`) and stops with "ticket NNNN isn't in
  tickets/open/ on origin/main" for a ticket only its branch has;
- `start` knows "this worktree's own branch" only by the name
  `t<NNNN>-…`; a given branch has any name (pull request #120's was the
  conductor's own, `claude/…`), so the worktree isn't recognised;
- `claim` pushes with `--force-with-lease=<branch>:` (create only), which
  origin refuses for a branch that already has its pull request.

In the course "Finish 0.3.0" (2026-12-19) the worker of 0119, whose
ticket was only on #120's branch, hit the first of these and the
conductor worked around it by hand. 0129 (open, on its own branch) makes
`start` write the start commit in a worktree `step` made on a
`t<NNNN>-…` branch; this ticket is the same for a given branch of any
name, and waits on nothing: the two change one function, a merge for
whichever lands second.

## Nick input

None.

## Scope

**Touches:** `xtask/src/ticket.rs`, `xtask/src/main.rs`, `xtask/tests/ticket.rs`, `.claude/skills/work-ticket/SKILL.md`

**In:**
- `ticket start <id>` in a worktree whose checked-out branch carries the
  ticket's file in `tickets/open/` at its head starts it there, whatever
  the branch's name and whether or not `origin/main` has the ticket:
  the start commit when it is `status: todo`, `resumed` when it is in
  progress. No new branch is made.
- `ticket claim <id>` there pushes that branch as it is: a branch origin
  already has is pushed plainly (a fast-forward, never a force), and a
  push origin refuses is reported as today.
- The other sessions' view: `taken` still reads a ticket worked on a
  branch of another name (its open pull request's title, or the branch's
  own `tickets/open/` file in progress).
- `work-ticket` step 2 says so in one sentence, where a conductor's
  brief says the branch was given.

**Out (do not do):**
- Reading Shuyi Crew's journal from `xtask`: the worktree's own branch
  and files say enough.
- `ticket done` and the ticket lint, unless a test shows they need the
  ticket on `main`.

## Implementation steps

1. A temp-repository test first: a branch `review-7` carrying a new
   ticket, checked out in a worktree, `main` without it.
2. Then `start`, then `claim`.

## Acceptance criteria

- [ ] `ticket start` on a branch of another name that carries a `todo`
      ticket `main` lacks prints `started <that branch>` and commits the
      start there (a test).
- [ ] `ticket claim` pushes a branch origin already has, without a force
      (a test).
- [ ] A second worktree asking for the same ticket gets `taken by` (a
      test).
- [ ] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- As in the criteria, with temp repositories and a local `origin`.

## Completion notes

*(Filled in by the session that completes the ticket: what was done,
the choices a reader wouldn't expect (an interface or a format that
differs from what Scope names, a split), notes for Nick, and always a `Follow-ups:` line naming the
tickets it leaves, each item starting with its id or a placeholder
(`engine#?<slug>`), or saying `Follow-ups: none`. A `bug` adds a `Guard:`
line: what now fails if the problem comes back, or `Guard: none, <why>`.
A criterion that wasn't done stays unticked, `- [ ] ~~…~~ (not done:
moved to NNNN)` or `(not done: dropped, <why>)`.)*
