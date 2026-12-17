---
id: "0056"
title: "Shuyi Crew's own skills say that merge order matters only when one PR fixes another's failure, and that a PR building on another's waits as a draft, so no session asks about the order of green features"
type: infra
milestone: "0.3.0"
model: sonnet-5 / gpt-6.1-terra
effort: low
status: done
blocked_by: []
nick_input: none
completed: 2026-12-17
---

# 0056 — The skills say when merge order matters

## Context

Sessions working beside each other message each other about the order
their PRs merge in, also when the order changes nothing. Nick, on
2026-12-15: "resolving errors --> this matters for merge order,
features --> why should this matter? if the CI is green, I merge what I
want." And: a session that wants to see how another implements something
"make[s] their PR a draft until the other is merged", so its PR can't
merge outside the agreed order, and is told when the other merged to
refresh its branch.

The machinery for this is other tickets': 3752 gives a wait its reason
and 0052 its meaning (`fixes` holds a landing, `builds-on` never does), 0053 makes a
`builds-on` run's PR a draft through commands a project's
`shuyi-crew.ron` names and tells it to mark it ready after `landed`
(3752). Neither is built, and this repository has no `shuyi-crew.ron`
yet (0022): here the `work-ticket` skill's §6 opens the PR and Nick
squash-merges it on GitHub. So the rule can be said now, in Shuyi
Crew's own skills (`.claude/skills/work-ticket/SKILL.md`,
`.claude/skills/conduct/SKILL.md`), with `gh` doing what 0053's
commands will do. Today neither skill says anything about merge order,
drafts or a `Waits on: #N` line.

The engine's skill text is the engine's: its `Waits on: #N` line and a
session's wait for it are `engine#3760`'s, its `waits` reply is
`engine#3769`'s (3730's and 3752's *Context*). This ticket edits no
engine file and files nothing there; the engine adopts Nick's rule, or
doesn't, through its own tickets.

A skill sentence is not a guard (`AGENTS.md`, rule 14), so a test keeps
the rule in the skills.

**Either order with 0052:** if 0052 is done, the skills also record a
wait with its commands where the project has a `shuyi-crew.ron`
(`shuyi work wait-for <item|PR> --reason fixes --failure E<n>` after a
`shuyi-crew checks` fail, or `--reason builds-on`; `reply --kind
waits` in a thread; `agree --fixes E<n>`), keep the `gh` steps below
for a repository without one, and the guard's phrase list names the
command; if not, 0052 adds those lines to both skills and to the
guard's list.

**Either order with 0053:** if 0053 is done, the skills say that where
the project's `shuyi-crew.ron` names `land.draft` and `land.ready`,
`land` runs them and the session doesn't run `gh pr create --draft` or
`gh pr ready` itself, and the step after a `builds-on` `landed` line is
0053's (merge `main`, run the checks, mark ready); the `gh` steps stay
for a repository without one, and the guard's phrase list names the
commands; if not, 0053 adds those lines to both skills and to the
guard's list.

## Nick input

None.

## Scope

**Touches:** `.claude/skills/work-ticket/SKILL.md`, `.claude/skills/conduct/SKILL.md`, `xtask/tests/skills.rs`

**In:**
- **One sentence in both skills, word for word:** "Merge order matters
  only when one PR fixes another's failure." A failure is a check that
  fails on `main`, on another open PR, or on this branch because of
  another PR's change. Every other pair of PRs (two features, a feature
  and a refactor, a PR that only reads another's code) merges in
  whatever order the user merges them, once each is green.
- **The `work-ticket` skill's §6** gains a *Merge order* paragraph:
  - **Green features:** no message to another session about which
    merges first. Overlapping files are a merge to resolve on the
    branch, not an order to agree.
  - **A PR that builds on another's open PR** (it needs to see, call or
    follow its code): open it as a draft, `gh pr create --draft`, with
    a line `Waits on: #N (builds-on)` in the body. No message to #N's
    session: its merge doesn't change. Once #N merges: `git merge
    origin/main`, run §4's checks, then `gh pr ready <this PR>`.
  - **A PR that is red because of a failure another PR #N fixes** (a
    check failing on `main`, or one another PR's change breaks): it
    waits as a draft with `Waits on: #N (fixes: <the failing check>)`.
    One message goes to the session that owns #N (or must write the
    fix), naming the failing check, unless that is this session. Once #N
    merges: `git merge origin/main`, §4's checks, `gh pr ready`.
  - **A draft PR is a PR with an open wait.** A session that ends while
    it waits (the merge isn't seen before it stops) leaves the PR a
    draft and writes the step left, word for word, in its final message
    and in the ticket's `## Progress`: "draft, waits on #N
    (<reason>); after #N merges: merge `origin/main`, run the checks,
    `gh pr ready`". Whoever resumes the item (a session, the conductor,
    Nick) does that step. Nothing tells the waiter of the merge yet:
    3752's `landed` and 3731's wake do, once built.
- **The `conduct` skill** gains the same sentence in a *Merge order*
  paragraph beside *The floor stays the user's*: the conductor sends
  no ordering message between workers whose items are green; it tells
  a worker of an order only when one item fixes another's failure,
  naming the failure; a worker's PR that waits is a draft until what it
  waits on lands, and the conductor's end report lists each draft with
  its `Waits on` line.
- **The `Waits on` line's reason.** The suffix is `(builds-on)` or
  `(fixes: <check>)`, the words 3752 gives a wait's `reason`; a
  session reads a line without a suffix as `builds-on`, since a `fixes`
  wait names its failure. 3752 reads every `Waits on` line as `builds-on`, whatever
  its suffix: a `fixes` wait in Shuyi Crew names a recorded failure
  (0052), which a PR body can't carry, so the suffix is for the people
  and sessions reading the PR.
- **The guard:** `xtask/tests/skills.rs`, run by `cargo nextest run
  --workspace` in CI. One table of `(file, phrase)` pairs; the test
  reads each file and fails naming the file, the missing phrase and
  this ticket. The phrases: the sentence above in both skills;
  `gh pr create --draft`, `Waits on: #N (builds-on)`, `(fixes: `,
  `git merge origin/main` and `gh pr ready` in the `work-ticket` skill;
  `Waits on` in the `conduct` skill.

**Out (do not do):**
- The planner's and `land`'s handling of a wait's reason, the `fixes`
  edge and its refusals: 0052. The `land.draft` and `land.ready`
  commands, the `landed` line's next step, a draft `land` won't mark
  ready: 0053 and 3752. The wake: 3731.
- A test that no skill sentence asks for an order between green
  features: a negative phrase check can't tell a rule from its
  exception, and the positive phrases already fail when the rule is
  removed or reworded.
- The engine's skills: `engine#3760`, `engine#3769`. No PR or issue on
  the engine (rule 12).
- A review level and who merges without a human: 0054. Follow-ups
  joining a course: 0055.
- A PR stacked on a doubted blocker's branch: 3720.

## Implementation steps

1. Write the *Merge order* paragraph into the `work-ticket` skill's §6
   and into the `conduct` skill.
2. Add `xtask/tests/skills.rs` with the phrase table and the test.
3. Delete one phrase by hand, see the test fail naming it, restore it.

## Acceptance criteria

- [x] Both skills carry the sentence "Merge order matters only when one
      PR fixes another's failure." word for word.
- [x] The `work-ticket` skill's §6 says: no ordering message for green
      features; a `builds-on` PR opens with `gh pr create --draft` and
      `Waits on: #N (builds-on)`, then after #N merges runs `git merge
      origin/main`, §4's checks and `gh pr ready`; a `fixes` wait names
      the failing check and sends one message; a session that ends
      while waiting writes the step left in its final message and
      `## Progress`.
- [x] The `conduct` skill says the conductor sends no ordering message
      between green items, and its end report lists each draft PR with
      its `Waits on` line.
- [x] `xtask/tests/skills.rs` passes, and fails naming the file, the
      phrase and 0056 when any phrase of its table is removed.
- [x] No engine file is edited.
- [x] `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo nextest run --workspace`, `cargo test --workspace --doc` and `cargo deny check` pass.

## Tests required

- `xtask/tests/skills.rs`: the phrase table over the two skill files.
  It is the guard: it fails when a skill loses the rule, the draft
  step or the ready step.
- A unit test of its checker on an in-memory text missing one phrase,
  so the failure message (file, phrase, ticket) is itself tested.

## Completion notes

Both skills carry the sentence "Merge order matters only when one PR
fixes another's failure." The `work-ticket` skill's step 6 gains a
*Merge order* paragraph: no ordering message for green features; a
`builds-on` PR opens with `gh pr create --draft` and `Waits on: #N
(builds-on)`; a `fixes` wait names its failing check and sends one
message; once #N merges, `git merge origin/main`, step 4's checks, a
push and `gh pr ready`; a session that ends while it waits writes the
step left in its final message and `## Progress`. The `conduct` skill
gains the same rule beside *The floor stays the user's*, and its end
report lists each draft PR with its `Waits on` line.

`xtask/tests/skills.rs` holds the `(file, phrase)` table and its test.
A phrase matches across line breaks (whitespace runs compare as one
space), so rewrapping a paragraph doesn't fail it. A unit test checks the
failure message on an in-memory text. I deleted the rule from the
`conduct` skill by hand, saw the test fail naming the file, the phrase
and 0056, then restored it.

0052 and 0053 are not done, so the skills use the `gh` steps alone; each
of them adds its commands to both skills and the table, as their
*Either order* paragraphs say. No engine file is edited.

Follow-ups: none