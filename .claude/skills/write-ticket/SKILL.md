---
name: write-ticket
description: Create a new ticket file in tickets/open/ from tickets/TEMPLATE.md — for follow-ups found while working, bugs, or new features. Use whenever work is found outside the current ticket's scope, or when Nick or a user reports a problem.
---

# Write a ticket

**A conductor never follows this skill in its own chat**: it starts a
sub-agent that does (the `conduct` skill, *Off the thread*; ticket 0122).

1. **Search first**, this checkout and the work in flight: a ticket
   that already covers it is amended, or left to its PR, never
   duplicated. This checkout's `tickets/` holds only `main` and this
   branch, so a ticket another session is writing or fixing right now
   isn't in it (ticket 0067):
   - this checkout: `grep -ril "<words>" tickets/`;
   - the open PRs: their titles and their ticket files,
     `gh pr list --state open --json number,title,headRefName,files`;
   - the ids `next-id` skipped: `cargo xtask next-id ticket --dry-run`
     names on standard error each id it skipped that isn't on
     `origin/main` yet, with the branch that reserved it and its open
     PR, if any. A branch's name says what it is about; read its ticket
     with `git show origin/<branch>:tickets/open/<NNNN>-<slug>.md`;
   - the `[shuyi-intent]` messages this session received: another
     session's start names its ticket and the files it works on.
2. **Number it** with `cargo xtask next-id ticket` (`--count <n>` for
   several), run from the branch that will open the PR: it prints the
   next id no open PR, `main` or reservation has taken and reserves it
   for this branch (`tickets/README.md`, *Numbering*). Never take "one
   past the highest" by hand: this checkout can't see another's open PR.
   If it says `not reserved: <reason>`, run `cargo xtask next-id reserve
   ticket NNNN` once the reason is fixed; the ticket lint's guard fails
   the PR until the id is reserved for it. A fork's author doesn't run
   `next-id` (it would reserve on the fork) but asks a maintainer for
   the id, giving the fork's head branch; the maintainer picks it with
   `next-id ticket --dry-run` from a clone whose `origin` is this
   repository and reserves it with `next-id reserve ticket NNNN --for
   <fork-owner>/<repo>:<branch>` (if that fails naming a holder, picks
   again). The file is `tickets/open/NNNN-short-slug.md`.
3. **Copy `tickets/TEMPLATE.md`** and fill in every section:
   - **Context**: why, and the tickets it builds on (`engine#NNNN` for
     Shuyi Engine's, `game#NNNN` for the game's);
   - **Scope**: In and Out, concrete enough that a fresh session does
     only this;
   - **Touches**: the `**Touches:**` line at the top of Scope, the files,
     folders (`a/`) or globs (`a/*.rs`) the ticket expects to change,
     each in backticks, or `none`. It is how parallel sessions see an
     overlap that isn't a blocker: `shuyi-crew plan` reads it as the
     ticket's footprint (`cargo xtask tickets footprint`) and holds two
     tickets apart on the journal's or the planner's schema, and
     `work-ticket` skips a ticket whose line overlaps one in flight.
     Without it, an overlap can only be a `blocked_by`, which serializes
     the tickets, or nothing, which leaves the collision for the PR. Name
     specific files: a broad glob collides with everything. A changelog
     entry is the ticket's own `changelog/<NNNN>.md`, never
     `CHANGELOG.md`, which only a release names (0206). It is an
     estimate; the worker's report (3708) compares the actual footprint
     with it;
   - **Implementation steps**: a suggested plan, not a contract. The
     implementer meets the acceptance criteria within Scope by whatever
     path works, since the steps are written before the code exists. A
     step whose order is a real constraint says why (as 3719's step 6
     and 3710's step 4 file the engine request only once the format is
     settled);
   - **Acceptance criteria** that can be checked, ending with the
     template's line that points at `AGENTS.md` rule 9 rather than a
     copy of the gates, which goes stale; **Tests required**;
   - **Size**: an `**Estimated size:**` line is information. Don't
     write a split rule into the ticket: `tickets/README.md`'s
     *Splitting* holds for every ticket, and the implementer chooses the
     cut;
   - `change` and `milestone` (`tickets/README.md`, *Releases*): Nick's
     rule is that polish and fixes ship in a patch release, features in a
     minor, breaking changes in a major. Choose the kind by what the
     ticket changes, and write `change:` when its `type` doesn't already
     say it (a `bug` is a `fix`, every other type a `feature`). A fix or
     polish found during a course takes the next patch's milestone, never
     the running minor's; a breaking change takes `Later`, as there is no
     major until Nick declares 1.0;
   - `model` and `effort`: the template's pair and effort are the
     default for a worker. A cheaper pair or a higher effort is set per
     ticket only with its reason in Context (a prose-only change, a
     hard design), because 3708 starts each worker with its ticket's
     model;
   - `blocked_by`: only what truly must land first. An `engine#` id is
     allowed; this repository is never a blocker in Shuyi Engine. A
     ticket not yet written is a placeholder, `engine#?<slug>`,
     `game#?<slug>` or `?<slug>` (`tickets/README.md`, *Blockers*),
     never only a sentence in Context: nothing reads prose. A ticket
     split off by a PR that finishes all its blockers needs a real one,
     or a `**Ready on landing:** <why>` line in Context (*Splitting*);
4. **A product question** (a name, a license, what goes public, what
   starts) is Nick's: `nick_input: decision`, and the question in
   *Nick input*. Technical questions are yours: decide them in the
   ticket. A ticket that changes how Shuyi Studio looks is `nick_input:
   sign-off` (`tickets/README.md`, *Nick input*): the lint fails its
   branch otherwise.
5. **Keep to `AGENTS.md`**: no ticket plans an engine dependency, a parse
   of a project's own files, or a PR or an issue on another project.
6. Commit it alone as `Ticket NNNN: <title>`, or with the work that found
   it, named by its id in that PR's `Follow-ups:` line: a placeholder is
   refused there. A follow-up that belongs to Shuyi Engine or the game
   and has no ticket there yet is a ticket here that waits on it
   (`blocked_by: ["engine#?<slug>"]`), named by its id here.
7. **A ticket the user wants worked now, while a course runs** (ticket
   0120): commit it at once, on the branch its worker will use
   (`t<NNNN>-<slug>`, from `origin/main`: `git switch -c t<NNNN>-<slug>
   origin/main`, run `next-id` there), or on the branch of the pull
   request the user wants it worked in. Never leave it uncommitted in the
   conductor's checkout: a worker's worktree is made from a branch, so
   the worker would start without its ticket. Push the branch, switch
   the conductor's checkout back to its own branch (git gives a branch
   one worktree), and hand the conductor the id, the branch and the pull
   request's number, if one is open. The conductor joins it with one
   call, `shuyi-crew course --add <NNNN> --group "<name>=<NNNN>" --branch
   <NNNN>=<branch> [--pr <NNNN>=<n>] --harness <h> --ack R<n>` (the
   `conduct` skill, *Adding to it*): the ticket need not be on `main`,
   and its worker pushes to that branch and opens no second pull request.
   A pull request that only adds tickets has no item: in the turn it is
   opened, `shuyi-crew pr --add <number>` has the course watch it.
