---
id: "3704"
title: "shuyi-crew land is a local merge queue: rebase, renumber what was taken, regenerate, re-bless mechanical goldens and run the item's checks through the commands the project names, then merge"
type: feature
milestone: First release
tier: 2
model: opus-5.5 / gpt-6.1-sol
effort: high
status: todo
blocked_by: ["3703", "engine#3758"]
nick_input: none
completed:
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

Amended on 2026-12-13 after "Unhobbling agent harnesses" (claude.dev
blog, 2026-12-08), against its harness-audit doc. An engine lock is
held through CI and review, which can take hours, and a `land` that
blocks on it runs inside an agent's tool call far past any harness's
tool-call limit: the harness kills the call, the agent runs it again,
and that is a poll loop (H3, fire-then-poll). A refused game push in a
hands-off or overnight run (3732, 3751) asks for an approval nobody
can give until morning, and nothing said that it isn't a failure (H3).
And nothing said what a second `land <item>` does after a lander
crashed mid-way, which a restarted conductor (3708) or a retry (3732)
would run: it would wait on its own lock or redo a renumber or a push
(H4, a start that isn't safe to repeat). So `land` returns at once
when the lock is held, a held push says what happens next, and a
landing is keyed by item and resumes.
A third pass the same day, against Anthropic's shared skills
(`anthropics/skills`, commit c82f95b: `claude-api/shared/harness-audit.md`
H3's last row, a guardrail that rests on the model;
`claude-api/shared/prompt-audit.md` 1d, unenforced instructions;
`claude-api/shared/evals/eval-audit.md` §4, cheat-resistant checks),
found that `shuyi-crew` reads `shuyi-crew.ron` from the current folder,
which for `land` is the item's own worktree and branch. The item being
judged supplies the `checks` that judge it: a branch that sets `checks:
["true"]` would pass a game's local landing, which has no PR review.
Only rule 9's prose ("never weaken a gate") stops it. So `land` reads
the project's config from the commit it lands onto.

**Either order with 3712:** if 3712 is done, the game push guard below,
and the sign-off on a `shuyi-crew.ron` change, accept only an answer
whose `via` is a user surface (3712's list, from Nick's answer); if
not, both fail closed: no recorded answer unlocks them, the push stays
held and the item unmerged, and the held message says the user pushes
or merges by hand; 3712 then adds the `via` check here that lets a
user-surface answer unlock them. An answer an agent wrote never unlocks
a push.

**Either order with 3752:** if 3752 is done, `land` writes its
`landed { item, pr, commit, title }` event when it merges, and no event
of its own for the same fact; an open `land-queued` is one of 3752's
implied waits on the item it is behind, and 3752's addressing and wake
carry `land-released` (below) to the runs queued behind the item as
they carry `landed`; if not, the queue works without them (a queued
run is told to run `land` again, below), and 3752 adds all three.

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
- **`land` never blocks on the lock.** When another item holds it,
  `land <item>` returns at once with an exit code distinct from a
  failure, writes `land-queued { item, behind, pr }`, and prints the
  holder, its PR and what frees it: the holder's `landed` event, or its
  `land-released` (below), which reaches the queued run through 3752's
  addressing and wake. An engine PR merges on GitHub, and a clone sees
  that only when something fetches (3752's *Out*: nothing of Shuyi
  Crew's fetches on a timer; `land` fetches `origin` before its
  rebase), so for the engine the message says the merge's wake comes at
  the clone's first `shuyi work` call (a `land` among them) after a
  fetch shows the merge on `origin/main`, since that call writes
  3752's `landed` and a fetch alone writes nothing, and that `land` run
  again after the PR merges fetches and lands. Where 3752 is not done yet, or lists the run as
  `unreachable`, the message says to run `land` again after that PR
  merges or closes and that `status` shows it, and promises no
  notification. The held-lock message names no way to take the lock
  except the stale-lock rule below. A `land-queued` is not a failed
  `land`, and 3732's retry bound doesn't count it.
- **A lock released without a merge says so.** Whatever releases the
  lock with the item not on `main` (a failed step, a stop, the holder's
  PR closed unmerged, the stale-lock rule) writes `land-released { item,
  pr, why }` in the same step. It reaches each run of the same clone
  with an open `land-queued` behind that item as `landed` does (3752's
  addressing and wake, when done), and its line says to run `land`
  again. The event stays in the releaser's clone (journals are per
  clone, 3752's and 0020's *Out*), so when the engine lock's holder is
  another clone's (its attempt id, below, is in no `land` event of this
  clone's journal), the held-lock message promises a wake only for the
  merge (3752's `landed`, which a clone's first `shuyi work` call
  writes once a fetch shows it the merge on `origin/main`, above) and
  says to run `land` again if the holder's PR closes or its landing
  fails. A closed PR is seen only by the next `land` or `status` call
  that reads the holder's PR, which releases the lock and writes the
  event; nothing watches GitHub for it (*Out*), so until such a call
  the lock stays held and no queued run is woken, and the held-lock
  message says so. A queued `land` run again after that takes the lock.
- **A landing is keyed by item and resumes.** The lock names its
  holder's attempt: the engine ref's commit, or `land.lock`, records the
  item and an attempt id `land` draws when it takes the lock, which its
  `land` event also records. A holder is this clone's only when this
  clone's journal has a `land` with that attempt id, never because it
  has some `land` of the item (an earlier attempt here at the same item
  doesn't make another clone's lock its own). A lock held for the same
  item by an attempt of this clone's is the run's own, and `land <item>`
  resumes it; one held by another clone's attempt queues it like any
  other holder. Only a dead attempt is resumed: a lander holds an OS
  lock on `land-<attempt>.lock` in the store from taking the land lock
  to its exit, which the OS frees when its process dies, and a resume
  takes that lock without waiting first, so of two `land <item>` calls
  in one clone one resumes and the other returns `land-queued` behind
  its own item's live attempt. Steps already
  journaled as done for the branch's current head are skipped, and the
  landing goes on from the last step event. A crash between a step's
  side effect and its event is read from git, not the journal: each
  commit `land` makes carries a `Shuyi-Crew-Land: <attempt> <step>`
  trailer, and a step whose commit is on the branch is done; the push
  is done when `git ls-remote origin` shows the branch at the local
  head, and a game's merge when local `main` contains the item's head.
  The resume writes the missing event and goes on, so a re-run after a
  crash makes no second renumber commit and no second push.
- **A held push says what happens next.** A game's push with no floor
  answer returns at once with: it leaves the machine, so it needs the
  user's floor answer Q<n> (posted, listed by `status`); the item is on
  local `main`; carry on with the next item; the push runs when Q<n>
  is answered. A held push is neither a failed `land` nor counted
  toward 3732's bound.
- **The target's config judges the item.** `land` reads `shuyi-crew.ron`
  from the commit it lands onto (`git show <target>:shuyi-crew.ron`),
  never from the item's branch, and its output says so. When the item's
  diff touches `shuyi-crew.ron`, `land`'s output names it; in a profile
  with no PR review (a game's local landing), such an item is held for
  the user's sign-off, a floor-style answer under 3712's `via` rule
  (failing closed until 3712, above), before it merges. `land` checks
  this before it takes the lock and, held, takes none, so the queue
  goes on while the user is away; signed off, `land` run again lands it
  from a fresh rebase and its checks like any item. A sign-off covers
  the item's patch by 3732's patch identity (computed here as 3732
  defines it if 3732 isn't done, and reused by 3732), never its head:
  `land`'s own rebase that leaves the patch unchanged keeps it, and any
  change to the patch asks again.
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
- An observer that sees a holder's PR closed unmerged with no `land` or
  `status` call: a documented limit. No timer of Shuyi Crew's reads
  GitHub (ADR-0187 §8, as 3752's *Out*), so the lock stays held until
  such a call.
- A `land-released` that reaches a run queued in another clone: events
  stay per clone; that run runs `land` again, as its message says.

**Estimated size:** about 1,400 lines (code 650, tests 550, docs 200).

**Split:** past 1,000 lines, split off the renumbering into a new ticket.

## Implementation steps

1. The lock and the step list as a pure function in `shuyi-crew-plan`
   (`land_steps(item, main, land) -> Vec<Step>`), run by `shuyi-crew`.
2. The `land` commands: the schema, its docs page, and running each.
3. Checks and the push or merge.
4. Docs.

## Acceptance criteria

- [ ] In a repository whose `shuyi-crew.ron` names a `renumber` that
      bumps a version file of its own, two items that each bump it,
      landed one after the other, get `main`'s version plus one and
      plus two, and its `checks` pass after each.
- [ ] An item that doesn't bump it lands with the version unchanged.
- [ ] A golden that conflicts is re-blessed by the `bless` command and
      committed with a journal event.
- [ ] A moved golden replay fails the landing with the replay diff
      (the fixture's `bless` command's output).
- [ ] Two landers at once, in one clone or in two: the second returns
      within a second with `land-queued`, naming the holder's PR, and
      lands only after the first item is on `main`: woken by the
      holder's `landed` where 3752 is done, and otherwise by running
      `land` again, as its message says.
- [ ] A holder that fails before its push, and one whose PR closes
      unmerged: each writes `land-released` (the closed PR's at the next
      `land` or `status` call, and nothing before one; the queued run
      woken by it where 3752 is done), and the queued run's `land`, run
      again, takes the lock and lands.
- [ ] A run queued in clone B behind a holder in clone A that fails
      before its push: B's held-lock message promised no wake for a
      release and said the merge's wake comes at B's first `shuyi work`
      call after a fetch shows the merge (a fetch alone writes no
      `landed`), B's
      journal has no `land-released`, and B's `land`, run again, takes
      the lock and lands.
- [ ] Clone B failed a `land` of X earlier, and clone A now holds the
      lock for X: B's `land Y` is queued with a message that promises
      only the merge's wake and says to run `land` again, and B's `land
      X` is queued too, not resumed.
- [ ] A lander killed after `renumber`, and again after its push, then
      run again: no second renumber commit, no second push, and one
      `landed` event; the same when each kill falls after the side
      effect (the `renumber` commit, the push, a game's merge) but
      before its journal event.
- [ ] Two `land X` calls at once in one clone, while X's attempt is
      this clone's and its lander is alive: one resumes and the other
      returns `land-queued`; with that lander killed, `land X` resumes.
- [ ] A landing that fails (a moved replay) releases the lock, and the
      next item lands.
- [ ] A game lands on local `main`, remote or not; its push is held
      until a floor answer, returning at once with the held-push
      message, and neither a held nor a failed push stops the next
      landing, which rebases on local `main`.
- [ ] A fixture branch that sets its `checks` to always pass and breaks
      a test is refused by `land`, and the refusal names the target's
      checks as the ones that ran; in a game profile, an item that
      changes `shuyi-crew.ron` is held for the user's sign-off without
      taking the lock, another item lands meanwhile, and once signed off
      it lands from a fresh rebase; a rebase that leaves its patch
      unchanged keeps the sign-off, and a change to the patch asks
      again.
- [ ] A game push with a floor answer whose `via` is not a user surface
      stays held. Where 3712 is not done, a game push with any floor
      answer in the journal stays held, and so does an item that
      changes `shuyi-crew.ron`, whatever answer it has.
- [ ] An engine landing that fails or is stopped after its push keeps
      the lock until its PR merges or closes.
- [ ] `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`,
      `cargo test --workspace` and `cargo deny check` pass.

*(On the move from the engine: its criteria for the engine's book, skill
pack and guides were dropped, as Shuyi Crew has none of them, and its
`run-gates` line became Shuyi Crew's checks.)*

## Tests required

- Unit: `land_steps` for each case; the config read from the target
  commit.
- Integration: a temporary repository with a golden, a version file
  and a `shuyi-crew.ron` of its own (never the engine's `VERSION`);
  each acceptance case.

## Completion notes
