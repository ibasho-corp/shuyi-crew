---
id: "0032"
title: "Two PRs took ticket id 0011: `cargo xtask next-id` picks an id no open PR or reservation has taken and reserves it under `refs/shuyi-crew/ids/`, and the ticket lint fails a new ticket whose id isn't reserved"
type: bug
milestone: First release
model: opus-5.5 / gpt-6.1-sol
effort: high
status: done
blocked_by: []
nick_input: none
completed: 2026-12-13
---

# 0032 — `next-id` reserves each ticket id, and the lint holds it

## Context

PR #15 (branch `t3704-local-merge-queue`, opened 2026-12-13 17:35 UTC)
added `tickets/open/0011-land-reads-a-pull-requests-state.md`. PR #16
(branch `claude/agent-harness-unhobbling-b7ca00`, opened 18:49) added
its own 0011, `the-ticket-steps-are-a-plan-not-a-contract`. Both
followed the `write-ticket` skill's step 2 and `tickets/README.md`'s
*Numbering*: "one past the highest in `open/` and `done/`", of the
writer's own checkout. Neither checkout could see the other's open PR.
The collision showed only as a merge conflict once #15 merged, and was
fixed by hand by renumbering #16's ticket to 0030.

Shuyi Engine fixed this class long ago, and the fix didn't carry over
when Shuyi Crew left the engine (`engine#3756`):

- **engine#2052** (done 2026-11-08): `cargo xtask next-id` prints the
  next number that neither `origin/main`, this checkout nor an open
  PR's added files (`gh pr list --state open --json number,files`) has
  taken. It never fills a gap, and warns when `gh` can't list the open
  PRs.
- **engine#3564** (done 2026-12-01): `next-id` **reserves** the number
  it gives, as the ref `refs/shuyi/ids/ticket/NNNN` on `origin`, pushed
  with an empty lease so no other session can take it; `--count <n>`
  takes a ticket's follow-ups in one call, `--dry-run` only prints, and
  `next-id reserve ticket NNNN` reserves a number chosen by hand. Its
  guard: `cargo xtask ticket-lint --base <rev>` fails a PR that adds a
  ticket whose number is neither on its base nor reserved for that PR,
  naming the command that fixes it.

Read them in the engine: `crates/xtask/src/ids.rs` (`next-id`),
`crates/xtask/src/tickets/reserved.rs` (the lint's guard),
`crates/cli/src/refs.rs` (the refs), `.claude/skills/write-ticket/SKILL.md`
step 2, and `docs/ticket-commands.md`. This ticket ports the design,
not the code: no engine crate is a dependency (`AGENTS.md` rule 4), and
the refs live under `refs/shuyi-crew/*`, never `refs/shuyi/*` (rule 5).

Shuyi Crew already has what a reservation needs:
`crates/shuyi-crew/src/refs.rs` (ticket 3703, copied from the engine's
`refs.rs`) creates a ref with an empty lease at a commit of the empty
tree, lists, reads and deletes refs with a lease on their own commit.
`xtask` reuses it (a path dependency on `shuyi-crew`) instead of a
third copy.

Ticket ids are the only numbers this repository hands out in parallel:
it has no ADRs, and the JSON schemas' `vN` versions move with a breaking
change, as the engine's contract version does (engine#3564 leaves those
out on purpose). The 37xx tickets moved from the engine keep their
numbers and are never extended: a new id is one past the highest below
3700.

## Nick input

None.

## Scope

**In:**
- `cargo xtask next-id ticket`: prints the next id past the highest
  below 3700 that neither `origin/main`'s `tickets/{open,done}` (`git
  ls-tree`), this checkout's, an open PR's added files nor a reserved
  ref has taken. It never fills a gap. `--count <n>` (1 to 9) gives
  `n` ids, one a line, in increasing order. `--dry-run` prints and
  reserves nothing. When `gh` can't list the open PRs, it warns, says
  to check them by hand (`gh pr list --state open --limit 1000`), and
  goes on with what it read.
- **Reserving is the default**, as in engine#3564: each id is reserved
  by pushing `refs/shuyi-crew/ids/ticket/NNNN` to `origin` with an
  empty lease, at a commit made for it (`refs::commit_with`: the empty
  tree, no parent, its message naming the ref, the owner
  `<owner>/<repo>:<branch>` of the PR to come and a nonce), never
  `HEAD`. A lost race takes the next id and retries, at most five
  times. A won ref is checked again (the open PRs' files, then
  `origin/main`, in that order); an id found taken there deletes its
  own ref and counts as lost. A push refused for any other reason (no
  rights, offline) prints the id with `not reserved: <reason>` and
  exits 0.
- `cargo xtask next-id reserve ticket NNNN [--for
  <owner>/<repo>:<branch>]`: reserves a given id for the current
  branch (or the named head, for a fork's PR), or fails naming who
  holds it (`main`, another open PR's file, a ref naming another
  owner). The owner's own PR and this checkout's files don't count as
  holders.
- **A fork's PR.** Reservations count only on this repository, which
  is `origin` in a maintainer's clone; in a fork's clone `origin` is
  the fork, where the guard never looks, and a fork's author can't push
  here. So a fork's ticket id is reserved by a maintainer, from a clone
  whose `origin` is this repository, with `next-id reserve ticket NNNN
  --for <fork-owner>/<repo>:<branch>`. Whether outside contributors
  may open PRs at all is Nick's (`AGENTS.md`, *Who decides what*); this
  ticket only keeps that path open.
- Pruning: each reserving run deletes the `refs/shuyi-crew/ids/ticket/*`
  refs whose id is on `origin/main`. An id reserved and never used stays
  reserved; ids are never reused.
- **The guard:** `cargo xtask ticket-lint --base <rev> --pr-branch <b>
  --pr-head-repo <owner>/<repo>` fails each ticket file the PR adds
  under `tickets/open/` or `tickets/done/` whose id is not on the base
  and has no ref `refs/shuyi-crew/ids/ticket/NNNN` whose commit names
  that head. A ref naming another owner fails the file, naming that
  owner. A missing ref fails it naming the fix, `cargo xtask next-id
  reserve ticket NNNN`, and that for a fork's PR a maintainer runs it
  with `--for` and the head. Ids are compared, not paths: a ticket moved
  from `open/` to `done/` keeps its base's id, and a file renamed in
  the PR (`git diff --find-renames`) is checked by its new id. With
  `--base`, refs that can't be read fail the files they would have
  cleared; without it (a local run), each is a warning.
- CI's `tickets` job, on a `pull_request`: checks out two commits
  (`fetch-depth: 2`) and passes `--base HEAD^1`, `--pr-branch` from
  `github.head_ref` and `--pr-head-repo` from
  `github.event.pull_request.head.repo.full_name`, through `env`. On a
  push to `main` it runs as today.
- The `write-ticket` skill's step 2 and `tickets/README.md`'s
  *Numbering* say to take the id with `cargo xtask next-id ticket`
  (`--count` for several), from the branch that will open the PR, and
  name the guard and the `reserve` command. They say a fork's author
  doesn't run `next-id` (it would reserve on the fork) but asks a
  maintainer for the id, giving the fork's head branch; the maintainer
  picks it with `next-id ticket --dry-run` from a clone whose `origin`
  is this repository, then reserves it with `next-id reserve ticket
  NNNN --for <fork-owner>/<repo>:<branch>` (if that fails naming a
  holder, the maintainer picks again). The `xtask` help lists both
  commands.
- PRs open when this lands reserve the ids they already use, with
  `next-id reserve`, in this PR's completion notes.

**Out (do not do):**
- Schema versions: they move with a breaking change, as engine#3564
  leaves the contract's version out.
- Any `refs/shuyi/*` ref or `<git common dir>/shuyi/` path (rule 5).
- A dependency on an engine crate, or a call into the engine's xtask
  (rule 4).
- Placeholder ids swapped in at merge: engine#3564 weighed and refused
  them (a placeholder copied into a PR body or another ticket must be
  rewritten after the merge).
- A fork's author reserving on this repository by themselves (no push
  rights here), or `next-id` reading the fork's own refs: a fork's id
  is reserved by a maintainer with `--for`, a documented limit.
- Renumbering a project's ids at land (`docs/land.md`'s `renumber`):
  that is the project's command, not this repository's tickets.

## Implementation steps

A suggested plan.

1. Push one test ref under `refs/shuyi-crew/ids/` to `origin` by hand
   and delete it, to check no ruleset refuses it; say what happened in
   the completion notes.
2. `xtask/src/ids.rs`: the taken set (`origin/main`, the checkout, open
   PRs, refs), the next ids, reserving, the re-check and pruning,
   through `shuyi_crew::refs` and `git`/`gh` run with `Command`. The
   reading of `gh` and `git` sits behind a trait, as `EngineTickets`
   does, so the tests need neither.
3. `xtask/src/main.rs`: `next-id ticket`, `next-id reserve ticket`, and
   `ticket-lint`'s new flags.
4. The guard beside the duplicate-id check in `xtask/src/ticket_lint.rs`.
5. `.github/workflows/ci.yml`, the skill and `tickets/README.md`.

## Acceptance criteria

- [x] With fixture inputs, `next-id ticket` skips an id an open PR adds,
      an id `origin/main` has, and a reserved id; it never fills a gap
      and never gives a 37xx id; `--count 3` gives three in order.
- [x] A lost race (the ref already exists) takes the next id; a won ref
      whose id then shows on `main` is deleted and the try counts as
      lost.
- [x] `--dry-run` creates no ref. A refused push prints `not reserved:
      <reason>` and exits 0.
- [x] `next-id reserve ticket NNNN` fails naming the holder when `main`,
      another PR or another owner's ref has it.
- [x] `ticket-lint --base` fails a PR that adds an unreserved ticket,
      naming `cargo xtask next-id reserve ticket NNNN`; fails one whose
      ref names another owner, naming it; passes a reserved one, a
      ticket moved from `open/` to `done/`, and a ticket only edited.
- [x] A fork's PR (`--pr-head-repo` another owner's) whose id was
      reserved only on the fork fails, naming `reserve` with `--for`;
      it passes once `next-id reserve ticket NNNN --for <its head>` is
      run against this repository.
- [x] Replayed on PR #16 before its renumber (0011 on its branch, 0011
      on the base after #15), the guard fails it.
- [x] No code or test writes a ref outside `refs/shuyi-crew/`.
- [x] CI's `tickets` job runs the guard on pull requests.
- [x] The `write-ticket` skill's step 2 and `tickets/README.md`'s
      *Numbering* use `next-id`, and say that a fork's author asks a
      maintainer for the id, who picks it with `next-id ticket
      --dry-run` from a clone of this repository and reserves it with
      `--for`.
- [x] The completion notes have a `Guard:` line naming the lint check
      and its tests.
- [x] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- Unit: the next-id logic over lists of names (gaps, 37xx, open-PR and
  reserved ids, `--count`); the retry on a lost race and the re-check;
  pruning; the guard's cases above, over a temporary `tickets/` and a
  fake ref reader.
- Integration: create, re-check and delete a reservation against a
  local bare repository as `origin`, as `shuyi-crew`'s claim tests do.

## Completion notes

Step 1: a test ref, `refs/shuyi-crew/ids/test-0032`, was pushed to
`origin` with an empty lease and deleted with a lease on its commit
(`git push --porcelain`: `[new reference]`, then `[deleted]`); no
ruleset refused either, and `git ls-remote origin 'refs/shuyi-crew/*'`
was empty after.

What changed:
- `shuyi-crew`'s `git` and `refs` modules moved from the binary into the
  library (`pub mod`), so `xtask` reuses them: no third copy. The binary
  imports them back (`use shuyi_crew::{git, refs}`); no code changed.
- `xtask/src/ids.rs`: `next-id ticket` (`next`), `next-id reserve`
  (`reserve`), the re-check, pruning, and the `Origin` trait: `GitOrigin`
  (git and `gh`) in a run, `FakeOrigin` (in memory) in the tests. A
  reservation's commit is `refs::commit_with`'s (the empty tree, no
  parent), its message `Reserve <ref>`, `Owner: <owner>/<repo>:<branch>`
  and the nonce.
- `xtask/src/ticket_lint.rs`: the guard, `reservations`, and `new_ids`,
  beside the duplicate-id check; `xtask/src/main.rs` the commands and
  `ticket-lint`'s `--base`, `--pr-branch` and `--pr-head-repo`. A
  tickets folder named without `--base` (a fixture) is linted without
  the guard.
- CI's `tickets` job, on a `pull_request`: `fetch-depth: 2` and `--base
  HEAD^1`, the head's names through `env`; on a push as before.
- `tickets/README.md` *Numbering* and the `write-ticket` skill's step 2.

Deviations:
- Renames are found without `git diff --find-renames`: the guard matches
  the checkout's ticket files to the base's by id, then by file name (a
  move between `open/` and `done/` keeps it), and a base file of that id
  left unmatched carries one renamed file. It reads the same in CI and
  in a local run with untracked tickets, which a diff of commits would
  miss. A file whose id the base has under another file (PR #16's case)
  is a collision no reservation clears, and fails naming the base's
  file.
- `next-id ticket --dry-run` fetches `origin/main` too (engine#3564
  fetches only when reserving), so the id a maintainer picks for a
  fork is read from `main` as it is.

From the review: `next-id` and `reserve` also count every ticket file
ever added on `origin/main` (`git log --diff-filter=A`), so an id stays
given after a revert removes its file and its ref was pruned; `gh pr
list` names `origin`'s repository with `--repo`; the lint and the guard
share one file-name rule (`ids::ticket_number`: an empty slug or `.MD`
is no ticket to either, and the lint fails it); `repo_of` reads a
remote's path, never its host or port. A second round: an id is
exactly four digits everywhere (`00042` or a number too long is no
ticket, which the lint fails); the history read takes merges (`-m`),
raw names (`-z`) and fetches a shallow clone's past first, failing
rather than reading less; the guard refuses an id the base's history
gave before even when a ref survives (CI's `tickets` job checks out the
whole history for it); and a `reserve` that confirms its owner's
existing ref moves it to its own commit, so a run still about to let
the old commit go no longer can.

PRs open when this lands: none was open on 2026-12-13
(`gh pr list --state open` empty), so no id needed reserving.

Guard: `cargo xtask ticket-lint --base` (`ticket_lint::reservations`),
run by CI's `tickets` job on every pull request; its tests are
`xtask/tests/reservations.rs` (unreserved, another owner, reserved,
moved, renamed, a fork's PR with `--for`, PR #16 replayed before and
after #15 merged, unreadable refs), with `next-id`'s in
`xtask/tests/next_id.rs` and `xtask/tests/reserve_git.rs` (a bare
`origin`).

Follow-ups: 0033 (a waiting `land`'s `git status` took `index.lock`
while the lander's `git add --all` wrote the index: a flake on CI's
macOS leg of this PR, in code this PR doesn't touch). Its id was taken
with this ticket's own `cargo xtask next-id ticket`, which reserved
`refs/shuyi-crew/ids/ticket/0033` for this branch.
