---
id: "0054"
title: "A review level in shuyi-crew.ron decides which green pull requests land without the user: every one waits for them at engineer, the player-facing ones at designer, none at one-shot, and at director the player-facing ones land and are reviewed together at the course's end"
type: feature
milestone: "Engine: studio"
model: opus-5.6 / gpt-6.1-sol
effort: high
status: todo
blocked_by: ["3710", "3712", "0131"]
nick_input: none
completed:
---

# 0054 — A review level decides which green PRs land

## Context

Nick, 2026-12-15, on merge order: "if the CI is green, I merge what I
want." Today he opens pull requests only to squash-merge them, because
the follow-ups pile up and he wants them closed out. He asked for a
setting so no person has to check every pull request: in the
conductor's flow a person is in the loop only to sign off, at the level
they chose. Developer or engineer level reviews every pull request,
designer level only those that change what the end user experiences,
one-shot none.

Nick, 2026-12-19 (amendment): "this shouldn't be necessary anymore, as
long as follow ups are automatically added to the course I want this to
change to the agent will merge (though this should be an opt-in setting
on our distributable, default off)". 0131 now adds that opt-in,
`land.merge`, with its events and its rule: the opt-in in the target's
`shuyi-crew.ron` is the user's standing approval for the merge, and
`land` never merges a draft, a sign-off item or a change to
`shuyi-crew.ron`. 0132 turns it on here once 0055 lands. This ticket
keeps only the review level: which green pull requests that opt-in
still leaves to the user.

What exists. 3710 adds `direction:` to `shuyi-crew.ron` with `control`
(`engineer`, `designer`, `director`, `one-shot`; `director` when
absent) and the floor (money, accounts, publishing, licenses, anything
that leaves the machine), the user's at every level. 3712 computes an
item's class from its resources (`feel`, `look-and-sound` and
`player-visible-technical` reach the player; `internal-technical`
doesn't), records where a floor answer came from (`via`) and counts
only a user surface, and adds `shuyi-crew level`. 3732 adds
`Human::SignOff`: the item is worked, then held before it lands until
the journal holds the user's sign-off for its current patch. `land`
(`docs/land.md`) lands `LocalMain` by moving `main` itself and
`PullRequest` by pushing the branch and its lock; it never merges a
pull request, and Shuyi Crew calls no host API (`AGENTS.md`, rule 4).
Nothing decides which pull requests need a person.

Decisions this ticket makes:

- **The setting is `direction.review`**, with the four level names.
  Left out, it is `control`'s value, so one level still says one thing
  and a user who wants another review than questions sets it alone.
  Nick's "developer/engineer" is `engineer`.
- **`director` lands green player-facing work and reviews it together
  at the course's end** (3732's end report), not one pull request at a
  time. 3710 defines `director` as approving the vision at milestones,
  not each feel choice. Holding each player-facing pull request open
  until a milestone would stall everything built on it and grow its
  conflicts, which is what Nick asked to stop; a look back that files
  new work where the user disagrees does not. The course is the
  milestone because it is the unit the user sets.
- **Player-facing is the project's answer, never Shuyi Crew's guess.**
  A new `commands.user_facing` gets the changed paths and prints `yes`
  or `no`; for a game, 3712's class of the item counts too. Either one
  saying `yes` makes the change player-facing. No answer (no command,
  no class, a command that fails or prints anything else) is `unknown`,
  reviewed as player-facing: a missing command must not merge unseen
  work.
- **Merging a pull request is 0131's `land.merge`**, the project's
  command, run by `land` after its checks pass and its push succeeds.
  This ticket only decides, per item, whether 0131's merge step runs.
- **The standing yes is the opt-in** (Nick, 2026-12-19; replaces this
  ticket's earlier `merge-green` floor question). Merging into the
  host's `main` publishes there; the user's approval for it is
  `land.merge` in the target's `shuyi-crew.ron`, which only a merge the
  user makes can put there, since `land` never merges a change to
  `shuyi-crew.ron` (0131). The same holds for `direction.review`: a
  lower level reaches `main` only through a pull request the user
  merges, so neither a branch nor `level` can lower its own review. A
  project without `land.merge` merges nothing at any level. Moving a
  local `main` (`LocalMain`) sends nothing off the machine, so the level
  applies there as is. Releases and publishing stay floor items
  (3712's `floor` class), held at every level.
- **The level adds holds and never lifts one.** An item that already
  needs the user (3732's `human`, 3737's batch sign-off, a `floor`
  class, a diff that changes `shuyi-crew.ron`) is a sign-off at every
  level, `one-shot` included. A branch can't lower
  its own review: the only branch whose `shuyi-crew.ron` differs from
  `main`'s after the rebase is one that changes it, and that one is a
  sign-off, so reading the level from the item's worktree is safe
  whether or not 0031 has moved `land` to the target's config.
- **Under `PullRequest`, the user's merge is the sign-off.** A held
  item is pushed as today and `land.merge` isn't run; the user reviews
  and merges on the host, and 3752's `landed` frees it. This changes
  3732's refusal under `PullRequest` (it refuses a `SignOff` item
  before the push, so no pull request would exist to review): `land`
  pushes it and refuses only the merge step, for every source of
  `SignOff`. Under `LocalMain`, 3732's patch sign-off is the unlock.

This repository's `shuyi-crew.ron` (0022) opts in to 0131's merge with
0132, once 0055 lands; until then Nick merges each pull request. The
follow-up tickets 0055 brings into a course are items like any other:
the level applies to their pull requests unchanged.

**Either order with 0045:** if 0045 is done, this ticket fills its
snapshot's `reviews` and each run's `review`; if not, nothing to do
(0045 adds both and reads this ticket's `review` events).

**Either order with 0055:** if 0055 is done, this ticket makes its end
report's line for a taken follow-up whose pull request the level holds
say it waits for the user's review, in this ticket's words; if not,
nothing to do (0055 writes that line with them).

**Either order with 0053:** if 0053 is done, `land.merge` runs only on
a pull request 0053 has marked ready, never on a draft whose builds-on
wait is open; if not, 0053 puts its ready step before `land.merge`.

## Nick input

None. Nick chose the levels and the floor on 2026-11-28
(`docs/decisions.md`, *the north star*) and what each level reviews on
2026-12-15, and that the opt-in in the project file is the standing
yes for a merge on 2026-12-19 (Context); this ticket asks nothing new.

## Scope

**Touches:** `crates/shuyi-crew-plan/src/review.rs`, `crates/shuyi-crew-plan/src/lib.rs`, `crates/shuyi-crew/src/config.rs`, `crates/shuyi-crew/src/land.rs`, `crates/shuyi-crew/src/questions.rs`, `crates/shuyi-crew/src/status.rs`, `crates/shuyi-crew/src/course.rs`, `crates/shuyi-crew/src/store.rs`, `crates/shuyi-crew/schemas/journal-event.v1.json`, `crates/shuyi-crew/schemas/status-pane.v1.json`, `studio/skills/conduct/SKILL.md`, `docs/shuyi-crew-ron.md`, `docs/land.md`, `docs/live-state.md`, `crates/shuyi-crew/tests/land.rs`

**In:**
- **`direction.review`** in `shuyi-crew.ron` (3710's `direction:`):
  `engineer`, `designer`, `director` or `one-shot`, `control`'s value
  when left out. `shuyi-crew check` refuses another value, naming it.
- **`commands.user_facing`** (optional): the changed paths on its
  standard input, one a line; prints `yes` or `no`, any case.
- **The review rule, pure, in `shuyi-crew-plan`:** `review(level,
  facing, human) -> Review`, `facing` one of `Yes`, `No`, `Unknown`,
  `Review` one of `SignOff`, `Batch`, `None`, with a golden table over
  every combination. `engineer`: `SignOff`. `designer`: `SignOff` when
  `facing` isn't `No`, else `None`. `director`: `Batch` when `facing`
  isn't `No`, else `None`. `one-shot`: `None`. An item with `human`
  set is `SignOff` at every level.
- **`land` decides and records.** After its checks pass, `land` runs
  `commands.user_facing` on the paths the branch changed against the
  `main` it lands on (as `report` does), joins 3712's class, applies the
  rule and writes `review { item, patch, level, facing, need }`, `patch`
  3732's patch identity. Then:
  - `SignOff` under `LocalMain`: 3732's refusal, unless the journal
    holds the user's sign-off for that patch;
  - `SignOff` under `PullRequest`: the push as today; 0131's merge
    step doesn't run, and its `merge-held` says the review level holds
    it;
  - `None` or `Batch` under `LocalMain`: `main` moves as today;
  - `None` or `Batch` under `PullRequest`: 0131's merge step runs as
    0131 wrote it (and does nothing on a project without `land.merge`).
    A `merge-refused` is a failed `land` that 3732's bound counts.
- **`shuyi-crew level --review <level> --ack R<n>`** (3712's `level`,
  extended) writes `direction.review` as `level` writes `control`; no
  floor question, as the change reaches `main` only through a merge the
  user makes (Context).
- **Plan and status.** An item whose last `review` says `SignOff` for
  its current patch, with no sign-off and not landed, is held with
  3732's code `human` (or `hands-off`). `status` shows the review level
  in force, whether the project opted in to `land.merge`, and each item waiting for a
  review with its pull request.
- **The course's end review** (director): 3732's end report lists the
  `Batch` items landed in the course as one review, each with its pull
  request or commit, in plain words ("these 4 changes the player sees
  landed; look at them together"). What the user wants changed becomes
  new tickets (`write-ticket`), which the user puts on a course; 0055
  adds only the follow-ups a course's workers write.
- **The `conduct` skill:** when a pull request waits for review, tell
  the user once, in plain words, which change and where to look; never
  merge one by hand; never run `level` except on the user's word.
- **Docs:** `docs/shuyi-crew-ron.md` (the two fields),
  `docs/land.md` (*The review level*: the rule, how it holds 0131's merge, the
  host's own checks), `docs/live-state.md` (the `review` event).

**Out (do not do):**
- Any host API call or `gh` in Shuyi Crew's code: merging is
  `land.merge`'s.
- Opening the pull request, drafts and marking one ready: today's
  skills and 0053.
- Which order items land in: 0052. Follow-ups joining a course: 0055.
- A per-area review override: `direction.overrides` stays 3712's, for
  questions.
- `land.merge`, its events and what it never merges: 0131. This
  repository's own opt-in: 0132.

## Implementation steps

1. `shuyi-crew-plan`: `Facing`, `Review`, `review()` and its golden
   table.
2. The two `shuyi-crew.ron` fields and their checks.
3. `land`: the classification, the `review` event, and the four outcomes,
   holding 0131's merge step where the level says so.
4. `level --review`.
5. `plan`, `status` and the end report; the `conduct` skill; 0045's
   fields (either order).
6. The docs, the fixtures and the tests below.

## Acceptance criteria

- [ ] The golden table covers every level, `facing` and `human`, and
      an item with `human` set is `SignOff` in every row.
- [ ] On a `PullRequest` fixture whose `land.merge` (0131) writes a
      marker file: at `engineer` the marker is never written and
      `merge-held` names the review level; at `one-shot` it is written
      once per green item and `merge-done` is journaled; without
      `land.merge`, nothing is merged at any level.
- [ ] At `designer`, an item whose `user_facing` prints `yes`, one whose
      command fails and one with no command are each pushed without a
      merge and held `human`; one that prints `no` is merged.
- [ ] At `director`, a player-facing item is merged and appears in the
      course's end review; an internal one is merged and doesn't.
- [ ] A branch that changes `shuyi-crew.ron` to `review: one-shot` is a
      sign-off and isn't merged, at every level.
- [ ] A `land.merge` that exits 1 (0131's `merge-refused`) is a failed
      `land` that 3732's bound counts.
- [ ] Under `LocalMain`, `SignOff` items are refused without the patch's
      sign-off and the rest land with no question asked.
- [ ] Hands-off (3732): an item the review level holds is worked, then
      held with code `hands-off` (under `PullRequest`, pushed and not
      merged) and listed in the end report; an item it doesn't hold
      lands when green; a `shuyi-crew.ron` change on a local `main` is
      held at `one-shot` too.
- [ ] `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo nextest run --workspace`, `cargo test --workspace --doc`, `cargo deny check` and `cargo xtask ticket-lint` pass.

## Tests required

- Unit (golden table, `shuyi-crew-plan`): `review()`; the planner
  still builds without `std` and its `no_floats` test passes.
- Integration: the marker fixture at each level, with and without
  `land.merge`; the `user_facing` answers
  (`yes`, `no`, failing, absent, garbage); the branch that lowers its
  own review; a refused merge; `check`'s refusals.

## Completion notes

*(Filled in by the session that completes the ticket: what was done,
deviations, notes for Nick, and always a `Follow-ups:` line naming the
tickets it leaves or saying `Follow-ups: none`.)*
