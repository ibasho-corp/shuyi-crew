---
id: "0275"
title: "`shuyi-crew gates` runs a project's own list of checks before a push, fast ones first, only those its changes touch, and stops at the first that fails"
type: feature
milestone: "0.5.0"
model: opus-5.6 / gpt-6.1-sol
effort: high
status: done
blocked_by: ["0273"]
nick_input: none
completed: 2027-01-02
---

# 0275 — A project's checks before a push

## Context

The last of the four tickets from Nick's answer of 2026-12-30 (0271 has it
whole): the ticket checker first, then the size of a pull request, then
the checks before a push. It waits on 0273 for that order, and because
0273 writes the shared code that says what a branch changed.

Shuyi Engine and the game each have `cargo xtask gates`. This repository
has only a list in rule 9 of `AGENTS.md`, run by hand.

**What both copies share** is the tool, with no setting: a list in order,
fast to slow; each check has a name, its steps and the CI job it stands
for; a run stops at the first failure and says what to do; a check the
branch's changes can't affect is skipped, and said to be; `--fast`,
`--list` and `--base`; a check only CI runs is listed with why; the
summary is a table to paste into the pull request.

**What differs is the list itself**, which is each project's setting:

- the engine has about 45 checks, the game about 23;
- **which changes matter**: the engine asks a shell script its CI shares,
  the game a workflow file. Both read that file's text to get the rules.
  Shuyi Crew reads neither (rule 4): a check names paths, or the project
  names one command that is given the changed paths and prints the groups
  they are in;
- the game has checks for a push alone (it refuses a push to a branch
  already merged). A check can say so.

**What stays in each project**, as steps the list calls or in its own
caller: a check run without a sign-in, folders cleared first, the engine's
claim on a failure two sessions share and its cleaning of idle worktrees,
the table in its skill, and the test that each CI job has its check.
engine#4209 (running the fast ones side by side) stays the engine's until
it asks for it here.

**`shuyi-crew checks` doesn't change.** It runs every line of
`commands.checks` and reports them all, and `land` uses it. A project puts
`shuyi-crew gates --fast` there, as the engine has `cargo xtask gates
--fast` there today.

**Rule 4 allows this as written**: Shuyi Crew runs commands the project
names.

Moving over is `engine#?gates-from-shuyi-crew` and
`game#?gates-from-shuyi-crew`; `cargo xtask gates` can stay as a thin
caller. Nothing here waits on them.

## Nick input

None.

## Scope

**Touches:** `crates/shuyi-crew/src/gates.rs`, `crates/shuyi-crew/src/gates_cmd.rs`, `crates/shuyi-crew/src/run.rs`, `crates/shuyi-crew/src/share.rs`, `crates/shuyi-crew/src/land.rs`, `crates/shuyi-crew/tests/land.rs`, `README.md`, `crates/shuyi-crew/src/changed.rs`, `crates/shuyi-crew/src/lib.rs`, `crates/shuyi-crew/src/main.rs`, `crates/shuyi-crew/src/config.rs`, `crates/shuyi-crew/tests/gates.rs`, `xtask/tests/workflows.rs`, `shuyi-crew.ron`, `AGENTS.md`, `docs/gates.md`, `docs/shuyi-crew-ron.md`, `changelog/0275.md`

**In:**
- `shuyi-crew gates [--fast] [--push] [--all] [--list] [--base <rev>]
  [<name>…]`. `--fast` runs the checks marked so; `--push` adds those for
  a push alone; `--all` skips nothing for its paths; a name runs that one.
- An optional `gates` section. For the engine, in part:

  ```ron
  gates: Some((
      groups: Some("bash scripts/changed-groups.sh"),
      list: [
          (name: "fmt", run: ["cargo fmt --all --check"], fast: true, job: Some("lint")),
          (name: "tickets", run: ["cargo xtask ticket-lint"], fast: true, job: Some("tickets")),
          (name: "size", run: ["shuyi-crew pr-size"], fast: true),
          (name: "tests", run: ["cargo xtask test-touched"], when: Groups(["code"]), job: Some("test")),
          (name: "sound", ci_only: Some("needs the runner's sound device"), job: Some("sound-parity")),
      ],
  )),
  ```

  and for the game, in part:

  ```ron
  gates: Some((
      list: [
          (name: "push-guard", run: ["cargo xtask push-guard"], fast: true, on: Push),
          (name: "fmt", run: ["cargo fmt --all --check"], fast: true, job: Some("lint")),
          (name: "tests", run: ["cargo nextest run"], when: Paths(["crates/**", "assets/**"]), job: Some("test"),
           hint: Some("run the failing test alone with `cargo nextest run <name>`")),
      ],
  )),
  ```

- Each step is a command line, split and run as every other command of the
  file. A check may also have `dir` and `env`.
- **In doubt, a check runs.** With no base, or a `groups` command that
  fails or names a group no check knows, nothing is skipped, and the
  output says why.
- A check's own output goes to standard error, the summary to standard
  output: each check as passed, failed, skipped or only in CI, and which
  were left when it stopped. Exit 1 on a failure.
- It runs on the session's share of the machine, and inside `land`,
  `checks` or `shuyi-crew run` on the share already given: it never waits
  for a second one.
- The config's version stays 1. The section is optional, a file without it
  reads as before, and an older `shuyi-crew` refuses a file that has it.
  With no section the command says so in one line and exits 0. No Shuyi
  Studio hook runs it.
- `docs/gates.md` has the two lines a project's own git `pre-push` hook
  needs to call `shuyi-crew gates --fast --push`, and lets the push
  through where `shuyi-crew` isn't installed.
- This repository names rule 9's checks as its list, `tickets` and `size`
  among them, and rule 9 names `shuyi-crew gates` in place of the
  commands. `land.checks` becomes `shuyi-crew gates --fast`, with the same
  two checks as today and the size. A test holds each CI job to a check in
  the list, or to one marked `ci_only`.

**Out (do not do):**
- Installing a git hook, here or in any project: a clone's settings are
  its owner's.
- Reading a project's CI files or scripts to learn its rules.
- Running checks side by side, retrying one, or fixing what one found.
- A change to `shuyi-crew checks`, or to what CI runs.
- Any change in Shuyi Engine or the game.

## Implementation steps

1. The section, with its errors: two checks of one name, a check with
   neither `run` nor `ci_only`, `Groups` with no `groups` command.
2. Which checks run, pure: from the list, the changed paths, the groups
   and the options.
3. The runner and its summary.
4. This repository's list, rule 9, `land.checks` and the test against
   `ci.yml`.

## Acceptance criteria

- [x] A run stops at the first failure, prints its hint, names the checks
      left, and exits 1.
- [x] A change to a document alone skips the checks whose paths or groups
      it isn't in, and the summary says each was skipped and why.
- [x] A `groups` command that fails skips nothing.
- [x] `--fast`, `--push`, `--all` and a name each run what they say, and
      `--list` runs nothing.
- [x] Inside `shuyi-crew run` and `land` it uses the share it was given.
- [x] No `gates` section: exit 0 with one line, and `checks` and `land`
      answer as before.
- [x] `shuyi-crew gates` in this repository runs all that rule 9 asked
      for by hand, and a new CI job with no check in the list fails a
      test.
- [x] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- `crates/shuyi-crew/tests/gates.rs`: scratch projects for the cases
  above, with small commands that pass or fail.
- `gates.rs`: which checks run, over lists shaped like the engine's and
  the game's.
- `xtask/tests/workflows.rs`: this repository's list against `ci.yml`.

## Completion notes

`shuyi-crew gates` is in `gates_cmd.rs`; the section and which checks run
are in the library's `gates.rs`, which `xtask` reads too.

Choices a reader wouldn't expect:

- A check given by name runs whatever changed, and takes no flag. A check
  that `--fast` or the lack of `--push` leaves out is in the table as
  skipped, with that reason.
- The `groups` command gets the changed paths on its standard input, one a
  line, and its output is words. With nothing changed it isn't run.
- What the commits change counts even where the worktree undoes it.
- Each command that gets a share is given `SHUYI_CREW_JOBS`; `gates` alone
  reads it, so `checks` and `land` take theirs as before.
- Every command of a project now runs without the hand-off's mark. Without
  that, `land.checks` here would have run the installed `shuyi-crew`, which
  doesn't know the section.
- A `gates` in a landing takes its list from the main the item lands on
  (`SHUYI_CREW_JUDGED_BY`), as 0031 has it for all that judges an item.
- The hook of `docs/gates.md` also drops the variables git gives a hook: in
  a linked worktree they led a check's own git calls back to the clone.
- `deny`, `clippy` and `doctests` are skipped here where nothing they read
  changed; CI runs them on every pull request.

Notes for Nick: `shuyi-crew.ron` changes, so this pull request's merge is
yours.

Follow-ups: 0317 (a test of `land` that failed once on a loaded machine).
