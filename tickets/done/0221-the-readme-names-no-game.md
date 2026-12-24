---
id: "0221"
title: Crew's public pages no longer name Nick's game
type: feature
change: fix
milestone: "0.3.1"
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: done
blocked_by: []
nick_input: none
completed: 2026-12-24
---

# 0221 — Crew's public pages no longer name Nick's game

## Context

`README.md` named Visions of Shuyi twice: as one of Crew's first users,
and as what Ibasho Corp. makes, in the note on who owns Crew. Asked on
2026-12-24, in the main chat, whether to take it out, Nick said: "Take
it out".

## Nick input

None. He has decided (Context).

## Scope

**Touches:** `README.md`, `xtask/tests/published.rs`

**In:**
- `README.md` says "a game" for the first, and names only the company in
  the second. Nothing else those sentences mean changes.
- Every other published page is searched for the name.
- A test that fails when the name comes back to a published page.

**Out (do not do):**
- Tickets, which are history, and test code, whose fixtures name the
  game's repository.
- The 0.3.1 release's files (0210).

## Implementation steps

1. Reword the two sentences.
2. Write the test, and see it fail on the old `README.md`.

## Acceptance criteria

- [x] No published page names the game.
- [x] The test fails on the `README.md` before this ticket.
- [x] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- `xtask/tests/published.rs`.

## Completion notes

`README.md` was the only published page with the name. The test reads
every tracked file but the tickets, `xtask/` and test code, a crate's
sources included, since their doc comments are published too. It compares
words only, so a line break or `visions-of-shuyi` doesn't hide the name.

Left as it is: the game's repository name in the fixtures of
`crates/shuyi-crew/src/announce/tests.rs` and `xtask/src/tickets/`.

No changelog entry: no program changes.

Guard: `no_published_page_names_the_game` in `xtask/tests/published.rs`.

Follow-ups: none
