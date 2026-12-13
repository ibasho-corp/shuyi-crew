---
id: "3708"
title: "The conductor: one chat runs waves of tickets with fresh workers, reloads itself from status after a compaction, and lands what passes"
type: feature
milestone: First release
tier: 2
model: opus-5.5 / gpt-6.1-sol
effort: high
status: todo
blocked_by: ["0010", "0014", "3704", "3706", "engine#3758"]
nick_input: none
completed:
---

# 3708 — The conductor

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

This is the first real test of the north star, on Nick's own tickets.
The user's chat is the orchestrator: it loops `status` → `plan` → one
fresh worker per item through the harness's own sub-agents → structured
reports → `land`. In Claude Code the loop can be a workflow script, so
waves run as code and the chat sees only summaries. Hooks re-inject
`status` after a compaction; where a harness has no hooks, the charter
refusal (3705) does the same job.

**Amended on 2026-12-13** after "Unhobbling agent harnesses" (claude.dev
blog, 2026-12-08). Its findings that bear on the conductor:

- A model plans around the limits it sees. A budget it can't see makes
  it stop early with hand-off notes nobody reads, so a worker sees its
  limits and is replaced only on a real compaction or a hard backstop,
  and the conductor sees the usage limit that actually stops a wave.
- A per-step ritual (a progress note after every step) costs tokens on
  every step; a note at commits and before a compaction does the job.
- Mandatory delegation and predefined roles cost more for no gain: the
  `agents:` key is a reservation of slots, not an order, and the roles
  table keeps only the sessions the conductor really starts.
- An unattended agent needs a way to report a problem with its task or
  its environment, so a broken credential or a false premise reaches
  someone before the PR.
- Retries are bounded (3732 owns the bound).

A second pass the same day, against the post's harness-audit doc,
narrowed and added:

- A hook line showing budget use on every counted tool call is a
  countdown in tool results (H3); it is dropped. The backstop is said
  once in the brief, `status` shows it when asked, and a session it
  ends is recorded as `capped`, not failed.
- Effort is a per-model setting: the keep list says re-set it for the
  target, never remove it wholesale. The validator's and retro's fixed
  efforts stay until 0012's sweep measures them on Opus 5.5, and
  `Effort` gains the `xhigh` level the target supports (the Opus 5.5
  section of Anthropic's model-migration guide: all five levels are
  supported).
- Calls that outlast the harness's tool-call limit (`land`, `done`) and
  a watcher that never exits need a completion path other than polling
  (H3).
- Start, restart and hand-off must be safe to repeat (H4): the
  conductor writes the item's start before it launches the worker.
- A blocking problem changes the plan, so it is a typed event with the
  charter check (the keep list: deterministic gates), not a tag on a
  free-text note.
- A sub-agent in its own worktree must not be a rival run to its parent.

**Either order with 3730:** if 3730 is done, the skill's journal-event
table handles its events: an `overlap` with no `agree` pauses the later
run, as a conflict does; an `agree` adds its `Discovered` edge; the
conductor hands each worker its unread lines at its next step; if not,
nothing to do (3730 adds those rows).

**Either order with 3731:** if 3731 is done, `harnesses.ron` gets the
row "message a running session" from its hooks and each harness's push;
if not, nothing to do (3731 adds the row).

**Either order with `engine#3733`:** the conduct skill starts each
worker with the ticket's model and effort, and with its `agents` (1
while `engine#3733` hasn't added that frontmatter key, or for a project
without it) as the most slots reserved for the item against the run's
cap (`Params::cap`), the worker itself counted in them. It is never
worded as "use N agents".

## Nick input

None. Nick answered on 2026-11-28 (`docs/decisions.md`, *the north
star*): rule 1 holds per worker, so one chat conducts several tickets
and each worker still works one ticket, one branch and one PR. Nick's
agent count is a hard cap; the conductor takes it as `Params::cap`
(ADR-0187 §2).

## Scope

**In:**
- A skill Shuyi Crew ships, `.claude/skills/conduct/`: the loop, the
  worker's instructions (its pack, its worktree, its report), what to
  do on each journal event (a
  conflict pauses the later run; a `blocked_on` adds a discovered edge),
  and the questions channel at the engine's fixed level (Nick: product
  classes and the floor; the agent: technical).
- **Delegation is the worker's call.** The worker is one of its item's
  `agents`, so its instructions say it may run up to `agents` less one
  sub-agents at once (none with `agents: 1`), and the item never runs
  more agents than the slots it reserved; that delegation pays
  off when parts need disjoint context (parallel reads, independent
  sub-changes); and that working alone is fine. The report records how
  many sub-agents it actually used, so 3716's and 3717's evals can say
  whether the reservation earns its slots. Sub-agents work in the
  worker's worktree and branch (shared reads, disjoint files). Where
  the harness gives a sub-agent its own worktree and branch, that
  branch is started with `shuyi-crew journal start <item> --parent
  <branch>`, and claims and `plan` treat parent and child as one holder
  and one run: neither's commit is refused on the other's claim.
- **The roles table, at its first use.** This ticket is the first
  caller of `roles::assign` (0003's `crates/shuyi-crew/src/roles.rs`),
  and it keeps only the rows for sessions the conductor starts: the
  worker, and the validator and retro where 3714 and 3742 start them.
  The `Planner` row goes unless 3737's plan step is named as its user.
  The validator keeps its fixed `High` and the retro its fixed
  `Medium`, each with a provenance line beside it (set by 0003, not
  measured on Opus 5.5); both are in 0012's effort sweep and are
  re-set only on its result. The cross-family validator and the user's
  validator-model override stay
  (report 2925, row 39), and so does the rule that nesting depth is the
  harness's limit (row 41). A removed row is added back only when 3716
  or 3717 shows it helps.
- **The `xhigh` effort.** `roles::Effort` gains `Xhigh` (`"xhigh"`)
  between `High` and `Max`, in `parse` and in its name, so every level
  `tickets/README.md` and the ticket lint accept parses. An effort word
  that doesn't parse is an error naming the ticket and the allowed
  words, never a silent default.
- A worker report schema (`work-report/v1`): changed resources,
  acceptance results with refs, new questions, proposed items, the
  actual footprint, the sub-agents used, and problems reported. At most
  4,096 bytes.
- **A problem report.** `shuyi-crew problem <item> --kind
  env|tool|ticket|other --what <text> [--ref <ref>] [--blocking]` writes
  a typed `problem` journal event (free text, at most 2,048 bytes;
  longer text is refused naming the limit and its size, as 3730's
  `note` is, never cut). It stays a typed event in either order with
  3730: code acts on it, so it is not a tag on `post`'s free-text
  `note`. `--blocking` changes the plan, so it takes `--ack R<n>` (3705's
  list of state-changing calls), and only the item's own run or the
  conductor may write it. A non-blocking problem may be a `note` once
  3730 is done. A blocking
  problem holds the item with plan reason `problem` (a new hold code in
  `shuyi-crew-plan`, pure data), naming the event. Its worker stops at
  its next checkpoint (its progress note current), and the slot is
  freed only once that worker's session has ended: until then the
  slot stays held, so no other item starts in it.
  `shuyi-crew problem <item> --resolve <ref> --ack R<n> [--why <text>]`
  closes it with a typed `resolved` event, by the same writers; the
  hold clears, and the item, back in `plan`, resumes in its open
  start's worktree and branch. A problem whose `--ref` names a question
  (3712's `ask`) is resolved only once that question has its answer;
  before, the resolve is refused naming the question. A problem that
  needs Nick (the floor: accounts, credentials) is raised
  through 3712's `ask` with class `floor`, not through a path of its
  own. A report is information, never approval: a reported broken
  credential is still Nick's to fix, and a `ticket` problem doesn't let
  the worker change the ticket's Scope (a new ticket, `write-ticket`).
  `finish` gains an optional `why`. **Either order with 3705:** if 3705
  is done, this ticket adds to `status` the list of open problems (ref,
  kind, blocking or not) and, in its unhashed block, the usage line of
  the row below; if not, 3705 adds both. **Either order with 3732:** if
  3732 is done, this ticket adds every open problem to its end report;
  if not, 3732 does. The conduct skill and the
  `work-ticket` skill each get one sentence: when the environment or
  the ticket, not the code, is what's wrong, report it, and carry on
  with what doesn't depend on it unless it is blocking, which stops
  the worker at its next checkpoint.
- **Retries are bounded** (3732's per-item bound). In the conduct
  skill's journal-event table, a refused `done` or a failed `land` maps
  to "retry with the recorded failure, up to the bound".
- **The usage limit, where the harness reports it.** `harnesses.ron`
  gets a capability row "reports usage or rate-limit state". Where a
  harness has it, the conduct skill sizes the next wave from the
  remaining window as well as the machine's fit. No budget question is
  added: the runs use Nick's subscription.
- **Long calls and the harness's tool-call limit.** `harnesses.ron`
  gets a row "longest foreground tool call; runs a command in the
  background and notifies on exit". Where the harness notifies on exit,
  the conduct skill runs `land` and `done` in the background and acts
  on the notification; where it doesn't, it runs them with `--detach`:
  the call returns once the step's `start` is in the journal, the step
  runs on and writes its own `finish`, and the skill reads that
  `finish` at each conductor step it already takes, as `watch --once`
  is, with no polling of its own. When no other step is scheduled,
  that next step is the user's next message: the conductor ends its
  turn naming the open detached step, and `status` lists it (a
  documented limit, in Out). The journal events 3704 and 3714
  write for each `land` step and `done` line carry the step's
  wall-clock duration. A foreground or background call that the
  harness reports it ended at its time limit, before its step's
  `finish`, is recorded as `capped` (stopped by a time limit), not as
  a failed `land` or a refused `done`, and doesn't count toward 3732's
  bound. A `--detach` call's return is not such an end: its step is
  never recorded as `capped`, and its outcome is its own `finish`.
  Capped calls have a bound of their own, 3732's per-item bound counted
  apart: past it the conductor stops retrying and writes a blocking
  `tool` problem naming the step and its durations, which holds the
  item (`problem`). No time value is set here: the durations are
  measured first (3717's rows).
- **The watcher reaches the conductor.** `shuyi-crew watch
  --until-event` keeps passing every `--every` seconds and exits 0
  after the first pass that writes a `conflict` or `cleared` event,
  printing it. Where the harness notifies on a background command's
  exit, the conduct skill runs it that way, handles the event, and
  starts it again. Where it doesn't, the skill runs `watch --once` at
  each conductor step it already takes, adds no polling of its own, and
  says a conflict is seen at the next step.
- An example Claude Code workflow script under the skill, and hooks for
  `PreCompact` (`shuyi-crew journal --handoff`) and `SessionStart` on
  compaction (`shuyi-crew journal --compacted`, then `shuyi-crew status`)
  in Shuyi Studio's mod (`studio/`, failing open: `AGENTS.md`, rule 6),
  never in a project's tracked `.claude/settings.json`; Codex gets the
  same `SessionStart` hook on `compact` (ADR-0187 §6's matrix), checked
  against its docs on the day. These hooks only re-inject state and add
  no rule of their own: claims, the charter refusal, done and landing
  are checked by `shuyi-crew` whatever the harness (ADR-0187 §6).
- **Fresh workers after a compaction.** A worker keeps its ticket's
  `## Progress` (3573) current at its commits and before a hand-off (the
  `PreCompact` hook's `journal --handoff`), not after every step. A
  worker is replaced only when it reports a compaction or reaches the
  harness's hard context limit: it stops at its next checkpoint, and a
  fresh worker continues from the progress note and its branch. Any
  tool-call or byte budget in `harnesses.ron` is a backstop sized well
  above the expected need, from the harness's real context window. The
  worker's brief states it once and says that crossing it ends the
  session (and, if the harness compacts, that compaction is on);
  `status` shows used and limit when asked. No hook injects a budget or
  usage figure into a worker's tool results. A session the backstop
  ends is recorded as `capped` (a journal `finish` outcome), not
  failed, and its successor continues from the progress note and the
  branch. Each such number records its provenance (the model, the
  harness version, and the 3717 or 3768 round that set it), so a model
  change marks it stale (3768). The user never compacts a worker.
- **Starts are the conductor's, and safe to repeat.** Before it
  launches a worker, the conductor writes the item's `start` (branch
  `t<id>-<slug>`, worktree path), keyed by item: a second start for an
  item with an open one writes nothing (0014). A replacement worker, or
  a restarted conductor, reads the open start and launches into that
  worktree and branch, never a new one. The old session ends without
  removing the worktree, so the sweep never takes the run for gone.
  The start also records the worker's session handle (the harness's
  task or session id). A restarted conductor launches into an open
  start only once no worker runs on it: where the harness can list
  and stop its sessions (a `harnesses.ron` row), it reattaches to the
  live worker, or stops it and waits for its end, first; where it
  can't, it launches nothing for that item until the user says the old
  worker is gone, as `release --holder` waits on the user (0015).
- The conduct skill says how a conducted run keeps "one ticket = one
  branch = one PR", in the words of the engine's `docs/decisions.md`
  rule "Rule 1 holds per worker". *(Cut on the move: the edit of the
  engine's `AGENTS.md` hard rule 1 and its `work-ticket` skill.)*
- ADR-0187 §6's capability matrix as data in the skill
  (`harnesses.ron`); a missing capability degrades to the CLI's check,
  never to no check.
- One run on the engine with a cap of 3 over at least six tickets,
  recorded in the completion notes: tickets landed, conflicts, renumbers,
  compactions and their refusals.
- **From 2925** (`docs/research/2925-skills-as-glue.md`, rows 28, 34 and 38):
  - a worker's prompt starts with the typed skill command
    (`/work-ticket NNNN`): in gstack's evals an unattended agent whose
    prompt only mentioned a skill loaded it in 0 of 60 sessions;
  - the worker report compares the actual footprint with the
    predicted one (the project's `footprint` command; the engine's is
    `cargo xtask tickets footprint`, 3567): it gives the count of paths
    outside it and the first few, and the whole list as a ref to a file
    in Shuyi Crew's store (as `engine#3707`'s `out/<sha256>` is in the
    engine's), so a long list
    never passes the report's 4,096 bytes;
  - the report opens with what failed or was skipped, what is
    unverified, and what changed outside the ticket's Scope.

**Out (do not do):**
- Launching workers itself: the harness does.
- Games: 3719 (on 3709 to 3714).
- Waking a conductor on a harness with no exit notification: a
  detached step that finishes when no other step is scheduled is read
  at the user's next message, and one whose process dies with no
  `finish` stays an open start that `status` shows, for the user to
  clear. A documented limit, not machinery here.

**Estimated size:** about 1,200 lines (skills 500, schema and code 350,
tests 250, docs 100).

**Split:** past 1,000 lines, split off the hooks, the workflow script and
the worker replacement into a new ticket.

## Implementation steps

1. The report schema and its check in `shuyi-crew`.
2. The conduct skill.
3. The mod's hooks and the script.
4. The recorded run.

## Acceptance criteria

- [ ] A worker report over 4,096 bytes is refused by `shuyi-crew report`.
- [ ] After a forced `/compact` in the recorded run, the next
      state-changing call is refused once, then succeeds after the
      charter is read.
- [ ] The recorded run lands at least six tickets with no renumber commit.
- [ ] In the recorded run, a worker replaced mid-ticket finishes from its
      progress note, and the successor redoes no work already committed
      (the journal and the branch show it).
- [ ] The worker's brief states its budget and what crossing it does;
      no worker is stopped below the budget unless it reported a
      compaction.
- [ ] The worker's instructions never say "use N agents"; a report
      carries the sub-agents used.
- [ ] With `agents: 1` the worker's instructions allow no sub-agent,
      and with `agents: 3` at most two at once.
- [ ] `shuyi-crew problem <item> --kind env --blocking` holds the item
      with code `problem`, naming the event, and the rest of the wave
      runs.
- [ ] `problem --resolve` on that problem clears the hold, and the next
      `plan` runs the item in its open start's worktree and branch;
      without `--ack`, or while its `--ref` question is unanswered, the
      resolve is refused.
- [ ] `roles` has no `Planner` row (unless 3737 uses it); the validator
      and the retro keep their fixed efforts, each with its provenance
      line.
- [ ] Every effort word the ticket lint accepts, `xhigh` included,
      parses; an unknown one is an error naming the ticket and the
      allowed words.
- [ ] No hook injects a budget or usage figure into a worker's tool
      results; a session ended by the backstop is journaled `capped`.
- [ ] With a cap of one, a worker that writes a blocking `problem`
      keeps its slot until its session has ended, and no other item
      starts before then.
- [ ] `problem --blocking` without `--ack` is refused; a `problem` over
      2,048 bytes is refused naming the limit and its size.
- [ ] `watch --until-event`: a pass that writes an event ends the loop,
      and a pass that writes none doesn't.
- [ ] Killing the conductor after it launches a worker and before the
      worker's first command, then restarting it, leaves one start, one
      branch and one worktree for the item.
- [ ] Killing the conductor while its worker keeps running, then
      restarting it, leaves one worker on the item: the restarted
      conductor reattaches to it or stops it before it launches, and
      where the harness can't tell, it launches nothing until the user
      answers.
- [ ] On a harness without exit notification, a `land` or `done` run
      with `--detach` writes its `finish` after the call returns, and
      the conductor acts on it at its next step; with no other step
      scheduled, the conductor's turn ends naming the open step, and
      the next turn reads its `finish`. A `--detach` call's return is
      never journaled `capped`; capped calls past their bound hold the
      item with a `tool` problem and are not retried.
- [ ] During a worker replacement, the journal has no release and no
      `outcome-unknown` for the run.
- [ ] A sub-agent branch started with `--parent` commits a resource its
      parent holds exclusively, and is not refused.
- [ ] Each `land` step and `done` line in the recorded run has its
      duration in the journal, and the notes give the share of calls
      that hit the harness's tool-call limit.
- [ ] The per-step progress note and the budget stop are compared in
      3717 (an arm with a note at checkpoints and a stop on compaction
      only, against the old way), with score and cost recorded, before
      a budget number is fixed in `harnesses.ron`.
- [ ] The recorded run's notes give its wall-clock time and the same
      tickets' summed worker time, so the speed-up is known.
- [ ] The user typed no `/compact` or `/clear` in the recorded run.
- [ ] `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`,
      `cargo test --workspace` and `cargo deny check` pass.

*(On the move from the engine: its criteria for the engine's book, skill
pack and guides were dropped, as Shuyi Crew has none of them, and its
`run-gates` line became Shuyi Crew's checks.)*

## Tests required

- Unit: the report schema; the `problem` hold code in the planner;
  the roles left and their efforts; `Effort::parse` over every lint
  word; `watch --until-event`'s loop end.
- Integration: conductor restart before the worker's first command,
  and with its worker still running; a `--parent` sub-agent branch's
  commit; `problem` over the limit; `problem --resolve`; `land
  --detach` and the capped-call bound.
- Integration: the skill's example workflow script and `harnesses.ron`
  read by a test of `shuyi-crew`, in Shuyi Crew's CI (the engine's
  `cargo xtask` skill-example checks aren't Shuyi Crew's).

## Completion notes
