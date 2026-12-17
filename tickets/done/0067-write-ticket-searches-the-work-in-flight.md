---
id: "0067"
title: "`write-ticket` searches the work in flight, not only this checkout: open PRs' tickets and the ids `next-id` skipped, each with its branch"
type: infra
milestone: "0.3.0"
model: sonnet-5 / gpt-6.1-terra
effort: low
status: done
blocked_by: []
nick_input: none
completed: 2026-12-17
---

# 0067 — `write-ticket` searches the work in flight

## Context

On 2026-12-16 two sessions ticketed the same bug minutes apart. Tickets
0024 and 0029 had turned `main` red: a timed-out claim exited 3. One
session reserved 0062 at 04:41Z and fixed it (PR 53). 0061's session
found the same failure while verifying, ran `write-ticket`, and wrote
0063, the same bug. It then proposed a session to fix it. Nick caught
it: "a diff session is already fixing main". 0063 was dropped from
PR 52.

`write-ticket`'s *Search first* greps this checkout's `tickets/`, which
holds only what is on `main` and this branch. 0062 lived on another
branch, with no PR yet, so the grep missed it. The one signal was in
step 2: `next-id` printed `0063`, skipping 0062. It knew the
reservation's branch, `t0062-a-timeout-is-an-error-not-a-refusal`,
which names the bug, and it said nothing.

0065 (PR 54) makes a session tell the others which files it starts on.
That would have messaged 0061's session, but `write-ticket` doesn't say
to read those messages before writing a ticket. This ticket is the
search side; 0065 is the announcing side.

## Nick input

None.

## Scope

**Touches:** `xtask/src/ids.rs`, `xtask/tests/next_id.rs`, `.claude/skills/write-ticket/SKILL.md`, `.claude/skills/work-ticket/SKILL.md`, `xtask/tests/skills.rs`

**In:**
- `cargo xtask next-id ticket` (and `--dry-run`) prints each id it
  skipped that isn't on `origin/main` yet, on stderr, one per line: the
  id, the owner branch of its reservation and, when one is open, the PR
  number and title. Stdout stays the ids alone, so callers that read it
  don't change.
- `write-ticket` step 1 searches the work in flight too: open PRs'
  titles and ticket files (`gh pr list --state open`), and the ids
  `next-id --dry-run` lists as skipped. A matching one is amended or
  left to its PR, never duplicated. Once 0065 lands, it also reads the
  `[shuyi-intent]` lines the session received.
- `work-ticket` step 4: a test that fails on `main` too is checked
  against the open PRs before it is ticketed (`gh run list --branch
  main`, `gh pr list`). One already being fixed is named in the
  completion notes, not ticketed again.
- A guard: a test that keeps the in-flight search in `write-ticket`
  (the way 0056 guards its skill text), and `next-id`'s skipped lines
  in its tests.

**Out (do not do):**
- 0065's announcing and `peers`.
- Telling waiting sessions when a fix lands (3752).
- CI on `main` (0068).

## Implementation steps

1. `next-id`'s skipped lines, with tests.
2. The `write-ticket` and `work-ticket` text, and the guard.

## Acceptance criteria

- [x] With an id reserved by another branch and not on `main`,
      `next-id ticket --dry-run` prints the next free id on stdout and,
      on stderr, the skipped id with its branch (and PR, if open).
- [x] `write-ticket` step 1 names the open PRs and the skipped ids;
      `work-ticket` step 4 says to check them before ticketing a failure
      that `main` has too. A test fails if either sentence goes.
- [x] `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo nextest run --workspace`, `cargo test --workspace --doc` and `cargo deny check` pass.

## Tests required

- `xtask`: `next-id`'s skipped lines, with and without an open PR.
- The skills' text guard.

## Completion notes

`cargo xtask next-id ticket` (and `--dry-run`) prints, after the ids,
one `skipped NNNN: …` line on standard error for each id below the last
it printed that `origin/main`'s history doesn't have: the owner its
reservation names, the open PRs that hold its ticket file or come from
that branch, and whether this checkout holds it (`ids::skipped`).
Standard output is still the ids alone. A part that can't be read is
left out and named on a `skipped ids: …` line; it never fails `next-id`.
`write-ticket` step 1 now searches the open PRs, the skipped ids and the
`[shuyi-intent]` messages too; `work-ticket` step 4 checks a failure
`main` has too against them before it is ticketed. `xtask/tests/skills.rs`
guards both steps' text: 0056 landed first with that file, so the
phrases are rows of its `PHRASES` table, each naming the ticket that
keeps it.

Choices a reader wouldn't expect:
- An open PR is now named `open PR #N "<title>"`, so the title reaches
  the skipped lines, and the guard's and `reserve`'s messages carry it
  too (`gh pr list` asks for `title`).
- `xtask/src/main.rs` prints the lines (four lines in `next_id`); it
  wasn't on the `Touches:` line.

Run on this repository it named 0063, the duplicate dropped from PR 52,
whose reservation is still held by `t0061-problem-refusal-exit`.

Coordinated: told 0066, 0025, 0045, 0056, 0044, 0023 and 0027 of the
files.
Coordinated: 0066 (both touch `xtask/src/main.rs` and the `work-ticket`
skill, in parts apart: its `tickets sessions` arm and steps 2, 3 and 6,
this ticket's `next-id` and step 4; no shared piece, whoever lands
second rebases).
Coordinated: 0056 (both add `xtask/tests/skills.rs`; whoever lands
second folds the other's checks into the file on `main`, as rows of
0056's `PHRASES` table).
Coordinated: 0027 (both touch `xtask/src/main.rs` and the `work-ticket`
skill, in parts apart: its `ticket` arm and steps 2 and 5; no shared
piece, whoever lands second rebases).

Follow-ups: none.
