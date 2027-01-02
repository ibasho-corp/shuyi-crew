---
id: "0316"
title: "A pull request that merges while its verdict is read is said as merged, never as one that needs a fix because its own merge moved the base"
type: bug
change: fix
milestone: "0.4.2"
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: todo
blocked_by: []
nick_input: none
completed:
---

# 0316 — A merged pull request needs no fix

## Context

Seen on 2027-01-02. #274 added one ticket and had no item; it was on the
course by `shuyi-crew pr --add 274`, and told `ready` (E6830). Nick merged it at
05:29:12Z as `f7a28263`, a squash. The watcher then woke the main chat with:

> #274 Ticket 0315: …: needs a fix: take in the base: #274 changed
> tickets/open/0315-set-up-this-project-from-studio.md, which its checks
> depend on

The pull request named as what merged is the one that is to take it in. Its
merge was heard after that: `pull-request-dropped`, `merged`, is E6839.

**Verified**, in the code at `f7a28263` and in the journal:

- `read` in `crates/shuyi-crew/src/ready.rs` asks GitHub once which pull
  requests are open, and only then judges each. `verdict` runs
  `land.pr_ready`, here `cargo xtask tickets pr-ready`, which reads GitHub
  again. `on_the_base` comes last and reads the tips of the base and the
  branch afresh from `origin` (`rerun::tips`).
- `rerun::needed` compares paths. After a squash the branch's commits aren't in
  the base, so each path it changed was changed on both sides. Nothing asks
  whether what merged is the pull request itself, though `who` in `rerun.rs`
  has just read its number from the commit's subject.
- Nothing reads the state again before the line is given.
- E6832, the event with that line, was written at 05:29:14Z, 2 s after the
  merge, and its `base` is still `424bdc8c`, the tip from before it, which the
  look reads first. It is the only such line in this clone's journal.
- The code is the same for a pull request with no item and for a run's own.

**Inferred:** the merge fell between `pr-ready`'s read of GitHub and the read of
the tips. `pr-ready` must have said `ready` for `on_the_base` to look at all,
and for one it sees merged it says `pending it is merged already`. The same
can come of an answer of GitHub's that is older than the merge.

**A run's own pull request can hit it too**, by the code; not seen yet. It is
worse there: the line has `again`, so `pull_requests` in `step.rs` has `step`
offer the run under `resume`, to take the base into a branch that merged.
`finish_landings` closes merged runs earlier in the same step, which leaves the
time in between. In `land`, `ready::now` gives `Behind` by the same code after
`not_open` has read the state.

**The rest of the class**, each a verdict read later than the state it rests on,
by the code:

- `pr-ready` itself sees the merge: `waiting: it is merged already`;
- the branch is deleted with the merge: `waiting: whether its checks depend on
  what merged since can't be told`, or, by Crew's own reading, `whether it
  merges can't be told`;
- the pull request is closed meanwhile: `needs a fix: it was closed unmerged`;
- a later merge changed the same lines: a conflict with its own merge.

**Not 0311:** that one is of a pull request still open, held by an old test
merge of GitHub's. It has `on_the_base` look at more of them, so this can show
more often after it. Both change `ready.rs`; neither needs the other.

**Ready on landing:** nothing has to come before it.

## Nick input

None.

## Scope

**Touches:** `crates/shuyi-crew/src/ready.rs`, `crates/shuyi-crew/src/rerun.rs`, `crates/shuyi-crew/src/land/merge.rs`, `crates/shuyi-crew/tests/ready.rs`, `crates/shuyi-crew/tests/hosted.rs`, `docs/shuyi-crew-ron.md`, `changelog/0316.md`

**In:**
- **The state is read once more, last.** Where a verdict that was asked for is
  anything but `ready`, the pull request's state is read again after it, by the
  same reader as before (GitHub, or `land.pr_state`), one read for all of a
  look's. One that merged or closed has no line, as one that had ended before
  the look: the watcher's own look tells of it, as `#274 … merged`. One whose
  worker keeps it waiting was not asked about, and costs no read.
- **Its own merge is never what it has to take in.** Where the host still
  answers `open`, though git shows that the base has the branch's whole change
  already (merging the branch's tip into the base's leaves the base's tree as
  it is), the verdict is no fix and has no `again`. It waits on the host, as
  `settling` does, and is looked at again soon.
- **Such a line isn't told at once**, also where the base moved with it, which
  today writes every line. Only after `SETTLE` is it said, once, as `waiting`,
  in words that say its changes are in the base and the host still calls it
  open.
- **Every caller**: the watcher, `step`, `status`, `pr <item>`, `pr <number>`
  (these two say `merged` or `closed`), and `now` for `land` and the preview.
  `land` holds such a landing with the words it has for one that merged
  already, and takes in no base.
- The completion notes name each place looked at.

**Out (do not do):**
- What the checks of an open pull request depend on (`land.rerun_on`, 0212).
- The stale test merge and the bound on a wait on the host (0311).
- A subject's `(#274)` as the proof of a merge: it is only text.

## Implementation steps

1. The failing test first: a `land.pr_ready` that, when it is asked, puts the
   item's squash on `origin`'s base and then prints `ready`.
2. The second read, in `read`, `listed`, `of_item`, `of_number` and `now`.
3. Git's answer in `rerun.rs`, asked only where `needed` has a reason.
4. The wait on the host, in `Watching`, on its fake clock.

## Acceptance criteria

- [ ] A pull request with no item that merges while `land.pr_ready` runs: the
      watcher says `#20 … merged.` and nothing else, and no `pull-requests`
      event has a line of it that isn't `ready` (a test).
- [ ] The same of a run's own: `step` doesn't offer it under `resume`, and the
      watcher tells only of its landing (a test).
- [ ] The base has the squash and the host still answers `open`: no `needs a
      fix` and no `again`, in the watcher, `step`, `status` and `pr <item>`;
      once the host says `merged`, that is all that is told (a test).
- [ ] The host never says so: one `waiting` line after `SETTLE`, and no more (a
      test on the fake clock).
- [ ] The branch deleted with the merge, a close meanwhile, and a `pr-ready`
      that saw the merge itself give no line either (tests).
- [ ] `land` of an item that merges while `land.pr_ready` runs pushes nothing
      (a test).
- [ ] Another pull request's merge that changed a shared file is still `take in
      the base`, naming it (0212's test, unchanged).
- [ ] A look where every verdict is `ready` makes no more calls than today (a
      test that counts them).
- [ ] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- Those named, in `tests/ready.rs` and `tests/hosted.rs` on the stand-in `gh`,
  and in the unit tests of `ready.rs` and `rerun.rs`.

**Guard (planned):** two tests, each for a pull request with no item and for a
run's own: one where the state was read before the merge and the base after it,
and one where the base holds the merge while the host still answers `open`. Both
fail once a pull request is asked to take in its own merge.

**Estimated size:** about 250 lines, over half of them tests.

## Completion notes

*(Filled in by the session that completes the ticket.)*
