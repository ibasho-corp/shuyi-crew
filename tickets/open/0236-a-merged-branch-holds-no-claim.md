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

**It took no worker slot, but the output said so.** `wave::cap` gives such a
holder its slot back by raising the cap, and the held line then prints the
raised numbers. In a scratch repository with `--agents 2`, one holder and
three free items, `plan` rightly ran two and held the third with `cap: 3 of
3 running`; `status` said `cap 2` and, below it, the same `3 of 3`. A run
that only waits (0195) goes through the same code.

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
| no pull request, its item done on main another way | kept |
| its pull request closed unmerged | not finished: rightly kept |

**Not in 0.4.0:** it takes no slot and stops no release, so it isn't what
a minor can't ship without (`tickets/README.md`, *Releases*).

`effort: high`: it frees claims of runs this session didn't start, where a
bug lets two workers write the same files.

## Nick input

None.

## Scope

**Touches:** `crates/shuyi-crew/src/merged.rs`, `crates/shuyi-crew/src/claim.rs`, `crates/shuyi-crew/src/plan.rs`, `crates/shuyi-crew/src/wave.rs`, `crates/shuyi-crew/src/hosted.rs`, `crates/shuyi-crew-plan/src/plan.rs`, `crates/shuyi-crew/tests/course.rs`, `crates/shuyi-crew/tests/hosted.rs`, `crates/shuyi-crew/tests/plan.rs`, `docs/live-state.md`, `changelog/0236.md`

**In:**
- **The read of merged pull requests takes claim holders too.** Beside the
  open starts, `merged.rs` looks at each branch of this clone that holds a
  claim and has no open start, with the same proof: the pull request merged
  at the branch's local tip, by `gh`'s list, or by `land.pr_state` with the
  tip brought into main. No second rule, and no more than the one `gh` read
  a call.
- **The same safety, with the last claim in the start's place.** The merge
  must not be older than the branch's last `claim` event (0215's rule). A
  commit past the merged tip, pushed or not, keeps the claims. So do
  uncommitted changes in its worktree: with no start, nothing else says a
  session is at work there. What can't be told is a note, and the claims
  stay.
- **A proven branch's claims end by themselves**, here and on `origin`, by
  the release a landed run gets, its `why` naming the pull request. The
  tip, the claims and the absence of a new start are read again under the
  store's lock, and no network call holds that lock. No `finish` is written
  for a run that has no start. The call that saw the merge neither lists
  the branch as running nor plans around its claims.
- **An item done on main counts where it is known**: a holder whose last
  start names an item that `commands.done` lists, with no open pull request
  and its tip on main. A tip on main alone proves nothing: a branch that
  claimed before its first commit has one too.
- **`release --holder` without `--force` takes such a branch**, by the same
  proof. Any other live run is refused as today, and a read that fails
  refuses.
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
4. The held line's numbers.
5. `docs/live-state.md`: *Who writes a `finish landed`* and *Releasing
   another run's claims*.

## Acceptance criteria

- [ ] A branch with claims and no start, its pull request merged at its
      tip after its last claim: after one `step`, its claims are gone here
      and on `origin`, one `release` event names the pull request, and
      `status` doesn't list it. A second call writes nothing.
- [ ] The same for a start closed as `abandoned` before the merge.
- [ ] The same for a squash merge whose branch on `origin` is deleted.
- [ ] A holder whose item `commands.done` names, with no pull request and
      its tip on main, is let go of; a holder with no commit yet, whose
      item isn't done, isn't.
- [ ] The claims stay for: a pull request closed unmerged, an open one, a
      commit past the merged tip, a claim newer than the merge, uncommitted
      changes in the worktree, and a read that fails (one note).
- [ ] A start or a claim made on the branch during the read keeps every
      claim.
- [ ] `release --holder` without `--force` frees the merged branch, its
      branch and worktree still there, and refuses each branch of the two
      criteria above.
- [ ] With a limit of 2, one holder and three free items, `plan` runs two
      and holds the third with `cap: 2 of 2 running`; the same with a run
      that only waits in the holder's place.
- [ ] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- One guard for each row of the class's table and each reason to keep a
  claim, named on the `Guard:` line: `tests/course.rs` and
  `tests/hosted.rs` with the fake `land.pr_state`, and `merged.rs`'s own
  tests for `gh`'s list, which no integration test can fake on Windows
  (0183's notes).
- `tests/plan.rs`: the held line's numbers.

**Estimated size:** medium, about 350 lines, most of them tests.

## Completion notes

*(Filled in by the session that completes the ticket: what was done,
the choices a reader wouldn't expect (an interface or a format that
differs from what Scope names, a split), notes for Nick, and always a `Follow-ups:` line naming the
tickets it leaves, each already written and each item starting with its
id, or saying `Follow-ups: none`. A `bug` adds a `Guard:`
line: what now fails if the problem comes back, or `Guard: none, <why>`.
A criterion that wasn't done stays unticked, `- [ ] ~~…~~ (not done:
moved to NNNN)` or `(not done: dropped, <why>)`.)*
