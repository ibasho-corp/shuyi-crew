---
id: "0025"
title: "Either-order clauses name each other: the ticket lint refuses an open ticket's \"Either order with B\" when open ticket B doesn't name it, and the one-sided pairs are fixed"
type: infra
milestone: First release
model: opus-5.5 / gpt-6.1-sol
effort: medium
status: todo
blocked_by: []
nick_input: none
completed:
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

**In:**
- Each pair above gets its other half in the ticket that lacks it, in
  the same either-order form, saying what that ticket does if it lands
  second.
- **A ticket-lint check** in `xtask/src/ticket_lint.rs`: for each open
  ticket A whose text holds "Either order with" followed by an id B of
  this repository, where B is an open ticket, B's text must name A. The
  error names both tickets. A clause whose B is done is not flagged: it
  is still a valid instruction for A's worker. `engine#` and `game#`
  ids are not checked. The text is matched after each run of
  whitespace, line breaks included, becomes one space, since clauses
  wrap (a clause may break between "order" and "with").
  Quoting the phrase with a real id in a ticket would trip the check,
  so tickets about it write B.

**Out (do not do):**
- Rewording clauses that already name each other.
- Checking what the two halves say: only that both exist.

## Implementation steps

A suggested plan.

1. The check and its fixtures.
2. Run it over `tickets/open/` and add each missing half.

## Acceptance criteria

- [ ] The lint fails on a fixture pair whose B doesn't name A, naming
      both, and passes once B names A.
- [ ] A fixture clause whose B is in `done/` passes.
- [ ] A fixture clause split across lines ("Either order" at a line's
      end, "with B" on the next) is found, and fails when B doesn't
      name A.
- [ ] `cargo xtask ticket-lint` passes over this repository's tickets.
- [ ] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- Unit: the check over a fixture pair with one side missing, both sides
  present, B done, and the clause split across lines.

## Completion notes
