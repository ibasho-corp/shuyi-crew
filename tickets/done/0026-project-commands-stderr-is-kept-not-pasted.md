---
id: "0026"
title: "A project command's standard error is kept in the store, not pasted into every answer: one summary line on success, its tail on failure"
type: feature
milestone: "0.2.0"
model: opus-5.5 / gpt-6.1-sol
effort: medium
status: done
blocked_by: ["0024"]
nick_input: none
completed: 2026-12-16
---

# 0026 — A project command's standard error is kept, not pasted

## Context

Found by the review of 2026-12-13 against Anthropic's shared skills
(`anthropics/skills`, commit c82f95b:
`claude-api/shared/harness-audit.md` H4 rows 2 and 3, output shape and
line noise; `claude-api/shared/managed-agents-tools.md`, a large tool
output goes to a file with a preview;
`claude-api/shared/cost-optimization.md` 2.2, the shape of a tool
result; `skills/mcp-builder/reference/node_mcp_server_v2.md`, a
response's size limit).

`run.rs`'s `output_with()` and `status()` inherit standard error, and
`docs/shuyi-crew-ron.md` says it "goes to ours, shown and never
parsed". `plan` runs the `footprint` command once per ready item. For
the engine that command is `cargo xtask tickets footprint`, which
prints cargo's Compiling, Finished and Running lines, with colour codes
and progress bars, so one `plan` over N ready items puts N copies of
cargo's output into the conductor's context at every step, and so do
the watcher and 3706's gatherers. Each later request pays for those
lines again, and nothing says what was dropped. Dropping standard error
on success would hide a warning a project means to show, so it is kept
and pointed at.

This ticket waits on 0024, which rewrites the same child-process wait in
`run.rs`.

## Nick input

None.

## Scope

**In:**
- A project command's standard error is captured. On success, when it
  wrote anything, the caller prints one summary line per command
  ("commands.footprint wrote 42 stderr lines: <store path>") and keeps
  the whole text in a file under the store (`<git common
  dir>/shuyi-crew/`). `--verbose` prints it inline instead.
- On failure, the error carries the last 20 lines of standard error,
  with colour codes stripped, and the path of the full text.
- One summary line per command, not per call: `plan` over N items that
  each write standard error prints one line for `footprint` naming the
  count of calls and the files.
- `docs/shuyi-crew-ron.md` says what is shown and where the rest is.

**Out (do not do):**
- Parsing standard error: it is still never parsed (`AGENTS.md`
  rule 4).
- Cleaning up the kept files: they are local and small; a follow-up if
  they grow.

## Implementation steps

A suggested plan.

1. Capture in `run.rs` and the store file.
2. The summary line, the failure tail and `--verbose`.
3. Docs.

## Acceptance criteria

- [x] `plan` over a fixture whose `footprint` command writes 100 stderr
      lines per item prints at most one summary line for `footprint` on
      success, and the full text is in the named store file.
- [x] A failing fixture command's error carries its last 20 stderr
      lines with no colour codes, and the file path.
- [x] `--verbose` prints the standard error inline.
- [x] A command that writes nothing to standard error adds no line.
- [x] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- Integration: `plan` over a fixture with a noisy `footprint`, on
  success and on failure; `--verbose`.
- Unit: the tail and the colour-code stripping.

## Completion notes

A new module, `crates/shuyi-crew/src/stderr.rs`, keeps a project
command's standard error; `run.rs` uses it for every call of
`output`/`output_with`/`json`/`items` and `status`, so `plan`, the
watcher, `context`'s gatherers, `report`, `status`'s brief, `charter`,
`id` and `checks` all take it.

- **Kept.** Each call's standard error goes straight into
  `<git common dir>/shuyi-crew/stderr/<secs>-<pid>/<field>.log`, under a
  `== <line>` header: the child writes the file itself, so nothing is
  held in memory. A call that wrote nothing is taken back out (and an
  empty file and folders with it), so a quiet command leaves no trace.
- **Summary.** A passing call is counted per field; `main` prints one
  line per command once the subcommand is done, before its error so a
  refusal's recovery stays the last line: `commands.footprint wrote 300
  stderr lines in 3 calls: <file>`. `watch` prints it once a pass, as it
  may never end.
- **Failure.** The error's first line is unchanged (the exit); the lines
  after it say `its last 20 of N stderr lines (all of it in <file>):`
  and the tail, indented, colour codes (CSI, OSC, other ESC sequences)
  stripped and a `\r`-redrawn progress line only its last drawing.
  `plan` keeps a held item's line to the first line and says the rest on
  stderr; `checks` prints the rest under its `fail` line.
- **`--verbose`.** `shuyi-crew --verbose <subcommand>`, before the
  subcommand only, so no free text a subcommand takes is read as it:
  standard error inherited as before, nothing kept.
- **Deviation, beyond the scope's words:** a command stopped at its
  deadline keeps its stderr too, and the timeout error carries its tail.
  Capturing in a pipe would have lost it (the deadline drops the pipe),
  where before it was shown live; writing to the file directly keeps it.
  Guard: `a_command_stopped_at_its_deadline_keeps_its_stderr`.
- **Not changed:** `land`'s steps, which already keep their own output
  in `land/<item>/.../<step>.log` through `land::capture`.
- **Tests:** unit (`stderr::tests`: the tail, the colour stripping, the
  failure text, the summary line); integration in `tests/plan.rs`
  (noisy `footprint` on success, on failure, `--verbose`, a quiet
  command) and `tests/deadline.rs` (the timeout).

Follow-ups: none (cleaning up the kept files stays out, as the scope
says, until they grow).
