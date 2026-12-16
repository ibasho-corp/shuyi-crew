---
id: "0058"
title: "The rules say CodeRabbit, on its free plan, reviews only PRs with enough shipping code, or enough code that writes git state, once, and that its comments are advice"
type: infra
milestone: First release
model: sonnet-5 / gpt-6.1-terra
effort: low
status: done
blocked_by: []
nick_input: none
completed: 2026-12-15
---

# 0058 — CodeRabbit reviews only big PRs, once

## Context

CodeRabbit's trial ended on 2026-12-15. Nick keeps it on its free
open-source plan: 1 review an hour for this repository (apart from the
engine's), and no automatic reviews under 10 stars. Every push to an
open PR and every review or resume command spends one. Nothing in this
repository said when to ask for a review, so sessions spent them on
small fixes and `resume`s.

## Nick input

**Decision (2026-12-15):** no paid CodeRabbit plan, never usage-based
pricing for any tool (a paid plan, if one comes up, is flat per seat);
a review only for big PRs, asked once after the last planned push with
green checks, without asking him; never `resume`, no second review, no
retry on the limit; its comments are advice. He suggested 3,000 changed
lines as the bar and left the heuristic to the agent.

## Scope

**In:**
- `AGENTS.md` rule 10: the plan, the limits, which PRs, how, and its
  comments as advice.
- The `work-ticket` skill's step 7: when to post the review request.

**Out (do not do):**
- A `.coderabbit.yaml` or a CI job that posts the request: the rule is
  followed by the session that opens the PR.
- Shuyi Engine's own rules.

## Implementation steps

1. Add rule 10 to `AGENTS.md`.
2. Add step 7 to `.claude/skills/work-ticket/SKILL.md`.

## Acceptance criteria

- [x] `AGENTS.md` states the free plan, the pricing rule, the limits,
  which PRs qualify and the exclusions, the once-only request,
  no `resume`, no retry, and comments as advice.
- [x] The `work-ticket` skill tells a session when to post the request.
- [x] `cargo xtask ticket-lint` passes.

## Tests required

- None: a rule in prose, no code.

## Completion notes

Added `AGENTS.md` rule 10 and the `work-ticket` skill's step 7.

Deviation: the bar is not 3,000 total lines. Of the last 30 merged PRs
only 2 passed it, both mostly tickets and docs, while PR #23 (894 lines,
about 200 of them source in `ids.rs`, `id.rs` and `land.rs`) is where
CodeRabbit found real bugs (0037, 0038). So the rule counts only
shipping code (`crates/*/src/`, `xtask/src/`, workflows, `deny.toml`):
300 lines, or 100 in the code that writes git state. At this
repository's pace that is a few reviews a day, under the hourly limit.

The
`@coderabbitai review` comment is named as the one exception to the
engine's rule 11 (no bare `@word` on GitHub).

Follow-ups: none
