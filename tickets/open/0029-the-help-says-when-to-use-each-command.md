---
id: "0029"
title: "The help says when to use each subcommand rather than its sibling and lists every accepted value, and a refusal has an exit code apart from an error"
type: feature
milestone: First release
model: opus-5.5 / gpt-6.1-sol
effort: medium
status: todo
blocked_by: ["0015"]
nick_input: none
completed:
---

# 0029 — The help says when to use each subcommand

## Context

Found by the review of 2026-12-13 against Anthropic's shared skills
(`anthropics/skills`, commit c82f95b:
`claude-api/shared/tool-use-concepts.md`, be prescriptive about when to
call a tool; `claude-api/shared/prompt-audit.md` group 3, contract
accuracy; `skills/mcp-builder/reference/node_mcp_server_v2.md`, names,
descriptions and errors; `claude-api/shared/model-migration.md` on tool
triggering).

The help (`crates/shuyi-crew/src/main.rs`'s `HELP_TEMPLATE`, `live.rs`'s
`HELP`) is the contract agents read. It says what each subcommand does,
not when to call one rather than a sibling: `items` against `plan`;
`claim <path>` against `claim --staged`, which is the pre-commit
hook's; `release` against `release --holder`, which is only for a run
the user says is abandoned; `watch --once` against the loop. `journal
finish <outcome>` lists only "landed, ...". A claim refusal and a broken
command both exit 1, so an agent can't tell "refused, here is the
recovery" from "error". 0014 touches only the `start` line, and no
ticket covers the help as a whole. This waits on 0015, which changes
`release --holder`'s contract.

## Nick input

None.

## Scope

**In:**
- Each help line says when to use the subcommand rather than its
  sibling, as listed above, and lists the accepted values. Until 3708
  closes the `finish` outcome set, the parser takes any id
  (`live.rs`'s `parse`), so the help says `<outcome>` is any id and
  gives `landed` and `abandoned` as examples; once the set is closed,
  the help lists it whole.
- A refusal (a claim refused, a release refused, a start refused) exits
  with a code distinct from an error, and its last line names the
  recovery. The codes are in the help and `docs/live-state.md`.
  **Either order with 0014:** if 0014 is done, its refused `journal
  start` and `journal finish` exit with the refusal code; if not, 0014
  gives them that code.
- A unit test fails when a subcommand the dispatcher accepts is missing
  from the help, or when the help's outcome text disagrees with the
  parser: it says "any id" while the parser refuses an unlisted id, or
  lists outcomes while the parser takes one it doesn't list. So
  whichever of this ticket and 3708 lands second, the help is brought
  in line.

**Out (do not do):**
- New subcommands.

## Implementation steps

A suggested plan.

1. The help lines.
2. The refusal exit code.
3. The help-coverage test.

## Acceptance criteria

- [ ] The help names when to use `items` or `plan`, `claim --staged`,
      `release --holder` and `watch --once`, and says what `finish`
      accepts: any id before 3708's closed set, the set once it exists.
- [ ] A refused claim exits with the refusal code and its last line
      names the recovery; a broken command exits with the error code.
- [ ] With 0014 done, a refused `journal start` (another item's start
      open on the branch) exits with the refusal code.
- [ ] Removing a subcommand's line from the help fails the coverage
      test; so does the help saying "any id" while the parser refuses
      an unlisted outcome, and, once the set is closed, adding an
      outcome without listing it.
- [ ] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- Unit: the help-coverage test; the exit codes of a refusal and an
  error.

## Completion notes
