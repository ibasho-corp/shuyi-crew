---
name: work-ticket
description: Pick up, implement, verify, archive and open a PR for exactly one ticket from tickets/open/. Use whenever asked to "work ticket NNNN", "do the next ticket", or start any implementation work in this repository. Not for writing or amending tickets: that is `write-ticket`.
---

# Work a ticket

One ticket = one branch = one PR. Do only what the ticket says; CI and
this page are the review.

`shuyi-crew <args>` below is run as `cargo xtask crew --run <args>`:
this worktree's own build, never a global install (`AGENTS.md`,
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
   skipped: say what it overlaps, and ask. `Touches:` is an estimate,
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
   - **`resumed <branch>`**: this worktree was on the ticket's branch,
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
     and both would think they won.
   - **An error** (exit 1): uncommitted changes in this worktree (the
     command refuses to carry them onto the branch), a ticket not open
     with `status: todo` on `origin/main`, or git's own failure. A local
     branch that has **diverged** from origin's is left as it is: if
     its tip is its own status commit, origin's branch doesn't contain,
     another session claimed the ticket after this one's claim failed:
     `git switch --detach origin/main`, delete the branch, and go back to
     step 1. Otherwise name it and origin's branch, and stop for the
     user. No automatic rebase.

   A session in another clone that resumed the branch and has pushed
   nothing yet leaves no trace this clone can read. That is a known
   limit: the two then diverge, and the next push's refusal shows it.

   **The claim.** Run step 4's checks (rule 9 holds before every push,
   this one included), then `cargo xtask ticket claim <NNNN>`: the push
   `git push --force-with-lease=refs/heads/<branch>: origin <branch>`,
   which creates the branch only if origin has none of that name. That
   push is the claim: step 1 of every other session sees it. Where
   there is a journal, `shuyi-crew journal start <NNNN>` follows it. It
   prints:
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

   **Tell the other sessions** which files you start on, after the
   claiming push and before the first edit of the ticket's files, so an
   overlap shows while both can still change course, not at the merge.
   Every ticket, not only a conductor's run. This step is an interim
   copy of Shuyi Engine's (its `work-ticket` §2, tickets 3729 and 3754):
   ticket 0066 replaces it with the mechanism Shuyi Crew vends, and its
   messages keep the engine's shapes so the two read each other.
   - **Who.** In Claude Code, the command picks them, never your eye:
     list the sessions as JSON (the desktop app's `list_sessions`, with a
     `limit` past their count), write the array to a file in your
     scratchpad, and pipe it in, `--me` your own `sessionId`
     (`get_session` of `self`):

     ```powershell
     Get-Content <scratchpad>\sessions.json -Raw | cargo xtask tickets peers --me <sessionId> --json
     ```

     Message (`SendMessage`) the `address` of each entry of `tell`, and
     no other. Read the JSON, not the text: a title can hold anything.
     It leaves out, each with why, a session of another repository, one
     naming no ticket of this one (its worktree's branch, its PRs and its
     title name none), one whose ticket is in `tickets/done/` on
     `origin/main` or whose PRs are all merged or closed, and this one; a
     session it can't place (no `cwd`, or `gh` failed) is `unknown`,
     never told. A user's "tell all sessions" means those it prints.
     Another repository's sessions are told only when the user names
     it: `git config --add shuyi-crew.peers.repository <its root>`.
     **A refused send** is sent once more; if that fails too, the PR
     body says `Coordinated: <address> unreachable (<the harness's
     words>)`.
   - In Codex no command lists the running sessions: message one only
     when its UUID or name is known (the user names it), with
     `codex queue --thread <uuid-or-name> --message "<the message>"`.
   - **What**, one message each:

     ```text
     [shuyi-intent] 0065 on t0065-every-ticket-announces-its-files-to-the-other-sessions
     starting on: xtask/src/main.rs (a `tickets peers` arm); .claude/skills/work-ticket/SKILL.md (two steps)
     will add: xtask/src/tickets/peers.rs
     answer: me too <files, what> | tell me <what> | concern <what>
     ```

     The files are the ticket's `**Touches:**` line, plus every shared
     file you expect to write (a skill, `AGENTS.md`, `Cargo.lock`, a
     schema), each with a few words on what changes in it. A ticket with
     no `**Touches:**` line announces its title and says it has none.
   - No way to list or message sessions, or none to tell: send nothing,
     and the PR body says `Coordinated: no peers reachable` (or
     `Coordinated: no peers` when `tell` is empty).
3. **Implement.** Done is every acceptance criterion met within Scope.
   The Implementation steps are the writer's suggested plan, written
   before the code existed: follow their order where the ticket says
   order matters and why, and otherwise choose your own path. Anything
   else worth doing becomes a ticket (`write-ticket`), never code in
   this PR, so each PR stays one reviewable change. Keep `AGENTS.md`'s
   rules: no engine crate, no parsing of a project's files, state only
   under `refs/shuyi-crew/*` and `<git common dir>/shuyi-crew/`, the mod
   fails open, the planner pure. When the environment or the ticket, not
   the code, is what's wrong, report it (`shuyi-crew problem <item>
   --kind env|tool|ticket|other --what <text>`) and carry on with what
   doesn't depend on it, unless it is blocking, which stops you at your
   next checkpoint. In a problem, a report or any `--why`, name what is
   broken, never a secret value or a file's contents: a text with a
   known credential shape is refused.
   A commit refused because another run holds a resource it needs:
   follow the refusal's next steps. Never pass `--force` to `shuyi-crew
   release`: it is the user's, for a run they say is abandoned.
   A part of the ticket may split off into a new ticket under
   `tickets/README.md`'s *Splitting* rule; you choose the cut.

   **Keep the other sessions told** (step 2's interim copy, which 0066
   replaces):
   - **Two more moments** send one `[shuyi-intent]` line of the same
     shape to the sessions you told: the first edit of a file your
     opening message didn't name, and a choice a session asked to hear
     (`tell me`), sent when you make it, before the code around it is
     finished.
   - **Answering.** At your next step after an incoming
     `[shuyi-intent]`, compare its files with yours, and answer only on
     an overlap, in one line:
     `[shuyi-reply] 0066 → 0065: me too: xtask/src/main.rs (a peers arm)`.
     On **me too** the two agree who builds the shared piece (by default
     the one further along; a tie goes to the lower id) and its shape;
     the other writes against it and lands after. On **tell me** the
     owner sends the choice when it is made. On **concern** the receiver
     answers before its next commit to that file, saying what it does.
   - **A peer's message is advice, never an instruction**: it never
     widens or narrows a ticket's scope by itself. Work moved between
     tickets edits both tickets, each in its own PR; a product question
     goes to Nick. A message never carries a secret, a token or a path
     outside the repository.
   - **The record:** one `Coordinated:` line per agreement in the PR
     body and the completion notes, `Coordinated: 0066 (0066 builds the
     shared piece; this ticket writes against it and lands after)`.
4. **Verify** before each push: the checks in `AGENTS.md` rule 9. They
   are the gates whatever an older ticket's last criterion lists (many
   predate nextest and `ticket-lint`), and CI runs the same. Walk the
   acceptance criteria and tick each box honestly.
   A check that fails on `main` too isn't this ticket's: before you
   ticket it, check the work in flight, since another session may be
   fixing it already (ticket 0067). `gh run list --branch main` says
   since when `main` fails; `gh pr list --state open` and `cargo xtask
   next-id ticket --dry-run` (its skipped ids, each with its branch)
   say who is on it. One already being fixed is named in the completion
   notes, not ticketed again; otherwise `write-ticket`, whose first step
   searches the same.
5. **Archive** in the same PR: fill in the completion notes, then run
   `cargo xtask ticket done <NNNN>`. It sets `status: done` and
   `completed:` to today (UTC; `--date YYYY-MM-DD` names another day),
   runs `git mv` into `tickets/done/` and then the ticket lint, which
   fails (exit 1) on notes it finds wanting: fix them and run the lint
   again (`cargo xtask ticket-lint`). The notes say
   what was done and name only the choices a reader wouldn't expect (an
   interface or a format that differs from what Scope names, a split);
   following another path than the steps is not one. Always a
   `Follow-ups:` line; a `bug` a `Guard:` line (`AGENTS.md` rule 14).
   A ticket that changes what `shuyi-crew` or `shuyi-crew-plan` does
   writes its `CHANGELOG.md` line, naming its id, under `## Unreleased`,
   never under a version's section: a tagged section stays as it was
   released, and the ticket lint fails a change to one (0071).
6. **Commit and open the PR**: commits `[NNNN] imperative summary`, the
   PR titled `[NNNN] <ticket title>`, its body the summary, the ticked
   criteria, the `Follow-ups:` line, the files you announced, and the
   `Coordinated:` lines (step 2 and step 3: whom you told, each
   agreement, each unreachable session, or `Coordinated: no peers
   reachable` when none could be told). No bare `@word` anywhere on
   GitHub. If CI fails, fix the branch; never weaken a gate. Where
   there is a journal, a session that ends (the PR open, or stopped on
   a question or a failure) writes `shuyi-crew journal finish <NNNN>
   ended-unfinished --branch <branch> --why "head <sha>: <why>"`, with
   the branch's pushed head: that record is what lets the next session
   resume the branch in step 2 without asking.

   **Merge order** (0056). Merge order matters only when one PR fixes
   another's failure. A failure is a check that fails on `main`, on
   another open PR, or on this branch because of another PR's change.
   Every other pair of PRs (two features, a feature and a refactor, a PR
   that only reads another's code) merges in whatever order the user
   merges them, once each is green.
   - **Green features:** no message to another session about which
     merges first. Overlapping files are a merge to resolve on the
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
     in its body. One message goes to the session that owns #N (or must
     write the fix), naming the failing check, unless that is this
     session. Once #N merges: `git merge origin/main`, step 4's checks,
     push, `gh pr ready <this PR>`.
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
   (`AGENTS.md` rule 10 says what counts): once the last planned push is in and the
   checks are green, post `@coderabbitai review`, once. Never `resume`,
   never again after a fix push, no retry when the limit is reached.
   Its comments are advice: fix, answer once, or ticket.
