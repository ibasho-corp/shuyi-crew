---
id: "0238"
title: "A worker's chat that has handed in takes the course's next ticket itself, compacted between the two, so a course of chats is no slower than one of sub-agents"
type: feature
milestone: "0.4.0"
model: opus-5.6 / gpt-6.1-sol
effort: high
status: in-progress
blocked_by: ["0097"]
nick_input: none
completed:
---

# 0238 — A worker's chat takes its next ticket itself

## Context

Since 0097 each worker of a course in the Claude desktop app is a chat of
its own, and the conductor starts the next ones on the app's
`<side-sessions-event>` turns only. That event comes when no chat it
started is working. So a course runs in waves: a worker that finishes
early leaves its place empty until the slowest of its wave has stopped,
where a course of sub-agents refills each place at once (the rolling
refill). Nick won't call workers as chats finished while they make a
course slower.

The way out needs no start and no message from the conductor: the chat
that has just handed in asks Crew for its next item and works it. It is
part of the group "Workers as chats" (0097, 0226).

**Ready on landing:** 0097's pull request writes this ticket and
finishes its only blocker.

What is known:
- A worker's chat waits for its own pull request's checks and merge
  (0097). A next item begins once the last one's work is handed in and
  nothing of it is left for this chat but that wait, or after the merge:
  the implementer decides which, by what keeps a red check fixed in the
  chat that caused it.
- `$.session.compact({ instructions })` compacts a chat from a plugin's
  hook, between turns; Studio's hooks call it for the conductor (0122,
  `studio/hooks/compact.ts`).
- *Not known, to be proved first:* how the chat goes on after that
  compaction, with nobody typing in it. Whatever does it says openly that
  it is the plugin, never the user. The app's rules on starts and
  messages are respected, and a refusal is reported, never worked around.

**Moved here from 0097** (2026-12-25): its recorded run with a real pull
request. 0097's scratch courses had no remote, so nobody has yet seen a
worker's chat get its pull request's events in a live course, nor
counted that the conductor's chat gets none. This ticket needs a live
course of chats anyway.

Effort `high`: two items in one chat touch the journal's starts, the
worktrees, the claims and the brief at once.

## Nick input

None.

## Scope

**Touches:** `crates/shuyi-crew/src/next.rs`, `crates/shuyi-crew/src/main.rs`, `crates/shuyi-crew/src/step.rs`, `crates/shuyi-crew/src/conduct.rs`, `crates/shuyi-crew/src/landed.rs`, `crates/shuyi-crew/src/now.rs`, `crates/shuyi-crew/tests/next.rs`, `studio/hooks/compact.ts`, `studio/hooks/register.tsx`, `studio/tests/compact.test.tsx`, `studio/skills/conduct/references/chats.md`, `studio/skills/conduct/references/worker-brief.md`, `docs/course.md`

**In:**
- **One call for the next item.** A worker's chat that has handed in asks
  Crew for its next one. Crew answers from the same plan, cap, order and
  holds as `step`, journals the start with this chat's handle, makes the
  worktree and branch, and names the new brief; or says there is none,
  and the chat ends as today. Two chats that ask at once, or a chat and
  the conductor's `watch --now`, never get one item twice.
- **Fresh chats are preferred when the app allows a start.** On a
  `<side-sessions-event>` turn the conductor still starts new chats for
  what is ready. A chat takes an item itself only for a place that would
  otherwise stay empty.
- **An item this chat can't run stays for a fresh one**: one whose model
  or effort differs from the chat's.
- **Compacted between two items.** Crew decides when, and what the
  summary keeps (the course, the new brief's file, what is still open of
  the last item) and drops (the last item's work). The plugin's hooks,
  not the pane, only pass that on, so it works with the pane closed.
- **The switch.** The chat works the next item in that item's own
  worktree, on its branch. Its reads, claims, commits and read id are the
  new item's; nothing of it lands in the last worktree, which a later
  step can remove.
- **The user's opening words** for a course of chats say that a chat may
  go on to another ticket, so nobody is surprised by it. The map shows
  the chat on the item it works now, and opens it from there.
- **The recorded run of 0097**: a live course of chats on a project that
  lands by pull request, where at least one item's pull request gets a
  failed check or a review. It checks 0097's rule that a worker's pull
  request is bound to the worker's own chat, with Auto-fix on there; what
  it shows to be wrong is fixed here.
- **A question** the user is asked in a chat holds that chat: it takes no
  next item while it waits.

**Out (do not do):**
- Starting a chat from a worker, or any way around the app's rule on
  starts.
- A message that stands in for the user's word.
- Courses of sub-agents, which keep the watcher and the rolling refill;
  Codex and Grok Build.

## Implementation steps

A suggested plan. Step 1 comes first, since the rest depends on it.

1. Prove, in a scratch project, that a chat goes on by itself after a
   compaction its plugin asked for, and in another worktree. If the app
   or auto mode refuses, stop, write its exact words here, and say what
   is left.
2. The call and its guard against handing an item out twice.
3. The brief's end, `chats.md` and the opening words.
4. The hooks: compact at Crew's word, then go on.
5. Measure a course with uneven items both ways.
6. 0097's recorded run; it can be one of step 5's courses.

## Acceptance criteria

- [ ] A chat that hands in gets the course's next item in the same chat,
      with no start and no message from the conductor.
- [x] No item is handed out twice, whoever asks at the same moment.
- [ ] A course whose items differ much in length isn't measurably slower
      than the same course with sub-agents and the rolling refill; both
      times are in the completion notes.
- [ ] A chat that did three items one after another still works to its
      brief on the third: its worktree, its branch, its claims, its
      report, its question to the user and its landing.
- [ ] The chat is compacted between two items with the pane closed, at
      Crew's word, and what makes it go on names the plugin.
- [x] When the app allows a start, a fresh chat is used.
- [ ] From 0097: in a recorded course with at least one item whose pull
      request gets a failed check or a review, the conductor's session
      holds no `ci-monitor-event` for any item's pull request, the
      worker's session holds each one, and the pull request's status
      names the worker's session as the bound one. The completion notes
      give the pull request, the count of such events in each of the two
      sessions (0 in the conductor's) and how they were read (the app's
      session event list or an exported transcript).
- [ ] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- `crates/shuyi-crew/tests/next.rs`: the next item, none left, an item of
  another model or effort left alone, a waiting question, two askers at
  once, an asker beside `watch --now`.
- The plugin's tests: the compaction is asked for only at Crew's word,
  with its instructions, and never for a chat that isn't a worker's.
- A recorded run of the uneven course and of the chat with three items.
- 0097's recorded run with a real pull request, as its criterion says.

## Progress

Built and tested; what is left is the live part, which needs Nick's go.

**Step 1, proved in `claude -p` sessions** (Claude Code 2.1.353, model
Haiku, scratch projects, 2026-12-26; not in the desktop app itself):
- `$.session.compact()` is refused: "not available in a headless (-p / SDK)
  session yet: compaction here runs inside a turn (a /compact prompt); catch
  it and carry on". `$.command.run({ command: 'compact', args })`, the
  engine's own call for a slash command, compacts the chat with those
  instructions: 5.1, 4.8 and 6.4 s, at 44K, 44K and 62K tokens.
- `$.prompt.submit({ text })` then opens the next turn by itself. The model
  reads it as the plugin's: asked who had sent it, it named the plugin.
- `EnterWorktree` took the chat from one worktree under `.claude/worktrees/`
  to a second and a third, a compaction before each; its commits landed on
  each one's own branch.
No refusal but the first call's was met, and nothing was worked around.

**Measured with stand-ins, not with real workers** (2026-12-26, this
branch's debug build, real Crew calls, real worktrees): seven items, one of
240 s and six of 60 s, two at once, each worker a process that sleeps its
item's length and then hands in.

| The course | Time |
| --- | --- |
| Sub-agents, the rolling refill | 307.2 s |
| Chats that take their next item (this ticket) | 332.3 s |
| Chats, waves only (0097) | 426.5 s |

The difference to sub-agents is five handovers of 7.2 to 7.6 s, one after
another: about 1 s of Crew's calls, and 6.4 s put in for the compaction,
the longest seen above. On items of a minute that is 8%; per item of half an
hour it is 0.4%. The stand-ins leave out what no script can time: a long
chat's compaction, and for sub-agents the conductor's own turn at each
refill. So the criterion on speed stays open until the live run.

**Not known until the live run:** whether the app takes both calls, what
auto mode says of a turn the plugin opened, how long a chat of 200K tokens
or more takes to compact, and 0097's pull-request events.

**Taken in from `main`** (2026-12-26: 3752, 0212, 0136). What `next` does
changed with it:
- A pull request that needs the base taken in (0212) is work again. One of
  the chat's own comes first: `next` names it (`None yet: …`) and gives no
  item. Another chat's takes its place in the course's count, as in a step.
- A chat that waits for another item to land (`wait-for`, 3752) is at no
  work, as one that asks: it alone gives no other chat a next item.
- The words a chat goes on with say to go back for a `[shuyi-landed]` line
  of its last item too, and to read that inbox in that item's worktree.
- 0136 changed nothing here: a promise is kept by the branch it was made
  on, and the hook still prints it at the compaction between two items.

**Draft until the live run.** Left: that run, the notes, `ticket done`,
CodeRabbit's one review, `gh pr ready`.

**The live run is prepared** in `D:/shuyi-crew-demo-0238`, a local
repository with no remote: four tickets, two at once. N01 is long; one chat
should do N02, N03 (its check on GitHub fails first) and N04. `bin/` and the
plugin's copy are this branch's, after that merge. It has no made-up
question any more, so it does not show the third item's question to the
user, which the criterion on three items names: that part needs another
proof. It needs, from Nick: a private scratch repository on GitHub with that
folder pushed to it, and one message in a chat opened there: "Work N01 to
N04, each in a chat of its own, two at once." Nick has not agreed to it yet.

## Completion notes

*(Filled in by the session that completes the ticket.)*
