---
id: "0248"
title: "A follow-up planned for another milestone than the course's stays off it: it joins only where the goal's own items have its milestone or something on the course waits for it, and the end report names the ones left out"
type: bug
change: feature
milestone: "0.4.0"
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: in-progress
blocked_by: []
nick_input: none
completed:
---

# 0248 — A follow-up for a later release stays off the course

## Context

On 2026-12-27, in this repository's course "Release 0.4.0" (`E4064`),
3752 landed and `E4814` (`course-grown`) added its follow-ups: 0242
(milestone `Later`) and 0243 (milestone `0.4.1`). `E4816` started 0243
six seconds later. Every item the goal named has the milestone `0.4.0`.
`AGENTS.md` rule 2 says a release collects only its kind of change, so
work planned for a later release shouldn't start in this one's course by
itself.

**0055 decided this on purpose, for a reason that doesn't hold.** Its
Out says: "Reading a `Follow-ups:` line or a ticket's milestone: rule 4.
Every written follow-up joins". Rule 4 forbids parsing a project's files.
The milestone doesn't need that: `graph` v1 already gives each item an
optional `milestone` (`crates/shuyi-crew/src/answers.rs`), and a
course's goal may be one (`course.rs`). This ticket replaces that line
of 0055; its other decisions stand.

**Why 0.4.0.** `course-grown` is new in 0.4.0 (0055), so the fault would
first reach users in that release. By `tickets/README.md`, *Releases*,
such a repair is part of its feature: `change: feature`.

## Nick input

None.

## Scope

**Touches:** `crates/shuyi-crew/src/grown.rs`, `crates/shuyi-crew/src/course.rs`, `crates/shuyi-crew/src/store.rs`, `crates/shuyi-crew/schemas/journal-event.v1.json`, `crates/shuyi-crew/src/endreport.rs`, `crates/shuyi-crew/src/status.rs`, `crates/shuyi-crew/schemas/status.v1.json`, `crates/shuyi-crew-plan/src/status.rs`, `crates/shuyi-crew/tests/course.rs`, `studio/skills/conduct/references/course.md`, `studio/skills/conduct/references/journal-events.md`, `docs/course.md`, `docs/shuyi-crew-ron.md`, `docs/status.md`, `changelog/0248.md`

**In:**
- **The course's milestones.** The `course` event records the
  milestones of the items its goal names, as `graph` gives them when it
  is set. Blockers the goal only unfolds to don't count, nor do items
  added later with `course --add`: one item the user adds from another
  milestone doesn't let in every follow-up of that milestone.
- **What joins.** A follow-up whose `milestone` is one of the course's
  joins as today. One with another milestone doesn't. Milestones are
  compared as whole strings, any case, as a goal's is; Crew reads no
  version or order in them.
- **What joins whatever its milestone:** a follow-up that `graph` gives
  none, any follow-up when the goal's items have none, and an open item
  that something on the course or a joining follow-up waits for.
- **A course set before this change** has no milestones recorded. They
  are read from its `course` event's items that `graph` still lists;
  with none left, every follow-up joins as today.
- **Named, not dropped.** `course-grown` gets an optional list of the
  follow-ups left out, each with its milestone. One is written even when
  nothing joined, so it stays once per course and parent. The end report
  and `status` name each one with its parent and milestone, in plain
  words that also say how to take it in: `shuyi-crew course --add <id>`.
  They don't keep the course from being over.
- **Taking one in.** `course --add` puts it on the course at generation
  0, and it then leaves the list of those left out.
- The docs and the `conduct` skill's references say the rule.

**Out (do not do):**
- Reading a ticket file, a `Follow-ups:` line or a changelog (rule 4).
- A setting in `shuyi-crew.ron`: a project that gives no `milestone`
  keeps today's behaviour.
- Taking off the course what already joined it: 0242 and 0243 in
  `E4064` are the conductor's to settle.
- The generation bound and the holds of 0055.

## Implementation steps

1. The milestones on the `course` event and in `course::now`, with the
   fallback for an older event.
2. The filter in `grown.rs`'s `growth`, applied to the named follow-ups
   before the unfold, so a blocker still comes in.
3. The left-out list in the event, `rows`, the end report and `status`.
4. The docs and the skill's references.

## Acceptance criteria

- [ ] A course whose goal's items all have milestone `0.4.0`, and a
      landed item that proposes follow-ups with `0.4.0`, `0.4.1` and
      `Later`: only the first joins and runs, and `course-grown` lists
      the other two with their milestones.
- [ ] The end report and `status` name the two left out, with their
      parent, their milestone and how to add them, with no bare code.
- [ ] A follow-up with no milestone joins, and so does any follow-up of
      a course whose goal's items have none.
- [ ] A follow-up with another milestone that a course item or a joining
      follow-up waits for joins.
- [ ] An item from another milestone added with `course --add` doesn't
      let in follow-ups of that milestone.
- [ ] A `course` event without the new field is read by the fallback.
- [ ] `course --add` takes in one left out, which is then no longer
      listed as left out.
- [ ] Two plans write one `course-grown` for a parent whose follow-ups
      were all left out.
- [ ] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- Unit, in `grown.rs`: each way in and out above, and the older event.
- Integration, in `crates/shuyi-crew/tests/course.rs`: the first two
  criteria with the built program.

## Completion notes

*(Filled in by the session that completes the ticket.)*
