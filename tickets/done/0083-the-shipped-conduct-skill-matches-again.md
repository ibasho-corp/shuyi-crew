---
id: "0083"
title: "The shipped conduct skill matches ours again: `studio/skills/conduct/SKILL.md` is copied from `.claude/skills/conduct/SKILL.md` after 0078 changed it"
type: bug
milestone: "0.3.0"
model: opus-5.5 / gpt-6.1-sol
effort: low
status: done
blocked_by: []
nick_input: none
completed: 2026-12-18
---

# 0083 — The shipped conduct skill matches ours again

## Context

`main` fails `shuyi-crew::hook
the_plugin_ships_the_conduct_skill_as_it_is_and_its_version_is_the_crates`
since 65ce5de (#88): "studio/skills/conduct/SKILL.md differs from
.claude/skills/conduct/SKILL.md: copy it again".

0046 (#87) added the shipped copy, `studio/skills/conduct/`, and 0078
(#88) changed step 3 of the original. Each PR was green on its own base;
#87 merged first, then #88, and nothing tested the two together before
`main` did. The two sessions had agreed that whichever landed second
copies the file; 0078's PR merged before its session could. Effort is
`low`: the fix is a file copy.

## Nick input

None.

## Scope

**Touches:** `studio/skills/conduct/SKILL.md`

**In:**
- Copy `.claude/skills/conduct/SKILL.md` over
  `studio/skills/conduct/SKILL.md`.

**Out (do not do):**
- A change to either copy's text.
- Making CI test a PR against the newest `main` (a merge queue or
  required up-to-date branches): a repository setting, and a cost on
  every PR, not this fix.

## Implementation steps

1. Copy the file; run the hook test, then `AGENTS.md` rule 9's checks.

## Acceptance criteria

- [x] `the_plugin_ships_the_conduct_skill_as_it_is_and_its_version_is_the_crates`
      passes on the branch, made from `origin/main` at 65ce5de.
- [x] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- None new: the hook test that caught this is the guard.

## Completion notes

`studio/skills/conduct/SKILL.md` is a copy of
`.claude/skills/conduct/SKILL.md` again, byte for byte; no other file
changes.

Follow-ups: none.

Guard: `the_plugin_ships_the_conduct_skill_as_it_is_and_its_version_is_the_crates`
in `crates/shuyi-crew/tests/hook.rs` fails whenever the two copies
differ, on any branch whose base has both; it is what caught this on
`main`. Two PRs each green on an older base can still pair into a red
`main`; 0068 makes sure that run is seen.
