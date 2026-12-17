---
id: "0025"
title: "Either-order clauses name each other: the ticket lint refuses an open ticket's \"Either order with B\" when open ticket B doesn't name it, and the one-sided pairs are fixed"
type: infra
milestone: "0.3.0"
model: opus-5.5 / gpt-6.1-sol
effort: medium
status: done
blocked_by: []
nick_input: none
completed: 2026-12-17
---

# 0025 — Either-order clauses name each other

## Context

Found by the review of 2026-12-13 against Anthropic's shared skills
(`anthropics/skills`, commit c82f95b:
`claude-api/shared/harness-audit.md` H1, deterministic work in code;
`claude-api/shared/prompt-audit.md` group 4, a sentence is not a guard;
`claude-api/shared/managed-agents-multiagent.md`, a sub-agent sees none
of the coordinator's conversation, so each task carries what it needs).

About 55 cross-ticket hand-offs read "**Either order with B:** if B is
done, do X; if not, B does". A worker reads only its own ticket and
pack, so a hand-off that only one side holds is lost when the other
side lands second. The most serious one, 3712's `via` rule for 3704's
and 3719's push guards (an agent-written floor answer would unlock a
push), was fixed in both tickets by the same review, and its 3704 half
was lost all the same: 3704 landed from its text before that review
(0031 carries it). A script over
`tickets/open/` then still found these one-sided pairs, where A names B
and B doesn't name A:

- 0016 names 3708;
- 0017 names 3705;
- 0019 names 3708;
- 3752 names 3705.

Rule 14 asks for a guard, not care, so the lint checks it.

## Nick input

None.

## Scope

**Touches:** `xtask/src/ticket_lint.rs`, `xtask/tests/ticket_lint.rs`

**In:**
- Each pair above gets its other half in the ticket that lacks it, in
  the same either-order form, saying what that ticket does if it lands
  second.
- **A ticket-lint check** in `xtask/src/ticket_lint.rs`: for each open
  ticket A whose text holds "Either order with" (in any case: the
  clause often starts mid-sentence, as 0012's and 3732's do) followed
  by a list of ids (`B`, `B and C`, `B, C and D`, as 0028's "with 3708,
  3730 and 3715"), each id B of this repository in that list that is
  an open ticket must be named in B's text below its frontmatter (a
  `blocked_by` entry is not a hand-off). The error names both tickets.
  A clause whose B is done is not flagged: it
  is still a valid instruction for A's worker. `engine#` and `game#`
  ids are not checked. The text is matched after each run of
  whitespace, line breaks included, becomes one space, since clauses
  wrap (a clause may break between "order" and "with").
  Quoting the phrase with a real id in a ticket would trip the check,
  so tickets about it write B.

**Out (do not do):**
- Rewording clauses that already name each other.
- Checking what the two halves say: only that both exist.
- Requiring B's half to be an either-order clause of its own: a
  documented limit. Valid halves are worded otherwise (0028's "The
  same holds with 0015 and 3751" for those two tickets' clauses;
  3719's clause for 3731, whose other branch is "nothing to do"), and
  rewording them is out above. So a mention of A in B that isn't a
  hand-off passes; step 2 reads each pair it touches by hand.

## Implementation steps

A suggested plan.

1. The check and its fixtures.
2. Run it over `tickets/open/` and add each missing half.

## Acceptance criteria

- [x] The lint fails on a fixture pair whose B doesn't name A, naming
      both, and passes once B names A.
- [x] A fixture clause whose B is in `done/` passes.
- [x] A fixture clause split across lines ("Either order" at a line's
      end, "with B" on the next) is found, and fails when B doesn't
      name A.
- [x] A fixture clause naming three ids ("with B, C and D") fails when
      only D doesn't name A, naming A and D; a lower-case clause is
      found; a B that names A only in `blocked_by` fails.
- [x] `cargo xtask ticket-lint` passes over this repository's tickets.
- [x] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- Unit: the check over a fixture pair with one side missing, both sides
  present, B done, the clause split across lines, a three-id clause, a
  lower-case clause, and a B that names A only in its frontmatter.

## Completion notes
`cargo xtask ticket-lint` now refuses an open ticket's "Either order
with B" clause when B is an open ticket of this repository whose text
below its frontmatter doesn't name it; the error names both files. The
clause is found in any case, across line breaks, with its list of ids
(`B`, `B and C`, `B, C and D`, ids in backticks or emphasis); `engine#`
and `game#` ids in the list are skipped, a done B passes, and a B whose
only mention of A is a `blocked_by` entry fails. Seven fixtures in
`xtask/tests/fixtures/either-order-*` cover the cases.

The four one-sided pairs that Context lists needed no new half: by the
time this ticket was worked, 0016, 0017, 0019, 3705 and 3708 had all
landed, so each pair had a done side, and the check passes over every
open ticket as they stand.

Coordinated: 0023 (both add a check to `xtask/src/ticket_lint.rs`;
0023 lands first, and this ticket rebases on it)

Follow-ups: none
