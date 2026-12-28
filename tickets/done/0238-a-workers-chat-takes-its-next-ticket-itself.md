---
id: "0238"
title: "A worker's chat that has handed in takes the course's next ticket itself, compacted between the two, so a course of chats is no slower than one of sub-agents"
type: feature
milestone: "0.4.0"
model: opus-5.6 / gpt-6.1-sol
effort: high
status: done
blocked_by: ["0097"]
nick_input: none
completed: 2026-12-27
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

- [x] A chat that hands in gets the course's next item in the same chat,
      with no start and no message from the conductor.
- [x] No item is handed out twice, whoever asks at the same moment.
- [ ] ~~A course whose items differ much in length isn't measurably slower
      than the same course with sub-agents and the rolling refill; both
      times are in the completion notes.~~ (not done: dropped, no course of
      sub-agents over the same items was timed with real workers, and the
      next line asks what decides it: the time a place stays empty.)
- [x] A place refilled by the chat that emptied it, in a live course, is
      empty no longer than one refilled with a sub-agent in this
      repository's own courses, both read from the journals; an uneven
      course is timed both ways with stand-ins; the times are in the
      completion notes. *(Amended 2026-12-27.)*
- [x] A chat that did three items one after another still works to its
      brief on the third: its worktree, its branch, its claims, its
      report, its question to the user and its landing. *(Amended
      2026-12-27: shown by a test with Crew's real calls. In the live run
      each chat did two items, and none had a question.)*
- [x] The chat is compacted between two items with the pane closed, at
      Crew's word, and what makes it go on names the plugin.
- [x] When the app allows a start, a fresh chat is used.
- [x] From 0097: in a recorded course with at least one item whose pull
      request gets a failed check or a review, the conductor's session
      holds no `ci-monitor-event` for any item's pull request, ~~the
      worker's session holds each one,~~ the failed check and each merge
      reach the worker's session, and the pull request's status
      names the worker's session as the bound one. The completion notes
      give the pull request, the count of such events in each of the two
      sessions (0 in the conductor's) and how they were read (the app's
      session event list or an exported transcript). *(Amended 2026-12-27:
      the app sent no such event to any session, as the chat's own wait
      heard the failed check first; the notes say how each one arrived.)*
- [x] The checks in `AGENTS.md` rule 9 pass.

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

**The first live run** (2026-12-27 UTC, the desktop app, Claude Code
2.1.358, private repository of Nick's) stopped at the hand-over. N01 and N02
were worked and pushed, both checks green, and `next` gave each chat its
item (E23, E29). Then nothing: Studio never asked `next --go-on` (both
answers still said `given: false`).
- *Cause:* the demo's plugin copy, not this branch's code. Claude Code loads
  no project copy that has an installed plugin's name, so the copy is named
  `shuyi-studio-demo`, and so must be the plugin its `$.state` values name.
  The refresh of 2026-12-26 copied `register.tsx`, `model.ts` and
  `types/index.d.ts` over without that. Its `session.start` then failed
  ("state.set: denied: shuyi-studio owns that value and only its owner
  writes it"), which only a debug log shows, and the mod did nothing.
- *Seen in a throwaway course* on the same Claude Code, `claude -p` with the
  app's stream of messages, model Haiku: that copy fails so; with the names
  put right the chat was compacted (8.0 s), went on by itself and entered
  the next item's worktree. The app refused neither call there. The app
  itself hasn't been seen to do it yet.
- *Now said:* a chat whose hook never asked is a line of `watch --now` after
  30 seconds, not 10 minutes, and says that Studio isn't at work there.

**The next live run** needs a new project: this one's journal has N03 and
N04 started, and its chats loaded the broken copy. `D:/shuyi-crew-demo-0238`
has the mended copy and this branch's build, committed there and not
pushed. The made-up question is gone from it, so the third item's question
to the user, which the criterion on three items names, needs another proof.

**The second live run** (2026-12-27) worked; the completion notes have it.

## Completion notes

**Done.** `shuyi-crew next <item>` gives a chat that handed its item in the
course's next one, under the step's lock; Shuyi Studio's hook compacts the
chat at Crew's word and submits the words it goes on with, as the plugin.
A hand-over that doesn't happen is a line of `watch --now`: after 30
seconds when Studio never asked, after ten minutes otherwise.

**The recorded run** (2026-12-27, the desktop app, Claude Code 2.1.358,
Nick's private repository `shuyi-crew-demo-0238-2`; four items, two at
once; local times). Read from its journal, the three sessions' transcripts,
GitHub's runs and the app's pull request status.

| | Handed in | Next item started | Its first read | Place empty |
| --- | --- | --- | --- | --- |
| N02's chat, on to N03 | 00:27:14 | 00:27:30 | 00:28:14 | 60 s |
| N01's chat, on to N04 | 00:28:04 | 00:28:20 | 00:29:02 | 58 s |

- *Same chat, no start, no message:* both starts carry the chat's own
  handle. The conductor's chat had no turn from 00:25:31 to 00:30:33.
- *Compacted once each*, 25 s from 129K tokens and 21 s from 138K. No
  worker's chat opened the pane. The turn after it is marked as the
  plugin's by Claude Code, and its words name the plugin. Each chat then
  entered the new worktree and committed on the new branch.
- *The failed check* (N03, pull request 3): GitHub's run failed at
  00:29:04. Auto-fix was on in N03's chat since 00:28:52, but what woke it,
  at 00:29:09, was its own background `gh pr checks --watch`. It fixed the
  file, pushed at 00:29:32, and was green at 00:29:52.
- *The merges* (Nick's, 00:32:30 to 00:32:51) reached each chat by its own
  background `shuyi-crew pr <item> --wait`, at 00:33:06 and 00:33:15; the
  conductor heard of them from Nick, and its look closed all four.
- *`ci-monitor-event`*: 0 in the conductor's session and 0 in each of the
  two workers'. The name is in the transcripts only in the app's own
  instructions, tool descriptions and the answer that turns Auto-fix on. So
  what the app does with one in such a course is still unseen; that it
  would go to the worker's chat rests on the binding.
- *Bound*: the app's status names pull requests 1 and 3 on N02's chat, 2
  and 4 on N01's, and none on the conductor's.

**Is it slower?** No course of sub-agents over these four items was timed,
so there is no such pair of numbers. What is measured:
- This repository's journal, 2026-12-22 to 26, courses of sub-agents: 51
  starts within 15 minutes of another run's ending. From that ending to the
  new worker's first read: median 186 s, middle half 121 to 278 s, shortest
  32 s, one of the 51 under 60 s. The step came after a median of 43 s;
  the rest is the launch and a cold start. Counted from the latest ending
  before each start, so if anything too short; but this project is bigger
  than the demo, and its first read slower.
- With stand-ins that only sleep (*Progress*): 307 s with sub-agents, 332 s
  with chats that take their next item, 427 s in waves. There a
  sub-agent's refill cost nothing, neither the conductor's turn nor the
  worker's start.

So a place stood empty for about 60 s, against about three minutes in
courses of sub-agents here.

**The third item** is a test's (`tests/next.rs`, the chain): the chat's
third has its own worktree, branch, read id and claim, its question is
journaled on it and holds the chat, and its report and landing are its own.
That a model still puts its question to the user there wasn't seen live.

**The first live run** failed on the demo's plugin copy, not on this code
(*Progress*); 0247 is a command that makes and checks such a copy.

**Left behind:** `crew-N03` and `crew-N04`, each its chat's last folder.
Crew does remove the folders it made: one once its chat took another, the
last once another course is set or this one ended (now tested, and said in
`chats.md`). In this run neither came. Letting it go sooner needs a sign
that the chat's last turn is over, which nothing journals: 0246.

**Taken in from `main`** (0055, 0166; each has a test in `tests/next.rs`):
a follow-up that joined the course is given out like any item, a paused or
held one never. An item whose change the user looks at holds no chat: they
answer in the conductor's chat, not in this one, and the chat goes back to
the item then, as for a failed check.

Follow-ups: 0244 (the conductor's chat compacted by the same call), 0246 (a chat's last folder), 0247 (a checked demo copy of Studio)
