---
id: "0035"
title: "`shuyi-crew --help` prints the first line of the live-state and land blocks at column 0: every help block keeps its indent, and a test says so"
type: bug
milestone: First release
model: sonnet-5 / gpt-6.1-terra
effort: low
status: todo
blocked_by: []
nick_input: none
completed:
---

# 0035 — Every help line is indented

## Context

Found while working 0034. `shuyi-crew --help` builds its text from
`main.rs`'s `HELP_TEMPLATE` and each module's `HELP`. `live.rs`'s and
`land.rs`'s `HELP` open with `"\` and a line break: a Rust string's `\`
continuation drops the leading whitespace of the next line, so their
first lines (`shuyi-crew journal`, `shuyi-crew land <item>`) print at
column 0, out of line with every other subcommand. 0034's `id.rs` block
had the same bug and was fixed with `\x20` and a test of its own lines;
nothing checks the others. 0029 rewrites the help's wording, not this.

## Nick input

None.

## Scope

**In:**
- `live.rs`'s and `land.rs`'s `HELP` keep their first line's indent.
- One test over the whole help (`help()` in `main.rs`): every line that
  starts a subcommand (`shuyi-crew ...`) is indented as the template's
  are, so a new block can't bring the bug back.

**Out (do not do):**
- The help's wording (0029).

## Implementation steps

1. Start each `HELP` that opens with a continuation with `\x20`, as
   `id.rs` does, or drop the continuation.
2. A test in `main.rs` over `help()`.

## Acceptance criteria

- [ ] `shuyi-crew --help` prints `  shuyi-crew journal` and `  shuyi-crew land <item> ...` indented as the other lines.
- [ ] A test fails when any help block's first line loses its indent.
- [ ] `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo nextest run --workspace`, `cargo test --workspace --doc` and `cargo deny check` pass.

## Tests required

- Unit: every line of `help()` naming a subcommand is indented.

## Completion notes
