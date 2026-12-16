---
id: "0028"
title: "Free text refuses a credential: every writer of free text into the journal or a committed file refuses known credential shapes, and the help says never to include one"
type: feature
milestone: First release
model: opus-5.5 / gpt-6.1-sol
effort: medium
status: done
blocked_by: []
nick_input: none
completed: 2026-12-15
---

# 0028 — Free text refuses a credential

## Context

Found by the review of 2026-12-13 against Anthropic's shared skills
(`anthropics/skills`, commit c82f95b:
`claude-api/shared/harness-audit.md`, whose unattended problem-report
tool's description says never to include a secret value or file
contents; `claude-api/shared/managed-agents-memory.md`, never store
credentials; `claude-api/shared/managed-agents-tools.md`, vaults;
`claude-api/shared/managed-agents-client-patterns.md` §9).

Several free-text channels reach the journal, the store, committed
files or public PR bodies: 3708's `problem --what`, work report and
`finish --why`, 3730's `say --why`, `reply --why`, `choice --what`,
`agree --shape`, `post`'s note text and PR `Coordinated:` lines, and 3715's
verbatim answers in `design/taste.ron`. A problem report about a broken
credential, or a note pasting an environment dump, would carry the
credential. Nothing keeps one out.

## Nick input

None.

## Scope

**In:**
- A check in `crates/shuyi-crew` that refuses text matching known
  credential shapes: `ghp_`, `github_pat_`, `sk-ant-`, `AKIA`, and a
  PEM private-key block. The refusal names the field and the pattern
  and never echoes the value.
- Every free-text writer that exists when this lands calls it (today's
  `journal` takes none: `journal finish`'s outcome is a checked word).
  **Either order with 3708, 3730 and 3715:** whichever of them lands
  after this ticket calls the check from each free-text writer it adds
  (3708's `problem --what`, the work report and `finish --why`; 3730's
  `say --why`, `reply --why`, `choice --what`, `agree --shape` and
  `post`'s note text; 3715's taste writer); if one lands first, this
  ticket adds the call to each of those writers. The same holds with
  0015 (`release --force --why`) and 3751 (`wait --revise --why`,
  `wait --reopen --why`, `answer --text`). Beyond the tickets named
  here, any free-text writer added after this one calls the check, and
  its ticket says so.
- The help for each such writer, and the `work-ticket` brief, say: name
  what is broken, never a secret value or a file's contents. **Either
  order with 3708:** the conduct skill's worker brief gets the same
  line from whichever lands second.

**Out (do not do):**
- Scanning committed files or the history: secret scanning is GitHub's.
- A pattern list beyond the shapes above: added when a ticket shows the
  need.

## Implementation steps

A suggested plan.

1. The check and its patterns.
2. The calls from the existing writers, and the help lines.

## Acceptance criteria

- [x] Each existing free-text writer refuses a fixture token of each
      shape, and the refusal names the field and pattern and doesn't
      contain the token. A refused call writes nothing: no event, no
      file, no other effect of the command.
- [x] Text with no credential shape is written as before.
- [x] The help of each free-text writer, and `work-ticket`, say never
      to include a secret value or a file's contents.
- [x] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- Unit: the check over each shape, and over near misses.
- Integration: each existing writer with a fixture token.

## Completion notes

`crates/shuyi-crew/src/secret.rs` holds the check (`secret::refuse`) and
its five shapes: `ghp_` and `github_pat_` with 30 or more characters
after them, `sk-ant-` the same, `AKIA` and exactly 16 capitals or
digits, and a `-----BEGIN ... PRIVATE KEY-----` header. A prefix must
start a word, so a prefix named in prose or inside a longer word passes.
The refusal names the field and the shape, says what the help says, and
never repeats the value.

The free-text writers that exist today, each checked: `problem --what`,
`problem --resolve --why`, `journal finish --why` and `release --force
--why` (checked in `main` once the project is read, **before the read
id's use is journaled**, so a gated call refused here writes nothing
either), and every string of the work report (`report`, checked as it is
read, the field named by its path, e.g. `acceptance[0].ref`). The ticket
said today's `journal` takes no free text; 3708 and 0015 had since added
`finish --why` and `release --force --why`, so both are covered.

Help: each writer's help says "never a secret value or a file's
contents"; a unit test in `main.rs` finds every help entry with a
`<text>` or `<reason>` flag, or the work report, and fails when one
doesn't, so a writer added later is held to it. `work-ticket` and the
conduct skill's worker brief say the same, guarded in `tests/conduct.rs`.

Tests: unit tests over each shape and near misses; `tests/secret.rs`
runs each writer with a fixture token of each shape (built at run time,
so no whole token is in the source) and checks exit 1, the message, and
that the journal, the store's files and the refs are unchanged; and
that clean text is written as before.

Follow-ups: none. 3730, 3715 and 3751 already say they call the check
from the writers they add.
