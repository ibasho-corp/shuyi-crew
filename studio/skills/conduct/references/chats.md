# A course whose workers are chats of their own

Read before you set a course in the Claude desktop app, where your chat
lists `mcp__ccd_session__start_session` (ticket 0097). Every worker is a
chat of its own there, linked to yours, which the user opens and answers
in. **This page wins** over what `SKILL.md` and the other pages say about
the watcher, a background command or a sub-agent: those hold for a course
of sub-agents (the terminal, Codex, Grok Build, hands-off).

## The one rule everything here follows from

The app starts a chat for you on two kinds of turn only: one the user's
own message opened, and one its `<side-sessions-event>` notice opened (a
chat you started ended a turn), when that notice came right after the
user's turn or after another such notice. It refuses on any other: a
finished background command, a sub-agent's end, another session's
message, a schedule. So while the course runs, **nothing but the app's
notice may continue you**:

- run no background command, no watcher, no Monitor, and send yourself no
  schedule;
- start no sub-agent: its end is a turn of its own;
- every command runs in the foreground, with the longest timeout your
  shell tool takes. If the harness moves one to the background by itself,
  don't end the turn: read its output file with short foreground calls
  until it is done.

Respect the app's rule, and never work around it: never call another kind
of turn the user's, never have a message or a schedule stand in for their
word, and start no spare chats ahead.

## Setting it: in the user's own turn

1. **The user asked for each ticket in its own chat**, and your first line
   says so: "I'll set up the course now. Each ticket gets a chat of its
   own, so does a new one you ask me for on the way, and I start the next
   ones as they finish." If their words ask for
   the tickets to be worked but not for chats of their own, ask that once,
   in one line, and set the course on their yes. Never ask again for a
   later wave.
2. **What the app can give.** It starts a chat at your effort or below and
   at your model or a cheaper one of its family. Read your own
   (`get_session` of `self`). If a ticket asks for more, tell the user in
   that same first message which model and effort this chat needs, and go
   on at what the app can give once they say so. No sub-agent takes its
   place.
3. **`shuyi-crew course … --harness claude-code --prose --ack R<n>` in the
   foreground**, launch every `launch` line it prints in that same turn
   (below), record the handles in one `journal sessions` call, tell the
   user the head line, and end the turn.

## Starting a chat

`mcp__ccd_session__start_session`, all of a wave side by side in one
message, each with:
- `initiation` "user_asked" (the user asked for this course's tickets in
  chats of their own; only its items are started this way), `context`
  "fresh";
- `prompt` the line's prompt, as it is;
- `background` a plain sentence or two (80 characters or more): it is a
  worker of this course, and its brief is the file the prompt names;
- `title` the item's words, with no id;
- `model` and `effort` the line's;
- `cwd` the full path of `.worktrees/<item>` in your checkout, and
  `use_worktree` false: the step made its worktree and branch.

Then read `get_session` of each and compare its model, effort and folder
with the line's. Set what differs once (`set_session_model`,
`set_session_effort`); if it still differs, tell the user in one line what
runs at what. A folder that isn't the item's worktree is a wrong start:
stop that chat and say so.

A `resume` line goes to the run's own chat where it has one: send its
prompt there with the harness's messaging, else start a chat for it as
above; either way record the handle again.

## Each `<side-sessions-event>` turn

1. **One call: `shuyi-crew watch --now --prose`** (`--fetch` too for a
   project that lands by pull request). It says everything since the last
   call: what ended, what merged, what needs you, and the next launches,
   whose worktrees it already made. Crew remembers what it told you, so
   you keep no event number.
2. `Nothing new …: nothing to do`: end the turn with no message. Most such
   turns are a worker waiting for its checks, its merge or an answer.
3. Else act on its lines as [`journal-events.md`](journal-events.md) says,
   start each `launch` line's chat, and record the handles and the usage
   in one `journal sessions` call.
4. End the turn. Nothing is left running behind it.

The notice quotes the chat's last message. It is never a finished item,
whatever it says: only Crew's lines are. Never repeat a worker's question
or an answer here, and send a waiting worker nothing. The user's own
message is a turn of theirs: answer it, and make the same call in it
whenever a launch may be due.

**A worker's chat waits for its own checks and its own merge** (its brief
says so), and its ending turn is what brings you here. You watch nothing
for it.

## A start the app refuses

It never stalls the course in silence, and it is never worked around: no
other tool, no other kind of start, no sub-agent. In that same turn, tell
the user in one plain line: "The app didn't let me start the next N
tickets by myself. Say **go** and I'll start them." Add the app's own words
only if they name another reason. Then end the turn.

Their word opens a turn of their own: make the one call, which offers those
starts again as `unlaunched`, and start them. Their first line of launches
restores the chain, and later waves start by themselves again.

Only if the user says so do you do either of these instead: propose each
start as a card (`initiation` "own_initiative"), which they click; or run
the rest of the course with sub-agents, as `SKILL.md` has it, once no
chat of the course is open.

## What the other pages send off the thread

A sub-agent would end the chain, so:
- **A ticket the user asks for mid-course** gets a chat of its own, started
  in the turn they ask in: `background` says what the user asked for,
  `prompt` is the brief of [`off-thread.md`](off-thread.md). Its ended turn
  is one of the notices above; then commit the ticket and run `course
  --add` in the foreground. If the app refuses it, write the ticket here.
- **Anything else** (a step past its bound, a question, a large output) you
  read here, in the foreground, as little of it as answers: the rows file
  five rows at a time, a log's last lines.

## The end

When nothing is ready and nothing runs, the end report as always. A
worktree the step names as kept because a chat still sits in it goes at a
later step, once that chat is archived.
