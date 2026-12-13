---
id: "0028"
title: "Free text refuses a credential: every writer of free text into the journal or a committed file refuses known credential shapes, and the help says never to include one"
type: feature
milestone: First release
model: opus-5.5 / gpt-6.1-sol
effort: medium
status: todo
blocked_by: []
nick_input: none
completed:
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

- [ ] Each existing free-text writer refuses a fixture token of each
      shape, and the refusal names the field and pattern and doesn't
      contain the token. A refused call writes nothing: no event, no
      file, no other effect of the command.
- [ ] Text with no credential shape is written as before.
- [ ] The help of each free-text writer, and `work-ticket`, say never
      to include a secret value or a file's contents.
- [ ] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- Unit: the check over each shape, and over near misses.
- Integration: each existing writer with a fixture token.

## Completion notes
