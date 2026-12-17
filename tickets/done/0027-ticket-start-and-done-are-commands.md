---
id: "0027"
title: "Starting, claiming and archiving a ticket are commands: `cargo xtask ticket start`, `claim` and `done` do the exact git steps and print what they did"
type: infra
milestone: "0.3.0"
model: opus-5.5 / gpt-6.1-sol
effort: medium
status: done
blocked_by: ["0030"]
nick_input: none
completed: 2026-12-17
---

# 0027 — Starting, claiming and archiving a ticket are commands

## Context

Found by the review of 2026-12-13 against Anthropic's shared skills
(`anthropics/skills`, commit c82f95b: `skills/pptx/SKILL.md` and
`skills/xlsx/SKILL.md`, which put exact steps in scripts and judgement
in prose; `claude-api/shared/harness-audit.md` H4, safe to repeat;
`claude-api/shared/prompt-audit.md` group 2, skill files).

0030 turns starting a ticket into exact bookkeeping written as prose in
`work-ticket`: fetch with prune; check local branches, origin, open PRs
and branches checked out in other worktrees; build the branch name from
the file's slug; commit the status with a claim token; run the gates;
push with `--force-with-lease=refs/heads/<branch>:`; on refusal delete
the branch and go back. Archiving is exact too: `status: done`,
`completed:`, `git mv`. Sessions run these at once, and a slip (another
slug, a plain push) breaks the claim. This repository's `xtask` is its
own tooling, so rule 4 doesn't apply.

## Nick input

None.

## Scope

**Touches:** `xtask/src/ticket.rs`, `xtask/src/main.rs`, `xtask/src/lib.rs`, `xtask/tests/ticket.rs`, `.claude/skills/work-ticket/SKILL.md`

**In:**
- `cargo xtask ticket start NNNN`: `git fetch --prune origin`; reports
  the ticket as taken by an origin branch `t<NNNN>-*`, an open PR
  `[NNNN]`, or a local branch checked out in another worktree (0030's
  rules). Otherwise it resumes the branch in this worktree, or creates
  `t<NNNN>-<slug>` from `origin/main` and commits the status with a
  claim token. It prints `started <branch>`, `resumed <branch>` or
  `taken by <what>`, and exits with a code for taken distinct from an
  error. `--named` is for a ticket the user named (0030's exception):
  it skips the origin-branch and open-PR checks and resumes on the
  pushed branch, tracking origin's; the other-worktree check stays.
- `cargo xtask ticket claim NNNN`: the leased push, run after rule 9's
  gates; prints `claimed` or `taken`, with the same exit codes.
- `cargo xtask ticket done NNNN`: sets `status: done` and `completed:`
  to today, runs `git mv` into `tickets/done/`, and runs the ticket
  lint.
- `work-ticket` steps 2 and 5 call these commands, step 2 with
  `--named` for a ticket the user named; the prose keeps the judgement
  (which ticket, what to do when taken).

**Out (do not do):**
- Opening the PR: `work-ticket` step 6 stays as it is.
- Choosing the ticket: step 1's judgement stays prose.

## Implementation steps

A suggested plan.

1. `start` and its taken checks.
2. `claim`.
3. `done`.
4. `work-ticket` steps 2 and 5.

## Acceptance criteria

- [x] Two clones and a bare remote: `start` then `claim` of one ticket
      in both; one claims, the other prints `taken` with its exit code.
- [x] A second `start` in the same worktree prints `resumed` and makes
      no second commit.
- [x] `start` in a worktree while another worktree has the ticket's
      branch checked out prints `taken by` naming that worktree.
- [x] After one clone pushes the ticket's branch, `start` in the other
      clone prints `taken by` that branch, and `start --named` there
      prints `resumed` on it, with no new commit.
- [x] `done` moves the file, sets both fields, and the ticket lint
      passes.
- [x] `work-ticket` steps 2 and 5 name these commands.
- [x] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- Integration: a bare remote, two clones and two worktrees for `start`
  and `claim`; `done` on a fixture ticket.

## Completion notes

`cargo xtask ticket start|claim|done` (`xtask/src/ticket.rs`) do the
exact steps 0030 wrote as prose, on the worktree they are run in;
`work-ticket` steps 2 and 5 call them and keep the judgement (the
journal check before working on origin's branch, what to do when taken
or diverged). `xtask/tests/ticket.rs` covers each criterion with a bare
remote, two clones and a second worktree, and `done` on a fixture ticket.

- `taken` exits 3, apart from an error's 1 and bad usage's 2.
- `start` refuses a worktree with uncommitted changes to tracked files,
  and a ticket that isn't `status: todo` on `origin/main`; a local branch
  that has diverged from origin's is an error that leaves both as they
  are.
- When `gh` can't list the open PRs, `start` warns and goes on: the
  origin-branch check still runs, and the skill says to look by hand.
  `XTASK_GH` names another program, for the tests.
- `done`'s date is today in UTC; `--date YYYY-MM-DD` names another. It
  stages the moved file.

Coordinated: told 0066, 0025, 0045, 0056, 0044, 0023 and 0067
Coordinated: 0066 (no shared piece; step 2's rewrite keeps 0066's *Tell the other sessions* paragraph whole; whoever lands second rebases)
Coordinated: 0067 (no shared piece, other hunks of `main.rs` and `work-ticket`; whoever lands second rebases)
Coordinated: 0056 (no shared piece, `work-ticket` step 6 against steps 2 and 5; whoever lands second rebases)

Follow-ups: none
