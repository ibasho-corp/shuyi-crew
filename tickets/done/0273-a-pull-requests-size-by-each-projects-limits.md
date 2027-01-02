---
id: "0273"
title: "`shuyi-crew pr-size` counts a pull request's lines and holds them to the limits its project names, 1,500 in Shuyi Engine and 3,000 in the game, and tells a session before it pushes one that is too big"
type: feature
milestone: "0.5.0"
model: opus-5.6 / gpt-6.1-sol
effort: high
status: done
blocked_by: ["0272"]
nick_input: none
completed: 2027-01-02
---

# 0273 — A pull request's size, by each project's own limits

## Context

The third of the four tickets from Nick's answer of 2026-12-30 (0271 has
it whole). This is the one he worried about:

> "PR size idk how we can have them separate as diff configs"

So the settings are the point: one tool that counts, and each project's
numbers and lists in its own `shuyi-crew.ron`.

**What both copies share** (Shuyi Engine's and the game's `cargo xtask
pr-size`; this repository has none) is the tool, with no setting: added
and removed lines from where the branch left `origin/main` to the working
tree, files git doesn't track yet included, binary files left out, a
renamed file under its new name; the five largest files; and a line of
context for the session when it commits or pushes, which never blocks.

**What differs is a setting:**

| | Shuyi Engine | The game | Setting |
| --- | --- | --- | --- |
| Warns past | 1,000 | 2,000 | `warn` |
| Limit | 1,500 | 3,000 | `limit` |
| Past the limit | CI fails, unless the finished ticket says why: `Size: N counted lines, <why>` | warns, never fails | `over_limit` |
| Not counted | paths: snapshots, `golden/`, schemas, `Cargo.lock`, made files | what `.gitattributes` marks `linguist-generated` | `left_out`, `generated` |
| Tickets | counted apart | counted in | `apart` |
| No limit for | bots, `sonar/`, posts, ticket-only | `engine-pin/`, `sonar/` | `exempt`, and 0272's kinds |
| A moved block | counts twice | counts once | `moved_once` |
| Lines by kind (code, tests, docs) | shown | not shown | `kinds` |

**Two differences go away:**

- The engine speaks at a commit only when the size crosses a number; the
  game repeats itself at each one. The tool does the engine's: a warning
  said every time is one nobody reads.
- The game's hook misses a `git -C <dir> commit`. Shuyi Studio's hook
  already reads those (`crates/shuyi-crew/src/hook.rs`).

**One stays in the game**: its warning about code marked to move to the
engine. That reads Rust, which rule 4 of `AGENTS.md` refuses. The game
runs it beside this command.

**`cargo xtask tickets pr-ready`'s count stays as it is.** It counts
shipping code for rule 10 (whether a review is due), finds test modules by
reading Rust, and answers another question.

**Rule 4 allows the rest as written**: it is git's own output, and git
answers what `.gitattributes` marks. Only the `Size:` line is read from a
ticket, under 0271's exception. That line, and 0272's kinds, are why this
waits on 0272.

Moving over is `engine#?pr-size-from-shuyi-crew` and
`game#?pr-size-from-shuyi-crew`: `cargo xtask pr-size` can stay there as a
thin caller, and each drops its own hook in the same change, or a session
hears the size twice. Nothing here waits on them.

## Nick input

None.

## Scope

**Touches:** `crates/shuyi-crew/src/pr_size.rs`, `crates/shuyi-crew/src/pr_size_cmd.rs`, `crates/shuyi-crew/src/size_hook.rs`, `crates/shuyi-crew/src/changed.rs`, `crates/shuyi-crew/src/git.rs`, `crates/shuyi-crew/src/joined.rs`, `crates/shuyi-crew/src/tickets/pull_request.rs`, `crates/shuyi-crew/src/lib.rs`, `crates/shuyi-crew/src/main.rs`, `crates/shuyi-crew/src/config.rs`, `crates/shuyi-crew/src/hook.rs`, `crates/shuyi-crew/tests/pr_size.rs`, `crates/shuyi-crew/tests/hook.rs`, `.github/workflows/ci.yml`, `shuyi-crew.ron`, `docs/pr-size.md`, `docs/shuyi-crew-ron.md`, `docs/studio-hooks.md`, `changelog/0273.md`, `README.md`

**In:**
- `shuyi-crew pr-size [--base <rev>] [--title <t>] [--branch <b>]
  [--strict] [--json]`: the count, what was left out and counted apart,
  the five largest files, and the verdict.
- An optional `pr_size` section. For the engine:

  ```ron
  pr_size: Some((
      warn: Some(1000),
      limit: Some(1500),
      over_limit: NeedsReason,
      left_out: ["**/*.snap", "**/golden/**", "**/*.schema.json", "**/Cargo.lock", ".agents/skills/**"],
      apart: ["tickets/**"],
      exempt: ["dependabot/**", "sonar/**"],
      kinds: {"tests": ["**/tests/**"], "docs": ["docs/**", "**/*.md"]},
  )),
  ```

  and for the game:

  ```ron
  pr_size: Some((
      warn: Some(2000),
      limit: Some(3000),
      over_limit: Warn,
      generated: true,
      moved_once: true,
      exempt: ["engine-pin/**", "sonar/**"],
  )),
  ```

- Left out, `warn` and `limit` are none (it only reports), `over_limit` is
  `Warn`, the lists are empty and the switches off. `limit` below `warn`
  is a config error.
- `over_limit: NeedsReason` passes past the limit only when the ticket the
  pull request finishes has `Size: N counted lines, <why>` in its notes,
  `N` within a tenth of the count and at least three words of why. It
  exits 1 only with `--strict`, which CI passes; by hand it warns.
- 0272's kinds: a pull request that only writes tickets, or that has no
  ticket by its kind, has no limit.
- Shuyi Studio's `PreToolUse` hook, on a `git commit` or `git push` in a
  project with a `pr_size` section, adds one line of context when that
  call takes the size past `warn` or `limit`, measured in the worktree the
  call names. It never denies, and says nothing to the user. A count that
  fails says nothing at all, and the commit's claim answers as before.
- Shared code for "what this branch changed" goes into a module of its
  own (`changed.rs`), as 0275 needs the same.
- The config's version stays 1. The section is optional, a file without it
  reads as before, and an older `shuyi-crew` refuses a file that has it.
  With no section the command says so in one line and exits 0, and the
  hook does nothing.
- This repository names a section with no numbers and `apart:
  ["tickets/**"]`, and CI's `tickets` job prints the size. It gets no
  limit: `tickets/README.md`, *Splitting*, says a line count alone is no
  reason to cut, and 18 of its last 204 worked pull requests are over
  3,000 lines.

**Out (do not do):**
- A limit for this repository, or a change to rule 10's count.
- A refusal in the hook, whatever the size.
- Reading Rust, or any file's contents but the ticket's `Size:` line and
  the lines of a file git doesn't track yet, which are only counted.
- Any change in Shuyi Engine or the game.

## Implementation steps

1. `changed.rs`: the base, the changed paths and their lines from git,
   with files git doesn't track yet.
2. The count from those and the settings, pure, with its tests.
3. `moved_once`, from git's own `--color-moved`.
4. The command, then the hook, which measures before and after the call.
5. This repository's section, the CI step and the docs.

## Acceptance criteria

- [x] One branch of 2,000 counted lines: with the engine's section and no
      reason, `--strict` exits 1; with a `Size:` line it passes; with the
      game's section it passes with no warning, and warns at 2,001.
- [x] Each setting has a case with it and one without.
- [x] A block moved between two files counts once with `moved_once` and
      twice without.
- [x] The hook speaks at the commit that crosses a number and not at the
      next one, and never denies.
- [x] Broken git, or no `origin`: the command says in one line that it
      couldn't measure; the hook says nothing, and the commit goes ahead.
- [x] No `pr_size` section: the command exits 0 with one line, and the
      hook's answers are byte for byte today's.
- [x] The hook stays within its 30-second timeout on a branch of 1,000
      changed files, and gives up on the size, not on the claim, first.
- [x] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- `crates/shuyi-crew/tests/pr_size.rs`: scratch repositories for the
  cases above, with both projects' sections.
- `crates/shuyi-crew/tests/hook.rs`: crossing, not crossing, a `git -C`
  call, no section, and a failure.

## Completion notes

`shuyi-crew pr-size` and the hook's line, by the `pr_size` section: what git
says a branch changed is in `crates/shuyi-crew/src/changed.rs`, the settings,
the count and the `Size:` line in `pr_size.rs`, the command in
`pr_size_cmd.rs`, and the hook's part in `size_hook.rs`.

Choices a reader wouldn't expect:

- No file is opened to count it, not even one git doesn't track yet, which
  Scope would allow: git counts those too, through a copy of the index in
  the temporary folder. A block moved into such a file is so found as well.
- The hook measures what the commit will record: the command's own `git add`,
  `-a` and named paths are done on that copy. It foretells
  plain commands only (`git add`s, one commit, one push of the branch under
  its own name); before any other it says nothing, and `pr-size` and CI
  count the commits themselves.
- A push is measured against what `origin` has of the branch, so the first
  push of a branch past a number is told again, once, after the commit was.
- On the project's main branch the hook says nothing.
- A hook knows no title, so a branch of no known kind that changes only
  `ticket_paths` counts as one that only writes tickets.
- What can't be measured exits 1 with `--strict` and 0 without, as CI must
  not pass what it couldn't count.
- `NeedsReason` without a `tickets` section is a config error: no ticket is
  read there.
- A block moved to a file that is left out or counted apart counts where it
  left, or it would count nowhere.

Follow-ups: none

## Progress

Done: the code, and the fixes for the one CodeRabbit round on pull request
273. Left: its CI on the last push, then `shuyi-crew land 0273`, which
leaves the merge to the user, as `shuyi-crew.ron` changes. Pull request 271
changes that file too: whichever merges second merges `origin/main` first.
