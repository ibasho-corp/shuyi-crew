---
id: "0053"
title: "A run that builds on another's pull request pushes its own as a draft, land marks it ready only after the other lands and the checks pass on the merged main, and the landed line says so"
type: feature
milestone: "Engine: studio"
model: opus-5.5 / gpt-6.1-sol
effort: medium
status: todo
blocked_by: ["0052", "3752", "0031"]
nick_input: none
completed:
---

# 0053 — A builds-on pull request is a draft until its base lands

## Context

Nick, 2026-12-15, on agents that message each other about merge order:

> "features --> why should this matter? if the CI is green, I merge what
> I want."

and, for the one case where a run does want an order:

> agents might want to see how something is implemented before a PR is
> merged --> they make their PR a draft until the other is merged, so
> theirs doesn't go outside the agreed order

3752 and 0052 split a wait in two by its `reason`: `fixes` (the waiter needs a
fix for a failure, and the order is kept) and `builds-on` (the waiter
reads or reuses another run's code, and nothing orders anyone else).
That leaves the waiter's own pull request: while its base is open, a
person who merges what is green could merge the waiter first, and with
it any of the base's commits the waiter merged in, outside the order the
waiter chose. A host refuses to merge a draft, so a draft is the guard
that needs no message: the waiter's pull request is a draft while its
`builds-on` wait is open, and is marked ready only after the base has
landed, `main` is merged in and the checks pass.

What exists:

- `land` (`crates/shuyi-crew/src/land.rs`, `docs/land.md`) with
  `land.to: PullRequest` pushes the branch and the lock's record, and
  the lock holds until the pull request merges or closes. It opens no
  pull request and never marks one draft or ready: Shuyi Crew calls no
  host's API itself, and a pull request's state is read only through
  the command a project names, `land.pr_state` (0011).
- 3752's `waits { run, on, why, reason }` (`reason` from its amendment
  of 2026-12-15; 0052 gives a `fixes` wait its failure and its hold),
  its `landed` line, and its wake.
- 0031's `land`: exit 3 for held (not a failure, so 3732's retry bound
  doesn't count it), the target's `shuyi-crew.ron` judging the item, and
  a re-run from the start as the resume.
- Nothing pushes a pull request that waits: a session that wants one
  seen opens it by hand, and only this repository's skills say to open
  it as a draft (0056).

Decided here, for Nick's "so no human must manually check":

- **Only `builds-on` makes a draft.** A `fixes` wait's hold is 0052's;
  such a waiter's checks are red until the fix lands, and its CI says
  so without a draft.
- **`land` marks ready, never the session.** The step that marks a
  draft ready runs inside `land`, after the rebase onto a `main` that
  has the base and after the target's checks pass (0031), so no draft
  becomes mergeable on a stale `main`.
- **A draft push takes no lock.** A draft lands nothing; holding the
  queue for it would stall every other item until its base merges.
- **No checks before a draft push.** It lands nothing, and the host's CI
  runs on it; the checks run when it is marked ready.

**Either order with 0054:** if 0054 is done, `land` runs `land.ready`
after the push and before 0054's `land.merge`, and never runs
`land.merge` for a branch whose `land-draft` has no `land-ready` yet; if
not, nothing to do (0054 runs its merge after `land.ready`).

**Either order with 0056:** if 0056 is done, the `work-ticket` and
`conduct` skills' by-hand steps (`gh pr create --draft`, `gh pr ready`)
become `shuyi-crew land <item>` where the project's `shuyi-crew.ron`
names `land.draft` and `land.ready` (for this repository, once 0022
adds its file), and 0056's guard checks the new text; if not, nothing
to do (0056 writes the skills that way).

## Nick input

None.

## Scope

**Touches:** `crates/shuyi-crew-plan/src/land.rs`, `crates/shuyi-crew/src/config.rs`, `crates/shuyi-crew/src/land.rs`, `crates/shuyi-crew/src/work.rs`, `crates/shuyi-crew/src/store.rs`, `crates/shuyi-crew/schemas/journal-event.v1.json`, `docs/land.md`, `docs/shuyi-crew-ron.md`, `crates/shuyi-crew/tests/land.rs`

**In:**
- **Two project commands**, in `land` beside `pr_state`, each optional,
  each with `{branch}` and `{item}`, read like `pr_state` (only by pull
  request; a `land.to: LocalMain` file that names one is refused, naming
  the field):
  - `draft`: makes the branch's pull request a draft, opening one as a
    draft if there is none (for GitHub: `gh pr ready {branch} --undo ||
    gh pr create --draft --head {branch} --title "[{item}] ..."`, the
    exact line written and checked on the day in
    `docs/shuyi-crew-ron.md`);
  - `ready`: marks the branch's pull request ready for review, and
    succeeds on one already ready (`gh pr ready {branch}`, checked on
    the day for that case).
- **`land <item>` with an open `builds-on` wait** (said by the run, or
  implied by a `Waits on: #N` line, 3752), whose base has not landed.
  An `agree`'s implied `builds-on` wait (3730, 0052) makes a draft
  when it leaves the non-owner work after the owner lands (copy a file,
  regenerate one, adapt to a signature): Nick merges what is green in
  any order, so only a draft keeps the agreed order (0084, Nick
  2026-12-17). One that leaves no such work makes none: it says who
  builds a shared piece, not a base the run chose to see first.
  - with `land.to: PullRequest` and `land.draft` named: no lock, no
    steps, no checks. The branch is pushed alone (`--force-with-lease`
    on what this clone last pushed of it), then `land.draft` runs; the
    journal gets `land-draft { item, branch, on, commit }`; exit 3, the
    message naming the base, saying the pull request is a draft until
    the base lands, that a `landed` line comes then (3752), and that
    `land <item>` again then marks it ready. Run again while the wait is
    open, it pushes the new commits and runs `land.draft` again;
  - with `land.to: PullRequest` and no `land.draft`, or with
    `land.to: LocalMain`: nothing is pushed or merged; exit 3, the
    message naming the base and saying to run `land <item>` again after
    its `landed` line;
  - `--wait` doesn't wait on a `builds-on` wait: it is the lock's.
- **`land` marks it ready.** Once no `builds-on` wait of the run is
  open, `land <item>` lands as today (0031: the lock, the rebase onto a
  `main` that has the base, the steps, the target's checks, the push).
  Right after the push, where `land.ready` is named, it runs
  `land.ready` and writes `land-ready { item, branch, commit }`. It runs
  it after every push, not only after a `land-draft` of this clone's,
  since a session may have opened the draft by hand (0056).
- **A ready step that fails** after the push fails the landing, exit 1,
  naming the command; the push stays (0031: once the item is out,
  nothing puts it back). `land <item>` again (the resume) finds its own
  pushed lock with no `land-ready` for that push's commit, and runs only
  `land.ready`.
- **A pushed lock held by a draft says so.** `land.pr_state` may print a
  fourth word, `draft`, read as `open` (the lock is kept). Another
  lander's held message (0031's) then says the holder's pull request is
  a draft, so nothing merges it until it is marked ready, and that
  `land <holder's item>` again marks it. The `docs/shuyi-crew-ron.md`
  example prints `draft` from `gh pr view`'s `isDraft`.
- **A wait the run drops.** `shuyi work wait-for <on> --drop` (3752's
  verb) closes the run's own wait on `<on>` with a `waits-dropped { run,
  on }` event; its next `land` lands as any green item. Refused for
  another worktree's run, as 3752 refuses `--as`.
- **A base that closes without landing**: when the base's run releases
  it unlanded, or its pull request is seen `closed` (0011), its
  `builds-on` waiters are addressed as 3752 addresses `landed`, with a
  line saying the base closed: take its commits out of the branch if
  they were merged in, then `wait-for <on> --drop` and `land` again. The
  wait stays open until dropped, so the draft stays a draft.
- **The `landed` line for a `builds-on` wait** (3752's) names `land
  <item>` as the step after merging `main` and running the checks.
- `docs/land.md` (the draft path, the ready step, the events, the
  limits below), `docs/shuyi-crew-ron.md`, the journal schema (a new
  minor version, additive), and `land`'s help.

**Out (do not do):**
- Ordering between items: 0052's. A `fixes` wait's hold: 0052's.
- Which green pull requests merge without a person (`land.merge`, the
  review level): 0054.
- A person who marks a draft ready by hand on the host and merges it:
  their choice (Nick: "I merge what I want"); nothing of Shuyi Crew's
  watches the host.
- A merge of the base's branch into the waiter's that conflicts with
  the base's squash on `main`: the waiter merges `main` (3752's line)
  and resolves it as any conflict; `land`'s rebase fails on one as
  today, and drops commits that became empty.
- 3720's stacked items: their own rule (`land` refuses one before its
  base lands) stays.
- The skills' text: 0056.

## Implementation steps

A suggested plan.

1. The planner (`crates/shuyi-crew-plan/src/land.rs`): a `Draft`
   outcome (an open `builds-on` wait; `PullRequest` with `draft` named,
   or not) and a `ReadyOnly` resume, unit-tested case by case.
2. `land.draft`, `land.ready` and `pr_state`'s `draft` in the config
   (`crates/shuyi-crew/src/config.rs`) and its checks.
3. The draft push, `land-draft`, the held messages.
4. `land.ready` after the push, `land-ready`, the resume.
5. `wait-for --drop`, the base-closed line; the docs.

## Acceptance criteria

- [ ] A fixture with a bare remote and `land.draft`, `land.ready` and
      `pr_state` named as scripts that record their calls: run B says
      `wait-for A --reason builds-on`; `land B` returns exit 3 within a
      second, no lock ref exists, B's branch is on the remote, `draft`
      ran once with B's branch, and the journal has `land-draft`.
- [ ] A lands. B gets the `landed` line naming `land B`; B merges
      `main`, `land B` takes the lock, rebases, runs the target's
      checks, pushes, runs `ready` once, and the journal has
      `land-ready`. `ready` never ran before that push.
- [ ] The same with a check that fails after the merge: `ready` never
      runs and the pull request stays a draft.
- [ ] With `land.to: LocalMain`, `land B` with the wait open returns
      exit 3 and leaves `main` and the remote as they were; after A's
      `landed`, it lands.
- [ ] A failing `ready` after the push: exit 1 naming it; `land B`
      again runs only `ready` (no second push) and writes `land-ready`.
- [ ] A lander that finds B's pushed lock while `pr_state` prints
      `draft` keeps the lock and its message says the holder is a draft.
- [ ] `wait-for A --drop`, then `land B`: lands with no `land-draft`. A
      base closed unlanded addresses B with the base-closed line, and
      B's wait stays open until dropped.
- [ ] Two green items with no wait between them (0052's guard): neither
      `land` runs `draft`, and both land in either order.
- [ ] A `shuyi-crew.ron` with `land.to: LocalMain` and `land.draft`
      named is refused at read, naming `land.draft`.
- [ ] `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo nextest run --workspace`, `cargo test --workspace --doc` and `cargo deny check` pass.

## Tests required

- Unit: the planner's `Draft` and `ReadyOnly` outcomes for each
  combination of target, named commands, wait reason and wait state;
  the config's checks for the new fields and `pr_state`'s fourth word.
- Integration, in `crates/shuyi-crew/tests/land.rs`'s fixtures: each
  criterion. These are the guards: each fails if `land` marks a draft
  ready before its base lands or before the checks pass, takes the lock
  for a draft, or pushes a draft for an item with no `builds-on` wait.

## Completion notes

*(Filled in by the session that completes the ticket: what was done,
deviations, notes for Nick, and always a `Follow-ups:` line naming the
tickets it leaves or saying `Follow-ups: none`.)*
