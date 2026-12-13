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
  sibling, as listed above, and lists the accepted values (every
  `finish` outcome the parser accepts, 3708's closed set when it is
  done).
- A refusal (a claim refused, a release refused, a start refused) exits
  with a code distinct from an error, and its last line names the
  recovery. The codes are in the help and `docs/live-state.md`.
- A unit test fails when a subcommand the dispatcher accepts, or a
  `finish` outcome the parser accepts, is missing from the help.

**Out (do not do):**
- New subcommands.

## Implementation steps

A suggested plan.

1. The help lines.
2. The refusal exit code.
3. The help-coverage test.

## Acceptance criteria

- [ ] The help names when to use `items` or `plan`, `claim --staged`,
      `release --holder` and `watch --once`, and lists every `finish`
      outcome.
- [ ] A refused claim exits with the refusal code and its last line
      names the recovery; a broken command exits with the error code.
- [ ] Removing a subcommand's line from the help fails the coverage
      test, and so does adding a `finish` outcome without one.
- [ ] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- Unit: the help-coverage test; the exit codes of a refusal and an
  error.

## Completion notes
