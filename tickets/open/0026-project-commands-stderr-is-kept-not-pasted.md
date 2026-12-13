---
id: "0026"
title: "A project command's standard error is kept in the store, not pasted into every answer: one summary line on success, its tail on failure"
type: feature
milestone: First release
model: opus-5.5 / gpt-6.1-sol
effort: medium
status: todo
blocked_by: ["0024"]
nick_input: none
completed:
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

- [ ] `plan` over a fixture whose `footprint` command writes 100 stderr
      lines per item prints at most one summary line for `footprint` on
      success, and the full text is in the named store file.
- [ ] A failing fixture command's error carries its last 20 stderr
      lines with no colour codes, and the file path.
- [ ] `--verbose` prints the standard error inline.
- [ ] A command that writes nothing to standard error adds no line.
- [ ] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- Integration: `plan` over a fixture with a noisy `footprint`, on
  success and on failure; `--verbose`.
- Unit: the tail and the colour-code stripping.

## Completion notes
