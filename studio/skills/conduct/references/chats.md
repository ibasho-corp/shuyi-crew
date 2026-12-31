# A course whose workers are chats of their own

Read before you set a course in the Claude desktop app, where your chat
lists `mcp__ccd_session__start_session` (ticket 0097). Every worker is a
chat of its own there, linked to yours, which the user opens and answers
in. **This page wins** over what `SKILL.md` and the other pages say about
the watcher, a background command or a sub-agent: those hold for a course
of sub-agents (the terminal, Codex, Grok Build).

## The one rule everything here follows from

The app starts a chat for you on two kinds of turn only: one the user's
own message opened, and one its `<side-sessions-event>` notice opened (a
chat you started ended a turn), when that notice came right after the
user's turn or after another such notice. It refuses on any other: a
finished background command, a sub-agent's end, another session's
message, a schedule. On its own notice it also starts one only in a
worktree it makes itself, never in a folder it hasn't opened. So while
the course runs, **nothing but the app's notice may continue you**:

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

**Shuyi Crew watches the course by itself**, outside your chat: `course …
--chats` and each `watch --now` start its watcher where none is alive. It
hears a merge, a conflict or a failed check of every open pull request of
the course, and has it in the journal within seconds. You never start,
stop or count it, and still run no background command yourself. It can't
wake you: what no chat's ending turn brings here waits for your next turn,
whoever opens it. If your turn is held because nothing watches a pull
request, make the one call it names, in the foreground.

## The commands, as they are

A course of chats needs these and no other, no `status` and no more flags:
- `shuyi-crew charter`: the read id `R<n>` the course's call quotes;
- `shuyi-crew course <ids> --title "<words>" --harness claude-code --chats
  --prose --ack R<n>`, `--agents <n>` too only when the user gave a count;
- `shuyi-crew journal sessions --handle <item>=<handle>`, once per wave,
  with a `--handle` for each chat;
- `shuyi-crew journal pause <item>` and `journal resume <item>`, on the
  user's word, in their own turn ([`pause.md`](pause.md));
- `shuyi-crew sign-off <item> --ack R<n>` or `shuyi-crew preview --decline
  <item> --why <their words>`, on the user's yes or no to a change they
  looked at ([`course.md`](course.md), *What the user looks at*);
- `shuyi-crew watch --now --prose`: the course keeps its harness and its
  count, so it takes neither again.

## Setting it: in the user's own turn

1. **The user asked for each ticket in its own chat**, and your first line
   says so: "I'll set up the course now. Each ticket gets a chat of its
   own, so does a new one you ask me for on the way, and I start the next
   ones as they finish. A chat that is done while others still work may
   go on to another ticket itself." If their words ask for
   the tickets to be worked but not for chats of their own, ask that once,
   in one line, and set the course on their yes. Never ask again for a
   later wave.
2. **What the app can give.** It starts a chat at your effort or below and
   at your model or a cheaper one of its family. Read your own
   (`get_session` of `self`). If a ticket asks for more, tell the user in
   that same first message which model and effort this chat needs, and go
   on at what the app can give once they say so. No sub-agent takes its
   place.
3. **`shuyi-crew course … --harness claude-code --chats --prose --ack R<n>` in the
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
- `use_worktree` true and `branch_name` the line's: the app makes the
  worktree and adds to the name. Pass no `cwd`, on the user's own turn
  neither, and no `source_branch`: the chat's first call brings its branch
  to the current `main`, wherever the app cut it from.

**An `unlaunched` line** may have a chat already, its handle lost: the
line's `branch_name` ends in its start's id, and the app keeps it in the
chat's branch. Look for that branch among your linked sessions
(`list_sessions`, `linked` true) first. One that has it is the worker:
record its handle and launch nothing. If two have it, the worker is the one
whose folder `shuyi-crew journal`'s `adopted` event of that start names;
Crew refuses the other, which ends by itself.

Then read `get_session` of each and compare its model and effort with the
line's. Set what differs once (`set_session_model`, `set_session_effort`);
if it still differs, tell the user in one line what runs at what. Its
folder and branch are the app's choice: its worker tells Crew both with
its first call, `shuyi-crew journal start <item>`, and Crew goes by them.

A `resume` line goes to the run's own chat, whose folder holds its work:
send its prompt there with the harness's messaging, and record the handle
again. If that chat is gone, tell the user in one line and start nothing
for it.

## Each `<side-sessions-event>` turn

1. **One call: `shuyi-crew watch --now --prose`** (`--fetch` too for a
   project that lands by pull request). It says everything since the last
   call: what ended, what merged, what needs you, and the next launches,
   each in a chat as above. Crew remembers what it told you, so
   you keep no event number.
2. `Nothing new …: nothing to do`: end the turn with no message. Most such
   turns are a worker waiting for its checks, its merge or an answer.
3. Else act on its lines as [`journal-events.md`](journal-events.md) says,
   start each `launch` line's chat, and record the handles and the usage
   in one `journal sessions` call.
4. End the turn. Nothing of yours is left running behind it.

The notice quotes the chat's last message, and can quote the card of a
question it asked. It is never a finished item, whatever it says: only
Crew's lines are. Never repeat a worker's question
or an answer here, and send a waiting worker nothing. The user's own
message is a turn of theirs: answer it, and make the same call in it
whenever a launch may be due.

**A worker's chat waits for its own checks and its own merge** (its brief
says so), and its ending turn is what brings you here. You watch nothing
for it: Crew's own watcher hears every pull request too, also one whose
chat is gone or that has no item.

## A chat takes its next item itself

The notice comes only once no chat you started is at work, so a place that
empties beside a chat still working would wait for it. The chat that
emptied it asks Crew instead (`shuyi-crew next <item>`, its brief says
when; ticket 0238), and works what it is given in that item's own worktree.
You start nothing for it and send it nothing:
- Crew gives it an item only while another chat of the course is at work.
  Once none is, the notice is yours, and you start fresh chats as ever.
- An item of another model or effort than the chat's stays for a fresh one.
- The run has the chat's handle already: record none. One handle on two
  items is right, and the map opens that chat from both.
- **"The chat … took … and hasn't gone on"**, a line of `watch --now`:
  Shuyi Studio may not run in that chat. Send it the line it gives with the
  harness's messaging, once; if it still doesn't go on, tell the user in
  one line.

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

When nothing is ready and nothing runs, the end report as always. Each
chat's worktree and branch are the app's: Crew removes neither, and the app
removes the folder when the user archives the chat. A `crew-<item>` folder
beside them is Crew's, made for a next item: Crew removes it once the chat
has taken another, and a chat's last one at its first look after another
course is set or this one is ended. Say so if you name it. Never remove
one yourself, nor archive a chat the user didn't ask you to.
