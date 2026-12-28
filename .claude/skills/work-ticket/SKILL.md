---
name: work-ticket
description: Pick up, implement, verify, archive and open a PR for exactly one ticket from tickets/open/. Use whenever asked to "work ticket NNNN", "do the next ticket", or start any implementation work in this repository. Not for writing or amending tickets: that is `write-ticket`.
---

# Work a ticket

One ticket = one branch = one PR. Do only what the ticket says; CI and
this page are the review.

`shuyi-crew <args>` below is plain `shuyi-crew`: in this repository it
runs this worktree's own build, and says when to rebuild it (`AGENTS.md`,
*Environment*).

1. **Choose.** First `git fetch --prune origin`: a clone's `origin/t*`
   refs are only as fresh as its last full fetch, and step 2's fetch
   refreshes only `main`.

   A ticket is **ready** (`tickets/README.md`, *Blockers*) when it has
   `status: todo`, isn't `Parked:`, and every `blocked_by` id is done:
   - this repository's id: its file is in `tickets/done/`;
   - an `engine#NNNN`: Shuyi Engine's `main` has it in `tickets/done/`,
     read with
     `gh api repos/ibasho-corp/shuyi-engine/contents/tickets/done --jq '.[].name'`
     (a name starting `NNNN-`).

   A ticket is **taken** when origin has a branch `t<NNNN>-*`, an open
   PR is titled `[NNNN] …` (`gh pr list --state open --search "[NNNN]
   in:title"`), or a local branch `t<NNNN>-*` is checked out in another
   worktree of this clone (`git worktree list --porcelain`). Other
   sessions of this clone, and other clones, work tickets at once, and
   a pushed branch or a checked-out one is all they can see of each
   other: `status: in-progress` lives on the branch, not on `main`.

   Take a ticket the user named, or else the first of the wave
   `shuyi-crew plan` prints (this repository's `shuyi-crew.ron` names
   its commands, 0022) that isn't taken and doesn't overlap one in
   flight; where `shuyi-crew` isn't built in this clone, the lowest id
   that is ready (`cargo xtask tickets ready`), not taken and not
   overlapping. Say which you skipped and why. Skip a taken id even in
   `plan`'s wave: `plan` reads only this clone's journal and claims, and
   the ready command reads `status` on `main`, so neither sees a start
   pushed on a branch by another clone.

   A ticket **overlaps one in flight** when its `**Touches:**` line and
   that of a ticket on an `origin/t*` branch can name one file or one
   exclusive resource: `cargo xtask tickets overlaps <NNNN> <in-flight
   NNNN>...` (the ids of the `origin/t<NNNN>-*` branches, other than
   its own) prints each, with why, and exits 1. Skip it, on `plan`'s
   wave too: `plan` doesn't see another clone's pushed start, so this
   check is the only one that does (0030's skip of a taken id covers
   that ticket alone, not its overlaps). A ticket the user named isn't
   skipped: it waits for the tickets it overlaps to land, on its own
   (*Waiting on an overlap*, below), and doesn't ask. `Touches:` is an estimate,
   so the check is advisory, and it is only as fresh as this step's
   fetch: two clones that fetch before either's claiming push lands can
   start two overlapping tickets (different branches, so both claims
   succeed). That window stays open; a missed overlap costs a conflict
   at the PR or in `land`'s rebase.

   - **A named ticket with a branch on origin or an open PR** isn't
     skipped: it goes to step 2, which resumes it (this is how 3708's
     replacement worker, started with `/work-ticket NNNN`, finds its
     branch). One checked out in another worktree is: say it is taken,
     name the worktree, and ask.
   - **Unable to check an `engine#` id** (no `gh`, offline, an error):
     don't start the ticket, because its blocker may not be done; say
     why, and take the next ready one.
   - **A named ticket that isn't ready**: say what it waits for, and
     ask.
   - **Never start a `Parked:` ticket**: starting one is Nick's call
     (`AGENTS.md` rule 3).
   - **Nothing ready, not taken and not overlapping**: list each open
     ticket that is blocked, taken, overlapping or parked with its reason, and stop without creating
     a branch, so an unattended session ends with an answer rather than
     an improvised task.

   **Waiting on an overlap** (ticket 0076), for a named ticket that
   overlaps one in flight. It is the interim over the harness's
   messaging that 3752's `landed` event and its wake replace, keeping
   their words (`waits`, `landed`), as step 2's announce is 0066's.
   Say in one line what it overlaps and that it waits for it, then:
   - **Subscribe.** Find the session of each ticket it waits on: run
     step 2's `shuyi-crew announce <NNNN> --me <your address> --sessions
     <file> --json` (the step `shuyi-crew announce --step` prints says how
     to list the sessions), and take the `address` of the `tell` entry
     whose `item` is that ticket. Send it, with the harness's messaging,
     `[shuyi-reply] <NNNN> → <theirs>: waits for yours to land`. Its
     session answers `[shuyi-reply] <theirs> → <NNNN>: ack waits`
     (step 6, *Waited on*).
   - **Wait idle**: end the turn. Don't poll, and don't ask the user to
     tell you when it lands: its session tells you.
   - **On `[shuyi-landed] <theirs> merged <sha>`** (or `dropped`):
     `git fetch --prune origin`, then run step 1's overlap check again on
     the ticket's `Touches:` as `origin/main` has it now and the
     `origin/t*` branches now in flight. A new overlap waits again, the
     same way. Else start (step 2) from the new `origin/main`. A branch
     it had already made is rebased on `origin/main`
     (`git rebase origin/main`); a conflict it resolves, it names in the
     PR body.
   - **A publisher that can't publish**: no `ack waits` by your next
     turn (its session is gone, archived, or another clone's), or no
     `tell` entry has that ticket (no session works it). Then, and only
     then, watch GitHub yourself: `cargo xtask tickets wait-landed <ids>
     --interval 900` in the background; its exit wakes you, and exit 0
     reads as `[shuyi-landed]` for each id it prints `landed` or
     `dropped`.
   - **Exit 3 or 4** of `wait-landed`, yours or the publisher's (it says
     so): say what failed in one line, and ask.
   - **"Start anyway"** from the user: start (step 2), and name the
     overlap in the PR body.
   - **A false start**, a session that ran step 2's announce, or edited,
     before it learned it must wait: send one `[shuyi-intent]` line to
     the sessions it told, `[shuyi-intent] <NNNN> waits on <ids>: its
     files are on hold`. After the wait, it runs step 2's *Tell the
     other sessions* again in full, the peers picked anew (the live
     sessions have changed), with the files of its rebased plan.
   - **The record**, one `Coordinated:` line per wait in the PR body:
     `Coordinated: waited for <id> to land (merged <sha>), told the peers
     again` (`dropped` for one closed unmerged).
2. **Start or resume** with `cargo xtask ticket start <NNNN>`, adding
   `--named` for a ticket the user named. The command does the exact git
   steps, so no session builds another branch name or pushes another
   way: it runs `git fetch --prune origin`, and a ticket's branch is
   `t<NNNN>-<slug>`, where `<slug>` is the ticket file's name after
   `NNNN-`, so two sessions starting one ticket name the same branch and
   its push decides between them. It prints one line:
   - **`taken by <what>`** (exit 3): a branch `t<NNNN>-*` is checked out
     in another worktree of this clone, or, without `--named`, origin has
     one or an open PR is titled `[NNNN] …`. It changed nothing. Go back
     to step 1; a ticket the user named: say what holds it, and ask. A
     warning that the open PRs weren't checked (no `gh`, offline) means
     that check didn't run: look with `gh pr list` before going on.
   - **`resumed <branch>`**: this worktree was on the ticket's branch
     with the ticket already started (`status` no longer `todo`),
     or it switched to the local branch (checked out in no worktree),
     or, with `--named`, to origin's branch, fast-forwarded to origin's
     tip and tracking it. It commits nothing and leaves `status` as it
     is. Then:
     - **No origin branch of its name**: a start whose claim never
       landed (its gates or its push failed). Run step 4's checks and
       the claim below before any other work.
     - **Origin's branch**: git can't tell whether a session elsewhere
       still works it, so work on it only when (a) this clone's journal
       records that the start's last session ended (a `finish`, or
       3708's `ended-unfinished`) and none of that start is open here
       since, and origin's branch is still at the head that record names
       (a commit no record here names means a session elsewhere took the
       branch up); or (b) this session is the replacement 3708's
       conductor launched for that start. Without a journal (no
       `shuyi-crew.ron`, or Crew not built here) neither holds.
       Otherwise say the branch may still be in use elsewhere and ask;
       continue only on the user's yes.
   - **`started <branch>`**: it created the branch from `origin/main`
     (this works in a worktree while `main` is checked out in another),
     set `status: in-progress` and committed it as `[NNNN] Start (claim
     <token>)`, the token 16 random hex characters: two sessions with one
     author could otherwise make the same commit in the same second, git
     would answer the second push "Everything up-to-date" with exit 0,
     and both would think they won. On this worktree's own `t<NNNN>-…`
     branch with the ticket still `status: todo` (a branch a conductor's
     `step` made), it writes that same commit there and creates nothing
     (ticket 0129).
   - **An error** (exit 1): uncommitted changes in this worktree (the
     command refuses to carry them onto the branch), a ticket not open
     with `status: todo` on `origin/main`, or git's own failure. A local
     branch that has **diverged** from origin's is left as it is: if
     its tip is its own status commit, origin's branch doesn't contain,
     another session claimed the ticket after this one's claim failed:
     `git switch --detach origin/main`, delete the branch, and go back to
     step 1. Otherwise name it and origin's branch, and stop for the
     user. No automatic rebase.

   **A conductor's worker** (ticket 0129), in the worktree and on the
   branch its conductor's `step` made, still runs this step: `cargo
   xtask ticket start <NNNN> --named`, which prints `started <branch>`
   and writes the start commit, then *The claim* below. Its brief's
   "Its start is written; never start another" is the journal's start
   (`step` wrote it), not these two
   commands. A start commit is never written by hand, and `status`
   never set by an edit: an uncommitted change to the ticket's file
   makes `ticket start` refuse, so commit or undo it first. Where the
   brief's branch was given to the course (any name, the ticket maybe not
   on `main` yet), the same two commands work the ticket on that branch:
   `start` makes no other, and `claim` fast-forwards it on origin, never
   with a force (ticket 0149).

   A session in another clone that resumed the branch and has pushed
   nothing yet leaves no trace this clone can read. That is a known
   limit: the two then diverge, and the next push's refusal shows it.

   **The claim.** Run step 4's checks (rule 9 holds before every push,
   this one included), then `cargo xtask ticket claim <NNNN>`: the push
   `git push --force-with-lease=refs/heads/<branch>: origin <branch>`,
   which creates the branch only if origin has none of that name. That
   push is the claim: step 1 of every other session sees it. Where
   there is a journal, `shuyi-crew journal start <NNNN>` follows it
   (*Your session's handle*, below). The claim prints:
   - **`claimed <branch>`**: origin has the branch at this worktree's
     commit (a second run says so again).
   - **`taken by origin/<branch> at <commit>`** (exit 3): another
     session took the ticket first. If the local branch's tip is its
     status commit, only the claim is lost: leave the branch (`git
     switch --detach origin/main`), delete it, and go back to step 1 (a
     ticket the user named: say it is taken, and ask). If it has commits
     after the status commit (work made after a failed claim, or this
     clone's claim that another clone rewrote), keep it as it is, name
     it and origin's branch, and stop for the user.
   - **An error** (offline, no rights, a refusing hook, or origin unable
     to say why the push failed): keep the local branch, report the
     error and stop. The next run resumes it and claims again.

   **Your session's handle** (ticket 0087), so the studio map can open
   the session that works the ticket:
   - **A session the user started** (no conductor's brief) records its
     own: `shuyi-crew journal start <NNNN> --own <handle>`, the handle
     in the desktop app the `sessionId` that `get_session` of `self`
     gives. Where the harness gives no id of its own session, leave
     `--own` out. A new chat that resumes the branch records its own the
     same way.
   - **A conductor's worker** (its brief says *Its start is written*)
     passes no `--own` and no `--session`: its conductor records its
     handle. Shuyi Crew journals an `--own` only on a run a session
     started with one and no conductor's handle is on, so a worker's
     never takes its conductor's place, whichever comes first; it says
     "`--own` journaled nothing" and exits 0.

   **Tell the other sessions** which files you start on, after the
   claiming push and before the first edit of the ticket's files, for
   every ticket: follow the step `shuyi-crew announce --step` prints, now
   and through the ticket (Shuyi Crew vends it, ticket 0066).
3. **Implement.** Done is every acceptance criterion met within Scope.
   The Implementation steps are the writer's suggested plan, written
   before the code existed: follow their order where the ticket says
   order matters and why, and otherwise choose your own path. Anything
   else worth doing becomes a ticket (`write-ticket`), never code in
   this PR, so each PR stays one reviewable change. A standing rule Nick
   gives in chat is work too: write its ticket with `write-ticket`, or
   tell your conductor, and never keep it only in an agent's memory
   (`AGENTS.md` rule 2). Keep `AGENTS.md`'s
   rules: no engine crate, no parsing of a project's files, state only
   under `refs/shuyi-crew/*` and `<git common dir>/shuyi-crew/`, the mod
   fails open, the planner pure. When the environment or the ticket, not
   the code, is what's wrong, report it (`shuyi-crew problem <item>
   --kind env|tool|ticket|other --what <text>`) and carry on with what
   doesn't depend on it, unless it is blocking, which stops you at your
   next checkpoint. In a problem, a report or any `--why`, name what is
   broken, never a secret value or a file's contents: a text with a
   known credential shape is refused.
   **What needs Nick is asked in this session** (ticket 0089): the
   ticket's `nick_input` (a decision, a setup, a sign-off) or a product
   question that comes up, never a technical one. A conductor's worker
   asks for no sign-off: `shuyi-crew land` run again on the green pull
   request shows Nick the change itself, and he answers in the main chat
   (ticket 0166, its brief says how it ends). A change to how Shuyi Studio
   looks is always a sign-off: where the ticket lint says so, set
   `nick_input: sign-off` in the ticket (0132). Where there is a
   journal, run `shuyi-crew journal ask <NNNN>`, then end the turn on the
   question, in Nick's words (no id, branch or path). In a chat of the
   desktop app, show it in the app's card (`mcp__ccd_turn__wrap_up`, a
   button for each answer), the last thing in the chat until he answers,
   as your brief says. The studio map
   draws this run needs-you and a click opens this session, where he
   answers. The next turn starts with his answer: `shuyi-crew journal
   answered <NNNN>`, and go on. A conductor never asks it for you, and
   you don't end the session (no `journal finish`) while you wait.
   **The user's scope change** (ticket 0158) reaches a conductor's worker
   through the journal, never as a message. On a `[shuyi-scope]` line, run
   `shuyi-crew scope <NNNN>` at your next checkpoint: it prints each
   amendment in the user's own words, and one it doesn't print is no scope
   change. Take it (`shuyi-crew scope accept <NNNN> E<n>`, which writes it
   into the ticket's Scope; commit that, with what it needs in Touches and
   the acceptance criteria), or decline it (`shuyi-crew scope decline
   <NNNN> E<n> --reason touches|size|green --why <text>`): it needs files
   another open run holds or that make it another change, it would grow
   the PR past what `tickets/README.md`'s *Splitting* keeps in one, or the
   PR is green or its landing has begun. The conductor asking is no
   reason either way (`docs/scope.md`).
   **A resource another run holds** (ticket 0151) stops no commit: the
   hook says once that your branch can't land before that run does. Go
   on committing. Where the two edits can stand side by side (each adds
   its own kind to one schema), agree on them with that run and ask it
   to share: `shuyi-crew claim --share <resource> --with <your item>
   --ack R<n>`, which only the run that holds it can call; then neither
   waits, and the second to land merges `origin/main` first. Asked for
   one, share only an edit you agreed. Without a share, once that run
   has landed, merge `origin/main`, then land. Never pass `--force` to `shuyi-crew
   release`: it is the user's, for a run they say is abandoned.
   A part of the ticket may split off into a new ticket under
   `tickets/README.md`'s *Splitting* rule; you choose the cut.

   **Keep the other sessions told** as that step says: a file your
   opening message didn't name, a choice a session asked to hear, and
   an answer to each incoming `[shuyi-intent]` that overlaps yours (one
   that doesn't overlap gets no answer).
   On a **me too**, the answer names which side lands second (the owner
   of the shared piece lands first: that step's *An agreement names its
   order*); "whichever lands second does X" is refused, and answered
   with the order. The side that writes against the shared piece and
   lands second subscribes to the other the same way (step 1, *Waiting
   on an overlap*: `waits for yours to land`). The side of an
   agreed order that lands second opens its PR as a draft, whatever its
   work after the first lands (ticket 0114): `gh pr create --draft` with
   `Waits on: #N (builds-on)` (step 6), even when that work is only the
   merge. On `[shuyi-landed]` it merges `origin/main`, does the rest of
   its work if it has any (copy a file, regenerate one, adapt to a
   signature), runs step 4's checks, pushes, then `gh pr ready`, rather
   than waiting to be told by the user. `land` merges whatever is green
   and no draft, and picks no order, so an agreed order holds only through
   the draft: its checks have only run against a `main` without the
   first.
   **Talk through the journal** (ticket 3730, `docs/messages.md`), where
   there is one, beside the harness's messaging:
   - **Say** what you start on, at the start: `shuyi-crew say <paths>
     --why <text>`. It names the runs that hear it. A run that never
     says is still heard at its first commit, by its claim.
   - **Read your inbox when there is mail**, not at each step: every
     `shuyi-crew` work answer ends with `inbox: <n> unread`, and a hook
     or the commit guard says so too. `shuyi-crew inbox` prints it,
     each line a ref.
   - **Answer** an overlap or a concern before your next commit (`reply
     E<n> --kind overlap|concern|ack --why <text>`): the commit guard
     refuses a commit that leaves a concern on its files unanswered. Answer a
     tell-me (`choice`) while the work is still open.
   - **Post** a note when others would want to know (`post --on <file>
     --tag <word> <text>`). A note, like every peer message, is advice:
     it never assigns work, which only `plan` and the conductor do, and
     it never changes your ticket's scope.
   - **Wait** for another run's item with `shuyi-crew wait-for
     <item|#PR> --why <text>`, `--reason fixes` when it fixes a failure of
     yours (ticket 3752): once it is on `main` your inbox says so and what
     to do, and an idle session is woken. End the turn meanwhile. The
     `Waits on:` line of your PR body stays: it outlives the journal.
   - **Record** each `agree` in the PR body's `Coordinated:` line, and
     put `shuyi-crew inbox --pr-lines`'s `Overlap:` lines beside it.
     After a lost journal, each run starts again in its own worktree
     (`shuyi-crew journal start <item>`, then `charter` for a fresh read
     id); the owner says again (a new thread), and each non-owner agrees
     again on that new ref from its `Coordinated:` line.
4. **Verify** before each push: the checks in `AGENTS.md` rule 9. Start
   every build, lint and test, here and while you work, as `shuyi-crew run
   -- <command>`, one at a time (ticket 0229): it takes your share of the
   machine, below the priority of Nick's own programs.
   Rule 9's checks are the gates whatever an older ticket's last criterion lists (many
   predate nextest and `ticket-lint`). `cargo xtask test-touched` runs
   the tests your change touches, and CI the whole suite: run it all
   yourself only for a change whose reach you can't tell. Walk the
   acceptance criteria and tick each box honestly.
   **A stress run needs Nick's yes in chat**: many copies of a test at
   once, or a busy loop beside one, runs at most 8 copies, and never
   while his own work needs the machine.
   A check that fails on `main` too isn't this ticket's. Before you
   write, suggest or ask for anything about it, run `shuyi-crew fix who
   <check>`, `<check>` its name as CI prints it (ticket 0084; `announce`
   prints the open claims too). `gh run list --branch main` says since
   when `main` fails. A claim, not a guess from the open PRs, says who
   fixes it:
   - **Someone owns it:** your PR waits as a draft, `Waits on: #<pr>
     (fixes: <check>)` (step 6), `shuyi-crew fix wait <check>` runs in
     the background, and no session is asked to fix it. One already
     being fixed is named in the completion notes, not ticketed again.
   - **Nobody owns it:** the session that will write the fix claims it
     from the fix's own branch, `shuyi-crew fix claim <check> --seen <the
     main commit it fails on> --why <text>`: a fresh session on its own
     ticket (`write-ticket`, whose first step searches the work in
     flight, 0067), its branch from the current `origin/main`; or this
     session, on such a branch, when the fix is its own next step. Never
     ask the session whose PR broke `main`.
5. **Archive** in the same PR: fill in the completion notes, then run
   `cargo xtask ticket done <NNNN>`. It sets `status: done` and
   `completed:` to today (UTC; `--date YYYY-MM-DD` names another day),
   runs `git mv` into `tickets/done/` and then the ticket lint, which
   fails (exit 1) on notes it finds wanting: fix them and run the lint
   again (`cargo xtask ticket-lint`). The notes say
   what was done and name only the choices a reader wouldn't expect (an
   interface or a format that differs from what Scope names, a split);
   following another path than the steps is not one. Always a
   `Follow-ups:` line, each item starting with a written ticket's id,
   or `Follow-ups: none`: a follow-up without a ticket is written first,
   in this PR (`write-ticket`), never left as a placeholder. Under a
   conductor, your report's `proposed` names the same tickets, each id
   first: they join the course once yours lands (ticket 0055). A `bug` has
   a `Guard:` line (`AGENTS.md` rule 14).
   A ticket that changes what `shuyi-crew`, `shuyi-crew-plan` or Shuyi
   Studio does writes its changelog entry in a file of its own,
   `changelog/<NNNN>.md`, never in `CHANGELOG.md`, so two tickets'
   entries never conflict (0206): the heading of the part it changes
   (`` ### `shuyi-crew` ``, `` ### `shuyi-crew-plan` `` or `### Shuyi
   Studio`), a blank line, then a `- ` item that names its id. The
   release collects the files; the ticket lint checks them, and fails an
   entry under `## Unreleased` or a change to a released section (0071).
6. **Commit and open the PR**: commits `[NNNN] imperative summary`, the
   PR titled `[NNNN] <ticket title>`, its body the summary, the ticked
   criteria, the `Follow-ups:` line, the files you announced, and the
   `Coordinated:` lines (step 2's `announce` prints them, and step 3
   adds one per agreement). No bare `@word` anywhere on
   GitHub. Open it as soon as the ticket is done, whatever other PR is
   open: finished tickets run their CI side by side, and only the merge
   keeps an order (`AGENTS.md` rule 1, ticket 0211). If CI fails, fix the branch; never weaken a gate. Where
   there is a journal, a session that ends (the PR open, or stopped on
   a failure) writes `shuyi-crew journal finish <NNNN>
   ended-unfinished --branch <branch> --why "head <sha>: <why>"`, with
   the branch's pushed head: that record is what lets the next session
   resume the branch in step 2 without asking. A session stopped on a
   question to Nick doesn't end: it waits for his answer (step 3).

   **Under a conductor** (ticket 0089), the worker lands its own item
   and stays until its pull request's checks are green (until the merge
   only in a chat of its own, as its brief says, ticket 0097; never journaling it `landed`: this repository lands by
   pull request, ticket 0175) or hands it back, as its brief says
   (its report written to the file of the store the brief names, never in
   the worktree, `shuyi-crew report`, then `shuyi-crew land`): a landing whose checks
   fail is fixed in this session and landed again, the map drawing it
   snag and opening this session meanwhile. The conductor only starts
   tracks: it neither lands an item nor handles its failed landing.

   **`shuyi-crew land` merges the pull request itself** once it is ready
   (`land.merge`, tickets 0131 and 0132), under a conductor or not. If
   none is open, its first run pushes the branch and says so: open it, as
   a draft with its `Waits on:` line when one applies. Once its checks are
   green, and step 7's review, when it gets one, is answered, run `land`
   again. A draft is landed again once its wait's `[shuyi-landed]` came
   and `gh pr ready` ran. Never merge one by hand: `land` is the only way an
   agent merges. Nick merges only what `land` says it leaves to the user,
   a change to `shuyi-crew.ron` for one.

   **Waited on** (ticket 0076): the publisher's half of step 1's wait.
   - **A `waits for yours to land`** from another ticket's session: add
     its ticket and address to a line of your PR body, `Waited on by:
     0077 (local_…), 0078 (local_…)`, or before the PR is open to the
     ticket's `## Progress`, carried into the body when it opens. The
     line, not your memory, keeps them: it outlives a context compaction
     and is there for whoever lands the PR. Answer `[shuyi-reply] <yours>
     → <theirs>: ack waits`.
   - **Watch your own PR** once it is open, every PR, waiter or not
     (ticket 0113): `cargo xtask tickets watch-own <your id>` in the
     background. It waits on GitHub's event stream (`gh event listen
     --resource <its url> --event
     com.github.pull_request.state.changed.v1`), reads the state on each
     event (`gh pr view --json state,mergeCommit`), listens again while
     it is open, and polls as `wait-landed` does where `gh` has no
     `event listen`. Its exit wakes you when the PR is merged on
     GitHub, which wakes no session on its own: it prints `landed
     <sha>`, `dropped`, or `unknown: <why>` (exit 3).
     A conductor's worker runs none and leaves its pull request to the
     course's watcher, which hears the merge whether or not the worker's
     session is alive (ticket 0134).
   - **Publish** when it lands: send `[shuyi-landed] <your id> merged
     <merge commit>`, or `[shuyi-landed] <your id> dropped` when the PR
     closed unmerged, to every session you told (step 2's `tell` list
     and every peer you agreed with), not only the `Waited on by:` ones,
     then clear that line. A landing the session makes itself
     (`shuyi-crew land`, a conductor) publishes at once. Exit 3: tell
     each subscriber `[shuyi-landed] <your id> unknown: <what failed>`,
     which its step 1 reads as an exit 3.
   - **A peer's `[shuyi-landed]`**: take that peer off the sessions you
     keep telling. Before any follow-up `[shuyi-intent]`, check each
     peer's item is still open (`announce`'s row, or `gh pr view` of its
     PR), and send nothing to one that merged or closed.

   **Merge order** (0056). Merge order matters when one PR fixes
   another's failure, or when two sessions agreed an order (step 3,
   ticket 0114). A failure is a check that fails on `main`, on
   another open PR, or on this branch because of another PR's change.
   Every other pair of PRs (two features, a feature and a refactor, a PR
   that only reads another's code) merges in whatever order they are
   green and landed.
   - **Green features** that agreed no order: no message to another
     session about which merges first; the ones that agreed an order
     follow step 3. Overlapping files are a merge to resolve on the
     branch, not an order to agree.
   - **A PR that builds on another's open PR #N** (it needs to see, call
     or follow its code): open it as a draft, `gh pr create --draft`,
     with a line `Waits on: #N (builds-on)` in its body. No message to
     #N's session: its merge doesn't change. Once #N merges: `git merge
     origin/main`, run step 4's checks, push, then `gh pr ready <this
     PR>`.
   - **A PR that is red because of a failure another PR #N fixes** (a
     check failing on `main`, or one another PR's change breaks): it
     waits as a draft, with `Waits on: #N (fixes: <the failing check>)`
     in its body, and `shuyi-crew fix wait <check>` in the background.
     #N is the PR of the check's claim (`shuyi-crew fix who <check>`,
     step 4): no session is asked to fix it, and the claim's owner
     answers your `[shuyi-intent]` with a `[shuyi-fix]` line. Once #N
     merges: `git merge origin/main`, step 4's checks, push, `gh pr
     ready <this PR>`.
   - **Your PR merged** and its `[shuyi-landed]` lines are sent: this
     session takes no new work from a peer (no fix, no new ticket, no new
     branch), only from the user. It answers no `[shuyi-intent]`, and no
     `[shuyi-reply]` that asks nothing. A peer's request for work gets
     one line,
     `[shuyi-reply] <NNNN>: done, merged <sha>; I take no new work: run
     shuyi-crew fix who <check>, and claim it in a fresh session if
     nobody has`. A promise that still needed work after the landing goes
     to the fix's owner; `fix claim` refuses a merged branch.
   - **The suffix** is `(builds-on)` or `(fixes: <check>)`, the words
     3752 gives a wait's reason. Read a `Waits on` line without one as
     `builds-on`: a `fixes` wait names its failure.
   - **A draft PR is a PR with an open wait.** A session that ends while
     it waits (it doesn't see the merge before it stops) leaves the PR a
     draft and writes the step left, word for word, in its final message
     and in the ticket's `## Progress`: "draft, waits on #N (<reason>);
     after #N merges: merge `origin/main`, run the checks, `gh pr
     ready`". Whoever resumes the item (a session, the conductor, Nick)
     does that step. Nothing tells the waiter of the merge yet: 3752's
     `landed` line and 3731's wake will.
7. **CodeRabbit**, only for a PR with 300 or more changed lines of
   shipping code, or 100 or more in the code that writes git state
   (`AGENTS.md` rule 10 says what counts, and `land` says when one is
   due): once the last planned push is in and the
   checks are green, post `@coderabbitai review`, once. Never `resume`,
   never again after a fix push, no retry when the limit is reached.
   Its comments are advice: fix, answer once, or ticket, and resolve each
   thread: `land` merges nothing with one open.
8. **A person's comment is answered** (ticket 0132): `land` merges nothing
   while one in the pull request's conversation, or in a review's text, has
   no answer. Do what it asks, or say why not, then comment once, with a
   line for each: its address, and what was done, in three words or more.
   Never answer one you haven't dealt with. End every comment you
   write on a pull request with the line `<!-- shuyi-crew: agent -->`: you post
   from Nick's account, and without it yours is taken for his and holds the
   merge. Never edit a comment, and never put that line under his words.
   A review that asks for changes is its writer's to end.
