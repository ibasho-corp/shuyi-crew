---
id: "0152"
title: "The course reports groups out of balance, and an item that joins goes into a group already chosen"
type: feature
milestone: "0.4.0"
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: done
blocked_by: []
nick_input: none
completed: 2026-12-27
---

# 0152 — The course reports groups out of balance

## Context

Nick, 2026-12-20, on a screenshot of the Studio pane during a course of
24 items. It had eight rooms (groups): five held one or two desks, and
one, "Smoother courses", held eleven:

> when deciding on categories I hope it first looks at the chosen ones
> and decides if it can fit in there or otherwise mold the category to
> fit the current ones in there + itself / bc rn we have so many 1
> worker categories / and the one with 7 workers the workers themselves
> have become so small it's hard to even click them we need to improve
> the experience somehow

The groups are the conductor's words (0045): `course --group
<name>=<ids>` and `groups --group`. Shuyi Crew records them and infers
none (`groups.rs`, `docs/live-state.md`), which stays so. But nothing
tells the conductor what its grouping looks like: each item that joined
the course (the user's additions, 0120; blockers the goal's unfolding
pulled in) got a new group of its own or fell into "Other" unseen, and
one group took everything else. The skill says "a few groups" and
nothing checks it.

Which item goes where stays judgment. Whether the result is balanced is
arithmetic, so the CLI reports it, as `status`'s `unworded` reports a
held item with no line, and the conductor regroups until the report is
empty. The pane's side (a desk too small to click) was 0153 (done).

Builds on 0120 (done): `course --add` is the call an item joins by.

## Nick input

None.

## Scope

**Touches:** `crates/shuyi-crew/src/course.rs`, `crates/shuyi-crew/src/groups.rs`, `crates/shuyi-crew/src/status.rs`, `crates/shuyi-crew-plan/src/status.rs`, `crates/shuyi-crew/schemas/status.v1.json`, `crates/shuyi-crew/tests/status.rs`, `docs/course.md`, `docs/live-state.md`, `docs/status.md`, `studio/skills/conduct/SKILL.md`, `studio/skills/conduct/references/course.md`

**In:**
- One pure function (integers only; in the planner's `status.rs`,
  beside `unworded`, if it fits there) from the course's items and the groups in force to a
  `regroup` report. With `n` items on the course that haven't landed
  and `g` groups holding at least one of them, counting only those
  items, it lists:
  - `ungrouped`: each item in no group, once any group is named (these
    are what the pane draws in "Other");
  - `alone`: each group of one item, when `n` is 2 or more;
  - `crowded`: each group whose count is more than twice the mean
    (`count * g > 2 * n`) or more than `max(8, ceil(n / 6))`;
  - `many`: the number of groups, when `g` is more than 6.
  Every course has a grouping that reports nothing (groups of even
  size, at most six of them), so the report can always be emptied.
- `course` (setting one and `--add`), `groups` and `status` carry the
  report: `status --json` as a `regroup` field beside `unworded`, empty
  when balanced; the text answers as one `regroup:` line per entry, in
  the user's words plus the ids, each saying what to do (`0131 is in no
  group: put it in one of lighting (4), shadows (3)`). Nothing is
  printed when balanced.
- `course --add` of an item with no `--group` answers with the groups
  in force and their counts, and names the item under `ungrouped`. An
  `--add` that names a new group of one is reported `alone` in the same
  answer.
- An item the unfolding pulled in as a blocker is named `ungrouped` in
  the answer of the call that pulled it in, so "Other" never collects
  one unseen.
- The conduct skill and its course reference, in this order, for an
  item that joins: put it in a group already chosen; else widen or
  rename one group so it holds its items and the new one (`groups
  --group` with the new name and all the ids, the old name removed);
  a new group only when neither fits. And: after any `course` or
  `groups` call, regroup until the answer has no `regroup:` line.
- The docs: `docs/course.md`, `docs/live-state.md` and `docs/status.md`
  say the report and its four rules.

**Out (do not do):**
- Shuyi Crew choosing a group, moving an item or renaming anything: it
  reports, the conductor decides (0045, `AGENTS.md` rule 4).
- A refusal: the unfolding adds items the conductor learns of only
  from the answer, so the call succeeds and reports.
- The pane's layout: 0153.
- Landed items: they aren't counted, so a group isn't reported `alone`
  because its others landed, nor does a finished course ask for
  regrouping.

## Implementation steps

1. The pure function and its tests first: the rules above are the
   contract; the thresholds are constants with a doc line each.
2. `status`'s `regroup` field and its schema, read from the course's
   and the groups' events in force, where `unworded` is built.
3. The `regroup:` lines in `course`'s and `groups`' answers, from the
   same function.
4. The skill, its reference and the docs.

## Acceptance criteria

- [x] The screenshot's course (24 items; groups of 11, 4, 2, 2, 2, 1,
      1 and one item in none) reports the item `ungrouped`, two groups
      `alone`, the group of 11 `crowded` and `many` (seven named
      groups); regrouped as five groups of 5, 5, 5, 5
      and 4 it reports nothing (a test).
- [x] A course of one item in one group, and a course of three items in
      one group, report nothing (a test).
- [x] `course` on a goal whose unfolding pulls in a blocker the groups
      don't name answers with a `regroup:` line naming that item and
      the groups in force with their counts (a test on the CLI).
- [x] `course --add` with no `--group` names the item `ungrouped`; with
      a new group of one it names the group `alone`; with an existing
      group it reports nothing new (tests on the CLI).
- [x] `groups --group` that empties the report answers with no
      `regroup:` line, and `status --json`'s `regroup` is then empty; a
      landed item is not counted (tests).
- [x] The conduct skill states the order (an existing group, then a
      reshaped one, then a new one) and "regroup until no `regroup:`
      line", and the docs and `status.v1.json` state the report and
      its four rules.
- [x] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- Unit tests of the report function: each rule alone, the boundaries
  (`count * g == 2 * n` is not crowded; 8 is not, 9 is, with `n` of 48
  or fewer; 6 groups are not `many`, 7 are), landed items left out, no
  group named at all (nothing `ungrouped`).
- CLI tests for `course`, `course --add`, `groups` and `status --json`
  as the criteria say.

## Completion notes

`shuyi_crew_plan::regroup` reports what is out of balance in a course's
groups; `course`, `course --add` and `groups` print a `regroup:` line for
each row, and `status` has them as `regroup`. The conduct skill, its
course reference and the docs say the order for an item that joins and
the four rules.

Choices a reader wouldn't expect:

- A group is `alone` when it was given one item. One whose other items
  landed isn't, as *Out* says, though *In*'s count alone would name it.
- A row of `status --json`'s `regroup` is `{kind, item, group, count,
  line}`, `line` being the text's own words.
- `status` cuts the rows after `unworded` when the budget is short, and
  a `--prose` answer too long to print keeps one `regroup:` line with how
  many there are, so a cut answer never reads as balanced.
- Follow-ups that join on a landing (0055) are in no group either: no
  `course` call answers for them, so `status`'s `regroup` names them,
  and the skill says so.

Coordinated: told 0132 before the first edit (its files are apart); 0242
and 0243 only wait, not told.

Follow-ups: none
