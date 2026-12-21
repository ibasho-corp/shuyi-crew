---
id: "3712"
title: "Questions are routed by the user's level and the decision's class, asked at most three at a time, and taken as provisional decisions that reopen only the work built on them"
type: feature
milestone: "Engine: studio"
tier: 2
model: opus-5.6 / gpt-6.1-sol
effort: high
status: todo
blocked_by: ["3710", "engine#3758"]
nick_input: decision
completed:
---

# 3712 — Routing questions by level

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

Every product the study found splits control by permission (read, plan,
act). None splits it by who decides what. Shuyi's `ask-nick` (at most
three, options with costs, a recommendation, "or describe your own")
works for one user, Nick, and is hard-coded to him; it is untested on
anyone else. This generalises it.

**Either order with 3732:** if 3732 is done, set its `human` on a
game's item that has an open `AskBlocking` question or a floor class;
if not, nothing to do (3732 reads them).

**Either order with 3751:** if 3751 is done, extend its `shuyi-crew
answer` to a game's question files; if not, nothing to do (3751 adds
`answer --item` for a waiting item, and this ticket extends it).

Amended on 2026-12-13 after "Unhobbling agent harnesses" (claude.dev
blog, 2026-12-08), against its harness-audit doc. The floor (money,
accounts, publishing, anything that leaves the machine) is Nick's at
every level, and 3704's `push-main` and 3719's push hook check for a
floor answer in the journal. But `answer` is a CLI command any agent session can run
with a read id it got for itself (3705), and nothing marks an answer as
the user's, so the only thing stopping an agent from answering the
floor question that unlocks its own push is the model choosing not to:
a guard that rests on model behaviour (H3). A floor answer now records
the surface it came from, and only a surface the agent doesn't drive
counts (unless Nick takes option 3's risk, below). A review of 2026-12-13 found the two the first amendment named
both drivable: an agent allocates a pseudo-terminal (`script`, a pty
library) and passes a TTY check, and Claude Code runs a
`UserPromptSubmit` hook on a message another session sends and on a
background subagent's report too, with nothing in its input saying
which (Claude Code's hooks docs, checked 2026-12-13). Which channels
count is Nick's to say; until he does, none does.

**`push-main`, in either order with 0031:** 3704 is done, and its
guard is `push-main` (`crates/shuyi-crew/src/land.rs`), which today
pushes on any `floor` event `yes` (`shuyi-crew floor push-main`). This
ticket makes `push-main` accept only a floor answer whose `via` is a
user surface whether or not 0031 is done, so no order leaves a window
where an agent-written answer pushes: a `floor` event with no `via`
(the `floor` command's, and every one written before this ticket)
unlocks nothing. If 0031 lands first, it has made `push-main` accept
none, and this ticket's check replaces that; if after, 0031 keeps this
check.

**Either order with 3719:** if 3719 lands after this ticket, it makes
its push hook accept only a floor answer whose `via` is a user
surface; if before, this ticket adds that check to its hook.

**From 3721 (done)** (`docs/research/3721-harness-plugins.md`, §6
items 5 to 7):
- **The pane's buttons write into the chat.** A press in Shuyi
  Studio's pane (0046) puts the person's answer into the conductor's
  chat as their own words; the chat holds the read id and runs
  `answer`, which records `via: conductor-chat`. A pane answer to a
  question of any class but the floor is taken that way.
- **A finding for Nick's decision, not a choice of it.** A mod and an
  agent's `Bash` run as the same user, so the CLI can't tell a call
  from one from a call from the other. Option 1 ("a button in Shuyi
  Studio's inbox, once its build shows an agent can't press it") holds
  only with a secret the agent's tools can't read: the user's sandbox
  keeping `Bash` out of the mod's store, or the mod's half running as
  another OS user. No mod API gives one today. So option 1 counts only
  through a recorded origin the agent can't write, such as one backed by
  that secret, and that origin is named and built before any gate
  accepts a pane answer. The pane's chat route is not that origin: an
  agent can drive the conductor's chat, so a pane answer taken through
  it records `via: conductor-chat` and is never option 1; it counts
  only if Nick picks option 3. Until such an origin exists, today's
  refusal stands for option 1: no floor answer from the pane counts
  through it, and until Nick decides, none counts through any channel.
- **Where `level` commits.** `level` writes the tracked
  `shuyi-crew.ron`. It commits the `direction:` change alone, as a
  commit of its own, on the project's `land.main` branch checked out
  where the conductor runs, never on a worker's branch, and pushes
  nothing (a push is the floor). It is refused, naming why, on any
  other branch or when `shuyi-crew.ron` there has uncommitted changes.
  **Either order with 0046:** its level slider puts "set the level to
  …" in the chat, and the `conduct` skill runs `level` on that
  sentence. If 0046 is done, add that line to the skill and check it
  with the slider's sentence; if not, add it all the same, and 0046's
  slider only types the sentence.
- **A question may carry clips** (0047): each option's clip, from the
  project's clip command. Routing and batches carry them as they are;
  this ticket's *Out* line on clips stands.

**Amended on 2026-12-15** after Nick's merge-order note ("if the CI is
green, I merge what I want", Nick, 2026-12-15): which green pull
requests land without the user is 0054's, blocked by this ticket. It
builds on three things here, which this ticket keeps as written: the
class from resources (`feel`, `look-and-sound` and
`player-visible-technical` reach the player, `internal-technical`
doesn't), the floor answer's `via` (0054's standing yes to merge into
the host's `main`, the floor question `merge-green`, counts only from a
surface Nick's answer names), and `level`, which 0054 extends with
`--review`. So this ticket makes an item's class a value another module
reads, not only `route`'s input, and writes `level` so a second field
of `direction:` can be set the same way.

## Nick input

Nick chose the four levels and the floor on 2026-11-28
(`docs/decisions.md`, *the north star*).

**Decision:** when an agent needs your yes to push, publish or spend,
where may that yes come from?
1. Only a button in Shuyi Studio's inbox, once its build shows an agent
   can't press it. Safest; without the studio, you push and publish by
   hand.
2. That, or the harness's own question box (Claude Code's
   `AskUserQuestion`), whose answer comes only from the person at the
   screen, if that holds when checked. Works without the studio.
3. Also anything typed in the conductor's chat. Easiest, but another
   agent's message to that chat looks the same, so an agent could say
   yes for you. Allowed if you pick it, as a risk you take knowingly.

Recommendation: 2. Or describe your own. Until you answer, no channel
counts, and the floor actions are yours to do by hand.

Found by 3721 (2026-12-15), for option 1: a button in the studio's pane
runs as you, and so do the agent's own commands, so the agent could
press it. Option 1 holds only if your sandbox keeps the agent's
commands out of the studio's files, or the studio runs as another user
on the machine. Until you decide, the pane's buttons type your answer
into the chat as your own words.

## Scope

**Touches:** `crates/shuyi-crew-plan/src/route.rs`, `crates/shuyi-crew-plan/src/lib.rs`, `crates/shuyi-crew/src/questions.rs`, `crates/shuyi-crew/src/main.rs`, `crates/shuyi-crew/src/charter.rs`, `crates/shuyi-crew/src/config.rs`, `crates/shuyi-crew/src/land.rs`, `crates/shuyi-crew/src/store.rs`, `crates/shuyi-crew/schemas/journal-event.v1.json`, `docs/questions.md`, `docs/shuyi-crew-ron.md`, `crates/shuyi-crew/tests/questions.rs`

**In:**
- In `shuyi-crew-plan`, pure: `route(level, overrides, class, divergence) ->
  AskBlocking | AskBatched | AssumeAndTell | DecideSilently`, a golden
  table over every combination that matches ADR-0187 §5's table cell
  for cell. The
  floor is `AskBlocking` at every level and no override lowers it.
  `divergence: large` turns `AskBatched` into `AskBlocking`; nothing
  else blocks. One change to that table (`docs/decisions.md`,
  2026-12-02: the user checks in on heavy design work only): at
  `director`, a `feel` or `look-and-sound` decision with `divergence:
  large` is `AskBatched` instead of `AssumeAndTell`, and a design page in
  Shuyi Crew's `docs/` records the table (how it departs from engine
  ADR-0187 §5: this change). Classes: `floor`, `vision`, `feel`,
  `look-and-sound`, `player-visible-technical`, `internal-technical`.
- An item's class computed from its resources (`rules` → feel; the
  palette or an image → look-and-sound; a save format or a target →
  player-visible technical; an internal crate → internal technical),
  public in `shuyi-crew-plan` with whether it reaches the player, for
  0054's review rule.
- `shuyi-crew ask|answer|assume`: a question file, a provisional decision
  with `provisional: true`; each item built on it carries `assumes:`,
  written on its own branch (ADR-0187 §1); an answer that differs files
  rework items for exactly those, and the planner schedules them.
- `answer` and `level` change state, so each takes `--ack R<n>`, a
  fresh charter read (3705, ADR-0187 §4).
- **A floor answer comes from the user.** The `answered` event records
  `via`. A `floor`-class answer is accepted only from a surface the
  agent doesn't drive, from the list Nick's answer gives (Nick input).
  An interactive TTY prompt is not one (an agent allocates a
  pseudo-terminal), nor is a `UserPromptSubmit` hook (it fires on
  other sessions' messages too), with one exception that is Nick's
  alone: if he picks option 3, the conductor's chat, read through that
  hook, counts with `via: conductor-chat`, a surface an agent can drive
  that he accepts knowingly, and the design page records that risk.
  Until Nick answers, the list is empty:
  `answer` on a floor question is refused from every surface, naming
  why, and the push guards find no floor answer, so the floor action
  stays the user's to do by hand. `push-main` gets this check here,
  in either order with 0031 (Context). Other classes keep every
  surface 3751 lists.
- An open `AskBlocking` question holds the items it names: the planner
  gets them as `Params::open_blocking` (3701, ADR-0187 §2).
- An answer that differs writes a `rework` journal event for each item
  it reopens, with `caused_by` naming the decision (3703's schema).
- Batches of at most three, in `ask-nick`'s shape, worded per level
  (player words at designer; nothing but the floor at one-shot).
- `shuyi-crew level <level> [--area <area>]`: the user changes the level
  or an override at any time by saying so in chat; it writes
  `shuyi-crew.ron`'s `direction:` (3710) and applies from the next
  question. Questions already queued are re-routed, never dropped.
- The engine's `ask-nick` skill reading its profile from the same table
  is the engine's half: filed as a request in the engine (Shuyi Engine's `AGENTS.md`,
  *Sibling repositories*) when this ticket needs it, never edited here.
- **From 2925** (`docs/research/2925-skills-as-glue.md`, row 15): at `designer`, a `feel`
  question about a played build asks for moments, not opinions: what
  happened and when, the best and the worst moment, where the player
  got stuck, and whether a choice mattered.

**Out (do not do):**
- Clips in questions: 3713. Taste: 3715.
- Which green pull requests land without the user, `level --review`
  and the `merge-green` floor question: 0054.

**Estimated size:** about 1,300 lines (code 550, tests 550, docs 200).

## Implementation steps

1. `route` and its golden table.
2. Class from resources.
3. The commands and the reopen.
4. The design page in Shuyi Crew's `docs/` (the engine's
   `shuyi-conduct` and `ask-nick` skills and its book are the engine's,
   not edited here).

## Acceptance criteria

- [ ] The golden table covers every level × class × divergence, equals
      engine ADR-0187 §5's table with this ticket's one change (its
      design page), and the floor
      is `AskBlocking` in every column and under every override.
- [ ] At director, a feel decision with `divergence: large` is asked,
      batched; one with small divergence is assumed and told.
- [ ] At designer, an internal-technical question is never asked.
- [ ] A differing answer files rework for the two items that assumed it
      and none other.
- [ ] With no surface named by Nick yet, `answer` on a floor question
      is refused with piped stdin, under a pseudo-terminal the test
      allocates, and through the `UserPromptSubmit` hook, naming why,
      and a push guard then refuses the push. Whether or not 0031 is
      done, `push-main` refuses with a `yes` recorded through the
      `floor` command (no `via`) and with one recorded by `answer`
      through any surface not on Nick's list. Once Nick answers, each
      surface he names records a user `via` that a push guard accepts,
      and every other surface is refused; if he picks option 3, a floor
      answer typed in the conductor's chat is accepted with `via:
      conductor-chat`, and the design page names the risk he accepted.
- [ ] Switching from designer to engineer re-routes a queued
      internal-technical question to `AskBatched`; switching back drops
      it to `DecideSilently` and logs the decision.
- [ ] `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`,
      `cargo test --workspace` and `cargo deny check` pass.

*(On the move from the engine: its criteria for the engine's book, skill
pack and guides were dropped, as Shuyi Crew has none of them, and its
`run-gates` line became Shuyi Crew's checks.)*

## Tests required

- Snapshot: the routing table. Unit: class from resources; reopen.

## Completion notes
