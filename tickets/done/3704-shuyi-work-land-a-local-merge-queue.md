---
id: "3704"
title: "shuyi-crew land is a local merge queue: rebase, renumber what was taken, regenerate, re-bless mechanical goldens and run the item's checks through the commands the project names, then merge"
type: feature
milestone: First release
tier: 2
model: opus-5.5 / gpt-6.1-sol
effort: high
status: done
blocked_by: ["3703", "engine#3758"]
nick_input: none
completed: 2026-12-13
---

# 3704 — The local merge queue

> Moved from Shuyi Engine on 2026-12-12 (engine ticket 3758). `shuyi work`
> reads `shuyi-crew`; `crates/work` reads `crates/shuyi-crew-plan`; an
> engine ticket is `engine#NNNN`. In the text below, a bare id that is
> neither a moved 37xx ticket nor one of this repository's is the
> engine's, and so is an `ADR-NNNN`.

## Context

Nick's answers of 2026-11-28 (`docs/decisions.md`, *the north star*),
as amended on 2026-12-02 (*the studio's layers serve the engine too,
and sessions talk while they work*), shape this ticket, and where its
text below says otherwise they win:

- **The studio is for games first, and its layers serve the engine
  too** (amended 2026-12-02). It is for every game made with Shuyi, and
  Nick tries it first on Visions of Shuyi's work; where a game's need and
  the engine's pull apart, the game's wins. The decision lists which
  layers serve the engine's own tickets.
- **Harnesses first, at tier 2.** It rides on the agent tools people
  already use (Claude Code, Codex, Cursor), through skills, MCP, and
  plugins and mods that change the harness's own UI and behaviour
  (3721). A Shuyi app of our own, Shuyi Studio (a working name), is the
  tier 3 north star (3718).
- **Four control levels:** `engineer`, `designer`, `director` (approves
  the vision at milestones, not each feel choice) and `one-shot`.
- **The floor**, at every level: money, accounts, publishing, licenses,
  and anything that leaves the machine (an upload, a push, a message).
- **Rule 1 holds per worker:** each worker works one ticket or item, one
  branch, one PR; one chat may conduct several at once, up to the
  user's agent count.
- **No token budget to ask about:** the runs use Nick's subscription.

Today each PR goes green against its own snapshot of `main`; pinned
goldens and versions are re-blessed by hand after each merge of `main`
(158 of 478 PRs had one). A queue that lands one item at a time, tests
the result and does the mechanical fixes itself removes that work. The
core's determinism makes the fixes mechanical when the only conflict is
a pinned value. Golden replays are the semantic-conflict check: two items
that pass alone but move a replay together have interacted.

**Either order with 3752:** if 3752 is done, `land` writes its
`landed { item, pr, commit, title }` event when it merges, and no event
of its own for the same fact; if not, nothing to do (3752 adds that
event to `land`).

## Nick input

None.

## Scope

**In:**
- `shuyi-crew land <item>`: one lander at a time (the engine: the shared
  ref `refs/shuyi-crew/land`, taken by compare-and-swap with Shuyi
  Crew's own ref helper (3703's), so landers in two clones exclude each
  other; a game: `land.lock` in the store, since it lands on its local `main`;
  ADR-0187 §1), the lock held until the item is on `main` (the
  engine: its PR merged; a game: its local merge), so the next item
  rebases on a `main` that has it. Before the engine's push, a failed
  step or a stop releases it at once (a retry takes it again). After
  the push, nothing releases it but the PR's merge or close, so a late
  merge never bypasses the queue;
  rebase on `origin/main` (the engine) or on local `main` (a game, with
  or without a remote); then the project's own steps, each a command
  its `shuyi-crew.ron` names (`land: (renumber, regenerate, bless,
  checks)`), run in order, each one's exit code read and its output
  kept: `renumber` renumbers an id, a version or an ADR number that
  `main` took without a reservation, and its links (for the engine:
  its ADR numbers, and the contract and pack `VERSION` with its
  `versions.json` line, ADR-0150); `regenerate` rewrites what the
  project generates; `bless` re-blesses its mechanical goldens and
  re-runs the check of each semantic set the item touches (ADR-0187
  §3); `checks` runs the item's checks. Shuyi Crew knows none of these
  files (`AGENTS.md`, rule 4); then push for the PR (the
  engine, whose profile counts a PR's push as approved, ADR-0187 §6),
  a game merges into its local `main` and releases the lock. Pushing a
  game's `main` to its remote is a separate step, only with a floor
  answer recorded in the journal; a push that fails leaves local `main`
  as it is, and the queue goes on from it. A step that fails (a moved
  replay, say) fails the item with the step's output.
- `land: (renumber, regenerate, bless, checks)` in `shuyi-crew.ron`'s
  schema and its docs page, each optional: a project that names none
  rebases, runs `commands.checks` and lands.
- The engine's half: its commands for `renumber`, `regenerate` and
  `bless` (which leave the text its adr-index bot writes on `main`,
  ADR-0182, to the bot) are asked of the engine as a request
  (Shuyi Engine's `AGENTS.md`, *Sibling repositories*) when 0002 plans the engine.
- Journal events for each step.
- **Either order with 3739:** if 3739 is done, write the land lock's
  model in its harness and list its invariants in *Tests required*:
  one lander between rebase and push, the lock released only by its
  holder, a crashed lander's lock recoverable, a stacked item never
  before its base. If not, nothing to do (3739 writes it). Either way,
  state the stale-lock rule: when a crashed holder's lock may be taken,
  and by whom (ticket 2925's report, §5, found it unstated).

**Out (do not do):**
- GitHub's merge queue (a repository setting: Nick's call, not this
  ticket's).
- Testing two items together before either lands: a follow-up once
  single landing holds.

**Estimated size:** about 1,400 lines (code 650, tests 550, docs 200).

**Split:** past 1,000 lines, split off the renumbering into a new ticket.

## Implementation steps

1. The lock and the step list as a pure function in `shuyi-crew-plan`
   (`land_steps(item, main, land) -> Vec<Step>`), run by `shuyi-crew`.
2. The `land` commands: the schema, its docs page, and running each.
3. Checks and the push or merge.
4. Docs.

## Acceptance criteria

- [x] In a repository whose `shuyi-crew.ron` names a `renumber` that
      bumps a version file of its own, two items that each bump it,
      landed one after the other, get `main`'s version plus one and
      plus two, and its `checks` pass after each.
- [x] An item that doesn't bump it lands with the version unchanged.
- [x] A golden that conflicts is re-blessed by the `bless` command and
      committed with a journal event.
- [x] A moved golden replay fails the landing with the replay diff
      (the fixture's `bless` command's output).
- [x] Two landers at once, in one clone or in two: the second waits for
      the lock, and starts only after the first item is on `main`.
- [x] A landing that fails (a moved replay) releases the lock, and the
      next item lands.
- [x] A game lands on local `main`, remote or not; its push waits for a
      floor answer, and a failed push doesn't stop the next landing,
      which rebases on local `main`.
- [x] An engine landing that fails or is stopped after its push keeps
      the lock until its PR merges or closes.
- [x] `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`,
      `cargo test --workspace` and `cargo deny check` pass.

*(On the move from the engine: its criteria for the engine's book, skill
pack and guides were dropped, as Shuyi Crew has none of them, and its
`run-gates` line became Shuyi Crew's checks.)*

## Tests required

- Unit: `land_steps` for each case.
- Integration: a temporary repository with a golden, a version file
  and a `shuyi-crew.ron` of its own (never the engine's `VERSION`);
  each acceptance case.

## Completion notes

`shuyi-crew land <item>` lands one item at a time. The planner's
`land_steps(item, main, &land)` (`shuyi-crew-plan`, pure) lists the
steps: take the land lock; rebase on `origin/main`, fetched (a project
landing by pull request), or on the local `main` (a game, remote or
not); the project's `land.renumber`, `land.regenerate`, `land.bless`,
each when named, what each rewrites committed on the branch; then
`land.checks`, or each of `commands.checks`; then the push for the pull
request, the lock kept, or a fast-forward of the local `main` and the
lock let go of. `releases_on_failure` says a failure or a stop lets go
at once before the push and never after it, and `verdict` is the
stale-lock rule, both unit-tested case by case. The program
(`crates/shuyi-crew/src/land.rs`) runs each step, reads each command's
exit code, keeps its output in `<git common dir>/shuyi-crew/land/<item>/`
and repeats its last 40 lines in a failure, puts the branch back where
it was on a failure, and journals every step (`land-lock`, `land-step`).
The lock is `refs/shuyi-crew/land` on `origin`, taken by
compare-and-swap with 3703's ref helper, for a pull request, and
`land.lock` in the store, locked by the system, for a local `main`.
`docs/land.md` is the page; `docs/shuyi-crew-ron.md` has the `land`
schema; the engine's profile lands `to: PullRequest`.

The stale-lock rule (`docs/land.md`): `land.lock` is let go of by the
system when its lander's process ends. The ref, pushed, is freed by any
lander once its pull request merged (`origin`'s `main` has the pushed
commit, or its tree since the rebase's base) or closed (the branch gone
from `origin`); only its own item on its own branch takes it over before
that. The ref, taken before its push, is freed by a lander on its
holder's machine once the holder's process (its id and start time) is
gone; across machines, by hand with `land --break`, which refuses a
pushed lock.

Deviations, each minimal:

- `land` has three fields the ticket's `(renumber, regenerate, bless,
  checks)` doesn't name: `to` (`LocalMain` or `PullRequest`) and `main`,
  since the program must know which lock and which `main` without
  knowing the project, and `mechanical`, which says which of a rebase's
  conflicted paths the steps write again. Without it a conflicting
  golden can't be told from a conflicting source file without parsing
  the project's files (rule 4); with it, such a conflict is taken from
  `main` and re-blessed (criterion 3). The commands get `{item}`,
  `{onto}`, `{fork}`, `{before}` and `{jobs}`, which a renumber needs to
  tell whether the item took a number and which one `main` is at.
- "A floor answer recorded in the journal" had nothing to record it:
  `shuyi-crew floor push-main <yes|no>` writes a `floor` event, and
  `shuyi-crew push-main` pushes once per `yes`: it reserves the yes
  (a `push-main` event `started`, under the journal's lock) before git
  runs, pushes that commit, and journals how it ended.
- A stop is Ctrl-C, caught with the `ctrlc` crate (MIT OR Apache-2.0):
  the step's command ends, and the landing lets go as a failure does.
- Not split, though past 1,000 lines (about 3,200 with the tests and
  docs; the estimate was 1,400): renumbering is one command in the
  step list, about 40 lines, so splitting it off would not have brought
  the rest under. The size is the lock, the rebase with its conflicts,
  the push and the integration fixture.
- `land` writes no `finish` event: the worker's `journal finish` stays
  the worker's, and 3752 adds `landed`.
- The integration fixture's steps are this test binary itself
  (`--ignored --exact fixture_<step>`), so it runs on every platform
  without a shell script.

3739 and 3752 aren't done: nothing to do for either (3739 writes the
lock's model; 3752 adds `landed` to `land`). The engine's half is not
asked yet: its `renumber`, `regenerate` and `bless` are requested of the
engine as a ticket there when the engine is planned with Shuyi Crew, as
the ticket says; `docs/land.md`, *Shuyi Engine's half*, says what to
ask. A pull request closed with its branch kept holds the lock until
the branch is deleted, since Shuyi Crew reads no pull request: 0011.

After review: the pull request's push writes the branch and the lock's
pushed record in one atomic push, so no lander sees one without the
other, and a push that reports a failure but reached `origin` keeps its
lock (the release leases on the record before it). Taking over one's
own pushed lock is a compare-and-swap first. A landing that never took
the lock changes nothing; a failed one removes the untracked files its
steps left. The wait's deadline holds before every retry, each attempt
keeps its own logs, and a journal write after publication only warns.

Follow-ups: 0011.
