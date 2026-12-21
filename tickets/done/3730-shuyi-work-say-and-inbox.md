---
id: "3730"
title: "shuyi work say, reply and inbox: a run announces the resources it starts on and why, each run on the same resources hears it and answers, and an unanswered concern holds the commit"
type: feature
milestone: "Engine: studio"
tier: 2
model: opus-5.5 / gpt-6.1-sol
effort: high
status: done
blocked_by: ["3703"]
nick_input: none
completed: 2026-12-21
---

# 3730 — Runs talk while they work: `say`, `reply`, `inbox`

> Moved from Shuyi Engine on 2026-12-12 (engine ticket 3758). `shuyi work`
> reads `shuyi-crew`; `crates/work` reads `crates/shuyi-crew-plan`; an
> engine ticket is `engine#NNNN`. In the text below, a bare id that is
> neither a moved 37xx ticket nor one of this repository's is the
> engine's, and so is an `ADR-NNNN`.

## Context

Nick, 2026-12-02 (`docs/decisions.md`, *the studio's layers serve the
engine too, and sessions talk while they work*): two tickets that
"supposedly" have no blockers start at once, then turn out to share an
area. Today that shows up at the merge or in a later retro, as a
conflict, duplicated work or two ways of doing one thing. He wants a
session to broadcast "I'm working on this file now for this reason",
and a concerned session to answer "I'm also on it" or "tell me early
what you decide", with the line open during the work. It is for the
engine's tickets and every game's items (the same decision: the
studio's layers serve the engine too).

What exists, checked 2026-12-02 (the decision lists it): each harness
has messaging of its own (Claude Code's `SendMessage` and agent teams'
mailbox, Codex's `codex queue`), and none crosses harnesses or knows
which files a session is on. MCP Agent Mail has inboxes and advisory
file leases, as a server of its own (ADR-0187 §8 rejects one for live
state). So the channel is part of the journal 3703 builds, addressed by
the same resources the claims use (ADR-0187 §3), and each harness only
delivers it (3731).

The prediction (3568's score, 3570's doubts, the planner's
`InferredExclusive` and `Soft` edges, ADR-0187 §2) catches an overlap
before a run starts; this catches the one it missed, while both runs
can change course. A missed overlap is evidence for the conflict
weights (3599, 3941).

**From 3729 (done):** the `work-ticket` skill's §2 *Tell the other
sessions* and §3 *Keep the other sessions told* carry the protocol
through the harness's own messaging (`ListAgents` and `SendMessage` in
Claude Code; `codex queue` to a known session in Codex, whose 0.173 has
no session list without a terminal). Since 2026-12-15 (`docs/decisions.md`) that step is copied here
(0065) and then vended by `shuyi-crew announce` (0066), which carries
sessions that have no run or journal; this ticket is the
journal-backed channel `announce` sends through once it exists. The
protocol stays unchanged by this ticket: its message kinds (me too,
tell me, concern) and the `Coordinated:` line stay the engine's, the
`Waits on: #N` line and the wake are `engine#3760`'s, and the `waits`
reply kind is `engine#3769`'s. `shuyi work say`, `reply` and `inbox`
keep its message shapes (`[shuyi-intent]`, `[shuyi-reply]`, the
`Coordinated:` line), so a session the engine's skill guides and one
Shuyi Crew guides read each other, with the harness's own messaging
only as the push 3731 describes. The engine's skill may point at them
in a step opening "If Shuyi Crew is installed," (ADR-0210): that is
filed as a request in the engine (its `AGENTS.md`, *Sibling
repositories*) when this ticket needs it.

**Amended on 2026-12-13** after "Unhobbling agent harnesses" (claude.dev
blog, 2026-12-08). The article found that a narrow messaging tool set a
ceiling, while a shared store plus git let agents build the notes and
hand-offs they needed, faster and on fewer tokens. So
the typed kinds below stay only where code acts on them (the commit
guard, the planner's edge, `choice` routing, conflict evidence, and the
engine's message shapes), and beside them sit a free-form `note`, a
filtered read of the journal, and size limits sized to a real
explanation. A run's first `claim` event is its start signal, so no
second event records the same fact. And the skill asks a session to read
its inbox when there is mail, not at every step: the piggyback, 3731's
hooks and the commit guard already say when there is.
A second pass the same day, against the post's harness-audit and
prompt-audit docs, narrowed this. The user doubts that a model finds
implicit cross-dependencies unaided, and these messages are how runs
find them, so no further coordination cut is made here (or in 3731 or
3752) until that doubt is answered: a note never assigns work (Nick's
decision of 2026-12-02 makes peer messages advice, never instructions;
work is assigned only by `plan` and the conductor), and an overlap is
answered before the next commit again, as Nick's "tell me early what
you decide" asks. The coordination facts code acts on are computed,
not left to an agent's choice of kind: a claim that crosses into
another run's resource outside a predicted footprint is an `overlap`
whether or not anyone replies, and a watcher `conflict` reaches both
runs. A cut `inbox` no longer marks unread what it never printed (H4,
truncation that drops data). And this ticket's wording on intents now
matches 3731's `say --auto`.
A third pass the same day, against Anthropic's shared skills
(`anthropics/skills`, commit c82f95b: `claude-api/SKILL.md` on
mid-conversation system messages and the operator channel,
`claude-api/shared/managed-agents-events.md` on system context sent
mid-session, `claude-api/shared/prompt-audit.md` group 4 on user text
against harness text, and `claude-api/shared/harness-audit.md` H3's
reminder row), found that the conduct-skill row this ticket and 3708
both planned, "the conductor hands each worker its unread lines", let a
peer's free text reach a worker as its lead's instructions, around
3731's pointer-only rule. The row now sends a pointer stated as a fact.

**Either order with 3705:** if 3705 is done, `status` gains the
reader's unread count and its open threads, each a ref; if not, nothing
to do (3705 shows them).

**Either order with `engine#3755`:** if `engine#3755` is done, add a
`fix { key, owner, state }` event for each claim, `wontfix` and release
of `cargo xtask fix`, read through a command the engine's
`shuyi-crew.ron` names (asked of the engine as a request if it has
none). It names no resource, so it is addressed to every live run that
3754's filter keeps; if not, nothing to do: the engine never writes
this journal, so the event waits for a Crew ticket after it.

**Either order with 0084:** if 0084 is done, add a `fix { key, check,
owner, state }` event for each claim and release of `shuyi-crew fix`,
addressed to every live run and to every run that starts while the
claim is open: a claim is a standing fact, so a run that starts later
reads it in its inbox too. If not, nothing to do: 0084 adds it.

**From 3754 (done):** the addressing below, for every event `fix`
included, leaves out the runs `peers::eligible` leaves out (another
repository not listed in `shuyi.peers.repository`, an item done on
`main`), and reads that setting for the repositories it may reach. The
rule is `peers::eligible` in `crates/xtask/src/tickets/peers.rs`, with
the file-local types and helpers it calls: pure, and calling nothing of
xtask outside that file. The file's `run`, `git`, `read_repository` and
`read_prs` are the command's I/O (`crate::api::Runner`,
`crate::ids::repo_of`), not the rule: this ticket ports the rule into its
own code, wherever that lives (Shuyi Crew after 3758), and the engine's
`cargo xtask tickets peers` keeps its own copy, as no engine gate may run
a Crew binary. Since 0066 the port exists: `shuyi_crew::announce`
(`queries` and `eligible`, pure), its project half the project's
`commands.sessions` and its key `shuyi-crew.peers.repository`; this
ticket's addressing calls it rather than porting the rule again.

**From 3721 (done)** (`docs/research/3721-harness-plugins.md`, §6
item 8): a user's reply from Shuyi Studio's pane would have no actor,
since "a run speaks only for itself" (Scope) and the user is no run.
So the pane never replies for the user. 0046 (done) draws each open
thread on its map from `threads`, and no button: Nick dropped the
thread buttons in his review (2026-12-17), and opening a run's session
by clicking its worker on the map is 0081's research. This ticket asks
the pane for nothing: the threads appear once `threads` is non-empty. **Either order with 0045:** if 0045 is done, fill its
pane snapshot's `threads` (each pair of runs and its unread count) from
the read marks; if not, nothing to do (0045 reads them).

**Either order with 0028:** if 0028 is done, every free-text field this
ticket writes calls its credential check: `say --why`, `reply --why`,
`choice --what`, `agree --shape` and `post`'s note text; if not, 0028
adds the call to each.

**Either order with 3708:** if 3708 is done, add rows to the `conduct`
skill's journal-event table: an `overlap` and an `agree` pause nothing
and order nothing (a watcher `conflict` still pauses, by 3708's row);
at its next step the conductor sends a worker with unread events only a
one-line pointer stated as a fact (the count, refs and kinds of the new
events, then `shuyi work inbox`), never a peer's text and never worded
as an order, as 3731's hooks do; a landed blocker or a changed
footprint is likewise sent as a statement of what happened, and the
worker's own ticket stays its brief; if not, nothing to do (3708 writes
those rows).

**Amended on 2026-12-15** after Nick's merge-order note (Nick,
2026-12-15: "features --> why should this matter? if the CI is green,
I merge what I want"): an order between two items is kept only where
one fixes the other's failure (0052). So an `agree` no longer writes a
`Discovered` edge: it records who builds the shared piece, and the
hand-over moves that ownership; an order comes only from 0052's `agree
--fixes E<n>`, which names a recorded failure of the non-owner. And an
`overlap` with no `agree`, typed or synthesized, no longer pauses the
later run: both runs hear it and answer it, and a `concern` still holds
the commit (that is hearing, not order). The overlap evidence for the
conflict weights is unchanged.

**Either order with 0133:** if 0133 is done and built its journal
fallback (a `[shuyi-intent]` event addressed to a peer's item, for a
harness whose sub-agent can't message a sibling), `say` replaces it:
`announce` writes the intent as a `say`, and the fallback's event is
read as one; if 0133 found the harness's own send or isn't done,
nothing to do (0133 uses `say` when it starts after this).

## Nick input

None.

## Scope

**Touches:** `crates/shuyi-crew/src/store.rs`, `crates/shuyi-crew/schemas/journal-event.v1.json`, `crates/shuyi-crew/src/work.rs`, `crates/shuyi-crew/src/address.rs`, `crates/shuyi-crew/src/claim.rs`, `crates/shuyi-crew/src/live.rs`, `crates/shuyi-crew/src/charter.rs`, `crates/shuyi-crew/src/main.rs`, `crates/shuyi-crew/src/lib.rs`, `docs/messages.md`, `docs/live-state.md`, `.claude/skills/work-ticket/SKILL.md`, `studio/skills/conduct/references/worker-brief.md`, `crates/shuyi-crew/tests/work.rs`

**In:**
- **Journal events** (3703's schema, in `crates/shuyi-crew`, a new
  minor version):
  - `intent { run, resources, paths, why }`: a run is starting on these;
  - `reply { to: E<n>, run, kind, resources, why }`, `kind` one of
    `overlap` (me too), `tell_me` (send me your choice), `concern`,
    `ack`; `resources` is the part of the intent's resources the reply
    is about, all of them when not given;
  - `choice { run, resources, what, thread: E<n> }`: a run's decision on
    a resource, sent to those who asked `tell_me`;
  - `agree { thread: E<n>, owner: run, shape }`: who builds the shared
    piece, and its shape (a signature, a file, a name);
  - `note { run, resources, re: E<n>?, tags, text }`: anything else a
    run wants others to read (progress, a hand-off, a non-blocking
    problem), free text, with tags in the run's own words. No code acts
    on a note's tags: a blocking problem is 3708's typed `problem`
    event, never a note. A note never assigns work: work is assigned
    only by `plan` and the conductor, and 3731's advice-only framing
    covers notes as it covers every peer message.
  A run is a live claim (3703's: for an engine ticket, the engine's
  claim of `engine#3572` where an engine command reads it, as 3703 says;
  `claims.ron` for a game's item): its item id and branch. `why`,
  `what`, `shape` and `text` are at most 2,048 bytes each: a sanity
  limit sized to a real explanation, not a budget to squeeze into.
- **Addressing is computed, never chosen.** An event reaches every other
  live run whose claims, predicted footprint (3567's for a ticket, read
  through the footprint command `shuyi-crew.ron` names; `engine#3711`'s
  for a game's item, as 3703 maps paths) or open intents share one of
  its resources; `--to <run>` adds one by hand. A run's first `claim`
  event on a resource (3703's, written by `claim --staged`) counts as
  its start on that resource for addressing, with the item's id and
  title as its why. A `note` with no resources reaches only its `--to`
  runs and the conductor (`main`); every note stays readable to any run
  through `journal`. A watcher's `conflict` and `cleared` events (3703)
  name branches, not resources, so they are addressed to the live runs
  of their branch `a` and branch `b` (a base pair reaches its one run),
  with the paths and the other run's item. A synthesized `overlap`
  (below) is addressed to both runs of its pair, or only to the local
  one when the holder is in another clone. The answer names each
  addressee and why (`shares registry:contract-version`).
  **Either order with `engine#3711`:** if `engine#3711` is done, a
  game's run is addressed by its item's footprint too; if not, a game's
  run is addressed by its claims and intents only, and a Crew ticket
  adds its footprints to the addressing once it is.
- **Commands** in `crates/shuyi-crew` (`shuyi work …`):
  - `say <paths|resources> --why <text> [--as <run>]`;
  - `reply E<n> --kind overlap|tell-me|concern|ack [--on <resources>]
    --why <text>`;
  - `choice <resources> --what <text> [--thread E<n>]`;
  - `agree E<n> --owner <run> --shape <text>`;
  - `post [--on <paths|resources>] [--re E<n>] [--tag <word>]... [--to
    <run>] <text>`: writes a `note`;
  - `journal [--for <run>] [--since E<n>] [--on <resource>] [--kind <k>]
    [--tag <word>] [--json]`: 3703's `journal` read gains filters, so a
    run can query the shared journal for what it needs. `journal.jsonl`
    stays plain JSONL, readable with `jq` or `grep` too;
  - `inbox [--as <run>] [--since E<n>] [--budget BYTES] [--peek]
    [--json]`: the `journal` read filtered to the unread events
    addressed to the run, by thread, oldest first, deterministic, 8,192
    bytes by default, each line a ref. Reading marks read only the lines
    it printed; lines cut for the budget stay unread, and the closing
    line gives their count and the oldest one's ref ("12 more unread
    from E512: shuyi work inbox"). `--peek` reads without marking.
  None leaves the machine: they write the clone's journal only. Each
  takes `--as <run>`; `say`, `reply` and `post` take no `--ack` (they change no
  item, as `claim --staged` takes none, ADR-0187 §4); `agree` changes
  the plan, so it takes `--ack R<n>` (3705).
- **A run speaks only for itself.** `--as` defaults to the run whose
  claim holds the current worktree's branch, and a command that names
  another run (an `ack`, an `agree`, an `inbox` that marks) is refused
  naming the worktree that holds it; only the conductor (`--as main`,
  ADR-0187 §4) may read a worker's inbox for it, with `--peek`. As with
  the charter's read ids, this guards against mistakes, not against a
  session of the same user set on doing harm.
- **The first claim is the start signal.** 3703's `claim --staged`, run
  by a project's own pre-commit hook where it calls it (the engine's
  tracked hooks never do, ADR-0210, so there 3731's harness hooks say
  it), already writes a `claim { resources }` event when the run first
  claims a resource. Addressing reads that event as the run's start on
  the resource, whether or not another run names it yet, so a later run
  on that resource finds it and both are addressed. Its why is the
  item's id and title (a pre-commit hook runs before git has the
  message), or the step of its `## Progress` note (3573) when it has
  one. `claim --staged` writes no separate `intent` for it; an `intent`
  comes from an explicit `say`, or from 3731's `say --auto` at a run's
  first edit of a resource where the mod's hooks run. A run that never
  calls `say` is still heard, at its first commit.
- **The piggyback.** Every `shuyi work` answer carries `inbox: { unread:
  <n>, oldest: E<n> }` for the run named by `--as` or the branch, so a
  bare MCP client with no hook sees there is mail.
- **The guard, whatever the harness, where a project's pre-commit hook
  runs `claim --staged`** (never in the engine, whose tracked hooks run
  no Shuyi Crew, ADR-0210: there 3731's hooks are the guard): it refuses
  a commit that writes a resource on which a `concern` addressed to this
  run has no `ack` or `agree` from it, naming the thread, the sender and
  `shuyi work reply E<n> --kind ack --why …`. Only a concern holds a
  commit; `overlap` and `tell_me` never do.
- **Ownership, not order:** an `agree` records that the owner builds
  the shared piece for the rest of the run, and writes no planner edge:
  either run may land first (0052 adds the order for an `agree` that
  names a failure). The agreement closes when the owner's item is done
  on `main`, journal or no journal. When the owner's claim is released
  or goes stale (3572's rule) and its item is not done, exactly one
  non-owner becomes the owner: the live one whose `agree` came first in
  the journal (lowest event id). It gets a `choice` event saying it now
  builds the shared piece; each other non-owner's agreement moves to
  it, with a `choice` saying so. After a lost journal, a non-owner
  records its agreement again from its own PR body's `Coordinated:`
  line (`agree` again), and the skill says so.
- **What the journal can lose.** Its files may be rebuilt or lost
  without harm to the repository (ADR-0187 §1), and a lost journal
  loses its waiting concerns, so a commit then goes through: a concern
  is advice, and its guard makes sure it is read, not that it is never
  lost. Agreements outlive it in the PR bodies' `Coordinated:` lines.
  The hook reads concerns when it runs; a concern written after that
  holds the next commit, not the one already admitted.
- **The learning:** an `overlap` between two runs the planner let run
  together is a journal fact the conflict weights read as a missed pair.
  It is computed, not only replied: when a live run's claim takes, or
  is refused on, a resource another live run holds, and that resource
  is outside at least one of the two runs' predicted footprints,
  addressing writes a synthesized `overlap` for the pair and resource,
  once. A refused claim takes nothing, and an exclusive resource is the
  likeliest missed pair, so the refusal counts as the overlap.
  **Either order with 0016:** if 0016 is done, the synthesized overlap
  is written from its `refused` event, and addressing sends that event
  to the holder's run; if not, the refusal path writes the synthesized
  overlap under the same lock, and 0016 adds its `refused` beside it.
  A holder in another clone (0016's ref on origin) has no run in this
  clone's journal and is not reached: messages stay in their clone
  (Out). The refused run alone gets the synthesized overlap, naming the
  holder's item (0016's `holder_item`) or, without one, its branch,
  and counted as outside the holder's footprint when no item gives
  one; its `Overlap:` PR line is the pair's record. A
  shared resource both footprints named is one the planner allowed on
  purpose, and is not a missed pair. The conductor pauses on neither a
  synthesized nor a typed overlap: it is evidence and advice, never an
  order. The typed `reply --kind
  overlap` stays (the engine's "me too" shape, and 3731's line points
  at it), and every reply kind above stays; a synthesized overlap is
  written whether or not anyone replies.
  Those weights are the engine's (`cargo xtask conflict-report`'s
  learner, `engine#3599` and `engine#3941`, and its weekly job), so this
  ticket only puts the evidence where the engine can read it: since the
  journal stays in its clone, `shuyi work inbox --pr-lines` prints one
  line per overlap thread of the run, `Overlap: <other item> on
  <resources>`, and the skill parts put them in the PR body beside
  `Coordinated:`. The engine's learner counting them (each `overlap` as
  a conflict of the resources it names, once per pair and resource) is
  filed as a request in the engine (its `AGENTS.md`, *Sibling
  repositories*) once the line's shape is settled.
- **A design page in Shuyi Crew's `docs/`** recording the messages as
  live state and the row "message a running session" (Claude Code:
  `SendMessage` between local sessions, agent teams' mailbox; Codex:
  `codex queue`; Cursor: to verify; bare client: the piggyback and the
  commit refusal), and how they extend engine ADR-0187 §1 and §6. No
  engine ADR is edited.
- A skill Shuyi Crew ships (in its own `.claude/skills/`) gains the
  session's part: say at the start; read your inbox when a `shuyi work`
  answer or a hook shows unread mail; answer an overlap or a concern
  before your next commit (the commit guard refuses a commit that
  leaves a concern unanswered), and a tell-me while the work is still
  open; post a note when others would want to know; record each `agree` in the PR
  body's `Coordinated:` line. The engine's pack skills
  (`shuyi-worktrees`) and its `work-ticket` skill are the engine's, and
  this ticket changes neither.
- **Either order with 3739:** if 3739 is done, write the ownership
  model in its harness and list its invariants in *Tests required*:
  one owner per overlapping pair at a time; in every delivery order, a
  commit that writes a resource is held exactly when, at the hook's
  check, a concern on that resource addressed to the run has no `ack`
  or `agree` from it (the guard above); a hand-over leaves exactly one
  owner. If
  not, nothing to do (3739 writes it).

**Out (do not do):**
- Delivery through a harness's hooks or messaging: 3731.
- A `waits` reply, and the `landed` event that reaches the runs that
  wait, however an item lands (on GitHub too): 3752.
- Addressing by course (a course's landings to every live run on it,
  and to a run that waits on the user): 3751.
- Running the non-owner stacked on the owner's branch: 3720.
- Messages between clones or machines: not planned; a message stays in
  the clone's journal, so a holder in another clone never hears of a
  refusal its claim caused (a documented limit).
- Reading a message as an instruction: a reply is advice; it never
  changes an item's scope (`docs/decisions.md`, 2026-12-02).

**Estimated size:** about 1,300 lines (code 600, tests 450, docs, the
design page and skills 250).

## Implementation steps

1. The five events in the journal schema; their version bump.
2. Addressing over claims, footprints and intents, pure, in a module
   of `crates/shuyi-crew` that does no I/O, with unit tests; the order is by resource id
   then run, never by a map's iteration.
3. `say`, `reply`, `choice`, `agree`, `post`, `journal`'s filters and
   `inbox`; the read marks per run under `<git common dir>/shuyi-crew/`.
4. The piggyback field on every `shuyi work` answer.
5. Addressing from `claim --staged`'s `claim` event, and its concern
   refusal, for a project's own pre-commit hook to call.
6. `agree`'s ownership and its hand-over (no planner edge).
7. The design page, the skill parts, the docs (the engine's
   `sync-agent-skills.ps1 -Check` is the engine's: Shuyi Crew has no
   loaders to sync).

## Acceptance criteria

- [x] Two worktrees of one clone, runs A and B, B's footprint naming a
      file A says it starts on: B's `inbox` holds A's intent, naming the
      shared resource; a third run with no shared resource gets nothing.
- [x] A commit in A to that file, with B's `concern` unanswered, is
      refused, naming B and the thread; after A's `ack` it succeeds.
- [x] A run that never called `say` is heard at its first commit on a
      resource another run names: that run's `inbox` shows the `claim`
      with the item's id and title, and `claim --staged` writes no
      `intent` event (runs without the mod's hooks).
- [x] Two runs whose footprints both miss a file: the first to commit
      it records only its `claim`, and the second's first commit of it
      addresses the first.
- [x] `post --on <file> --tag progress <text>` reaches the runs sharing
      the file; `journal --tag progress --for <run>` lists it; a
      `note` of 2,048 bytes is kept whole, and a longer one is refused
      naming the limit.
- [x] `agree` with B as the owner writes no edge: `plan --json` shows
      none between A and B, and with both green either lands first.
- [x] An `overlap` with no `agree`, typed or synthesized, pauses
      neither run: the conductor's template filled from that journal
      holds no pause.
- [x] Every `shuyi work` answer carries the `inbox` field.
- [x] An `ack` naming another worktree's run is refused, naming it.
- [x] When the owner's claim goes stale before it lands, with two
      non-owners, only the one that agreed first gets the build
      `choice`; the other's agreement moves to it.
- [x] An owner whose item is done on `main` closes the agreement, and no
      `choice` is sent when its claim is later deleted.
- [x] `inbox --pr-lines` prints one `Overlap:` line per overlap thread
      of the run, naming the other item and the resources.
- [x] `inbox --peek` is byte-identical for one journal read twice, and
      fits its budget, naming what it cut and the ref to the rest; a
      plain `inbox` then answers the same, the next one answers the
      lines that were cut, and the one after that nothing new.
- [x] Two worktrees whose commits conflict: after `watch --once`, each
      run's `inbox` shows the conflict naming the other's item and the
      paths; a third run gets nothing.
- [x] Two runs claim a `path:` resource that one run's footprint
      missed, with no reply sent: `inbox --pr-lines` prints the
      `Overlap:` line for both; a resource both footprints named gives
      none.
- [x] A claim refused on an exclusive resource another run holds, the
      resource outside one run's footprint: `inbox --pr-lines` prints the
      `Overlap:` line for both runs; a second refusal on the same pair
      and resource adds none.
- [x] Two clones and a bare remote, a claim refused by a holder's ref
      from the other clone: the refused run's `inbox --pr-lines` prints
      the `Overlap:` line naming the holder's item, or its branch when
      the ref names no item; the other clone's journal gets nothing.
- [x] If 0028 is done when this lands: a fixture token of one of its
      shapes in `say --why`, `reply --why`, `choice --what`, `agree
      --shape` and `post`'s text is each refused, naming the field and
      not containing the token, and nothing reaches the journal.
- [x] A `note` carries no assignment: the skill's text and the design
      page say work is assigned only by `plan` and the conductor.
- [x] No conductor-to-worker message the conduct skill's template
      produces contains a peer event's `text` or `why`: a test fills the
      template from a fixture journal and checks it.
- [x] The skill's session part says to read the inbox when there is
      unread mail, not at each step. Where 3717 (or 0012's candidate
      arm) can run it, a before/after round records score and cost.
      (Neither is done, so no round could run.)
- [x] `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`,
      `cargo test --workspace` and `cargo deny check` pass.

*(On the move from the engine: its criteria for the engine's book, skill
pack and guides were dropped, as Shuyi Crew has none of them, and its
`run-gates` line became Shuyi Crew's checks.)*

## Tests required

- Unit: addressing (claims, footprints, intents, `--to`), its order,
  the 2,048-byte limits, `journal`'s filters.
- Integration: two worktrees of a temporary repository whose
  pre-commit hook calls `claim --staged`; each case above; two writers saying at once (two threads).

## Completion notes

Shipped as `shuyi-crew say`, `reply`, `choice`, `agree`, `post`,
`inbox` and `journal`'s filters (`shuyi work` reads `shuyi-crew`), the
five kinds in the journal schema's v1.2, the addressing in
`crates/shuyi-crew/src/address.rs` (pure) and the commands in
`work.rs`; the design page is `docs/messages.md`.

Choices a reader wouldn't expect:
- A reply's kind is its `answer` field: `kind` is the event's own tag.
- A word with a `:` is a resource id and any other a path; a project's
  id with no `:` is given with `--resource <id>` (`say`, `choice`,
  `post`), which Scope doesn't name, and a reply's `--on` matches the
  answered event's own resources first (CodeRabbit on PR #137).
- Addressing is computed when read, from the journal and the reader's
  footprint (each event against the reader's claims and intents as they
  were when it was written), so no event stores its addressees and an
  inbox needs one footprint read, not one per live run; the writer's
  answer still names each run it reached and why. A run is its branch
  (`--as` takes the branch, the item or `main`), as the charter's
  worker is; read marks are per run under
  `<git common dir>/shuyi-crew/inbox/`.
- A synthesized overlap is a `reply` with `answer: overlap` and `with`
  (and `with_item`) naming the other run, written by `live.rs`'s claim
  after it takes or is refused, for a run with an item only. The commit
  guard is in `claim --staged` alone (the Claude Code commit hook is
  3731's).
- An agreement's hand-over is written by the next work command that
  sees the owner's claims released before its item is done (landed in
  the journal, or gone from the project's `graph`).
- "`plan --json` shows no edge" is checked as no `refused` event, the
  only event `plan` reads as a discovered edge; no fixture `plan` ran.
- The conductor's rows went into the conduct skill's
  `journal-events.md`, and its pointer is `conduct::unread_pointer`
  (`inbox --as <run> --peek --pointer`): `worker-brief.md`, in this
  ticket's `Touches:`, stayed with 0122, which was changing it.
- The 3705 and 0045 either-orders (`status`'s unread count and the
  pane's `threads`) and the 0084 one (a `fix` event) touch files other
  runs held: they are 0167 and 0168. 3739 is open: no ownership
  model was written.

Follow-ups: 0167 (`status` and the pane show unread messages), 0168
(a fix claim reaches every live run), engine#?learner-reads-overlap-lines
(the engine's learner counting `Overlap:` lines, the engine's request
to file now that their shape is settled).
