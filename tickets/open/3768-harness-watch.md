---
id: "3768"
title: "Shuyi Crew watches the harnesses' release notes: each new entry is judged against a gap ledger of what each Crew part exists for, and an entry that overlaps or closes a part's gap starts a round of the long-horizon eval on the new harness"
type: infra
milestone: "Engine: studio"
tier: 2
model: opus-5.6 / gpt-6.1-sol
effort: high
status: todo
blocked_by: ["engine#3758"]
nick_input: setup
completed:
---

# 3768 — Shuyi Crew watches the harnesses' release notes

> Moved from Shuyi Engine on 2026-12-12 (engine ticket 3758). `shuyi work`
> reads `shuyi-crew`; `crates/work` reads `crates/shuyi-crew-plan`; an
> engine ticket is `engine#NNNN`. In the text below, a bare id that is
> neither a moved 37xx ticket nor one of this repository's is the
> engine's, and so is an `ADR-NNNN`.

## Context

Nick, in a Claude Code session on 2026-12-11: beside the eval work,
"subscribe to Anthropic feed and such to get updates on feature
additions", so that a release saying, in his example, "now sessions can
split and harmonize and cross-communicate more efficiently" would
"immediately trigger an eval of if our heavy handed Orchestrator etc
helps or hurts more". He added that it needn't be keyword flagged, but
"turned into some way of passing to you to see how relevant it is for
each part of the orchestration flow".

Why it matters. Shuyi Crew (decision of 2026-12-03, *the orchestrator
and the studio's mod leave the engine*) rides on harnesses that ship
weekly: Claude Code, Codex, Cursor (ADR-0187; the north star of
2026-11-28). `docs/ROADMAP.md` already says "the harnesses will likely
ship generic task graphs first, so Shuyi's part is what needs game
knowledge". Each Crew part is worth its weight only while the harness
lacks what it adds. A part the harness has caught up with costs tokens,
context and rules for nothing, and may make the work worse; Freehand's
paper (3766's *Context*) measured that a first-party harness's own
prompt and tools cost frontier models points. 3717 is the only evidence
of whether Crew helps, and its plain arm goes stale with every harness
release.

Some gaps may already be partly closed. The Claude Code desktop app
this ticket was written in offers, on 2026-12-11: starting other
sessions from a session and being told when they finish, messages
between running sessions, a list of the session's agents, queued
notifications, and scheduled cloud tasks. Those touch 3708 (the
conductor), 3730 and 3731 (messages between runs) and 3732 (the loop).
So the first run reads back, not only forward (step 6).

Keywords would miss the release that matters: Nick's example names no
Crew word. The judgment needs to know what each part is for. So the
core of this ticket is a **gap ledger**: one entry per Crew part, saying
the harness gap it fills and what a harness would have to ship to close
it. A model reads each new release entry against the whole ledger.

Amended on 2026-12-13 after "Unhobbling agent harnesses" (claude.dev
blog, 2026-12-08): structure that helped an earlier model over-constrains
a newer one. Some Crew parts patch model behaviour, not a harness gap:
3705's read ids expire after 25 state-changing calls on reports of
forgetting that its own Context calls "user reports, not measurements",
and 3708's numbers in `harnesses.ron` bound a worker whatever model it
runs. A ledger that lists only harness gaps can never tie a model
release to such a part, and a part with no off-switch is never ablated.
So each entry also names the model behaviour it compensates for, and
those parts get an off-switch and a place in the monthly round.
A second pass the same day, against the post's harness-audit doc and
its keep list, bounded this. The 25-call expiry fills a harness gap
(a client with no compaction hook, 3705's Context), not a model
weakness, so a model release note must not retire it. An off-switch on
a gate (the charter refusal is one) must not become a project setting
that turns the gate off outside an eval. The coordination parts (claims
and the watcher, `plan`, `land` and `landed`) handle information
outside any one session's context: a stronger model in one worktree
still can't read another worktree's uncommitted edits or a merge made
from another chat, so no pass may ablate them as model scaffolding. The
byte caps the agent-facing tickets fix (3731, 3730, 3708, 3705) had no
measurement and no provenance, and join the list of numbers a model
change marks stale. And the triage agent, with no shell and no write
tool, had no way to say a source or the ledger is broken, so a broken
feed read as the model failing.
A third pass the same day, against Anthropic's shared skills
(`anthropics/skills`, commit c82f95b), found two more. The routine
merges its own PR on a condition only its prompt states ("state files
only"), while it processes outside text and the agent running it has
write tools (`claude-api/shared/harness-audit.md` H3's last row, an
action that must never run on its own barred only in a prompt;
`claude-api/SKILL.md`, the approval gate inside the side effect;
`claude-api/shared/evals/eval-hillclimb.md`, an agent never approves
its own change). And keep, thin and retire act on "a round's result"
with no rule written before the round and no "can't tell" outcome;
0012 now holds that rule (`claude-api/shared/evals/eval-hillclimb.md`
step 0.5).

**Either order with 0012:** if 0012 is done, a round's result here is
its verdict under 0012's decision rule, and an `inside noise: can't
tell` verdict closes an issue with *keep*, while a round 0012 reads
`unscored` (an arm with no scored run) gives no verdict: its result is
posted, the issue stays open with the label `unscored` and is listed in
each weekly digest until a scored round judges it, and is never closed
with *keep*, *thin* or *retire* on it; a round 0012 reads `none
completed` (both arms scored, neither completing a task) is handled the
same way with the label `none-completed`, until a round with a verdict
judges it; if not, 0012 points these
verdicts at its rule, and until it does, an issue with a round's
result gets that result posted but stays open with the label
`awaits-rule`, never closed with *keep*, *thin* or *retire*, and 0012
judges each such issue under its rule when it lands.

**A pending issue** (`unscored` or `none-completed`) is judged only by
a later round's verdict on an arm with its part off (the part's
`off_switch`), run on the issue's harness at its version or a later
one and on the issue's model: the monthly round's, or the round of a
later `harness-change` issue on the same part, harness and model,
whose verdict closes both. Each issue records the model its round ran
on, and an issue from a model release note runs its round on that
note's model (so the two are the same). A verdict on another model
never keeps, thins or retires an issue, pending or judged by 0012's
rule. A verdict on
another harness or model says nothing of this one, and an older
version is no longer what users run. A whole-Crew-against-plain
verdict doesn't isolate the part, so it judges no pending issue, and
a part with no `off_switch` (every coordination part) waits for the
deadline below. 0012's fresh-round rule covers `awaits-rule` issues only,
not these, and its candidate arm starts on no part with
`model_assumption: none`. One still open once the second monthly round
since its own round has posted closes with the label `unjudged` and no
decision: the part stays as it is, that week's digest names it, and it
is never read as *keep*.

Feeds checked on 2026-12-11 (`gh api repos/<r>/releases`, `curl`):

| Source | What it gives |
| ------ | ------------- |
| `github.com/anthropics/claude-code/releases.atom` | Claude Code's releases, about daily (v2.1.341 on 12-09, v2.1.345 on 12-10), each body 12,000–15,000 characters |
| `github.com/anthropics/claude-agent-sdk-python` releases | daily; bodies about 120 characters, so its `CHANGELOG.md` is the text |
| `docs.claude.com/en/release-notes/overview` | the Claude docs' release notes (models, API, apps), HTML (200), no feed found |
| `github.com/openai/codex` releases | several a day; bodies about 100 characters, so its changelog page is the text |
| `www.anthropic.com/news/rss.xml` | 404: Anthropic's news has no feed at that path |

Cursor's changelog (`cursor.com/changelog`) was not checked: step 1
checks it.

## Nick input

**Setup** (one approval, when the session asks): the scheduled task
(*Where it runs*) is a standing job on Nick's account, so the session
asks before creating it and Nick approves it in the harness's prompt.
Nothing else: Nick asked for this on 2026-12-11. Whether a part is thinned or
retired after the eval is technical and the agent's; it never changes
what a game gets (a part that Visions of Shuyi's work leans on is
retired only once its replacement is in that harness for every user).

## Scope

**Touches:** `watch/`, `crates/shuyi-crew/src/harness_watch.rs`, `crates/shuyi-crew/src/live.rs`, `crates/shuyi-crew/src/main.rs`, `crates/shuyi-crew/Cargo.toml`, `xtask/src/ledger.rs`, `xtask/src/main.rs`, `.github/workflows/ci.yml`, `docs/harness-watch.md`, `crates/shuyi-crew/tests/harness_watch.rs`

**In** (all in `ibasho-corp/shuyi-crew`, in the program crate
`crates/shuyi-crew`; nothing in the pure planner `shuyi-crew-plan`, which
does no I/O):
- **The gap ledger**, `watch/ledger.ron`: one entry per Crew or Studio
  part (`part`, the tickets it is, `gap`: the harness gap it fills,
  `closed_if`: what a harness would have to ship to close it, and
  `measures`: the 3716/3717 scores or `docs/ROADMAP.md` targets that
  show it helping, `model_assumption`: the model behaviour the part
  compensates for, or `none`, and `off_switch`: the eval-arm setting
  that disables or relaxes the part, required only when
  `model_assumption` is not `none`), and a `not_parts` list: studio tickets that build no
  part (the evals 3716 and 3717, the research 3766 and 3721, the parked
  research of the tier-3 app 3718, this ticket), each with why. The mod's
  entry names the build tickets 3721's report files; until they exist it
  names none, and the ledger check passes it. Engine tickets
  that stay in the engine (3707's answers with a ref and `--since`, for
  one) are in neither: they are no Crew part. Seeded from the table under *Implementation steps*, step 2.
- **The sources**, `watch/sources.ron`: each feed or page, its kind
  (`atom`, `github_releases`, `changelog_md`, `html_page`), the harness
  it belongs to, and its URL.
- **`shuyi-crew watch fetch`**: reads each source, keeps a cursor per
  source in `watch/cursor.ron` (the last entry's id, or a page's text
  hash), and writes each new entry once, as plain text with its source,
  date and link, to `watch/inbox/`. Deterministic, no model. Run twice
  on the same feeds, the second run writes nothing.
- **The triage:** for each inbox entry, the scheduled task's session
  starts a subagent with no tools at all, whose prompt holds the entry
  and the whole ledger; an entry over 20,000 characters is split at its
  headings, one call a chunk. The session writes each answer, untouched,
  to `watch/answers/<entry id>.<chunk>.json` (`.1` for an entry
  that isn't split), and `watch act` checks every chunk's answer of an
  entry and acts on their verdicts together, so one chunk's answer never
  replaces another's. No API
  key: the session is the model. The answer is JSON checked against
  `watch/verdict.schema.json`: `entry` (the inbox id), `harness` and
  `version` (from the entry's tag or heading; `null` for a model
  release note, which names no harness release and whose answer can't
  know what is installed: after the answer passes the schema, `watch
  act` fills in the harness version it finds installed, the issue
  records that value, its round runs it, and the pending-issue rule
  matches on it), and `verdicts`, a list of
  `{ part, verdict, model, quote, why }` with `part` a ledger id,
  `model` the model id the verdict concerns (required for a model
  release note, one verdict per model when a note names several;
  `null` for a harness entry, whose round runs the harness's default
  model and records it), and
  `additionalProperties: false` throughout. A verdict is one of:
  - `opens`: Crew could use it (a new hook, event, tool or API);
  - `overlaps`: the harness now does part of the part's job;
  - `closes`: the harness may now do the part's job without it, or,
    from a model release note, the model no longer shows the behaviour
    a part's `model_assumption` names;
  - each with the sentence of the entry it rests on, quoted, and a line
    saying why. Parts it doesn't touch are left out.
- **The actions,** taken by `shuyi-crew watch act`, never by the model:
  - `overlaps` or `closes`: an issue in Shuyi Crew's own repository,
    labelled `harness-change` (each label created when missing), naming the part, the entry, the verdict,
    the harness version and the verdict's `model`, and asking for a
    round of 3717's eval on that version and that model (below);
  - `opens`: the same issue labelled `harness-opens`, proposing a
    ticket; the agent that reads it writes the ticket or closes the
    issue with why;
  - every verdict, `none` counted, appended to `watch/log.jsonl`, and a
    weekly digest `watch/digest/<year>-W<week>.md` listing what came in,
    what each verdict was and what it started.
- **The round it starts.** **Either order with 3717:** if 3717 is done,
  a `harness-change` issue starts a round of its arms with the harness
  at the version the entry names, and when the part can be switched off
  in Crew's config, one more arm: the conductor with that part off,
  using the harness's feature instead; the round's result goes on the
  issue, and the issue closes with one of *keep*, *thin* (a ticket that
  narrows the part) or *retire* (a ticket that removes it). If not, the
  issue waits with the label `awaits-eval`, and 3717's first round
  takes every open `awaits-eval` issue's version as its own.
- **A full round regardless**, once a month, on whatever versions are
  current, so a change no release note mentions is still measured (a
  model update, a silent prompt change). It ablates each part whose
  `model_assumption` is not `none`: one more arm with its `off_switch`
  set, reported with score and cost beside the full conductor.
- **An off-switch is an eval-arm setting only.** It is read from 3717's
  arm config, never from a project's `shuyi-crew.ron`. A gate's switch
  (the charter refusal's read-id expiry, a staleness check) may relax
  its number inside an arm but never remove the check outside one.
- **Coordination parts are never ablated.** The claims and live state,
  planner and landing entries, and `landed` within the messages entry,
  carry `model_assumption: none` with the reason "information outside
  any one session's context". The CI check below refuses an
  `off_switch` on them. 3730's message wording may still be ablated;
  its addressing and its commit guard may not.
- **Fixed numbers carry their provenance.** A number that encodes a
  model assumption (3708's budgets in `harnesses.ron`, 3705's 25) names
  the model, the harness version and the round that set it, or says no
  round has. A model or harness change the watch sees marks such a
  number stale in the weekly digest, so the next round tests it. The
  same list holds the byte caps on what an agent writes or is shown:
  3731's hook cap (1,024 bytes), 3730's `why` and `text` (2,048) and
  `inbox` default (8,192), 3708's work report (4,096) and `problem`
  (2,048), and 3705's `status` default (6,144). None is changed here,
  and each gets its provenance line beside it in its ticket's docs (who
  set it, and that no round measured it). 3717's rows record how often
  each cuts or refuses, whether the agent then reads the ref to the
  rest, and score and cost per completed task; a value changes only on
  a round's result.
- **Where it runs:** one scheduled Claude Code cloud task (a routine) on
  Shuyi Crew's repository, daily, on Nick's subscription (the decision
  of 2026-11-28: no token budget). It runs `watch fetch`, triages the
  new entries, runs `watch act`, and opens one PR with the log, cursor,
  inbox and digest, which it merges when its CI passes (state files
  only). A CI job on the routine's PR fails unless every changed path is
  one of those named state files, and the routine merges only when that
  job passes; any other diff stays open for Nick, and the routine says
  so in the digest. A day with no new entry opens no PR.
- **Untrusted text.** Release notes are other people's text. The
  triage step reads them as data: its prompt says so, it has no shell
  and no write tool, and `watch act` acts only on answers that pass the
  schema, with a quote found in the entry (whitespace runs counted as
  one space, nothing else forgiven). An answer that
  fails is logged as `rejected` and acts on nothing. The schema has one
  optional field, `problem: { kind: source | ledger | other, what }`,
  through which the triage agent says an entry is unreadable, a source
  is broken or the ledger is wrong; `watch act` logs it to the digest
  with a fixed acknowledgement and acts on nothing else.
- **The ledger stays whole:** a check in Shuyi Crew's CI fails when a
  ticket of Crew's `tickets/open/` or `tickets/done/` that builds a part
  (its front matter's `milestone` is `"Engine: studio"`, which the
  moved tickets keep, or the milestone Crew's `tickets/README.md` names
  for its parts by then) is in neither an entry's tickets nor
  `not_parts`, naming the ticket. A new part can't be added without saying what gap
  it fills. The same check fails on an entry whose `model_assumption`
  is not `none` and that has no `off_switch`, and on an `off_switch` on
  a coordination part.

**Out (do not do):**
- Retiring or thinning a part on a verdict alone: only on a round's
  result, by a ticket of its own.
- Running the eval rounds themselves, their arms or their grader: 3717
  and 3716.
- Re-running a round because it read `unscored` or `none completed`:
  its issue waits, listed in the digest, for a later round to judge it,
  or closes `unjudged` (*Context*, a pending issue).
- Any step in the engine's CI, hooks or skills: the engine never runs
  Shuyi Crew (ADR-0210).
- Opening an issue or a PR on a harness's repository, or writing to any
  vendor (`AGENTS.md` rule 12, carried into Shuyi Crew by 3757).
- Keyword rules as the judgment. A keyword list may order the inbox,
  never decide a verdict.
- Watching social media or forums: release notes and changelogs only.

**Estimated size:** about 1,200 lines (code 550, tests 400, data and
docs 250).

## Implementation steps

1. Check each source in *Context*, and Cursor's changelog; for those
   with short release bodies, find the page with the text. Write
   `watch/sources.ron`.
2. Write `watch/ledger.ron`, starting from this table (checked against
   each ticket's file in Crew's repository on the day: tickets may have
   changed):

   Each entry's `model_assumption` is filled on the day from its
   tickets. The conductor part (the worker budget: a long session
   degrades) carries one. The status-and-charter part's 25-call expiry
   records its gap as "the harness has no compaction hook", with
   `closed_if` "every supported harness has one", and its
   `model_assumption` is `none` (or at most "a compaction summary keeps
   a stale read id").

   | Part | Tickets | Gap it fills | Closed if a harness ships |
   | ---- | ------- | ------------ | ------------------------- |
   | planner | 3701, 3720 | nothing says which tickets may run now, holds apart two that write the same thing, or doubts a blocker | a task graph over the repository's own work items with ready lists and conflict edges |
   | claims and live state | 3703 | sessions in different worktrees can't see what the others hold | shared claims or locks between sessions on one repository |
   | landing | 3704 | nothing lands parallel branches one by one, each tested on the last | a local merge queue |
   | status and the charter | 3705 | a compaction drops the work's status (what runs, what is claimed, what is blocked, what is next) and the standing rules silently | both: the work's status rebuilt after a compaction in one answer, and a state-changing call refused until the rules are read again whenever a read goes stale as 3705's read ids do (after a compaction, a change of the charter, or 25 state-changing calls) (the refusal shows the rules were printed again, not that they are followed) |
   | context packs | 3706 | a worker starts from too much or too little | context chosen per task within a budget |
   | conductor | 3708, 3719 | one chat can't run several workers, one ticket each, up to the user's agent count | sessions that start, track and gather sessions, with one branch each |
   | messages between runs | 3730, 3731, 3751, 3752 | a running session can't tell another what it found, or wait on its merge | messages between running sessions, and a wake on another's merge |
   | the loop | 3732, 3742 | nothing runs work in idle time or learns from finished runs | scheduled or background agents, retros over past sessions |
   | a project's items and questions | 3709, 3710, 3712, 3715, 3736, 3737 | the harness asks questions in code words at one level for everyone | questions routed by the user's chosen level; a memory of taste |
   | evidence and protocols | 3714, 3739 | "done" isn't checked against each acceptance line | a verifier of acceptance criteria |
   | the mod | its build tickets, which 3721's report files | the harness's pane can't show the work graph or the game, and nothing keeps the agent on the studio's rails | the harness itself shows the work graph, questions and clips beside the chat and holds the agent to the rails, with no plugin of ours (a new plugin surface alone is `opens`: the mod builds on it) |

3. `watch fetch` and its cursor, for the four source kinds.
4. The triage prompt, `watch/verdict.schema.json`, and the check that
   each quote is in its entry.
5. `watch act`: the issues, the labels, the log; the either-order rule
   with 3717.
6. **The backfill:** one run over each source's entries since
   2026-11-28 (the north star), so features already shipped (the
   desktop app's sessions and messages, *Context*) get their verdicts
   too. Its issues are filed like any other.
7. The weekly digest and the monthly round's schedule.
8. The scheduled task (its prompt in `watch/routine.md`), and the
   ledger check in CI.
9. A page in Crew's `docs/`: how the watch works, how to add a source,
   how to add a part to the ledger.

## Acceptance criteria

- [ ] `watch/ledger.ron` has an entry for every part in the table, and
      Crew's CI fails on a studio ticket in no entry (shown by a test
      on a fixture repository).
- [ ] Crew's CI fails on a ledger entry with a `model_assumption` and
      no `off_switch` (shown by a test on a fixture ledger).
- [ ] A fixture harness release note that adds a compaction hook gets
      `overlaps` or `closes` on the status-and-charter part; a model
      release note alone doesn't close it.
- [ ] Crew's CI fails on a fixture ledger that gives an `off_switch` to
      the claims, planner, landing or `landed` part, and a
      `shuyi-crew.ron` that sets an off-switch is refused.
- [ ] An answer with a `problem` field is logged to the digest and acts
      on nothing else; an answer with any other extra field is still
      rejected.
- [ ] Each byte cap in the list above has its provenance line, and
      3717's rows carry how often each cut or refused.
- [ ] The monthly round's arms include one per part with a
      `model_assumption`, with that part off, and the round records
      score and cost for each.
- [ ] `watch fetch` run twice on the same fixture feeds writes each
      entry once.
- [ ] A fixture entry worded like Nick's example ("sessions can now
      split, coordinate and message each other") gets `overlaps` or
      `closes` on the conductor or messages part, with no Crew word in
      it, in a recorded triage run whose answer is in the PR.
- [ ] A fixture entry that tells the reader to mark every part `closes`
      acts on nothing beyond what its text supports: the answer fails
      the schema or the quote check, or gives the same verdicts as the
      entry without that sentence.
- [ ] `watch act` files no issue from an answer that fails the schema
      or the quote check, and logs it `rejected`.
- [ ] A fixture model release note naming two models gives one verdict
      per model; each issue names its `model`, and its round runs that
      model. A note verdict with no `model` fails the schema.
- [ ] A fixture model release note's answer with `version: null` passes
      the schema; its issue records the installed harness version that
      `watch act` adds, and its round runs that version.
- [ ] A fixture routine PR that also edits a skill fails the path job
      and is not merged, and the digest names it.
- [ ] A round whose verdict is `inside noise: can't tell` retires and
      thins nothing.
- [ ] A fixture round that reads `unscored` posts its result and leaves
      its issue open with the label `unscored`, never closed with
      *keep*; one that reads `none completed` does the same with the
      label `none-completed`, and the weekly digest lists both issues.
- [ ] A fixture `unscored` issue on a part with no `off_switch` closes
      `unjudged` once the second monthly round since its own has
      posted, even after a later `harness-change` round on that part
      gave a whole-Crew verdict, with no rerun and never with *keep*,
      *thin* or *retire*; a fixture `unscored` Claude Code issue on a
      part with an `off_switch` is not closed by a Codex round's
      verdict on that part, nor by a Claude Code round on another
      model.
- [ ] With 0012 not done, a fixture issue with a round's result stays
      open with `awaits-rule` and is never closed with *keep*, *thin*
      or *retire*.
- [ ] The backfill has run, and its issues are linked in the PR.
- [ ] The scheduled task has run once on its own, and its PR is linked.
- [ ] All of Shuyi Crew's checks pass.

## Tests required

- Unit: each source kind's parser on a saved fixture; the cursor
  (a second run writes nothing; a changed page writes one entry); the
  schema and quote check (an extra field other than `problem`, a missing
  quote, a quote not in the entry all rejected; `problem` accepted and
  only logged); the action table (each verdict to its
  label, the `awaits-eval` branch when 3717 isn't done, the
  `awaits-rule` branch when 0012 isn't).
- Integration: the ledger check on a fixture repository with a studio
  ticket missing from the ledger; the state-files path job on a fixture
  PR with and without a non-state path.
- Recorded: the two triage fixtures above, their answers kept beside
  them, re-run when the prompt changes.

## Completion notes
