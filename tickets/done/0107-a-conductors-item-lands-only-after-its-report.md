---
id: "0107"
title: "A conductor's item lands only after its report: `land` refuses a started item whose worker journaled no `report`"
type: bug
milestone: "0.3.0"
model: opus-5.5 / gpt-6.1-sol
effort: medium
status: done
blocked_by: []
nick_input: none
completed: 2026-12-19
---

# 0107 — A conductor's item lands only after its report

## Context

In 0102's sign-off demo (2026-12-19: four tickets, two slots, workers as
Claude Code background helpers of the conductor), item D03 landed on the
local `main` before its worker ran `shuyi-crew report`; the report came
afterwards. The conductor's end report noticed it: "land didn't require
a report".

The worker's brief (`studio/skills/conduct/references/worker-brief.md`,
*You land your own item*) says `report`, then `land`, and the `report`
event is what the end report and the course's counts read: the paths a
branch changed beside its predicted footprint (`outside`), and the
sub-agents' overrun. `land` (`crates/shuyi-crew/src/land.rs`) never
looks for one, so the order is only a sentence in a brief, and a worker
that skips or reorders it lands an item the journal has no report of
(`AGENTS.md` rule 14: a sentence is not a guard).

## Nick input

None.

## Scope

**Touches:** `crates/shuyi-crew/src/land.rs`, `crates/shuyi-crew/tests/land.rs`, `docs/land.md`, `CHANGELOG.md`

**In:**
- `land <item>` on a branch with an open start of `<item>` refuses (exit
  3, landing nothing) while that start has no `report` event, its
  refusal's last line naming the `report` call to run first.
- An item landed with no start (a session the user runs by hand, no
  journal) lands as today.
- Its refusal is a hold, never a failure: no retry is counted (3732).

**Out (do not do):**
- What a report holds, or its schema (work-report/v1 stays as it is).
- The conduct skill's text, beyond a line in `worker-brief.md` if the
  refusal's words change what a worker does.

## Implementation steps

1. Read the start's events in `land`'s pre-checks, where the sign-off
   is checked, and refuse before the land lock is taken.
2. Tests and `docs/land.md`.

## Acceptance criteria

- [x] `land` refuses a started item with no `report`, landing nothing,
      and names `shuyi-crew report` in its last line.
- [x] After the report, the same call lands.
- [x] An item with no start lands as before.
- [x] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- CLI: a started item with no report is refused (exit 3) and `main` is
  unchanged; after `report`, it lands.
- CLI: an item landed with no start in the journal still lands.

## Completion notes

`land` checks for a report before taking any lock, right after the
check for an item already on `main`. If the journal has an open start
of the item on the branch being landed, and no `report` event names
that start, `land` refuses with exit 3. The refusal's last line is
"run `shuyi-crew report <item> --file <json>` first; land it again
then". It refuses before any step or lock event is journaled, so no
retry is counted. An item with no open start on its branch lands as
before. `docs/land.md` (*The target's `shuyi-crew.ron` judges the
item*) and `CHANGELOG.md` say so. The worker's brief already reads
exit 3 as held and says to follow the last line, so it is unchanged.

One file outside Touches: `crates/shuyi-crew/tests/watch.rs`. Two of
its tests start items and land them without a report, so they now
write one first. Its fixture's `footprint` command was a placeholder
that never ran, and `report` reads the footprint, so it now prints an
empty footprint.

Guard: `a_started_item_with_no_report_is_held_and_lands_after_its_report`
and `an_item_with_no_start_lands_with_no_report` in
`crates/shuyi-crew/tests/land.rs`.

Coordinated: told 0105 (`local_190754fb-a7c0-479a-b078-924fce5af2fe`) and 0108 (`local_d9e4e423-a90c-49f5-a716-cb8f7897434f`) before the first edit; waited for 0105 to land (merged 838bbb5530c03cbfd917a99fb2bdc796d8b1c2ec); no peers for the later `tests/watch.rs` notice.

Follow-ups: none.
