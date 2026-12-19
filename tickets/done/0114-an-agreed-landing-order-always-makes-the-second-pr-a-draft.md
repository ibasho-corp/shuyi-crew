---
id: "0114"
title: "An agreed landing order always makes the second pull request a draft, even when its only work after the first lands is the merge, and a test keeps the skills from saying otherwise"
type: bug
milestone: "0.3.0"
model: opus-5.5 / gpt-6.1-sol
effort: low
status: done
blocked_by: []
nick_input: none
completed: 2026-12-19
---

# 0114 — An agreed landing order always makes the second PR a draft

## Context

Nick merges every green pull request himself and does not work out an
order (his rule since 2026-12-17, after #87 and #88). So when two
sessions agree an order, the only thing that keeps it is the second
pull request being a draft: a host refuses to merge a draft, and no
session has to wake at the right moment to keep a promise.

The skills say otherwise for one case. On 2026-12-19 the sessions of
0109 (#112) and 0110 (#109) agreed at 20:16Z that 0110 lands first and
0109 second. Both followed the text: the second side's only work after
the first lands was merging `origin/main`, running the checks and
pushing, so "an agreement that leaves neither side such work makes no
draft", and #112 stayed ready for review. Nick expected it to be a
draft; it was turned into one by hand afterwards. Every session that
follows the skill as written will do the same again.

The rule was written that way on purpose in 0084 (its Scope: "the
implied `builds-on` wait makes no draft" became "an agreement that
leaves neither side work makes no draft"), from Nick's 2026-12-15 "if
the CI is green, I merge what I want" (0053's Context). That holds for
two green features that agreed nothing. It doesn't hold once two
sessions have named an order: an order nobody enforces is an order
Nick doesn't know about, and "merge `origin/main`, run the checks,
push" is still work, since the second side's checks have only run
against a `main` without the first.

This is a `bug` because the text broke an agreement it set up, and
0084's fix didn't hold for this case (AGENTS.md rule 14). The lines
that say so are guarded today, but the wrong way round: the announce
step's test requires `makes no draft`, and `xtask/tests/skills.rs`
requires "Merge order matters only when one PR fixes another's
failure." in both skills.

`effort: low`: the change is prose in three files plus two test
constants and one new check; no design is open.

Builds on 0056 (the merge-order rule and its skill test), 0076 (the
wait on an overlap), 0084 (the agreed-order draft). Not the same as
0052 and 0053, which change what the planner and `land` do with a
`builds-on` wait; this ticket changes only what the skills and the
announce step tell a session to do.

## Nick input

None.

## Scope

**Touches:** `.claude/skills/work-ticket/SKILL.md`, `studio/skills/conduct/SKILL.md`, `crates/shuyi-crew/src/announce_step.md`, `crates/shuyi-crew/src/announce/tests.rs`, `xtask/tests/skills.rs`, `CHANGELOG.md`

**In:**
- **The rule, everywhere it is said:** whenever two sessions agree a
  landing order (a `me too` answered with "X lands first, Y second"),
  the pull request that lands second is opened as a draft,
  `gh pr create --draft` with `Waits on: #N (builds-on)` in its body,
  even when its only work after the first lands is merging
  `origin/main`, running the checks and pushing. On `[shuyi-landed]`
  it does that work, then `gh pr ready`. Two pull requests that agreed
  no order still need no draft and no message.
- **`.claude/skills/work-ticket/SKILL.md`, step 3**, the paragraph that
  starts "On a **me too**":
  - "When it has work to do once the first lands (copy a file,
    regenerate one, adapt to a signature), its PR is a draft" becomes
    unconditional: the side that lands second always opens its PR as a
    draft; the examples become what it does on `[shuyi-landed]`, after
    the merge of `origin/main`, when it has any;
  - "An agreement that leaves neither side such work makes no draft."
    is removed, and the reason replaces it: the user merges whatever is
    green, so an agreed order holds only through the draft.
- **`.claude/skills/work-ticket/SKILL.md`, step 6, *Merge order***:
  - "Merge order matters only when one PR fixes another's failure."
    becomes: merge order matters when one PR fixes another's failure,
    or when two sessions agreed an order (step 3);
  - the **Green features** bullet says it covers pull requests that
    agreed no order, and points at step 3 for the ones that did.
- **`crates/shuyi-crew/src/announce_step.md`**, *An agreement names its
  order*: "**The pull request that lands second is a draft** when its
  session has work to do once the first lands" loses its condition, and
  the bullet "**An agreement that leaves neither side work** after the
  other lands makes no draft: two green pull requests merge in any
  order." is removed. This file is what `shuyi-crew announce` prints,
  so it ships.
- **`studio/skills/conduct/SKILL.md`**, *Merge order*: its first
  sentence changes as in `work-ticket` step 6, "Send no ordering
  message between workers whose items are green" says it is for items
  that agreed no order, and the sentence listing which worker PRs are
  drafts adds the second side of an agreed order.
- **The guard** (rule 14): `xtask/tests/skills.rs` gains a list of
  phrases a file must *not* carry, checked over the three files above
  with the same whitespace squashing as the required phrases, each
  failure naming the file, the phrase and this ticket. At least:
  `makes no draft`, `no draft is needed`, `no draft is made`, `needs no
  draft`, and the old rule sentence "Merge order matters only when one
  PR fixes another's failure". It also gains required phrases for the
  new rule (the unconditional draft sentence in all three files).
  `crates/shuyi-crew/src/announce/tests.rs` drops `makes no draft` from
  its required list, requires the new sentence, and asserts
  `makes no draft` is absent.
- **`CHANGELOG.md`**: one line under `## Unreleased` naming 0114, since
  `announce` prints the changed step.

**Out (do not do):**
- The planner, the journal or `land`: what a `builds-on` wait holds is
  0052's and 0053's.
- Turning a ready PR into a draft by itself (`gh pr ready --undo`) or
  any watcher that enforces the draft: the session opens it as a draft.
- Rewriting `tickets/done/` (0084's, 0099's, 0101's, 0102's
  `Coordinated:` lines that say "no draft") or 0113's Context: they are
  history. The forbidden-phrase check reads only the three files above.
- `studio/skills/conduct/references/journal-events.md`'s "whichever
  lands second rebases" for a `conflict` event with another clone's run:
  no order is agreed there.

## Implementation steps

1. Change the three texts as Scope says. Keep `work-ticket` step 3 and
   the announce step saying the same thing in the same words where they
   can, since the tests compare phrases.
2. Flip the two tests: the announce test's list, and in
   `xtask/tests/skills.rs` the `RULE` constant, the new required
   phrases, and a `FORBIDDEN: &[(&str, &str, &str)]` list with a check
   beside `missing`.
3. Add a test, like `a_missing_phrase_is_named_with_its_file_and_the_ticket`,
   that a text carrying a forbidden phrase fails naming the file, the
   phrase and 0114.
4. Add the `CHANGELOG.md` line.

## Acceptance criteria

- [x] `grep -rn -i "makes no draft\|no draft is needed"` over
      `.claude/skills/`, `studio/skills/` and `crates/` finds nothing
      outside the tests' own lists.
- [x] `work-ticket` step 3, the announce step and `conduct` each say
      that the side of an agreed order that lands second opens its PR as
      a draft with `Waits on: #N (builds-on)`, whatever its work after
      the first lands, then merges `origin/main`, runs the checks,
      pushes and runs `gh pr ready`.
- [x] Neither skill says merge order matters *only* when one PR fixes
      another's failure.
- [x] Putting back "An agreement that leaves neither side such work
      makes no draft." in any of the three files makes `cargo nextest
      run --workspace` fail, naming the file and 0114.
- [x] `CHANGELOG.md` has the 0114 line under `## Unreleased`.
- [x] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- `xtask/tests/skills.rs`: the forbidden phrases are absent from each
  of the three files; the new required phrases are present; a fixture
  text with a forbidden phrase is reported with its file, phrase and
  ticket.
- `crates/shuyi-crew/src/announce/tests.rs`: the step requires the
  unconditional draft and lacks `makes no draft`.

## Completion notes

The side of an agreed order that lands second is now a draft whatever
its work after the first lands, in `work-ticket` step 3, the announce
step and `conduct`; step 6's and `conduct`'s *Merge order* say order
also matters when two sessions agreed one, and the green-features rules
cover only PRs that agreed no order. The three texts share the phrase
"a draft, whatever its work after the first lands", which the tests
require in each.

`xtask/tests/skills.rs` now also reads `announce_step.md` and has a
`FORBIDDEN` list, matched without regard to case as well as whitespace
(so "Makes no draft" at a sentence start is caught too).

Coordinated: no peers

Guard: `xtask/tests/skills.rs` fails, naming the file, the phrase and
0114, when "makes no draft", "no draft is needed", "no draft is made",
"needs no draft" or the old "Merge order matters only when one PR fixes
another's failure" appears in either skill or the announce step, or
when the unconditional draft phrase goes missing; the announce test
asserts the same of the step `shuyi-crew announce` prints.

Follow-ups: none
