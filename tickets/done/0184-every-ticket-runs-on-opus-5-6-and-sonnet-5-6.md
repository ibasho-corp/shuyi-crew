---
id: "0184"
title: Every open ticket runs on Opus 5.6 and Sonnet 5.6, and the model list knows both
type: infra
milestone: "0.3.0"
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: done
blocked_by: []
nick_input: none
completed: 2026-12-21
---

# 0184 — Every open ticket runs on Opus 5.6 and Sonnet 5.6

## Context

Nick, 2026-12-21: "WE'RE SWITCHING EVERY TICKET FROM 5.5 TO 5.6 FOR
SONNET AND OPUS".

A ticket's `model:` pair is what its worker launches on (3708), and a
word reaches a model only through `crates/shuyi-crew/harnesses.ron`,
which has neither 5.6 word. That list last went stale in the engine run,
and `step` started nothing (0180). So the words go in with the tickets
that use them.

Anthropic's docs, 2026-12-21: the model ids are `claude-opus-5-6` and
`claude-sonnet-5-6`; Opus 5.5 and Sonnet 5.5 are legacy, not removed.
The older words stay in the list: another project's tickets, such as
Shuyi Engine's, still write them and must keep starting.

0175, 0181 and 0183 are finished on their own branches, which archive
them, so they are left as they are.

## Nick input

None.

## Scope

**Touches:** `crates/shuyi-crew/harnesses.ron`, `crates/shuyi-crew/src/harness.rs`, `crates/shuyi-crew/src/roles.rs`, `tickets/TEMPLATE.md`, `tickets/README.md`, `tickets/open/*.md`, `CHANGELOG.md`

**In:**
- `harnesses.ron` gains `opus-5.6` and `sonnet-5.6`, each with its
  checked `claude-code` argument; `opus-5.5`, `sonnet-5.5` and
  `sonnet-5` stay.
- Every ticket in `tickets/open/` but 0175, 0181 and 0183: `opus-5.5`
  becomes `opus-5.6`; `sonnet-5` and `sonnet-5.5` become `sonnet-5.6`.
  0012's effort sweep measures Opus 5.6, the model the workers run on.
- The template, `tickets/README.md` and the code's docs that name the
  default pair.

**Out (do not do):**
- The Fable, Haiku and gpt words.
- `tickets/done/`, which is history, and fixtures that only need some
  known word.
- Any effort: 0012's sweep decides those.

## Implementation steps

1. The words and their test.
2. The open tickets, the template and the docs.

## Acceptance criteria

- [x] On `claude-code`, `opus-5.6` launches `claude-opus-5-6` and
      `sonnet-5.6` launches `claude-sonnet-5-6` (a test).
- [x] `opus-5.5`, `sonnet-5.5` and `sonnet-5` still launch their own
      models (a test).
- [x] No `model:` line in `tickets/open/` or `tickets/TEMPLATE.md` names
      an older Opus or Sonnet, but those of 0175, 0181 and 0183.
- [x] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- `harness.rs`: the two new words and the three older ones each launch
  their checked argument.

**Estimated size:** small; one line in each open ticket.

## Completion notes

`harnesses.ron` gains `opus-5.6` (`claude-opus-5-6`) and `sonnet-5.6`
(`claude-sonnet-5-6`), checked 2026-12-21 against Anthropic's models
overview; the three older words keep their rows. 44 open tickets, the
template and `tickets/README.md` name the 5.6 words. In 0012, the effort
sweep measures Opus 5.6, and its Context still cites the Opus 5.5 section
of the migration guide, which is what was read then. `roles.rs`'s fixed
efforts say they are not measured on Opus 5.6. Fixtures keep the older
words, which also shows that they still work.

0182 landed first too, so it keeps its 5.5 line with 0175, 0181 and
0183, in `tickets/done/`.

Outside this pull request: 15 tickets not yet on `main` (the
conductor's checkout) still name 5.5; they move there.

Coordinated: told 0175, 0181 and 0183 before the first ticket edit;
`CHANGELOG.md` alone is shared, they land first, and 0184 merges `main`
after them, keeping every entry.

Follow-ups: none
