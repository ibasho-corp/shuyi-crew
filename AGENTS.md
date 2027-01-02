# AGENTS.md

How to work on Shuyi Crew and Shuyi Studio. This applies to people and
coding agents alike; Claude Code reads it through `CLAUDE.md`. Read
[`README.md`](README.md) first.

The process is light on purpose: Shuyi Engine's habits that cost nothing
(tickets, one ticket = one branch = one PR, the licenses, fmt, clippy,
the tests, cargo-deny), and none of its heavy gates until one of this
repository's own tickets shows the need.

## Who decides what

- **Nick (owner)** decides the product: names, licenses, what goes
  public, who may contribute, which parked work starts. He does not
  review code and doesn't want technical questions.
- **The coding agent** decides everything technical.

**Main chat** is Nick's word for the conductor: the chat that runs a
course with the `conduct` skill.

## Rules

1. **One ticket = one branch = one PR**, worked from `tickets/open/`
   with the `work-ticket` skill. The PR moves the ticket to
   `tickets/done/`.
   **Finished tickets run their CI side by side: each is pushed and gets
   its pull request as soon as it is done, and only the merge keeps an
   order** (Nick, 2026-12-23; ticket 0211, `land.host_checks`).
   **`shuyi-crew land` merges a run's pull request once it is green and
   not a draft** (Nick, 2026-12-19; ticket 0132, `land.merge`). No agent
   merges one any other way, nor turns on GitHub's auto-merge. Nick
   merges only what `land` leaves to him: a change to `shuyi-crew.ron`,
   and a pull request of no run. A sign-off ticket waits for his yes,
   and a change to how Shuyi Studio looks always is one. A draft waits for
   what its `Waits on:` line names, and any pull request for an answer to
   each person's comment. An agent ends each comment it writes there with
   `<!-- shuyi-crew: agent -->`, as it posts from Nick's account.
2. **No unticketed work.** Found something else to do? Write a ticket
   (`write-ticket` skill). A standing rule Nick gives in chat is work
   too: it goes into the repository by a ticket, to a check, a hook, a
   mod or guarded text, in that order, and never only into an agent's
   memory (ticket 0135).
   **A release collects only its kind of change** (Nick, 2026-12-20;
   ticket 0164): polish and fixes ship in a patch release, features in a
   minor, breaking changes in a major, and there is no major until Nick
   declares 1.0. A ticket's `change` says its kind, and the ticket lint
   holds its milestone and each release ticket to it.
3. **Parked stays parked.** A ticket whose title starts with `Parked:`
   is not started until Nick unparks it.
   **The Claude desktop app comes first** (Nick, 2026-12-23; ticket
   0164): no Codex or Grok Build ticket is started or holds a release
   until Nick says so. What already works there stays, and removing it is
   his call.
4. **It knows no game and no engine.** No dependency on any crate of
   Shuyi Engine (`deny.toml` bans each by name), no parsing of
   `shuyi.ron`, of Rust or of asset files. A project is reached only
   through the commands its `shuyi-crew.ron` names
   ([`docs/shuyi-crew-ron.md`](docs/shuyi-crew-ron.md)), and their
   output. Two exceptions. Where `origin` is on `github.com`, Shuyi Crew
   reads a pull request itself, through `gh` (Nick, 2026-12-28; ticket
   0254). And in a project whose `shuyi-crew.ron` has a `tickets` section,
   `shuyi-crew tickets lint` reads its ticket files itself, only those, and
   looks up on GitHub which ticket numbers another project has; never code
   or game files (Nick, 2026-12-31; ticket 0271).
5. **Its state is its own.** Shuyi Crew keeps its state under
   `refs/shuyi-crew/*` and `<git common dir>/shuyi-crew/`, never under
   `refs/shuyi/*` or `<git common dir>/shuyi/`, which are Shuyi
   Engine's.
6. **Shuyi Studio fails open.** In a repository without a
   `shuyi-crew.ron`, every hook of the mod exits 0 and does nothing, so a
   broken mod can never stall a session on another project.
7. **The planner is pure.** `shuyi-crew-plan` has no I/O, no clock and no
   floats: it is `no_std`, CI builds it without `std`, and clippy and
   its `no_floats` test refuse a float (its crate docs).
8. **Ids.** This repository's tickets are `0001` and up. The tickets
   moved here from Shuyi Engine keep their 37xx numbers. An engine
   ticket is written `engine#NNNN`, the game's `game#NNNN`. An
   `engine#` id may be a blocker here; a `crew#` id is never one in the
   engine.
9. **Tests are the review.** Before pushing: `shuyi-crew gates`. It runs
   the `gates` list of `shuyi-crew.ron` (format, tickets, size, licenses,
   clippy, tests, doctests) on your share of the machine, skips what your
   change can't affect, and stops at the first failure
   ([`docs/gates.md`](docs/gates.md), ticket 0275); `shuyi-crew gates
   <name>` runs one of them. cargo-nextest is the test runner (`cargo
   install cargo-nextest --locked`). Its `tests` check, `cargo xtask
   test-touched`, runs the tests your change touches and says which
   (ticket 0231); CI runs the whole suite on every PR, on three systems,
   and builds the planner without `std`.
   Run it all yourself (`cargo nextest run --workspace`, about half an
   hour of CPU) only for a change whose reach you can't tell. Never
   weaken a gate to pass it.
   **A stress run needs Nick's yes in chat**: many copies of a test at
   once, or a busy loop beside one, runs at most 8 copies, and never
   while his own work needs the machine.
10. **CodeRabbit reviews only big PRs, once.** It is on its free
    open-source plan, and no paid plan replaces it: never usage-based
    pricing for any tool, and a paid plan, if one ever comes up, is
    flat per seat. The repository has under 10 stars, so CodeRabbit
    never reviews on its own, and it allows 1 review an hour here,
    counted apart from the engine's. Every push to an open PR, and
    every `@coderabbitai review`, `full review` or `resume`, uses one.
    - **Which PRs:** count only shipping code, additions + deletions:
      `crates/*/src/` and `xtask/src/` (without test modules),
      `.github/workflows/` and `deny.toml`. Tickets, docs, skills,
      tests, goldens, lockfiles and generated files don't count, as
      they are most of a PR's lines and least of its risk. A PR gets a
      review when that count is 300 or more, or 100 or more in code
      that writes git refs, pushes, merges or writes files under the
      git common dir (today `git.rs`, `refs.rs`, `ids.rs`, `land.rs`,
      `land/` and `store.rs` in `crates/shuyi-crew/src/`), where a bug
      corrupts state and the tests are weakest. A bug fix, a
      Dependabot PR, a chore, a docs-only change or a merge-only push
      never gets one below those counts. `cargo xtask tickets pr-ready`
      counts them, and says when a review is due (ticket 0132).
    - **How:** post `@coderabbitai review` once, after the PR's last
      planned push, with the checks green; no need to ask Nick. Never
      post `@coderabbitai resume`, and never ask again after a fix
      push. If CodeRabbit says the review limit was reached, leave it:
      no retry, no waiting on it. These comments are the one exception
      to the engine's rule 11 below.
    - **Its comments are advice, never a gate:** fix the real ones,
      answer a wrong one once with why, and write a ticket for one that
      belongs elsewhere.

### From Shuyi Engine, word for word

Shuyi Engine's rules 7, 11, 12 and 14 hold here as written there. Their
ADRs, tickets and decisions are the engine's
([`ibasho-corp/shuyi-engine`](https://github.com/ibasho-corp/shuyi-engine)).

7\. **Licenses.** The engine is MIT OR Apache-2.0. Ship only
   dependencies and assets under the permissive licenses in ADR-0002 §8:
   no GPL, LGPL, MPL or copyleft, nothing non-commercial, nothing that
   costs money. Watch default features that pull in denied code
   (ADR-0004 §7). Every non-crate asset goes in `THIRD_PARTY_ASSETS.md`
   once one exists.

11\. **Never write a bare `@word` on GitHub** (PR title or body, commit
    message, comment, release notes). GitHub turns it into a mention of
    that user. Put it in backticks or drop the `@`.

12\. **Never open a PR or an issue on another project** ([decision of 2026-11-10](https://github.com/ibasho-corp/shuyi-engine/blob/main/docs/decisions.md#2026-11-10-no-prs-or-issues-on-other-projects)).
    A bug in a dependency is fixed or worked around here, in this
    repository, and stays so until a release of the dependency fixes it
    on its own. No ticket plans a PR or an issue upstream, or waits on
    one.

14\. **A fixed problem stays fixed** (ticket 3574). A fix covers the
    problem's whole class (every writer, thread, test or path of its
    kind), not the one instance that failed, and leaves a guard that
    fails when it comes back: a test, a `cargo xtask` check, a lint.
    A sentence in a skill or the notes is not a guard. A fixed bug's
    completion notes name it on a `Guard:` line, which the ticket lint
    asks for (the `work-ticket` skill, §3 and §5). A bug that was fixed
    before names the ticket whose fix didn't hold (`write-ticket`).

## Environment

- Nick's machine: Windows 11, Rust with the **GNU** host toolchain; no
  MSVC. Never require MSVC locally.
- The pinned Rust (`rust-toolchain.toml`) is Shuyi Engine's, and moves
  when the engine's does.
- Git remote: `https://github.com/ibasho-corp/shuyi-crew` (public).
- Run Shuyi Crew as plain `shuyi-crew <args>`, the one Shuyi Studio
  installs (ticket 0115). Here, `shuyi-crew.ron` names this checkout's
  own build (`crew`), so the installed program hands each call to the
  worktree's build and each worktree runs the code it is changing. When
  it says the build is missing or older than its sources, run what it
  names (`cargo xtask crew`).
