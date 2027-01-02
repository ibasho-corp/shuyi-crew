# Landing: the local merge queue

Each item's branch goes green against its own snapshot of `main`. When
two land one after the other, the second one's pinned values (a version,
an id, an ADR number, a golden) are stale, and someone re-blesses them
by hand after each merge of `main`: 158 of Shuyi Engine's first 478
pull requests needed that. `shuyi-crew land` does it itself (ticket
3704): it lands one item at a time, rebases it on a `main` that has
every item landed before it, runs the project's own fixes and checks,
and only then pushes it or merges it.

```text
shuyi-crew land <item> [--every <seconds>] [--wait <seconds>]
shuyi-crew land --break
shuyi-crew floor push-main <yes|no>
shuyi-crew push-main
```

`land` runs in the item's worktree, on its branch, with nothing
uncommitted: no changed file and no untracked one, since a failed
landing's cleanup would remove it. A worktree with one is refused, exit
1, naming the paths, at most 10 and then how many more; a worker's
report goes in the store, not there (`<git common
dir>/shuyi-crew/reports/<branch>.json`, ticket 0137). It knows
none of the project's files (`AGENTS.md`, rule 4): every fix is a command the project's `shuyi-crew.ron` names
([`shuyi-crew-ron.md`](shuyi-crew-ron.md), `land`).

## Side by side

Finished tickets run their CI side by side (Nick's standing rule, ticket
0211): each is pushed and gets its pull request as soon as it is done,
and only the merge keeps an order. A project lands so by saying that its
host runs its checks on each pull request:

```ron
land: (to: PullRequest, host_checks: true),
```

There, `land` waits for no other item, whatever other pull request is
open:

- it takes **no land lock**: a push changes only the item's own branch,
  which its lease and `lander.lock` protect. Whoever merges on the host
  keeps the merges in order, one at a time;
- the holds (the report, the sign-off), the claim check, the rebase or
  the merge of `origin/<main>`, the project's steps and the guard of
  reserved ids are as below;
- of the checks, only **`land.checks`** run here, when the project names
  it: the quick ones. `commands.checks` never do: the host runs those;
- the branch alone is pushed, as a fast-forward leased on its tip there.
  A branch `origin` has as it is, `<main>`'s tip in it, isn't pushed
  again: exit 0 too, and its last line says so;
- it never reads `refs/shuyi-crew/land` but to let go of a record its
  own item left there, from before the project landed so
  (`land-released`, `side by side`);
- **run again after `<main>` moved, it leaves a green branch as pushed**
  (ticket 0212): when `origin` has the branch as it is and its pull
  request is `ready` by `land.pr_ready` and by *What merged since*
  ([`shuyi-crew-ron.md`](shuyi-crew-ron.md)), a push would only run the
  same checks again. In any doubt `<main>` comes in: a commit not pushed
  yet, a check that failed or still runs, a conflict, a draft, a file both
  changed, or no answer;
- **the work on this machine takes a slot** (ticket 0212): the project's
  steps, `land.checks`, and a push that runs a pre-push hook. A clone has
  `land.local_at_once` of them, 1 by default, each a file the system
  locks (`land-slot-<n>.lock` in the store), so a landing that dies frees
  its own. Fetches, merges and the guard of reserved ids take none. With
  every slot taken, `land` waits, saying whose they are, for `--wait` in
  all (480 s by default here); past it the branch is put back and it exits
  3, its last line naming `land --detach`, which waits until its turn.

Nobody is queued: a run that ended `--waits lock` (an older session's) is
offered by `step`, `plan`, `status` and `course` as one to resume, all of
them at once, first queued first, within the worker limit and before any
new item.

Shuyi Crew can't see a host's CI, so the field is off by default: without
it, or on a local `main` (where `shuyi-crew check` refuses it), items land
one at a time, as the rest of this page says, and that queue is what
makes each item green on the `main` it lands on.

## The target's `shuyi-crew.ron` judges the item

The worktree's `shuyi-crew.ron` is the item's own, on its branch, so
`land` reads only where the item lands from it (`land.to`, `land.main`).
Everything it runs (`land`'s commands, the checks, `land.mechanical`,
`land.pr_state`, the `ids` guard, the deadlines) comes from
`git show <target>:shuyi-crew.ron`, the commit it lands onto:
`origin/<main>`, fetched first, for a project landing by pull request,
or the local `<main>`. Its output says so (ticket 0031). A branch that
sets `checks: ["true"]` runs the target's checks all the same.

Before the lock, a target with no `shuyi-crew.ron`, or one that names
another target (`to` or `main`), is refused, exit 1: the item that adds
the file, or moves where items land, is landed by hand. Under the lock,
the rebase reads it again at `{onto}`; if `main` moved and changed it
meanwhile, the landing fails and lands again, so what runs is always
`onto`'s.

When the item's diff from `{fork}` changes `shuyi-crew.ron`, `land`
says so. Landing on a local `main`, which has no pull request's review
to see the change, such an item is held before the lock, exit 3, and
the queue goes on without it, until the user signs off its patch as it
is now (`shuyi-crew sign-off <item> --ack R<n>`, ticket 3732), or merges
it by hand. By pull request, the review sees it, and it lands.

**A sign-off item** (the target's `graph` command says `"human":
"sign-off"`) is held the same way, exit 3, whatever it lands on, unless
the journal holds the user's sign-off of its patch now. A sign-off is of
one patch: a rebase that leaves the patch unchanged keeps it, and any
change to the patch makes it stale, so a resumed run or a direct call
can't land a result the user never saw. The patch's identity is
[`course.md`](course.md)'s, *The sign-off and the patch's identity*.
`graph` is asked in the item's worktree; where its branch lists the item no
more, as one that moved its ticket to done, the worktree the course was set
in says it, else the clone's first (ticket 0166).
Where the project names `land.pr_ready`, the item is pushed all the same,
and held only once its pull request is green, when the user is shown it
(*The user's look*, below).

**A started item lands after its report** (ticket 0107). When the
journal holds an open start of the item on this branch, and that run
journaled no `report` event, `land` holds it before the lock, exit 3,
landing nothing, its last line naming the call to run first:
`shuyi-crew report <item> --file <json>` (or without `--file`, for the
branch's own file in the store). The end report and the
course's counts (the paths outside the footprint, the sub-agents'
overrun) read that event, so the order is a guard, not a sentence in
the worker's brief. A hold is a refusal, never a failure: no step ran,
so no retry is counted. An item with no open start on its branch (a
session the user runs by hand, with no journal) lands as before.

A limit: a command of the target's config that runs a file of the
item's own tree (a script the item changed) runs the item's version of
that file. A project that wants its checks out of an item's reach names
commands that don't read its tree's scripts.

## The claim check

Before the lock, `land` checks claims (ticket 0044): the rail that holds
with every hook off (no hook at all, a Codex hook awaiting re-trust, a
script that commits, a write inside `Bash` that no edit hook sees).

1. The branch's changed paths since it forked from the target (`git diff
   --name-only <fork> <branch>`) are mapped to resources by the target's
   `resources` command.
2. `origin`'s claim refs are fetched, as `claim --check` fetches them
   ([`live-state.md`](live-state.md), *A check that claims nothing*), so
   a claim another clone made after this clone's last fetch is seen.
3. A path whose resource another live run holds in a way a claim would
   be refused refuses the landing, exit 3, in the claim's agent text: each
   held resource, its holder, and the next steps (asking that run to share
   it, a blocking problem, or waiting for that run to land, then merging
   `main` and landing again). It is the one place a claim holds a run's
   work: no commit is refused for one (ticket 0151), and a resource the
   two runs share refuses neither
   ([`live-state.md`](live-state.md#sharing-a-resource)). It never names
   `--force`. Nothing lands: `main` and `origin` are unchanged.
4. When the claim refs can't be fetched, nothing lands either, rather than
   land on stale refs: an error, exit 1 (a call that timed out is an
   error, not a refusal, ticket 0062), its last line "Try again once
   origin answers."

The check claims nothing, and journals nothing. A clone with no `origin`
reads its own claims only. The branch's own claims, and those of its
sub-agents' branches, never refuse it.

## The steps

The planner's `land_steps` (`shuyi-crew-plan`, pure) lists them; the
program runs them in order and journals each:

1. **Take the land lock** (never [side by side](#side-by-side)). While another landing holds it, `land`
   returns at once, exit 3, queued ([*Queued*](#queued), ticket 0031):
   a lock is held through a pull request's CI and review, hours, longer
   than any harness lets a call run, and a call that blocked on it would
   be killed and run again, a poll loop. `--wait <seconds>` waits that
   long at most, looking every `--every` seconds (10), for a person at a
   terminal; past it, it is queued the same way.
2. **Rebase** on `origin/main`, fetched (a project landing by pull
   request), or on the local `main` (a project landing on it, with or
   without a remote). A conflict in a path the project's
   `land.mechanical` names is taken from `main`, for the steps below to
   write again; any other conflict fails the landing, naming the paths.
   So does a conflicted path the item's commit deleted and `main`
   changed, even one `land.mechanical` names: taking `main`'s side would
   bring it back on the item, and no later step need remove it (ticket
   0031). A path `main` deleted stays deleted.
   A pushed branch is never rewritten (ticket 0181): when `origin`
   already has the item's branch at a commit the rebase would leave out
   (a worker's own push, or an earlier landing's, before `main` moved),
   `main` is merged into the branch instead, by the same rules (a
   conflict `land.mechanical` names taken from `main`, any other
   failing the landing, which pushes nothing). By pull request, that is
   `origin`'s branch read at this step; on a local `main`, this clone's
   `origin/<branch>`, read without the network. A branch not on
   `origin`, or one whose tip there `main` already has, rebases. The
   user's git options for merges (`branch.<name>.mergeOptions`,
   `pull.twohead`) don't apply to this one, so git never leaves it
   uncommitted nor settles a conflict by itself. A landing killed in it
   leaves it in progress; the item's next landing aborts it, as it does
   a rebase, but only while it is still the one that landing saw before
   it waited for the lock.
   A project's `land.mechanical` prints the paths of its `regenerated`
   resources (its `resources` command's answer), so the watcher marks
   mechanical the conflicts this step resolves, and pauses no run on
   them ([`live-state.md`](live-state.md), *The watcher*).
3. **The project's steps**, each named or not, in this order:
   - `renumber`: renumbers an id, a version or an ADR number that `main`
     took without a reservation, and its links;
   - `regenerate`: rewrites what the project generates;
   - `bless`: re-blesses the mechanical goldens, and re-runs the check of
     each semantic set the item touches (a golden replay: two items that
     pass alone but move a replay together have interacted, and the
     landing fails with the replay's diff).

   Each one's exit code is read and its output kept, and what it
   rewrote is committed on the branch, `shuyi-crew land <item>: <step>`.
4. **The checks**: first, for a project whose `shuyi-crew.ron` has an
   `ids` section, the guard of reserved ids ([`ids.md`](ids.md)): each
   id the branch adds over `{onto}` must be reserved for it (its ref
   names this branch), or the landing fails, naming `shuyi-crew id
   reserve`. Then `land.checks`, or each of `commands.checks` when it
   isn't named (side by side, `land.checks` alone, if named). The guard's commit, and the reservations it passed on,
   are kept for step 5.
5. **Push or merge**. First, for a project with `ids`, right before
   either: `HEAD` must still be the commit the guard checked, and each
   new id's reservation, read again, must still name this branch (ticket
   0036, [`ids.md`](ids.md)). Either refusal fails this step before
   anything is published, and what is published is that checked commit,
   never `HEAD` read again. Then:
   - side by side, the branch alone, as above;
   - by pull request (`land.to: PullRequest`, Shuyi Engine, whose
     profile counts a pull request's push as approved, ADR-0187 §6): the
     branch and the lock's pushed record go to `origin` in one atomic
     push (`git push --atomic`), each leased on what the landing last
     saw, so no lander ever sees one without the other, and the landing
     ends there. The lock is held until the pull request merges or
     closes, so the next item rebases on a `main` that has this one.
     The push is a fast-forward of each ref (ticket 0181): a project's
     pre-push hook may refuse any update that isn't (Shuyi Engine's
     does, "a push never needs force"), and the push carries code, so
     it goes through the hooks, never with `--no-verify`. The branch
     descends from its pushed tip (step 2 merges rather than rewrite
     it), and the lock's pushed record is a child of the record it
     replaces; the leases stay, a compare-and-swap over
     fast-forwards. Where the clone has a pre-push hook, the push has
     `deadlines.push_secs` for it, 20 minutes by default, and says once
     when it has waited longer than a network call may
     ([`shuyi-crew-ron.md`](shuyi-crew-ron.md), *Deadlines*). A push that
     fails or is stopped may have arrived: the lock and the branch on
     `origin` say, and only when they don't is it one that "may or may
     not have reached" `origin`;
   - on the local `main` (`land.to: LocalMain`, the default, a game):
     `main` is moved to the branch by compare-and-swap, so no other branch
     ever moves, and the lock is let go of. The worktree that has `main`
     checked out, if one does, follows as a fast-forward would: its own
     changes are kept, or the move is refused before anything changes; an
     ignored file at a path the item adds is overwritten, as `git merge
     --ff-only` overwrites it. All the while git's own lock on that
     worktree's index (`index.lock`) is held, so no checkout or merge can
     run there; while another git command holds it, the landing fails, and
     lands once that command is done. A failure before `main` moves puts
     that worktree's files back, and says so if it can't. Once `main` has
     moved, the item is on it: a failure to write that worktree's index is
     a warning, never undone. `push-main` never reads `main` mid-move.
     One case git leaves open: `git switch` lets go of `index.lock` just
     before it writes `HEAD`, and no lock of git's covers both, so a
     switch made in that worktree at the very moment of a landing may
     find the item's changes in its index. The landing looks at `HEAD`
     before and after, puts the files back when it sees the switch in
     time, and warns when it sees it only after.

The rebase never moves another branch (`rebase.updateRefs` is off for
it). The commands get these placeholders: `{item}`; `{onto}`, the `main`
commit rebased on; `{fork}`, where the branch forked from it; `{before}`,
the branch's commit before the landing; `{jobs}`, the landing's
share of the machine's cores ([`shuyi-crew-ron.md`](shuyi-crew-ron.md),
*A build's share of the machine*). A
renumber tells whether the item took a number from `{fork}` to
`{before}`, and which number `main` is at from `{onto}`.

A project that names no `land` step rebases, runs `commands.checks` and
lands.

### The program it runs from

In a project whose `shuyi-crew.ron` names `crew`, its own build of
`shuyi-crew`, `land` runs from the build its checks may rebuild. Windows
refuses to remove the last name of a running program, so there `land`
first makes one more hard link to it, in the same folder,
`<build>.land-<seconds>-<pid>` (ticket 0209): the checks replace the
build as cargo does, and the landing runs on. The link takes no disk
while the build is unchanged. A program can't remove its own last name,
so each such landing removes the names earlier ones left, skipping one
still in use: a worktree holds one at most, with no other landing running
there. The build's folder is one git ignores, or the link would count as
a change of the worktree.

A link that can't be made stops nothing: `land` says why on standard
error, with `crew.build`, the command that builds it by hand. None is
made without `crew`, when the installed `shuyi-crew` is what runs, by
`land --detached` or `land --break`, or on another system.

### Queued

A `land` that finds the lock held changes nothing, writes `land-queued`
(the item queued, and the holder's item, branch and attempt), and exits
3, a refusal ([`live-state.md`](live-state.md), *Exit codes*), never a
failure: ticket 3732's retry bound doesn't count it. Its message says,
a line each, what frees the lock, and on its last line when to run
`land` again. It names no way to take the lock but the stale-lock rule
below (`land --break` is for a person):

- the holder's item and branch, its state (landing, or pushed: held
  until its pull request merges or closes), its attempt, and whether it
  is this clone's;
- a landing: its failure or stop lets go of it at once; one on a local
  `main`, its merge;
- by pull request: its merge is seen only after a fetch, and the next
  `land` fetches `origin` before it looks; a closed pull request frees
  the lock at the next `land` that looks (`land.pr_state`, or its branch
  gone from `origin`), and nothing before one: the course's watcher
  hears a merge by itself and frees the lock then (ticket 0134), but a
  closed pull request may be reopened, so it frees nothing;
- this clone's holder: a `land-released` this clone writes is in its
  journal, but one another clone's `land` makes (it saw the pull request
  closed) is not; another clone's holder: none of its releases reaches
  this clone;
- no notification reaches the queued run itself: the conductor's step
  offers it again when it is its turn (ticket 0195), or run `land` again
  once the holder's landing ends, or its pull request
  merges or closes.

A `land` of an item whose lander still runs in this clone is queued
behind it before it looks at the worktree: each lander holds
`land/<item>/lander.lock` in the store for its life, so a second never
aborts the first one's rebase nor reads its half-made state.

**An attempt** is `<clone>-<folder>`: `<folder>`, the attempt's log
folder's name (`<secs>-<pid>`), is unique only in its own folder, and
`<clone>` is the clone's id, written once at its first use in
`<git common dir>/shuyi-crew/clone-id` (the `git hash-object` of the
host's name, that folder's absolute path and the clock in nanoseconds),
so two clones' attempts never share a name. The lock names its holder's
attempt (the ref's record, `land.holder`), and so does the `land-lock`
`take`. A holder is this clone's only when this clone's journal has a
`take` with its attempt: an earlier attempt here at the same item
doesn't make another clone's lock this clone's.

### Running a landing again

A re-run starts from the beginning, on the branch a crash left: that is
the resume. The steps get `{fork}`, `{before}` and `{onto}`, commit only
what they change, and a branch already on `{onto}` isn't rebased, so a
renumber that committed is not committed again, and a push that reached
`origin` pushes no new commit (its own pushed lock is taken over). A
rebase an earlier landing left in progress (it was killed) is aborted
once the re-run holds the lock, putting the branch back; a re-run that
finds the item on the target already (a merge whose event never reached
the journal) writes the missing `merge` event and ends, exit 0. The
tests kill a lander at each of these points (`SHUYI_CREW_LAND_KILL`, a
debug build's hook) and run it again.

### A landing longer than a call

Some harnesses end a call that runs too long, and don't say when a
background one exits (`harnesses.ron`: the longest foreground call, the
notice on a background exit). There a landing whose checks outlast a
call is started detached (ticket 0142):

```text
shuyi-crew land <item> --detach --ack R<n>
```

It journals a `detached-start` (the item, the call, its log) and
returns at once, exit 0, having started the same `land` in a process of
its own, outside the caller's: the harness ending the call doesn't end
it. That process journals its own `detached-finish` with the landing's
exit code. `shuyi-crew land --detached <item>` reads the last one of the
item's current run (its open run's, never an earlier run's; with no run
open, the last since its last run ended): exit 3 with `still runs` while
it does, else the landing's own exit code and its output's last lines;
it changes nothing and takes no `--ack`. Exit 0 is a landing on a
project that lands on its local main, and a push (its last line says
`pushed`) on one that lands by pull request: nothing is merged then, and
the run waits on the pull request's merge (ticket 0175). The next `step`
names it under `detached`, `status` in its clock block, and a
`detached-finish` wakes a conductor's watcher.

**One use of the read id** (ticket 0176). The call that accepts
`--detach` charges its read id, and leaves a one-time token beside the
step's log naming the `detached-start` and the read id. The landing
takes that token instead of charging again, so a read id with one use
left lands detached. A token whose step isn't open, that names another
start or read id, that no charged use in the journal stands behind, or
that was taken already is refused, exit 1: exit 3 would read as queued.
A `land` run any other way charges its read id as always.

**Who owns it** (ticket 0175). A detached step is in one of four states,
which admission, `step` and `status` read the same way: `starting` (its
`detached-start` is journaled and its supervisor has written no holder
yet, for at most the command deadline), `running` (the holder names a
live process), `gone` (the holder names a process that ended, or none
was written within that bound) and `finished` (its `detached-finish` is
journaled). A second `--detach` of the item reads that state under the
same store lock as the `detached-start` it would append: while the open
step is `starting` or `running` it starts nothing and names the open
step, so the first's finish stays the one read; only a `gone` step is
replaced.

A detached landing's return is never the harness cutting a call off, so
`journal finish <item> capped:time` is refused while the item has a
detached step with no finish.

**Cut off past the bound.** A `land` the harness ends mid-step leaves
its `land-lock` `taken` in the journal with nothing after it: no step's
failure, no push, no release. `land` counts those for the item, apart
from failures and never as attempts, back to the last landing that
ended on its own (to tell the two apart, a landing that ends with the
ref still held, a push that waits on its pull request, journals
`land-lock` `keep`). Past `retry.bound` in a row
([`course.md`](course.md)), the next `land` of the item refuses, exit
3, and writes one blocking `tool` problem naming the steps the last one
finished and their times: running it again the same way would be cut
off again. Land it detached, then resolve the problem. A detached
landing is never counted.

**Its place in the queue** (ticket 0195). A run whose session ended
while its landing is queued (`journal finish <item> ended-unfinished
--waits lock`) takes no worker slot. `step`, `plan`, `status` and `course`
look at the lock as the next `land` would, changing nothing, and only
while such a run waits. Once the lock is free, or the next `land` would
let go of it, they offer one run to resume, before any new item: the
first by its `land-queued`, less one a blocking problem or the user holds
back. While a run at work is ahead in that queue, none is. A lock the
run's own earlier push holds is its turn at once. Without `land.pr_state`,
a pull request closed with its branch kept on `origin` keeps the lock
(above): its own run is offered again, as `gh` lists the pull request
closed, and its next `land` takes the lock over; the others wait, the
step's `waiting` naming that item as the holder.

### A failure

A step that fails (a command's exit other than 0, a conflict that isn't
mechanical, a push refused) fails the landing, exit 1, with the step's
output: its last 40 lines in the error, all of it in
`<git common dir>/shuyi-crew/land/<item>/<attempt>/<step>.log`, one
folder an attempt, so an earlier failure's log stays its own. The
branch is put back where it was before the landing, and the untracked
files a step left are removed (the worktree was clean when the landing
began, untracked files counted whatever `status.showUntrackedFiles`
says; a worktree switched to another branch meanwhile is left as it is,
says, and is looked at again once the lock is taken, so a change or a
commit made while it waited stops the landing instead; ignored files are
never touched). If the branch can't be put back, the error says so. Once the
item is out (pushed, or merged into `main`), nothing puts the branch
back, a stop then included. Before a push, the lock is let
go of at once, so the next item lands: a `land-released` (`failed at
<step>`, or `stopped at <step>`), and the error's last line says to run
`land` again once what failed is fixed. Ctrl-C stops a landing the same
way. A landing that never took the lock (it was queued) changes
nothing. A command's output is read for 5 seconds at most after it
ends, so a background process it left holding the pipes never holds the
lock.

A push that reports a failure may have reached `origin` all the same:
the lock's record there says which. When even that can't be read, the
branch is kept as it was pushed, and the error asks to compare
`origin`'s branch and lock before landing again. The lock is let go of by a
compare-and-swap on the record it had before the push, which fails if
the push went through, so a published branch always keeps its lock.
Once an item is pushed or merged, a journal write that fails is a
warning, never a failure that would put back a branch already out.

After its push, a landing that fails (its pull request's checks go red)
or is stopped keeps the lock: nothing lets go of it but the pull
request's merge or close, so a late merge never bypasses the queue. Its
own item may land again (a fix): it takes its own lock over, first
writing who is taking it over by compare-and-swap, so two landings of
the item never both do; if that landing fails, the pushed record it took
over is put back. While it runs, the lock is held whatever becomes of
the push before (merged or closed).

Putting the earlier record back is a compare-and-swap on `origin` too,
and its error says how it went (ticket 0038). A swap that reports a
failure may have gone through all the same, so the lock is read again:

- at the earlier push's record: it is back, and holds the lock;
- still at this landing's own takeover: the lock names a landing that
  is gone as its adopter. The error says so, and gives the `git push`
  that puts the earlier record back, leased on that takeover, so it
  changes nothing if the lock has moved since;
- at another record (`land --break` cleared this landing, and another
  took the lock or took it over): the error names its holder and gives
  no command, since that record isn't this landing's to replace;
- gone: no landing holds it, and the error says so;
- unreadable (`origin` out of reach): the error says so, with the
  takeover's commit to compare the lock against and the same leased
  command.

## Merging a green pull request

By default `land` ends at its push, and the user merges the pull request
on the host. A project that names `land.merge` in its `shuyi-crew.ron`
([`shuyi-crew-ron.md`](shuyi-crew-ron.md#having-land-merge)) has `land`
merge it, in the same call, once it is ready (ticket 0131). Nothing is
left armed on the host: the merge happens in that call or not at all.

**It is the user's standing yes.** A merge leaves the machine, which the
floor keeps for the user. The field is that approval, given once, for this
one action. `land` reads it from the target's `shuyi-crew.ron`, so a
branch can't opt itself in, and never merges a change to that file, so
turning it on or changing what it runs is always a merge the user makes.
No agent runs a merge command itself.

After its push, `land` checks, in this order:

1. The item is a run's: the journal has a start of it on this branch.
2. The item isn't marked for the user's sign-off by the target's `graph`
   command, or the user signed off what was pushed.
3. The item isn't paused (`journal pause`, ticket 0130).
4. The branch doesn't change `shuyi-crew.ron`.
5. `land.pr_state` says `open`, or, on `github.com` with none named, GitHub
   does (ticket 0254; `land.merge` is refused on another host without it). A draft waits for its `Waits on:` line or
   for the user; so does a branch with no pull request yet.
6. `origin` still has the branch at the commit this landing pushed.
7. `land.pr_ready` says `ready`, asked last, right before the merge. A host
   takes a condition on the commit but none on comments, so feedback written
   in the seconds between that answer and the merge isn't seen. What counts as open feedback is the
   project's to say there. Here, a change to how Studio looks is always a
   sign-off, and a person's unanswered comment is no `ready`
   ([`shuyi-crew-ron.md`](shuyi-crew-ron.md#this-repositorys-own-profile)).

Side by side, it checks the pause and `land.pr_state` again once it has the lock. Then it
runs `land.merge`, once, with the commit it judged as `{head}`, so a branch that moved merges nothing, and reads `land.pr_state` again, a few
times over some seconds, as a host may show a merge late.

| What it found | Event | Exit |
|---|---|---|
| merged | `merge-done` | 0 |
| `pending`: the checks still run | `merge-held` | 3: run `land` again when they have ended |
| any other hold above | `merge-held` | 0: it waits for a fix or for the user |
| a hold that can't be checked (`origin` or the journal can't be read) | `merge-held` | 1 |
| not merged: the command failed, or returned without merging | `merge-refused` | 1: `land` never tries twice in one call |
| the command ran, and the state can't be read after it | `merge-unknown` | 1: run `land` again |

The state decides, never the command's exit alone: a command that failed
after the host merged is a merge. A `land` run again after a
`merge-unknown`, a `merge-refused` or a merge it was cut off in reads the
state first: with the pull request merged and the branch at the commit it
pushed, it writes the `merge-done`, lets go of the lock and lands nothing
again.

**The lock.** Where items land one after the other, the pushed lock stays
through a hold or a refusal, and a merge lets go of it by the stale-lock
rule, in the same call. Side by side the push takes no lock, so the merge
takes the ref right before it asks `land.pr_ready`, and lets go of it when
it has merged or not (`land-lock` `release` `merged`, or `land-released`
`merge held`, `merge refused` or `merge unknown`). Another landing that is merging then
queues this one, exit 3, or for `--wait` at most.

**No other order.** `land` waits on no other pull request. An agreed order
is a draft, which it never merges. Side by side, a `land` run again after
`main` moved merges a green pull request as it is, unless its checks
depend on what merged (*Side by side*). Then nothing is merged: it takes
`main` in and pushes, and the host checks it again. A merge that comes
between the push and the question holds it the same way, exit 3.

A project without `land.merge` runs none of this.

## The user's look

An item the user signs off is shown to them as the change itself, not as a
list to check (Nick, 2026-12-20; ticket 0166). It needs a project that
lands by pull request and names `land.pr_ready`; anywhere else the item is
held as it was, for its worker to ask.

`land` does it, in this order:

1. Not signed off yet, the item is pushed as any other, so its checks run.
   It is never merged.
2. `land` run again once the pull request is green shows it, and exits 3:
   its last lines say where the user looks, and what to run on their yes
   and on their no. `shuyi-crew preview <item>` does the same by hand, and
   refuses one that isn't green or whose turn it isn't.
3. On the yes, `shuyi-crew sign-off <item> --ack R<n>` takes it down, and
   the next `land` lands it, with `land.merge` as far as `main`. It
   refuses a yes to another patch than the one shown.
4. On the no, `shuyi-crew preview --decline <item> --why <text>` takes it
   down, and `land` holds the item, with the user's reason, until its
   patch changes.

**What is shown** is the branch with the main branch merged in, in a
worktree of its own under the store (`preview/tree`), so it has what landed
since. No hook of the project runs there. One that conflicts shows nothing:
the item is a snag, and its worker takes `main` in.

- **A change under `studio/`** where that folder is Shuyi Studio (by its
  manifest's name) is copied into the folder the conductor's chat loads the
  mod from, and the pane redraws with it. The mod itself names that folder
  (`preview --mod`), and only one made for that chat alone. Only files git
  tracks are written or removed, those that were there kept in the store
  (`preview/main`), never beside the mod, where a second copy would load
  too. Only the mod is loaded: where the branch changes Shuyi Crew's own
  sources too (`crew` in `shuyi-crew.ron`), the chat still calls its
  checkout's build, and the hold says so (ticket 0262).
- **Any other change** is given to the project's `land.preview`
  ([`shuyi-crew-ron.md`](shuyi-crew-ron.md#having-land-show-a-change)),
  whose address is the user's link. An address others could open is
  refused.
- **Neither**: the hold says that it can't be shown, and why.

**One at a time.** Where items land one after the other, only the holder of
the land lock is shown. Side by side, it is the first that is green: it
keeps its turn, signed off, until it merged, or until the user's no or the
end of its pull request. The others wait (`waiting`), and the next `plan`
or watcher's pass shows the first of them.

**Nothing is left behind.** `preview/state.json` says what is shown,
written before anything outside the store changes. After a crash, or once
an item's turn is over, the next `plan`, watcher's pass or start of the
conductor's chat puts `main`'s files back and stops what runs.
`shuyi-crew preview --restore` does it by hand. A `land.preview` whose
command ended, by itself or after three days, is taken down too, and the
conductor is told, as its link is dead.

## The land lock

| Project | Lock | Held |
|---|---|---|
| by pull request, its host running the checks (`land.host_checks`) | none: a push touches the item's branch alone, and what needs an order, the merge, is made on the host | never, but while `land` itself merges (*Merging a green pull request*) |
| by pull request, without it | the ref `refs/shuyi-crew/land` on `origin`, taken by compare-and-swap like a claim's ref ([`live-state.md`](live-state.md)), so landers in two clones exclude each other | from the rebase until its pull request merges or closes |
| on its local `main` | `land.lock` in `<git common dir>/shuyi-crew/`, locked by the system, which every worktree of the clone shares | from the rebase until the item is merged into `main` |

The ref's commit is made for it: the empty tree, its message naming
the item, the branch, the lander's machine, process and start time, and
once pushed, the commit pushed, its tree and the `main` commit it was
rebased on. A free lock is taken with a commit of no parent (a new
ref), and let go of by deleting the ref; every record written while it
is held (a takeover, the push's record, `--break`'s) is a child of the
one it replaces, so each move of the ref is a fast-forward (ticket
0181). Only a failed takeover's putting back of the earlier record
moves it back, by a push that carries no code and skips the hooks, as
a claim's does.

### The stale-lock rule

When may a lock whose holder crashed be taken, and by whom (ticket
2925's report, §5, found this unstated):

- **`land.lock`** is the system's: it is let go of when its lander's
  process ends, a crash too. Nothing else can hold it.
- **The ref, pushed**, is let go of by any lander that sees its pull
  request merged (`origin`'s `main` has the pushed commit, or a commit
  with its tree since the commit it was rebased on: a squash or a rebase
  merge; the lock kept `main` there meanwhile) or closed (`origin` no
  longer has the branch). Until then every other lander waits, whatever
  became of the lander that pushed; only the same item, on the same
  branch and for the same `main`, takes it over, while no other landing
  of it is (one alive, or
  on another machine). What a pull request is, the project's command
  `land.pr_state` says where it names one (ticket 0011;
  [`shuyi-crew-ron.md`](shuyi-crew-ron.md)). Where it names none and
  `origin` is on `github.com`, Shuyi Crew reads it itself through `gh`
  (Nick, 2026-12-28; ticket 0254), and its answer has the same words; on
  any other host only the project's command says it. Such a command is `gh pr view {branch} --json state,baseRefName,headRefOid --jq
  '.state, (select(.state == "MERGED" and .baseRefName == "main") |
  "head " + .headRefOid)'`. A lander that
  sees a pushed lock asks, `{branch}` the lock's branch, and reads
  one word, any case, and the commit a second line `head <commit>` names
  (whether a pull request can be merged is another
  command's, `land.pr_ready`, which only `land`'s own merge asks: *Merging
  a green pull request*):
  - `closed` frees it (`closed`), its branch kept on `origin` or not;
  - `merged` frees it (`merged`) only when what merged has the recorded
    push: `origin`'s `main` has it, as above, or the commit `head` names is
    it or descends from it, since a branch may be pushed to again after
    `land` recorded its push, and squashed (ticket 0252). A commit this
    clone doesn't have is fetched by its id. `head` counts only for a lock
    whose main branch is the one `land.main` names. With no `head`, a later push
    on `origin`'s branch whose tree `main` has says it, unless the
    branch had that tree by the recorded push already. A pull request the
    host merged while a landing of its item was taking the lock over (a
    fix on top) merged an earlier push: the lock is kept, as when the two
    commits can't be compared, and `land` says why and what frees it;
  - `none`, no pull request, leaves it to `origin`, as where nobody
    reads pull requests: its push on `main`, or its branch gone, frees it, and
    its own item takes it over;
  - `open` keeps it, even with its branch gone, and so does `draft`
    (ticket 0131);
  - a command that fails, or prints another word, keeps it, its own item
    waiting too: the landing waits, the error said once, naming the
    command. So does one still running at `--wait`'s end, or after 60
    seconds (it is stopped), and one whose output something it started
    still holds 5 seconds after it ended: a part of an answer is none.
    An answer read after that limit is never used, and nor is one longer
    than 4096 bytes; a lookup's standard error is shown, never kept.
    A lander past `--wait` never takes its own lock over.

  With `land.pr_state` named, a branch on `origin` that isn't a plain name (letters, digits, `.`,
  `_`, `-` and `/`, not all digits, which `gh pr view` would read as
  another pull request's number) is never given to the shell: that
  lock, pushed before the project named `land.pr_state`, is read by
  `origin` alone, as without it, and `land` refuses such a
  branch a new lock, so none is pushed anew; one pushed before still
  lands again (a fix), taking its own lock over.
  Without `land.pr_state`, on another host than `github.com`, `origin` is
  all it reads, a later push `main`
  has squashed among it: a pull request
  closed with its branch kept holds the lock until the branch is
  deleted.
A freeing that fails (offline) leaves the lock as it was: the next `land`
that needs the lock looks again and frees it, whichever item held it.
Each freeing with the item not on `main` (`closed`, `holder-gone`,
`broken`) is a `land-released`; a merge's is a `land-lock` `release`
(`merged`).

- **The ref, taken before its push**, is let go of by a lander on the
  same machine as its holder, once the holder's process is gone (no
  process with its id and start time). A lander on another machine can't
  see that, and waits. A person who knows the holder is gone frees it
  with `shuyi-crew land --break`, which refuses a pushed lock.
- **The ref, pushed and being taken over** by a landing of its item, is
  held while that landing runs. A lander on another machine can't see
  whether it does; a person who knows it is gone clears it with
  `shuyi-crew land --break`, which clears only that landing, by
  compare-and-swap, and leaves the push holding the lock.

The ref names the branch its item lands on, and its merge is looked for
there, whatever the profile of the lander looking.

Each is a compare-and-swap on the ref's commit, so a lander never lets
go of a lock someone took after it looked. The planner's `verdict` is
this rule, unit-tested case by case.

## Pushing a game's `main`

Pushing leaves the machine, which is on the floor at every control
level: `land` never pushes a game's `main`. `shuyi-crew push-main` does,
once an answer it accepts is in the journal; a project that lands by
pull request is refused, its `main` moving only by a merge. It reads
the target's `shuyi-crew.ron` (the local `main`'s), as `land` does.

**No recorded answer unlocks it yet** (ticket 0031). `shuyi-crew floor
push-main yes` records an answer, but any session can run it, so an
answer counts only once it comes through a user's own surface, its
`via` one of those ticket 3712 names. Until then `push-main` holds,
exit 3, saying that pushing leaves the machine and needs the user, that
what landed is on the local `main` (go on with the next item), and that
the user pushes by hand, `git push origin <commit>:<main>`. It names no
command that records an answer, and `floor`'s own output says it
unlocks no push yet.

Once an answer counts, each push needs its own, for the profile's
`main` (the answer names it), recorded after the last push of that
branch began. Under the
journal's lock, `push-main` first reserves the yes, a `push-main` event
`started` naming the commit; only then does git push that commit (not
the branch, which a landing may move meanwhile), and a second event says
`pushed`, `failed` or `unknown`. So one yes is one push, even for two at
once, or for one whose outcome never reached the journal. The push runs
the project's pre-push hook under `deadlines.push_secs`, as `land`'s does.
When it reports a failure or is stopped, `origin`'s `main` is read: with
the commit on it, the push is `pushed`; without, `failed`; and when it
can't be read, `unknown`, the message saying the push may or may not have
reached `origin` (ticket 0198). A push that fails leaves the local `main`
as it is: the queue goes on from it.

## The journal

Every step is an event ([`live-state.md`](live-state.md)):

- `land-lock`: the lock taken (`taken`, or `adopted`, its own pushed
  lock taken over; its `attempt`), or let go of with the item on `main`
  (`landed`, `merged`), or a takeover cleared (`adopter broken`), or a
  landing that ended with the ref still its own (`keep`, ticket 0142:
  a push waiting on its pull request). A
  journal written before ticket 0031 also has `wait` and the releases
  below;
- `land-queued`: a `land` queued (ticket 0031): the item, and the
  holder's item (`behind`), branch (`behind_branch`) and attempt, each
  `null` when its record can't be read;
- `land-released`: a lock let go of with its item not on `main`
  (`failed at <step>`, `stopped at <step>`, `closed`, `holder-gone`,
  `broken`, and side by side `merge held`, `merge refused` or `merge unknown`): the item, its branch (`item_branch`) and attempt. A run
  queued behind it runs `land` again. Side by side, where there is no
  lock, a landing that failed or was stopped writes it too, so its end is
  in the journal;
- `land-step`: `rebase` (`paths`, the conflicts taken from `main`),
  `renumber`, `regenerate`, `bless`, `ids` (the guard, and again its
  re-check right before the push or merge), `checks`, `push`, `merge`,
  each
  with `ok`, a command's exit `code`, its `log`, and the `commit` it
  made or moved to;
- `merge-held`, `merge-done`, `merge-refused` and `merge-unknown` (ticket 0131), only where
  the project names `land.merge`: the item, its pull request's branch
  (`item_branch`), and `why`, or for a merge the `commit` on `main` that
  has it, `null` when git shows none. A `merge-held` whose merge is the
  user's has `user: true` (ticket 0304);
- `preview` (ticket 0166): what became of showing an item to the user:
  `loaded`, `waiting`, `conflict`, `none`, `restored` or `declined`, with
  its branch (`item_branch`), its `patch`, its `url` when it has one, and
  `why`;
- `floor`, and `push-main` (`started`, then `pushed`, `failed` or
  `unknown`);
- `detached-start` and `detached-finish` (ticket 0142): a landing
  started with `--detach`, and its own end with its exit `code`.

On a local main, `land` writes the item's `landed` event once it merged
it, which tells the runs that wait on it ([`messages.md`](messages.md),
ticket 3752). A run queued for the lock isn't told by it: the conductor's
step looks at the lock and offers the first of the queue again (ticket
0195). Events stay per clone: a
release written in one clone never reaches a run queued in another,
which runs `land` again, as its message says.

## Shuyi Engine's half

The engine names no `renumber`, `regenerate` or `bless` yet. Its
commands for them (its ADR numbers, its contract and pack `VERSION`
with its `versions.json` line, ADR-0150; its goldens; but not the text
its adr-index bot writes on `main`, ADR-0182, which stays the bot's) are
asked of the engine as a request, which becomes a ticket there (Shuyi
Engine's `AGENTS.md`, *Sibling repositories*), when the engine is
planned with Shuyi Crew. Until then its profile lands by pull request
with its checks alone.
