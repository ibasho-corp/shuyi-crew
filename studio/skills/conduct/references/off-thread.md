# Off the conductor's thread

Read when a job below comes up (ticket 0122). The conductor's chat
holds only the conducting: what the user must know, the launches, the
handles' call and the watcher. Every other job runs **off the thread**,
in a sub-agent started for it, and comes back as a short prose
hand-back. The rule is "off unless listed": a job the skill's *On the
thread* list doesn't name runs here, however small it looks.

**In a course of chats** (the desktop app, ticket 0097) no sub-agent is
started: [`chats.md`](chats.md), *What the other pages send off the
thread*, says where each job goes.

**How to start one.** Claude Code: the Agent tool, in the background,
with the brief below as its prompt; its hand-back is a wake turn of its
own. Codex and Grok Build: their own sub-agent, or a new session where
`shuyi-crew harness <name>`'s `ParallelWorkers` row says the harness has
none in the chat. It runs at the model the job names, or the
conductor's own when none is named. It starts in step 1 of a wake turn
(the user first), never in place of the launches, the one call or the
watcher.

**Every brief** carries the data line of
[`worker-brief.md`](worker-brief.md) once, says what to leave
uncommitted, and ends with the hand-back below.

## The hand-back

Every job's hand-back, and every worker's, is **prose of at most 5
lines** (never more than about 10), written for the user to read
over the conductor's shoulder:

- no JSON, no journal line, no diff, no log excerpt, no help text and
  no command dump: a fact is said in a sentence;
- the detail stays in a file the hand-back names by its full path (a
  report, a log, a draft), for a later look by whoever needs it;
- an error message is quoted once, exactly, when a decision turns on it;
  never the lines around it.

The conductor relays a hand-back's line to the user only when it is one
of the four things it speaks for (the skill's *Silent unless it is the
user's*); otherwise it acts on it and says nothing.

## A ticket the user asks for mid-course

Brief: the user's words for the ticket, as they said them, and the
branch of the pull request they want it worked in, if they named one;
then:

1. Search the open and done tickets and the work in flight for one that
   already covers it (`write-ticket`'s first step). One that does: hand
   back its id, its title, and whether it is on `main` or which branch
   carries it, and write nothing.
2. Choose the id without reserving it (`cargo xtask next-id ticket
   --dry-run`), and add a worktree of its own for the worker's branch,
   `<scratch>` a folder outside the conductor's checkout: for a new
   branch, `git worktree add <scratch>/<id> -b t<id>-<slug>
   origin/main`; for the pull request's branch the user named, `git
   worktree add <scratch>/<id> <branch>` (no `-b`: the worker works in
   that pull request). Then, in that worktree, reserve the id for its
   branch (`cargo xtask next-id reserve ticket <id>`); if another
   reservation took it, choose again.
3. Write the ticket there with the project's `write-ticket` skill, and
   run its lint (`cargo xtask ticket-lint` here). Fix what it names.
4. **Commit nothing** and push nothing, `write-ticket`'s step 7
   included: the conductor's bookkeeping commits it.
5. Hand back: the id, the title in the user's words, the branch, the
   pull request's number when it was the user's, and the worktree's
   path.

**An existing ticket** (step 1 found one): no commit. One on `main`:
`shuyi-crew course --add <id> --group "<name>=<id>" --harness <h>
--prose --ack R<n>`, with no `--branch`; one a branch carries: the same
with `--branch <id>=<branch>` (and `--pr <id>=<n>` for its pull
request).

**A new ticket**: the conductor then does its bookkeeping, two calls and
no reading:
`git -C <worktree> add tickets && git -C <worktree> commit -m "Ticket
<id>: <title>" && git worktree remove <worktree>` (the ticket file is
never read into its chat), then `shuyi-crew course --add <id> --group
"<name>=<id>" --branch <id>=<branch> [--pr <id>=<n>] --harness <h>
--prose --ack R<n>` in the background ([`course.md`](course.md), *Adding to it*),
with `--next <id>` when the user wants it as soon as possible (either
kind of ticket). Its exit is a wake turn: launch the row it prints.

**A pull request that only adds tickets** has no item: whoever opens it
runs `shuyi-crew pr --add <number>` in the same turn, so the course's
watcher hears it (ticket 0256).

## A step past its bound

When the step's prose is its counts and the file its rows are in (more
launches than fit the bound), the items are already started: their
launches mustn't wait.

Brief: the rows file's path, read only. Hand back each row's line as
the step's prose would print it (`launch <item> with model `<m>`, effort <e>,
prompt: <prompt>`, and the `resume`, `unlaunched`, `ask` and `detached`
rows), five lines a hand-back, launches first; the conductor launches
each batch as it arrives, then records the handles in one call, and
asks for the next batch until none is left.

## A question the user asks

Any question `shuyi-crew status --pane` (its prose) doesn't answer, or
that needs more than one short file read: a code question, "do we have
a ticket for …", a pull request's state, why an item is held.

Brief: the user's question in their words; where to look (the tickets,
the code, `gh pr view`, `shuyi-crew journal`, `status --json`); read
only, commit nothing. Hand back the answer in at most 5 lines, the
evidence named by path or link. The conductor gives the user that
answer as it is, shortened if it can be.

## Reading a large output

A failed command's log, a worker's long report, a diff, a CI log, the
journal past a few events: anything over a few lines never enters the
conductor's chat. Send a command's output to a file, and start a
sub-agent on the file.

Brief: the file's path, what the conductor must decide from it (or "is
any of this the conductor's or the user's?"), read only. Hand back the
verdict in at most 5 lines and the file's path.

## A failure that must reach the conductor: the condensing brief

**Resolve first.** A failure is handled where it happens: by the item's
worker (its checks, its landing, its pull request's CI and reviews), or
by a fresh sub-agent started for it with the brief above. It reaches the
conductor only when the conductor or the user must act: a decision that
is the user's, an item that is blocked, a product question, a run the
watcher holds for a conflict. Any other failure is the worker's, and
wakes nobody.

When one must reach it, a condensing sub-agent reads the raw output
first. Brief: the raw output's file, the item and the task that failed.
Hand back exactly three things, in prose:

1. **Which item and which task failed**, in a sentence (`0042's
   landing: the checks step`).
2. **The specific error**: its exact message, quoted once.
3. **The action needed and whose it is**: the conductor's, the user's,
   or the worker's once it has an answer.

Then the raw file's full path. Nothing else of the raw output: no line
of the log, its JSON, or a stack. Nothing the decision needs is lost:
the three lines carry it, and the file holds the rest for a later look.

## A retro's or an end report's long parts

Where [`retro.md`](retro.md) asks for more than `course --report` or the
step prints (the usage per item, the problems' story, the kept
worktrees' disk use), a sub-agent writes it.

Brief: the journal range, what the part must say, and the file to write
it to (in the store's folder, or the scratch folder), uncommitted. Hand
back the file's path and the one sentence the user must read first.
