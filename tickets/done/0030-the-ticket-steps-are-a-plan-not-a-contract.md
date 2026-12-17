---
id: "0030"
title: "A ticket's steps are the writer's suggested plan, not a contract: the work-ticket and write-ticket skills and the template say so, the per-ticket Split lines give way to one rule with its reason, and the stale selection clause says when it holds"
type: infra
milestone: "0.2.0"
model: sonnet-5 / gpt-6.1-terra
effort: low
status: done
blocked_by: []
nick_input: none
completed: 2026-12-16
---

# 0030 — A ticket's steps are a plan, not a contract

## Context

"Unhobbling agent harnesses" (claude.dev blog, 2026-12-08) finds that
structure written for an earlier model over-constrains a newer one.
One of its patterns is fixed process guidance: a fixed step order, a
sprint-like split, or a rule with no reason, where a goal, its reason
and completion criteria would do. Its advice is to prescribe order only
where order truly matters, and to have every kept rule say when it
applies and why.

This repository's ticket process has three such places:

- **The steps as a contract.** The `work-ticket` skill's step 3 says
  "Implement the steps in order. A step that turns out wrong: deviate
  minimally and say so in the completion notes." The template asks for
  "deviations" in the completion notes. So every done ticket has a
  `Deviations:` block, even with nothing to say (0008 and 0009 write
  "No deviation from the steps."). The real ones (0001's git trees API,
  0010's wrapped conflicts answer and `PlanV1`) were good choices made
  against steps written before the code existed. Scope In/Out and the
  acceptance criteria already define done; the steps are the writer's
  guess at an order.
- **The Split lines.** Fourteen open tickets carry "**Split:** past
  1,000 lines, split off X into a new ticket" (3704, 3705, 3706, 3708,
  3709, 3710, 3712, 3714, 3719, 3730, 3732, 3736, 3751, 3768). Nothing
  says why the rule exists. Every done ticket that went past the line
  (3701, 3703, 0010) declined to split and spent a paragraph on why:
  the named part had its own criteria in the ticket, or the count was
  test and doc lines that don't make review harder.
- **A stale scope.** `work-ticket` step 1 ends "This selection holds
  until 0001 and the planner exist." Both are done (0001, 3701, and
  0010's `shuyi-crew plan`), yet this repository has no
  `shuyi-crew.ron`, so the hand selection is still the one that works
  here. Read literally, the rule has expired.

The ticket lint (`xtask/src/ticket_lint.rs`) checks the completion
notes only for `Follow-ups:`, so none of this touches a gate. (`AGENTS.md`
rule 14 says the lint asks for a bug's `Guard:` too; it doesn't yet,
and 0023 adds that check.)

Amended on 2026-12-13, a second pass against the post's prompt-audit
and harness-audit docs, which found four more places in the same files:

- **Two sessions take the same ticket.** Step 1 picks the lowest ready
  id, and `status: in-progress` lives only on an unpushed local branch,
  while several worktrees of this clone are live at once. Two sessions
  told "do the next ticket" pick the same one, and nothing either can
  see marks it taken until a PR opens (prompt-audit, coordination gap).
- **The start step isn't safe to repeat** (harness-audit, H4). Step 2's
  `git switch main` fails in a worktree while `main` is checked out in
  another, and `git switch -c` fails on a resumed session or 3708's
  replacement worker, whose prompt starts with `/work-ticket NNNN`.
- **Three gate lists that disagree** (prompt-audit, duplication). The
  template's last criterion leaves out `cargo xtask ticket-lint`, which
  `AGENTS.md` rule 9 and `work-ticket` step 4 require, and most open
  tickets still list `cargo test --workspace` from before 0009's switch
  to nextest. A worker ticking its ticket's own list can skip a gate.
  The list belongs in one place: rule 9.
- **The template's default model** (prompt-audit, a per-model value).
  `model: sonnet-5 / gpt-6.1-terra` is the seed commit's placeholder,
  and 3708 starts each worker with its ticket's model. The target for
  workers is Opus 5.5, which the Opus 5.5 section of Anthropic's
  model-migration guide names the default for most work, agentic coding
  included, with a default effort of `medium`. The pairs follow Shuyi
  Engine's convention, so the whole pair changes. This ticket's own
  `sonnet-5` at `low` effort stays: it is a chosen pair for a prose
  change.

A third pass the same day, against Anthropic's shared skills
(`anthropics/skills`, commit c82f95b), found two more:

- **A branch checked out in another worktree** (as
  `claude-api/shared/managed-agents-self-hosted-sandboxes.md` refuses to
  reuse a mount another sandbox holds). Local branches are shared by
  every worktree of a clone. Step 1 counts a ticket as taken only by an
  origin branch or an open PR, and step 2 resumes any local `t<NNNN>-*`
  branch. Between one session's branch creation and its claiming push,
  which waits on rule 9's gates for minutes, a session in another
  worktree picks the same ticket, "resumes" the branch, and its `git
  switch` fails because the branch is checked out elsewhere; the skill
  doesn't cover that case.
- **No stop when nothing is ready** (as
  `claude-api/shared/preserved-thinking-migration.md` step 1 says
  "nothing to migrate: say so and stop", and
  `claude-api/shared/prompt-audit.md` groups 2 and 3 ask a skill's
  description to say when not to use it). Step 1 covers a named ticket
  that isn't ready, but not the case where no ticket is ready and
  untaken, which the taken-ticket skip above makes more likely; an
  unattended session would improvise. The skill's description gives
  triggers but doesn't say that writing or amending tickets is
  `write-ticket`'s.

## Nick input

None.

## Scope

**In:**
- **`work-ticket` step 3**, reworded: meet every acceptance criterion
  within Scope. The steps are the writer's suggested plan; follow
  their order where the ticket says order matters, and otherwise choose
  your own path. In the completion notes, name only the choices a
  reader would not expect (an interface or a format that differs from
  what Scope names). Anything else worth doing still becomes a ticket,
  and the `AGENTS.md` rules it lists stay.
- **`tickets/TEMPLATE.md`**: the heading `## Implementation steps`
  stays (the open tickets keep their shape), with one line under it:
  "A suggested plan; say where order matters and why." The completion
  notes' note drops "deviations" and asks for the unexpected choices
  instead. `Follow-ups:`, `Guard:` and the unticked-criterion form stay.
- **`write-ticket` step 3**: the steps are a suggestion, and a step
  whose order is a real constraint says why (as 3719's step 6 and
  3710's step 4 do: the engine request is filed only after the format
  is settled).
- **The Split lines.** The fourteen `**Split:**` lines are removed from
  the open tickets; `**Estimated size:**` stays as information. One rule
  with its reason goes in `tickets/README.md`, and `write-ticket` points
  at it: split when a part can land green and be useful on its own, and
  keeping it would make the PR hard to review or hold back work others
  wait on; leave unsplit a part whose acceptance criteria are in this
  ticket. The implementer chooses the cut, and a split is a new ticket
  with `blocked_by` (one ticket = one branch = one PR).
- **`work-ticket` step 1's last sentence**, reworded: use this
  selection until this repository has a `shuyi-crew.ron` that
  `shuyi-crew plan` can read (0022); then take the wave `plan` prints. The
  blocker check, "unable to check an `engine#` id: don't start it", and
  never starting a `Parked:` ticket stay as they are.
- **`work-ticket` step 1, a taken ticket.** First `git fetch --prune
  origin`: a clone's `origin/t*` refs are as old as its last full
  fetch, and step 2's `git fetch origin main` refreshes only `main`.
  A ticket with a branch `origin/t<NNNN>-*` or an open PR titled
  `[NNNN]` is taken: skip it and take the next ready one. Say why:
  other sessions of this clone and other clones work tickets at once,
  and the pushed branch is what they can see. The check stays when
  step 1 takes `plan`'s wave (0022): `plan` reads only this clone's
  journal and claims, and the ready command reads `status` on `main`,
  so neither sees a start pushed on a branch. A taken id in the wave is
  skipped the same way. The skip is for a ticket step 1 chooses; a
  ticket the user named (`/work-ticket NNNN`, as 3708's replacement
  worker is started) goes to step 2 even with a pushed branch, and
  step 2 resumes on it.
  A ticket is also taken when a local branch `t<NNNN>-*` is checked out
  in another worktree of this clone (`git worktree list --porcelain`):
  skip it and say why, a named ticket included (say it is taken, and
  ask).
- **`work-ticket` step 1, nothing ready.** When no ticket is ready and
  untaken, list each one that is blocked, taken or parked with its
  reason, and stop without creating a branch. The skill's description
  adds: not for writing or amending tickets (`write-ticket`).
- **`work-ticket` step 2 becomes "Start or resume".** If a branch
  `t<NNNN>-*` exists locally or on origin, or a PR for the ticket is
  open, continue on it and leave its status as it is. A local branch
  with no origin branch of its name is a start whose claim never
  landed (its gates or its push failed): resuming it runs step 4's
  checks and the claiming push below before any other work. When origin
  does have a branch of its name, the local branch's status commit (the
  one with its claim token) tells the two apart: if origin's branch
  contains it (`git merge-base --is-ancestor <commit>
  origin/<branch>`), it is this clone's pushed claim; if not, another
  session claimed the ticket after this one's claim failed, and the
  session takes the refused-push path below at once, with no checks and
  no push. A claim being this clone's doesn't show that no other session
  works the branch now: git can't tell whether a session in another
  clone has ended. So a session continues on origin's branch, with or
  without a local copy, only when (a) origin's branch is at a head this
  clone's journal recorded for that start (its own claiming push, or the
  head a `finish` or 3708's `ended-unfinished` names; a standalone
  `/work-ticket` session writes these too, a journal `start` with its
  claiming push's head and a `finish` with the branch's head when it
  ends, and where Crew isn't built there is no journal, so it always
  asks), no session of
  that start is still open here (where the local branch points doesn't
  matter, so fast-forwarding it first proves nothing): a commit on origin that no record here names means a
  session elsewhere took the branch up, and this clone's journal can't
  say whether it has ended; or (b) it is the replacement 3708's conductor
  launched for that start. Otherwise it says the ticket's branch may
  still be in use elsewhere and asks the user, and continues only on
  their yes. Continuing means working from origin's tip: under (a),
  (b) or the user's yes, a local branch that lacks origin's commits is
  first fast-forwarded to it (`git switch <branch>`, the branch the
  check above found, whatever slug it has, then
  `git merge --ff-only origin/<branch>`, so the merge never moves
  whatever branch the session was on, such as `main`);
  one that has diverged (commits of its own too) is kept as it is, and
  the session names it and origin's branch and stops for the user, as
  on the refused-push path (no automatic rebase). A session in another clone that resumed the branch and
  has pushed nothing yet leaves no trace this clone can read; that is a
  documented limit, and the two pushes then diverge, which the next
  push's refusal shows. A local
  branch is resumed only when it is checked out in no worktree, or is
  the one already checked out in this session's own worktree. Otherwise
  `git fetch origin main`, then `git switch -c t<NNNN>-<slug>
  origin/main` (which works in a worktree while `main` is checked out
  elsewhere), where `<slug>` is the ticket file's name after `NNNN-`,
  so two sessions starting one ticket name the same branch. Set
  `status: in-progress` and commit, with a random claim token in the
  message: two sessions with one author can otherwise make the same
  commit in the same second, and git answers the second push
  "Everything up-to-date" with exit 0, so both would think they won.
  Then run step 4's checks (rule 9 holds before every push, this one
  included), and push with
  `git push --force-with-lease=refs/heads/<branch>: origin <branch>`,
  which creates the branch only if origin has none of that name. That
  push is the claim, and step 1 of another session sees it. If it
  fails, `git ls-remote origin refs/heads/<branch>` says why: a branch
  there at a commit other than this session's means another session
  took the ticket first, so delete the local branch and go back to
  step 1 (a ticket the user named: say it is taken, and ask). The
  branch is deleted only while its tip is its status commit, so nothing
  but the claim is lost; one with commits after it (work made after a
  failed claim, or this clone's claim that another clone rewrote on
  origin) is kept as it is, and the session names it and origin's
  branch, and stops for the user. Any other
  failure (offline, no rights, a refusing hook, or `ls-remote` itself
  failing) keeps the local branch, reports the error and stops; the
  next run resumes it and pushes again.
- **One gate list.** `tickets/TEMPLATE.md`'s last criterion becomes
  "- [ ] The checks in `AGENTS.md` rule 9 pass." `work-ticket` step 4
  gains one clause: the gates are rule 9's, whatever an older ticket's
  last criterion lists.
- **The default model pair.** `tickets/TEMPLATE.md` and the example in
  `tickets/README.md` read `model: opus-5.5 / gpt-6.1-sol` and
  `effort: medium` (the effort is already `medium`; only 0012's sweep
  changes it). `write-ticket` step 3 says a cheaper pair or a
  higher effort is set per ticket, with its reason in Context. No
  existing ticket's model or effort changes (0012's sweep measures
  effort first).
- While editing these files, any line that gives a rule with no reason
  or scope gets its reason, and none gains an emphasis word. No rule is
  removed: the repository's rules in `AGENTS.md` are boundaries.

**Out (do not do):**
- Rewriting the Implementation steps or the completion notes of other
  tickets, open or done: they read as suggested plans from now on.
- A `shuyi-crew.ron` for this repository: 0022.
- The ticket lint's `Guard:` check: 0023.
- The last criterion of other open tickets: they keep their old gate
  lists, and step 4's clause says rule 9 wins.
- `AGENTS.md`'s rules themselves, the CI gates and the ticket lint's
  checks.

## Implementation steps

A suggested plan; the order doesn't matter.

1. The two skills and the template.
2. `tickets/README.md`'s split rule, and the fourteen `Split:` lines.
3. `work-ticket` steps 1 and 2.

## Acceptance criteria

- [x] `work-ticket` no longer says "in order" or "deviate minimally";
      it says the steps are a suggested plan, when order binds, and
      what the completion notes name.
- [x] `tickets/TEMPLATE.md` keeps `## Implementation steps` with its
      one line, and its completion-notes note no longer asks for
      deviations.
- [x] `grep -l '^\*\*Split:\*\*' tickets/open/*.md` finds nothing, and
      `tickets/README.md` has the split rule with its reason.
- [x] `work-ticket` step 1 says the hand selection holds until this
      repository has a `shuyi-crew.ron`, and keeps the blocker and
      Parked rules.
- [x] `work-ticket` step 1 runs `git fetch --prune origin` first, skips
      a ticket with an `origin/t<NNNN>-*` branch or an open `[NNNN]` PR,
      says why, and keeps that check on `plan`'s wave; a ticket the
      user named with a pushed branch is resumed on it, not skipped.
- [x] Two worktrees of one clone start one ticket: while the first
      runs its gates before its claiming push, the second skips the
      ticket and names the other worktree.
- [x] `work-ticket` step 1 says what to do when nothing is ready and
      untaken (list each with its reason, stop, no branch), and its
      description says it is not for writing or amending tickets.
- [x] Running `work-ticket`'s start twice on one ticket, in a worktree
      while `main` is checked out elsewhere, leaves one branch and one
      status commit, pushed.
- [x] Two sessions in two clones starting one ticket at once: one push
      creates the branch, the other is refused, and that session goes
      back to step 1, also when both commit as one author in the same
      second (the claim token makes the commits differ). Step 2 runs
      step 4's checks before its push.
- [x] A start whose gates fail leaves a local branch with no origin
      branch; the next run resumes it and runs the checks and the
      claiming push before other work. A claiming push to an
      unreachable origin keeps the local branch and reports the error,
      not a lost claim.
- [x] A start whose gates failed, then another clone's claim of the
      same branch name: a run naming the ticket (`/work-ticket NNNN`)
      doesn't resume the local branch; it deletes it, says the ticket
      is taken, and asks. A local branch whose status commit origin's
      branch contains is resumed.
- [x] The refused-push path, with a local branch holding a commit after
      its status commit (origin's branch not containing it): the branch
      is not deleted; the session names it and origin's branch, and
      stops.
- [x] A named ticket whose branch is on origin, with no local branch
      and no record in this clone's journal that the pushing session
      ended, is not resumed: the session says the branch may be in use
      elsewhere and asks. With a `finish` or `ended-unfinished` for that
      start, or as 3708's replacement worker, it resumes. A session that
      still has its local branch, when origin's branch has commits the
      local one lacks (another clone resumed and pushed), is not
      resumed either without that record: it says the branch may be in
      use elsewhere and asks. Nor is one whose journal records that its
      start's last session ended, when origin's branch has moved past
      the head that record names: it asks too, even when it first
      fast-forwards its local branch to origin's tip. Only 3708's
      replacement worker resumes without asking in that case.
- [x] A session resuming under a `finish`/`ended-unfinished` record or
      as 3708's replacement, whose local branch lacks commits origin's
      branch has, fast-forwards to origin's tip before any work; one
      whose local branch has diverged from origin's keeps it, names
      both branches, and stops.
- [x] `tickets/TEMPLATE.md`'s last criterion points at `AGENTS.md`
      rule 9, and `work-ticket` step 4 says rule 9's gates win.
- [x] `tickets/TEMPLATE.md` and `tickets/README.md`'s example read
      `opus-5.5 / gpt-6.1-sol` at `medium`, and `write-ticket` says when
      and why a ticket sets another pair or effort.
- [x] Validated by a before/after eval where one exists: if 0012's
      candidate arm runs, a round compares this commit with `main`
      (score and cost) and the PR records it; if not, the completion
      notes say so, and 0012's first round includes this change.
- [x] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- None new: the change is to prose. `cargo xtask ticket-lint` runs over
  the edited tickets.

## Completion notes

Done. `work-ticket` step 1 now fetches with `--prune`, skips a taken
ticket (an origin branch, an open `[NNNN]` PR, or a branch checked out
in another worktree) and says why, keeps that skip on `plan`'s wave,
holds the hand selection until a `shuyi-crew.ron` exists (0022), and
stops with a list when nothing is ready; its description sends ticket
writing to `write-ticket`. Step 2 is "Start or resume", with the
create-only claiming push, the claim token, the ancestor check and the
journal-or-ask rule for an origin branch. Step 3 makes the steps a
suggested plan; step 4 names rule 9's gates; step 5 asks for the
unexpected choices. `tickets/TEMPLATE.md`, `tickets/README.md` (a
*Splitting* section, the model pair) and `write-ticket` follow.

The git behaviour step 2 rests on was checked in a scratch repository:
`git switch -c <b> origin/main` works in a worktree while `main` is
checked out in another; switching to a branch checked out elsewhere
fails ("already used by worktree"); of two clones pushing one branch
name with `--force-with-lease=refs/heads/<b>:`, the second is refused
and `merge-base --is-ancestor` then shows its status commit missing
from origin's branch; without a token, two same-author same-second
commits are identical and the second push prints "Everything
up-to-date" with exit 0.

Choices a reader wouldn't expect:
- Ten `**Split:**` lines were removed, not fourteen: 3704, 3705, 3706
  and 3708 were done before this ticket started.
- Step 4 points at rule 9 instead of keeping its own copy of the gate
  list, which would have been the third list the ticket set out to
  remove.
- `shuyi-crew journal start` records no head, so the head a resume
  compares against is the one a session's `journal finish ...
  ended-unfinished --why "head <sha>: ..."` names; step 6 now has every
  session that ends write that record. A start with no such record is
  one a session may still hold, so step 2 asks.
- Step 3 points at the *Splitting* rule, and `write-ticket` says the
  `**Estimated size:**` line is information and when a ticket sets
  another model pair or effort.

Eval: 0012's candidate arm isn't built (0012 is open), so no
before/after round ran; 0012's first round includes this change.

The gates passed, but the first `cargo nextest run` failed one test
this change doesn't touch,
`landings_of_an_item_whose_lander_lives_are_queued_and_one_run_after_it_lands`,
on a machine with many worktrees building; the full rerun passed (565
of 565). It is added to 0070, which covers tests whose time windows
fail under load. (An earlier `cargo clippy` run crashed rustc itself
compiling `syn`, STATUS_STACK_BUFFER_OVERRUN; it passed with `-j 4`.)

Follow-ups: none (the flaky test is added to 0070).
