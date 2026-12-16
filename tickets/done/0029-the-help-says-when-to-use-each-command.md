---
id: "0029"
title: "The help says when to use each subcommand rather than its sibling and lists every accepted value, and a refusal has an exit code apart from an error"
type: feature
milestone: First release
model: opus-5.5 / gpt-6.1-sol
effort: medium
status: done
blocked_by: ["0015"]
nick_input: none
completed: 2026-12-15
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

- [x] The help names when to use `items` or `plan`, `claim --staged`,
      `release --holder` and `watch --once`, and says what `finish`
      accepts: any id before 3708's closed set, the set once it exists.
- [x] A refused claim exits with the refusal code and its last line
      names the recovery; a broken command exits with the error code.
- [x] With 0014 done, a refused `journal start` (another item's start
      open on the branch) exits with the refusal code.
- [x] Removing a subcommand's line from the help fails the coverage
      test; so does the help saying "any id" while the parser refuses
      an unlisted outcome, and, once the set is closed, adding an
      outcome without listing it.
- [x] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- Unit: the help-coverage test; the exit codes of a refusal and an
  error.

## Completion notes

The refusal code is **3**, apart from an error's 1 and bad usage's 2
(`crates/shuyi-crew/src/refusal.rs`). A refusal's text starts
`refused: ` and `main`'s error path exits 3 for it. The refused
`claim` and `release --holder` now end on the next steps, the sweep's
notes moved before them, so the last line is the recovery. The refused
`journal start` and `journal finish` (0014 and 3708 were already done)
exit 3 too, as does a refused `--ack`, which the help listed as an
error before: it is a refusal with a one-line recovery. The help's
`Exit:` paragraph and `docs/live-state.md`'s new *Exit codes* section
list the codes and which refusals take 3; `docs/charter.md` says a
refused `--ack` exits 3.

The help now says when to use `items` (the project's own list) rather
than `plan` (what to start, live runs and the cap taken in), `claim
<path>` (before writing, an agent's, with `--ack`) rather than `claim
--staged` (the pre-commit hook's, never an agent's), `release` rather
than `release --holder` (only once this clone sees the run is gone) and
`--force` (the user's), and `watch --once` (one pass) rather than the
loop and `--until-event`. `journal finish` lists the closed outcome set
whole, since 3708 had already closed it, and says any other word is bad
usage; `journal usage` lists its `--effort` words.

Coverage: `main.rs`'s `SUBCOMMANDS` lists every form the dispatcher
takes, and the dispatcher refuses a first word not listed there, so a
new subcommand can't be dispatched until it is listed. The test asks
the help for each listed form and checks that each one parses with
sample arguments. It also checks that the help lists only listed
subcommands. A second test asks the help for every outcome in
`Outcome::words()`, which is built from the parser's own tables, so an
added cap or class fails it, and checks the help never says "any id"
while the parser refuses an unlisted word. Removing the `watch --once`
line was tried by hand, and the test failed as it should.

Deviation: the check only goes as deep as the first word. A new second
word under an existing subcommand (a new `journal <word>`) is caught
only once it is added to `SUBCOMMANDS`. Catching it in the dispatcher
would mean making each module's parser table-driven.

`land`'s holds keep exit 1 until 0031 and 0052, which already plan exit
3. `problem`'s refusals are ticket 0061.

Follow-ups: 0061.
