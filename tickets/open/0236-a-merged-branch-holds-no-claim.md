---
id: "0236"
title: "A branch whose work is merged holds no claim and isn't shown as running, whether or not its run was ever journaled as started"
type: bug
change: fix
milestone: "0.4.1"
model: opus-5.6 / gpt-6.1-sol
effort: high
status: todo
blocked_by: []
nick_input: none
completed:
---

# 0236 — A merged branch holds no claim

## Context

On 2026-12-25 `status` still showed `claude/studio-as-mod-0d8806` as
running. Its pull request #117 merged on 2026-12-19 at 23:55:16Z, at the
branch's very tip (`3c75103a`), and nothing was committed since. Nick asked
why ("why tf").

**What happened.** Its chat claimed four files (E122, E123) and never ran
`journal start`. Everything that ends a merged run begins from a start:

- `merged::close` (0183) reads `open_starts`, so it never looked at this
  branch;
- `release_landed` (0134) frees a branch whose last start has a `finish
  landed` (`store::landed_branches`); with no start there is none;
- `sweep` lets go only once the branch or its worktree is gone, and both
  were still there;
- `release --holder` refuses for the same reason, and names `--force`,
  which is the user's. That is how it ended (E4268).

So `plan::live_runs` listed it as `branch:claude/studio-as-mod-0d8806` for
five days. Its claims held four paths, and the watcher paired it with every
new run: the journal has 110 `conflict` and 106 `overlap` events naming it.

**Seen again on 2026-12-26, in Shuyi Engine** (0.3.1, squash merges, no
`land.pr_state`): nine such branches (engine PRs 1095, 1099, 1100, 1101,
1105, 1107, 1111, 1121, 1125), each merged at its local tip after its last
claim, its worktree there and clean, 3 to 5 days after its last event. They
held from 1 to 1,018 claims. This time it cost more:

- three ready items of a new course were held with code `score` against
  finished work, with no end (one at 510‰, for two docs both write);
- a squash-merged branch conflicts with every branch that has main's newer
  text, so one watcher pass woke the conductor with 18 false events;
- Nick had to run `release --force` nine times.

The journal shows who claims: each `claim` is a commit's (`claim --staged`,
or the commit hook in `hook.rs`). Studio's edit hook only checks (3731). So
every session that commits and never runs `journal start` ends like this.
Naming `land.pr_state` doesn't help: on a build of 2026-12-26 with one that
answers `merged`, and the tip in main by a merge commit, `status` still
listed the branch and `release --holder` still refused it.

**It took no worker slot, but the output said so.** `wave::cap` gives such a
holder its slot back by raising the cap, and the held line then prints the
raised numbers. In a scratch repository with `--agents 2`, one holder and
three free items, `plan` rightly ran two and held the third with `cap: 3 of
3 running`; `status` said `cap 2` and, below it, the same `3 of 3`. A run
that only waits (0195) goes through the same code.

**Seen again on 2026-12-31**, on a branch that isn't merged and never had a
worker: `tickets-release-0-4-1` (#256) holds only tickets. Its two commits
claimed them (E6126, E6141), and with a limit of 4 the main chat read `5 of 5
running`. By `wave::cap` it took no worker's place, but the line had the main
chat believe so. The last point of *In* is the fix for it, whether or not the
branch ever merges.

**The fixes that didn't hold:** 0183 (a merged run holds no slot) took
"every open start" as its class. 0134 named this very kind of run in its
point 4, "a branch that holds claims with no open start", and freed it only
after a `finish landed`. 0215's rule (only a merge made after the run began
counts) holds and is reused here.

**What 0147 (#198) covers:** another clone's claim ref on `origin` whose
item is done, for `watch --fetch` alone. It frees nothing, and reads no
claim of this clone. Its `commands.done` is reused here.

**The class** (`AGENTS.md` rule 14): every way a finished branch of this
clone keeps a claim, or is shown or counted as running:

| The branch | Today |
|---|---|
| claims, no start at all | kept: this bug |
| its start closed other than `landed` (`abandoned`, `outcome-unknown`), then its pull request merged | kept, unless the course's watcher heard the merge (read in the code) |
| squash-merged, so its tip isn't on main | proven for an open start by `gh`'s list; not looked at otherwise |
| its branch on `origin` deleted after the merge | the same |
| landed, claimed again with no new start, then merged again | kept: a claim after the `finish landed` takes it out of `landed_branches`, and nothing looks again (read in the code) |
| merged, then the branch moved onto main (a pull, a reset), nothing of its own past main | kept: its tip is no merged head |
| no pull request, its item done on main another way | kept |
| its pull request closed unmerged | not finished: rightly kept |

**Not in 0.4.0:** it holds ready items, but it is a fix, `release --force`
gets a course past it, and a minor waits on no fix (`tickets/README.md`,
*Releases*).

**What a wrong release would cost**, and why the rules below are enough: an
edit claims nothing, and a commit claims again whatever its branch doesn't
hold. So a session let go of while it carries on in the same worktree has
its claims back at its next commit. What it could lose is the hold on work
not merged yet, and that is what a moved tip, uncommitted changes and a
newer claim each show. The three overlap on purpose: the commit hook claims
just before the tip moves, while the changes are still uncommitted, and the
claim's time is this machine's clock against the host's `mergedAt`.

`effort: high`: it frees claims of runs this session didn't start, where a
bug lets two workers write the same files.

## Nick input

None.

## Scope

**Touches:** `crates/shuyi-crew/src/merged.rs`, `crates/shuyi-crew/src/claim.rs`, `crates/shuyi-crew/src/plan.rs`, `crates/shuyi-crew/src/wave.rs`, `crates/shuyi-crew/src/hosted.rs`, `crates/shuyi-crew/src/others.rs`, `crates/shuyi-crew/src/watch.rs`, `crates/shuyi-crew-plan/src/plan.rs`, `crates/shuyi-crew/tests/course.rs`, `crates/shuyi-crew/tests/hosted.rs`, `crates/shuyi-crew/tests/plan.rs`, `crates/shuyi-crew/tests/watch.rs`, `docs/live-state.md`, `changelog/0236.md`

**In:**
- **The read of merged pull requests takes claim holders too.** Beside the
  open starts, `merged.rs` looks at each branch of this clone that holds a
  claim and has no open start, with the same proof: the pull request merged
  at the branch's local tip, by `gh`'s list, or by `land.pr_state` with the
  tip brought into main. No second rule. A branch whose tip is in main counts
  too, whatever its merged head was, when its pull request merged after its
  last claim: it has nothing of its own left.
- **The read stays cheap, however many hold claims.** In Shuyi Engine the
  one list (`gh pr list --state closed --limit 1000`) takes 5.5 s and is
  already cut at 1,000, so an older merge isn't in it; one branch's
  (`--state merged --head <branch>`) takes 0.5 s. So:
  - what this clone can tell comes first: a holder with uncommitted
    changes is asked about by no one, and with no other there is no read;
  - where the list is read anyway, for an open start, the holders use it;
    else up to five holders are read by branch, and more by the list;
  - a holder a cut list doesn't name is read by branch, five a call at
    most, the rest named in one note and read by the next calls;
  - on GitHub no `land.pr_state` runs for a holder. Elsewhere it does,
    after the open starts', in the same deadline.
- **The same safety, with the last claim in the start's place.** The merge
  must not be older than the branch's last `claim` event (0215's rule). A
  commit past the merged tip, pushed or not, keeps the claims. So do
  uncommitted changes in its worktree: with no start, nothing else says a
  session is at work there. They are read as the commit hook reads them
  (untracked files count, ignored ones don't), in every worktree that has
  the branch checked out. What can't be told is a note, and the claims
  stay. A merged branch kept only for a claim newer than its merge (a
  commit that failed leaves one) is a note too, so it never holds an item
  unsaid.
- **A proven branch's claims end by themselves**, here and on `origin`, by
  the release a landed run gets, its `why` naming the pull request. The
  tip, the claims and the absence of a new start are read again under the
  store's lock, and no network call holds that lock. No `finish` is written
  for a run that has no start. The call that saw the merge neither lists
  the branch as running nor plans around its claims.
- **The watcher wakes nobody for a merged branch**, also where no
  `land.pr_state` is named and it runs no step. It doesn't ask at every
  pass: only when a pass is about to write a `conflict` or an `overlap` that
  names a holder with no open start, once per holder and tip while it runs.
  Proven merged, the holder is let go of and no event is written; when it
  can't be read, the event is written as today.
- **An item done on main counts where it is known**: a holder whose last
  start names an item that `commands.done` lists, with no open pull request
  and its tip on main. A tip on main alone proves nothing: a branch that
  claimed before its first commit has one too.
- **`release --holder` without `--force` takes such a branch**, by the same
  proof, read again under the lock like a landed one's (`Pick::Landed`),
  never as `Pick::All`. An agent may run it: it frees only what `step`
  would. Any other live run is refused as today, one with an open start and
  another clone's among them, and a read that fails refuses.
- **The numbers printed are the real ones.** The held line counts only runs
  that take a slot, against the cap as `status` gives it, for a holder of
  claims and for a run that only waits.

**Out (do not do):**
- Ending claims by age, or because a chat is idle: a run at work and an
  idle one look the same.
- Making a claim require a start.
- Removing the branch or worktree of a run no `step` made.
- Another clone's claims (0147, 0216).

## Implementation steps

A suggested plan.

1. The guard's test, failing on today's `main`: a branch with claims and no
   start, squash-merged, its branch on `origin` deleted.
2. Let `merged.rs` look at a holder as at a run, the time of its last claim
   as the time it began.
3. The release, beside `Pick::Landed` in `claim.rs`, and `release --holder`
   by the same proof.
4. The watcher's look before it writes an event.
5. The held line's numbers.
6. `docs/live-state.md`: *Who writes a `finish landed`* and *Releasing
   another run's claims*.

## Acceptance criteria

- [ ] A branch with claims and no start, its pull request merged at its
      tip after its last claim: after one `step`, its claims are gone here
      and on `origin`, one `release` event names the pull request, and
      `status` doesn't list it. A second call writes nothing.
- [ ] The same for a start closed as `abandoned` before the merge.
- [ ] The same for a squash merge whose branch on `origin` is deleted.
- [ ] The same for a branch that landed, claimed again with no new start and
      merged again, and for one moved onto main after its merge.
- [ ] An item that shares paths with such a branch, held with code `score`
      before, is planned by the call that saw the merge.
- [ ] `watch --once` beside such a branch, squash-merged and in conflict
      with a new one, writes no `conflict` and no `overlap` that names it;
      when the merge can't be read, it writes them. A later pass of the
      same watcher asks nothing about an unmerged holder at the same tip.
- [ ] No read is made when each holder has uncommitted changes and no start
      is open; up to five holders alone are read by branch, six by the list;
      one missing from a cut list is read by branch.
- [ ] A holder whose item `commands.done` names, with no pull request and
      its tip on main, is let go of; a holder with no commit yet, whose
      item isn't done, isn't.
- [ ] The claims stay for: a pull request closed unmerged, an open one, a
      commit past the merged tip, a claim newer than the merge, uncommitted
      changes in the worktree (an untracked file is one), and a read that
      fails (one note). The claim newer than the merge has its note.
- [ ] A start or a claim made on the branch during the read keeps every
      claim.
- [ ] `release --holder` without `--force` frees the merged branch, its
      branch and worktree still there, and refuses each branch of the two
      criteria above.
- [ ] With a limit of 2, one holder and three free items, `plan` runs two
      and holds the third with `cap: 2 of 2 running`; the same with a run
      that only waits in the holder's place.
- [ ] The same where the holder is an open pull request's branch that adds only
      tickets: the item that is free starts, and neither `status` nor `plan`
      counts that branch as a worker at work.
- [ ] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- One guard for each row of the class's table and each reason to keep a
  claim, named on the `Guard:` line: `tests/course.rs` and
  `tests/hosted.rs` with the fake `land.pr_state`, and `merged.rs`'s own
  tests for `gh`'s list, which no integration test can fake on Windows
  (0183's notes). Which reads are made is a function of its own, tested
  without `gh`.
- `tests/watch.rs`: the watcher's look.
- `tests/plan.rs`: the held line's numbers.

**Estimated size:** medium to large, about 550 lines, most of them tests.

## Completion notes

*(Filled in by the session that completes the ticket: what was done,
the choices a reader wouldn't expect (an interface or a format that
differs from what Scope names, a split), notes for Nick, and always a `Follow-ups:` line naming the
tickets it leaves, each already written and each item starting with its
id, or saying `Follow-ups: none`. A `bug` adds a `Guard:`
line: what now fails if the problem comes back, or `Guard: none, <why>`.
A criterion that wasn't done stays unticked, `- [ ] ~~…~~ (not done:
moved to NNNN)` or `(not done: dropped, <why>)`.)*
