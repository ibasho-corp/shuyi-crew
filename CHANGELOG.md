# Changelog

The releases of `shuyi-crew` and `shuyi-crew-plan`, which share a
version. Each entry names the tickets it comes from (`tickets/done/`).
A released section stays as it was released. A change not yet released
has its entry in its ticket's own file, `changelog/<NNNN>.md`, never
here: the release collects those files into its version's section, under
an empty `## Unreleased` (`docs/releasing.md`).

## Unreleased

## 0.4.1 — a big course is watched again

On a course of many open runs, the watcher takes seconds where it took
minutes, and hears a merge soon after it starts. GitHub's open pull requests
are read a few at a time. A pull request the main chat opens joins the course
by itself, and a run whose pull request merged is no longer offered again
because its local branch is behind.

### `shuyi-crew`

- The watcher's pass over a big course takes seconds, where 50 open runs
  took it 13 minutes and nothing was heard meanwhile: one git reads every
  branch, one merges every pair, and how two commits merge is kept in the
  store, so neither the next pass nor the next watcher merges a pair again
  whose branches didn't move (0264).
- The watcher hears a merge within seconds of its start, however long it takes
  to look for conflicts between branches: it looks at GitHub first and does
  the rest beside the listening. One at work on a long step no longer counts
  as stopped, so the conductor's turn isn't held for it (0291).
- A course with 50 open pull requests has them read (0294). GitHub is asked for
  a few at a time, and gave up on all of them at once before. A call that fails
  keeps no other pull request from being read, and one that wasn't read is
  still heard live.
- A pull request that the main chat or one of its sub-agents opens during a
  course joins it by itself, however it was opened: nobody has to remember
  `pr --add`. Once every check is green, the main chat is told once for each
  commit that the merge is the user's (0295).
- A run whose pull request GitHub updated from `main` before it merged is
  closed as landed, though its local branch never got that update (0307). It
  was called merged "without the branch's tip" and offered again. Now only a
  commit the merge lacks does that, and where it can't be told, the run waits
  on and a note says why and how to close it.

## 0.4.0 — pull requests that merge themselves, and each worker in its own chat

A project can now have Crew merge each pull request itself, once it is
ready. In the Claude desktop app each worker is a chat of its own, which
asks you its questions there and goes on to the next ticket while others
still work. On GitHub, a course's open pull requests are watched live, so a
merge, a conflict or a failed check is heard within seconds. The main chat
takes fewer turns, the Studio map is tidier, and *Update Shuyi Crew* works
on Windows while other chats use it.

### `shuyi-crew`

- A course takes the tickets its own work leaves: once an item lands,
  each ticket its worker's report names in `proposed` joins the course
  with what it waits on, written once as a `course-grown` event, and a
  later wave runs it. Follow-ups past `course.follow_up_generations` in
  `shuyi-crew.ron` (2 by default) are held `follow-up-depth` until a
  `course --add` names them. The end report and `status` list the ones
  taken, the ones held and the ideas nobody ticketed (0055).
- `harnesses.ron` has a row for linked sessions, and `harness launch`
  says which kind of worker to start (`worker`): a session of its own in
  the Claude desktop app, a sub-agent elsewhere. `step --prose` names
  each launch's effort. A worker's brief says how to ask in a chat of its
  own, and that its pull request is bound to that chat, with Auto-fix on
  there (0097).
- `watch --now` is one look at everything since the last event handled,
  with the step's launches, for a course whose workers are chats: the app
  lets the next ones start only while nothing runs in the conductor's
  background, so `watch --until-event` is refused beside them. `pr <item>
  --wait` blocks until a pull request merged or closed, for the worker's
  own chat (0097).
- `course --chats` is a course whose workers are chats of their own: Crew
  makes them no worktree, `step` says how the app is to (`use_worktree`, a
  `branch_name`, never a folder), and each chat's `journal start` takes
  the worktree and branch it is in, brought to the current `main`. Crew
  leaves both to the app after the landing (0097).
- A wrong flag prints one line that names `shuyi-crew --help`, not the
  whole help. `step --prose` names the worktrees a process still runs in
  on one line, and says once what to check before an unlaunched start
  (0097).
- A run can be paused and resumed: `journal pause <item>` keeps its start,
  its claims and its slot, and until `journal resume <item>` the map and
  the band draw it as waiting, with why, and no step starts another worker
  for it (0130).
- A project can have `land` merge an item's pull request itself, once it
  is ready: name the command in `land.merge` of `shuyi-crew.ron`, beside
  `land.pr_state` and `land.pr_ready`. Off by default: without it the
  user merges, as before. `land` merges only an item of a run, never a
  draft, a sign-off item or a change to `shuyi-crew.ron`, and leaves
  nothing for the host to merge later. While the checks run it exits 3,
  and is run again when they have ended. `land.pr_state` may answer
  `draft` (0131).
- Before it merges a pull request, `land` asks whether it is ready last,
  right before the merge, so a comment or a review given while it was
  landing still holds the merge (0132).
- What a chat promises for later is kept in the journal: `journal owe`
  writes it with whom it is for and when it is due, `status` and `step` say
  it once it is, so does the hook after a chat's compaction, and the end
  report lists what is still open, until `journal owe --kept` or
  `--dropped` closes it (0136).
- `watch --fetch` takes a claim ref on `origin` whose item is done for no
  live run, though its branch never had a pull request: the new, optional
  `commands.done` in `shuyi-crew.ron` names the items done on the main
  branch, one a line. Without it, nothing changes (0147).
- A claim another run holds stops a landing, never a commit (0151): the
  commit's hook and `claim --staged` let the commit go ahead, claim what
  is free, and say once per resource and holder that the branch can't
  land before that run does. An agent's own `claim <path>` and an edit's
  check are refused as before.
- `claim --share <resource> --with <item>` lets another open run of the
  clone in on a resource this run holds (0151): both hold it, neither's
  commit or landing waits for the other, and a new journal event `share`
  records it.
- `course`, `course --add` and `groups` answer with a `regroup:` line for
  each thing out of balance in the course's groups, and `status` has them
  as `regroup`: an item in no group, a group of one, a group far larger
  than the others, more than six groups. Landed items don't count, and
  nothing is refused or moved (0152).
- `scope` carries a scope change the user types in the main chat to a
  running worker (0158): `scope amend` journals the user's own words, and
  refuses any the harness doesn't say the user typed there since the item
  started; `scope <item>` prints them, and the worker answers with `scope
  accept` or `scope decline`. A new optional command, `context.amend`,
  writes the words into the item. New journal events: `scope-amended`,
  `scope-accepted`, `scope-declined`.
- `hook claude-code UserPromptSubmit` records the digests of a prompt, and
  no text (0158).
- An item the user signs off is shown as the change itself, not as a list
  to check. Once its pull request is green, `land` loads a change of Shuyi
  Studio, merged with the main branch, into the conductor's own pane, and
  gives any other change to the project's new `land.preview`, whose
  localhost or private address is the user's link. One is shown at a time;
  the user's yes (`sign-off`) or no (`preview --decline <item> --why
  <text>`) takes it down, and so does the next `plan` after a crash. New:
  `preview <item>`, `preview --restore` (0166).
- By pull request, with `land.pr_ready` named, an item waiting for the
  user's sign-off is pushed so that its checks run. Once signed off, `land`
  merges it where the project names `land.merge` (0166).
- `status` shows the unread messages of its worktree's run: how many, the
  oldest one's ref, and each thread with the other run in it (`inbox` in
  `--json`, left out when there is none). The studio map's snapshot now
  has each pair of live runs with unread messages between them (0167).
- `fix claim` and `fix release` journal a new event, `fix`, which every
  live run of the clone reads in its inbox (0168): the check, its owner,
  and whether it was claimed, released or given up. A run that starts
  later reads a claim too, while it is still open.
- The memory the cap sets aside for a worker is learned: from 5 runs on
  whose checks passed under `land` or `shuyi-crew checks`, it is the most
  one of the last 20 held on this machine, and a quarter. A
  `session.memory_mib` in `shuyi-crew.ron` still wins, and until then the
  4 GiB default stands. `cap` prints the number and whose it is on a
  `memory:` line, and `status` has it in `cap.memory` (0189).
- After a merge, a pull request that is already green keeps its checks
  unless they depend on what merged: a file both changed, or a path the
  project names in the new `land.rerun_on`. Then its line is `needs a fix:
  take in the base`, naming the file, and `step` offers its run again, as
  it does for a conflict. `land` run again on a green pull request leaves
  it as pushed instead of starting its checks over (0212).
- With `land.host_checks`, one landing of a clone at a time runs the
  project's commands; `land.local_at_once` says how many. The next one
  waits its turn (0212).
- Without `land.host_checks`, a queued `land` by pull request names the
  field that ends the queue (0212).
- On Windows the cap can weigh a worker's committed memory against the room
  under the commit limit, beside its resident memory against free memory:
  the new, optional `session.commit_mib` in `shuyi-crew.ron` says what one
  worker commits, `shuyi-crew cap` prints its line, and `sessions_bound` in
  `status --json` may be `commit`. Without the field, and on Linux and
  macOS, the cap is as before (0220).
- On Linux and Windows, what a call past its deadline, or a stopped
  watcher's `land.pr_wait`, starts while it is being stopped is stopped
  with it (0224). One look at
  the process table missed it, and it ran on by itself.
- While you are away (hands-off), a worker in a chat of its own has a
  permission prompt denied and journaled, as a sub-agent's is, where you
  installed the hook of `shuyi-crew harness allowlist claude-code`. The
  conductor's prompts and those of a chat you started stay yours (0226).
- `run -- <command>` runs a build, a lint or a test on the session's
  share of the machine, with the command's own streams and exit code: the
  cores divided by the runs at work, never less than 2, and a priority
  below that of the person's own programs, which every process it starts
  inherits. On Windows all it started ends when it is stopped (0229).
- `checks` and `land`'s steps that build take the same share, where they
  took all the cores whatever else ran; `{jobs}` is that share (0229).
- `shuyi-crew.ron`'s `session` takes two new, optional fields (0229):
  `jobs_env`, the environment variables set to the share, and `priority`,
  `BelowNormal` (the default) or `Normal`. A project that names neither
  still has its checks and landings run below normal.
- `harness allowlist` proposes each check also after `shuyi-crew run --`,
  and never `run` with any other command (0229).
- A call handed off to a checkout's own build ends with that build's exit
  code also when it is past 255, as Windows' are (0229).
- `run -- <command>` keeps the CPU and the time each command took, in a
  clone with a journal, and says in one line on standard error when one
  took more than twice its usual CPU, or more than half of the machine
  beside other runs. It never stops a command or changes its exit code,
  and keeps no argument's value (0230).
- `run --report` prints those commands by the CPU they took, biggest
  first (0230).
- On Linux and macOS `run` now waits for the command instead of becoming
  it: it passes on the signals that ask it to stop, and ends by the signal
  that ended the command. A `run` killed with `kill -9` leaves the command
  running (0230).
- `status`, `plan`, `step` and `cap` spend far less CPU sizing worktrees:
  a `status` beside big `target/` folders took 19.6 s of its own CPU and
  takes about 4 s, and 0.4 s when asked again within ten minutes. They
  open no file to size it and keep a size for ten minutes, and all but
  `cap` walk no running worker's worktree when the disk can't bind the cap
  (0234).
- `next <item>` gives a worker's own chat, once it handed `<item>` in, the
  course's next item, from the step's own plan and under its lock, so none
  is given out twice. It gives one only while another chat of the course is
  at work, as the app has the conductor start fresh chats otherwise. A
  start's journal event has the `model` it was launched with, and an item of
  another model or effort is left for a fresh chat (0238).
- `status --pane --json` has `chats`, `true` when the course's workers are
  chats of their own and left out otherwise (0244).
- A follow-up planned for another milestone than the items a course's
  goal names stays off the course, unless something on it waits for the
  follow-up, and one that had joined comes off while no run works it. The
  end report and `status` name each one left out, and `shuyi-crew course
  --add <id>` takes it in (0248).
- `land` lets go of the land lock when a later push of its branch merged, a
  squash too: by the commit `land.pr_state` may now name on a second line,
  `head <commit>`, after `merged`, else by what `origin` shows. A lock it
  keeps says why and what frees it. `none` from `land.pr_state` no longer
  holds the lock for good (0252).
- On `github.com`, Shuyi Crew reads a course's pull requests itself,
  through `gh`, so a project there names no `land.pr_state` or
  `land.pr_ready`: `pr <item>`, `step`, `status` and the watcher say
  `ready`, `waiting` or `needs a fix` with the reason, and a merge closes
  its run and frees its land lock. A command the project names is still
  asked in its place. `pr <item>` reads where the pull request stands
  first, so one that merged or closed is never called ready, and one that
  can't be read is `waiting`, saying why. `land.merge` no longer needs
  `land.pr_state` there, and still needs `land.pr_ready` (0254).
- On `github.com`, `watch --until-event` hears every open pull request of the
  course live, with no `land.pr_*` named: it keeps one `gh event listen`
  beside each and wakes the conductor within seconds of a merge, a close, a
  conflict, a failed check, and all checks finished (the new event
  `pull-request-changed`, never of an old commit). Merges close together are
  one wake, and a merge no longer waits for the other pull requests to
  settle. Where it can't listen (no `gh`, not signed in, `gh` older than
  2.105.0, live events not enabled, too many subscriptions, a stream that
  fails), it says so once and reads every 15 s. One watcher runs per clone:
  a second `watch --until-event` takes over from the first (0255).
- `shuyi-crew pr --add <number>` puts a pull request that has no item, such
  as one that only adds tickets, on the course, on `github.com`: the watcher
  hears it like any other until it merges, closes or is taken off with
  `pr --drop <number>`. `shuyi-crew pr <number>` says whether any pull request
  can be merged (0256).
- `step`, `status` and `status --pane` name each open pull request of the
  course that isn't watched live, and why; with no watcher running, the
  command that starts one (0257). `status --pane --json` has them as
  `unwatched`.
- The main chat doesn't end its turn while a pull request of the course is
  open and no watcher runs: it is told to start one, three times a turn at
  most. Then the turn ends with one line, "These pull requests aren't
  watched: #12, #14.", which the end report repeats (0257).
- A course whose workers are chats of the Claude desktop app is watched live
  too: `course --chats` and `watch --now` start a watcher outside the main
  chat, which has each merge, conflict and failed check in the journal within
  seconds and ends no turn. The main chat hears of it at its next turn (0258).
- `pr <item> --wait` listens itself only while no watcher hears that pull
  request (0258).
- In a course of chats too, the main chat doesn't end its turn while a pull
  request is open and nothing watches it. It is told to run `shuyi-crew watch
  --now --prose` (0258).
- `status --pane --json` says since when each pull request in `unwatched`
  isn't watched live, as `since`, across the gap between two watchers (0260).
- `journal held <kind> --from <agent id or #pull request>` counts a notice
  kept from the conductor's chat, and `journal held` prints how many of
  each kind were since the course began (0262). With `--by <time>`, one not
  written by then isn't counted.
- `status --pane --json` names the session that conducts, as `conductor`
  (0262).
- When the change of a sign-off item is shown in the studio pane and also
  changes Shuyi Crew, `land` and `preview` say that the chat still runs the
  old Shuyi Crew (0262).
- `watch --until-event` ends only when there is something for the
  conductor to do or tell, so a course that only waits starts no turn.
  It passes over a conflict or an overlap between two runs, which their
  workers settle as they land, a clearing that no paused run waited for,
  and a pull request whose verdict is the one last told, its finished
  checks too. A conflict with the main branch ends it only when no
  worker is on that run. A worker that only waits for its merge is told
  once, with its pull request's verdict. A read that failed is no
  verdict: after 10 minutes of failures one line says so. The next end
  counts what was passed over, `Passed over since E12: 4 overlaps, 1
  cleared`. `watch --now` and the `Stop` hook ask the same question
  (0263).
- `land`, while it waits for the land lock, and the course's watcher say a
  fetch that `origin` refuses once, whichever way git words the refusal
  (0265).
- Live listeners of merged and closed pull requests no longer fill the GitHub
  account's limit: `watch` deletes each one of this repository 2 minutes after
  its pull request ended, whoever made it, also where the project names its
  own `land.pr_state` and `land.pr_wait` (0276).
- A run says what it waits for (`wait-for <item|#PR>`, or `reply --kind
  waits`) and hears in its inbox when that item is on `main`, whether
  `land` or a merge on GitHub put it there, and what to do next. Runs whose
  item, agreement or pull request waits on it hear it without asking, and
  so do runs working on what it changed. `woke` and `status` list the
  waiters that haven't heard, and one sender wakes each (3752).
- `land` doesn't merge the pull request of a paused item: it pushes it,
  and merges it once it is resumed and landed again (3752).

### `shuyi-crew-plan`

- `Course` has its follow-ups' `generations` and the last that runs;
  `Code::FollowUpDepth` holds one past it (0055).
- `regroup` reports what is out of balance in a course's groups, and
  `StatusInput` and `Status` carry it (0152).
- `CapLine::memory`, a `MemoryLine`: the memory a session needs, and
  whose number it is (0189).
- `PaneInput` and `Pane` have `chats` (0244).
- `FollowUpKind::LeftOut`, a follow-up off the course for its milestone
  (0248).

### Shuyi Studio

- In the Claude desktop app, the `conduct` skill starts each worker as a
  chat of its own, linked to the conductor's, and later chats start by
  themselves as earlier ones finish. A click on one that needs you opens
  its chat, where its question waits with a button for each answer. The
  answer never goes through the conductor's chat, though the app's own
  notice there can quote the question (0097).
- Other workers' messages wake no chat that waits for you, unless they
  concern its files (0097).
- The `conduct` skill says how to pause a worker or the whole course and go
  on with it, whether the workers are sub-agents or chats of their own
  (0130).
- Where a project has `land` merge, a worker opens its pull request and
  lands again until it is merged, and no agent ever merges one by hand
  (0131).
- The `conduct` skill journals each promise it makes you in the same turn,
  never only in the chat or in a memory note (0136).
- The conductor puts an item that joins a course in a group already
  chosen, else in one it reshapes, and in a new one only when neither
  fits; it regroups until nothing is out of balance (0152).
- A `UserPromptSubmit` hook runs `shuyi-crew hook` on each prompt while
  items run, and the conduct skill sends a scope change by `scope amend`
  (0158).
- A change to sign off is one line, "Needs you: <its title>": it is loaded
  in the pane, or "Open it" is its link. The "needs you" count leaves it
  out (0166).
- *Update Shuyi Crew* works on Windows while other chats use
  `shuyi-crew`: it builds first, then sets the old program aside for the
  moment the install takes. An update that fails, or is cut short, leaves
  or puts back the old version, and two chats that press at once take
  turns. Every press in Studio now answers at once or within two seconds,
  while its work goes on, so none is reported as failed for taking long
  (0223).
- The `conduct` skill starts workers in chats of their own while you are
  away too, in the Claude desktop app (0226).
- The map draws a room only while it has a desk, so no empty room is left;
  with no desk anywhere the ring stands alone. Two workers that talk each
  have one small speech bubble at their own desk, in place of the dashed
  lines and floating bubbles across the map. On the desktop, hovering one
  shows lines to the workers it talks with. The fifth and sixth room have
  a colour and an icon of their own (0227).
- Studio starts `shuyi-crew` only when the journal, the plan or the branch
  changed, and once a minute otherwise, not every 5 seconds in every open
  chat (0232).
- In a course of chats, a chat that is done while others still work goes on
  to the next ticket itself, in that ticket's own worktree. Its context is
  shortened between the two, and what tells it to go on says it is the
  plugin (0238).
- In the Claude desktop app the conductor's chat is compacted past 400K
  tokens with nothing typed, as in the terminal. In a course whose workers
  are chats of their own, Claude Code compacts it inside a turn, near 367K,
  so the app can go on starting them (0244).
- The conduct skill says the course's one watcher hears every open pull
  request by itself: the main chat and its workers start no listener of
  their own. A pull request that only adds tickets joins the course in the
  turn it is opened, and one that merged is never offered for merging
  again (0259).
- The pane says "Not watched live: #12" under the map once a pull request of
  the course hasn't been watched live for more than five minutes, with the
  reason on hover, and nothing otherwise (0260).
- The main chat takes no turn for a worker that only waits on its own
  background work, for the notice that follows a worker's report, nor for
  CodeRabbit's comment that it won't review a pull
  request, which leaves one line. What was held goes with the next prompt.
  A reply that is only "·" isn't drawn in the desktop app (0262).
- The main chat is known as the one that conducts after a resume, a restart
  of the app or an update of the mod, also when it loaded the conduct skill
  long before (0262).
- The `conduct` skill wakes the chats that wait on an item once it lands
  (3752).

## 0.3.1 — merges heard by themselves, and a studio that says when it is out of date

A course now hears a merged pull request by itself, and a project can have
its finished items pushed side by side, without waiting for one another.
The "needs you" button opens the worker that needs you, and the studio says
when what it shows is old. The rest fixes and polishes commit checks,
landing, the worker limit and the map.

### `shuyi-crew`

- The course hears a merge by itself: `watch --until-event` reads the
  state of every run's pull request at its start and at each pass, and
  with the new `land.pr_wait` listens beside each open one, so a merge or
  a close on the host is acted on at once, whoever made it and with no
  worker's session alive. A merge is journaled as landed and its claims
  and the land lock let go of; the step then removes the worktree and the
  local branch, runs the project's new `land.landed` once, starts the next
  item, and says it all in one line. A pull request closed unmerged is a
  `pull-request-closed` event (0134).
- A `finish landed` frees the run's claims at the next `step`, with no
  `release --holder`, whoever wrote it (0134).
- The course keeps its harness: `step` needs no `--harness` after the
  first call, nor does `watch` where the project names `land.pr_state`
  (0134).
- `journal finish` takes `--branch` and `--start` together when they agree,
  and a second `finish landed` writes nothing and exits 0 (0134).
- In a project that names its own build, a Shuyi Studio hook runs the build
  of the checkout its input names, not of the folder the session was opened
  in, and no build that is stale, broken or too old to know the hook blocks
  a tool call: the hook exits 0 and says which build failed and what
  rebuilds it. Studio's `rail.sh` exits 0 on its own too (0138).
- Shuyi Studio's hook checks every `git commit` of a shell command, each
  in its own worktree, not only the first: a refusal for any one denies
  the command (0139).
- A merge of `main` into a run's branch claims only the branch's own
  paths (0145): the commit's claim (`claim --staged`, and Shuyi Studio's
  hook on `git commit`) leaves out each path staged as the merged branch
  has it, so it holds nobody off those files and isn't refused for a run
  that holds one.
- A real file whose name holds `$`, a backtick or `%NAME%`
  (`posts.$slug.tsx`) can be claimed and committed: `claim` refuses such
  a path only when git knows no file of the worktree by that name (0154).
- `land <item> --detach` charges its read id once: the landing it starts
  runs on that acceptance, so a read id with one use left lands detached
  instead of being refused after the call said it started (0176).
- `shuyi-crew pr <item>` says in one line whether a run's pull request can
  be merged: `ready`, what it waits for, or what fix it needs, by the new
  `land.pr_ready` command and never while its worker is at work. When a
  pull request merges or closes, `watch --until-event` ends with a line for
  every other open one of the course, still ready or not, once the host
  has worked it out; `step` and `status` say the lines again at each call
  (0185).
- The automatic worker limit no longer falls because work is going on: the
  memory and disk the running workers already hold are added back, each up
  to one session's need, before it is worked out. `shuyi-crew cap` prints
  what they hold beside what is free (0188).
- A push that runs the project's pre-push hook (`land`'s, `push-main`'s)
  has a deadline of its own, `deadlines.push_secs`, 1200 s by default, and
  says when it waits longer than a network call may. One stopped at its
  deadline names the field and the hook, leaves no process of the hook
  behind, and `push-main` reads `origin` before it says whether the push
  arrived (0198).
- A merge finished with `git merge --continue` is checked as one finished
  with `git commit` is: a conflict resolved in a file another run holds is
  refused, and one in a free file is claimed (0200).
- A run stopped in a merge of `main` no longer overlaps another run on
  the paths the merge brought in, so the watcher wakes nobody for them;
  its own change on top of one still counts (0201).
- `announce` no longer tells a run that only waits, for the land lock or
  its pull request's merge, so no ended worker is woken to say nothing.
  It lists the run under `left_out` as `waiting`, with its branch, what
  it waits for and which announced files that branch changes, and the
  `Coordinated:` lines name it (0205).
- Shuyi Studio's hook checks a `git commit` whose `-C` names an absolute
  folder in that folder, even after a `cd` it can't follow (`cd -`, a
  variable), where it passed the commit over (0207).
- On Windows, a landing no longer fails because its checks rebuild the
  program it runs from: `land` keeps a second name for the build
  `crew.path` names while it runs, and the next landing removes it (0209).
- Finished items run their CI side by side: a project whose host runs its
  checks says `land.host_checks: true`, and `land` then pushes each item
  as soon as it is finished, with no land lock and whatever other pull
  request is open. Only `land.checks` run on the machine, if named, and
  no run waits for the lock: each one queued for it is offered again at
  once. Without the field, items land one at a time as before (0211).
- On Windows, Shuyi Studio's hook reads a Git Bash path (`/d/repo`) in a
  `cd`, a `git -C` or a `git add` as the drive's (`D:/repo`), and checks
  the commit there, where it passed it over (0213).
- A pull request that merged before a run started no longer closes that run
  as landed (0215), as when a ticket is worked on the branch that first
  carried it: only a merge made since the start does. Where the time can't
  be told, a note names the command that closes the run by hand. `fix claim`
  works from such a run too.
- `step` removes a landed run's worktree only once its worker's session is
  known to have ended and no process runs in it, and says in `kept` why it
  keeps one. A removal that fails never leaves a folder without its `.git`:
  the tracked files are put back, though files git ignores, such as build
  output, may be gone (0215).

### Shuyi Studio

- The `conduct` skill has the conductor run nothing for a merge: the watcher
  does a landing's bookkeeping (0134).
- The `conduct` skill has a standing rule you give in chat written into
  the repository, by a ticket, never only into the agent's memory, and
  knows that "main chat" means the conductor (0135).
- The `conduct` skill keeps a course for a release to that release's kind
  of change: a polish or fix found while it runs goes under the next
  patch release, unless it blocks the release (0164).
- The studio map draws a desk only for a worker at work or a piece that
  needs you; a piece that only waits is counted, in the legend, in "Up
  next" and in a room with no desk, not drawn as an empty desk. A press
  on a desk that needs you, with no worker on it, drafts the question
  (0173).
- A room on the map is no wider or taller than its desks and name need,
  a short row is centred, the space above the rooms is there only while
  two workers talk, and the pane's header and "Up next" bar end where the
  map does (0173).
- The band above the prompt and the terminal pane's row of dots stay on
  one line within their width: a dot per piece while they fit, otherwise
  a count per state, or "N of M landed" alone where it is narrow (0179).
- The `conduct` skill says a pull request is ready only on `shuyi-crew pr`,
  and passes on the lines after a merge in the same turn, unasked (0185).
- A conductor's chat past 400K tokens that the mod can't compact, as in
  the Claude desktop app, says so in one line above the prompt: type
  `/compact` to shorten it. The mod still knows the conductor's chat
  after a resume (0190).
- The band looks for `shuyi-crew` again every 30 s while it is missing,
  didn't answer or is older than the plugin, and the studio turns on by
  itself once it is found. Only a program the system can't find is called
  not installed; one that didn't answer gets *Look again*. Every press
  looks first, so none installs over a Crew that runs, and `/studio crew`
  says why a look failed (0191).
- The studio pane never stays on an old reading unsaid: it gives up a read
  that hangs, finds the project again when its folder is gone, and reads at
  once on `/studio`. After about 30 s without a good read it says from when
  its reading is and why, and `/studio crew` shows the last failure. The
  band also notices a Shuyi Crew that was replaced while the session runs
  (0197).
- The pane's goal has a line of its own and wraps, however long; the
  worker limit sits above it, at the right of "Today's goal", so the two
  never touch (0199).
- The conductor doesn't message a run that only waits: on an overlap
  only the run at work is told, and a waiting run is told of the
  overlaps still open when it is resumed (0205).
- The "needs you" button above the message box opens the worker that
  needs you, as a click on its desk does, and the next one on each press.
  Where it can't be opened, the pane opens with a ring round that desk,
  and a toast says why (0208).
- When something comes to need you, the toast names it and points at the
  button, whose next press goes there (0208).
- A press on a desk with no worker running says so under the map, beside
  the question it drafts (0208).
- A count of more than one reads "2 need you", in the pane, the band and
  the Codex status line (0208).
- The conductor never holds a finished item back for another's pull
  request (0211).
- The `conduct` skill keeps a conductor to its own runs: it messages,
  holds, resumes and reports on only the runs and sessions it started or
  its course holds, and leaves the user's other chats alone, telling the
  user when something there matters (0214).

## 0.3.0 — one chat conducts a course, with Shuyi Studio beside it

One session sets a course and runs its tickets and their blockers in
waves until nothing is ready. The first release that holds Shuyi Studio,
the plugin that draws the course beside the chat and holds its claims.

Tried for real: a course of seven tickets on Shuyi Engine, conducted end
to end from Claude Code in the Claude desktop app, before the last fixes
that run led to (0143). The Codex and Grok Build parts follow those
programs' docs and our tests, and have not yet been checked in a real
one (0140 and 0162 are open).

### `shuyi-crew`

- A course (3732, `docs/course.md`): `shuyi-crew course <goal>` unfolds
  a milestone or ids of the project's new `commands.graph` into those
  items and every item they wait on, in waves; `plan` takes them first
  and, without `--fill`, nothing off the course; `course --report` and
  `--end`. `mode hands-off|attended` holds or asks what needs the user,
  `retry` hands out the next fix attempt up to `retry.bound` (2 by
  default), `clear-failed` lets a failed item run again, and `land`
  refuses a sign-off item until `sign-off` records the user's yes at its
  patch.
- `status --pane --json` is Shuyi Studio's whole snapshot, read from the
  store alone: each run's state, and the groups and lines the conductor
  sets with `shuyi-crew groups`, under a read id (0045).
- `shuyi-crew hook <harness> <event>` is the one command Studio's hooks
  call: it claims what a `git commit` stages and checks an edit's path
  against other runs' claims, in Claude Code's, Codex's or Grok Build's
  JSON, and says nothing without a `shuyi-crew.ron` (0044). `claim
  --check` says whether a claim would be granted and makes none, `claim
  --staged` takes `--json`, `land` refuses a branch that changed a path
  another live run holds, and `studio install` prints the line that
  installs Studio.
- `plan` notes an item whose footprint names no path and no resource
  (0022).
- Shuyi Studio's pane and map in Claude Code (0096, 0099, 0103, 0108,
  0109, 0119, 0153, 0155, 0156, 0161): a room per group, sized so every
  desk can be clicked, its title counting the workers at work and those
  that need you; a legend of the states in use; "Up next" below. A run
  the user's own session works opens too, where the app can open a
  session in a split view. "How much I ask you" is a slider on the
  desktop and buttons elsewhere, showing director by default: setting
  it puts "Set the level to …" in the chat, and Shuyi Crew doesn't yet
  store or apply a level.
- Teammates get only released versions of Shuyi Studio: once this
  release is tagged, the marketplace names the plugin at the tag (0117).
- Studio's `conduct` skill is the only copy of the conductor's steps
  (0083, 0085).
- A run that only waits takes no worker slot (0195). `journal finish
  <item> ended-unfinished --waits merge|lock` says that a run's part is
  done and it waits for its pull request's merge or for the land lock; an
  older journal's is told by its `why` or its queued landing. `plan`,
  `step`, `status` and `course` no longer offer it as work to resume, so
  ready items start in its place, while its files still hold others back.
  It is offered again when its pull request closed unmerged, or, one run
  at a time and before any new item, when its turn at the lock comes. The
  step's answer lists such runs under `waiting`, each with what it waits
  for and, while the lock it waits for is held, who holds it; `course
  --report` counts them apart from the items being worked on. A branch that only holds claims no longer
  raises the number of workers started when its item has a run too.
- A course keeps the user's worker limit (0193). `--agents <n>` on
  `course`, `course --add`, `step` or `watch --until-event` is journaled
  with the course, and every later plan uses it untold: a `step`, the
  watcher's step, the stop hook, `plan`, `status`, the pane and `cap`.
  `plan`, `status` and `cap` given a count use it for that call only.
  `--agents` no longer needs `--harness` on `course`, and the pane says
  "Up to 3 at once, as you asked".
- A course's step reads only the course (0192). With a course in force
  and no `--fill`, `course`, `step`, the watcher's step, `status` and
  `plan` run the project's `footprint` only for the course's items and
  those a live run works, and give `conflicts` those alone: a step on a
  project of 500 ready tickets no longer reads all 500. A ready item off
  the course is still listed, held `off-course`, also when its
  `footprint` would fail.
- A pass of `watch` holds the store's lock only to read the runs and to
  write its events (0127), never while it merges, so `course`, `journal`
  and `step` no longer time out behind it. Before it writes, it reads
  the runs and each pair's last state again: a run that ended meanwhile
  gets no `conflict` or `overlap`, and a pair another watcher journaled
  meanwhile is left to the next pass.
- At work means a live worker (0186). In `status --pane` a start `step`
  made that no worker's handle is on is `waiting`, `at_work` false; a
  run is `working` only while `at_work`, whatever an older plan held;
  and a group's `running` counts the live runs, its `waiting` the open
  runs with none. A worker a message resumed can be recorded: `journal
  sessions --handle` and `journal start --session` or `--own` journal
  the handle an idle run already has, and `step` notes an idle run whose
  branch claimed since its session ended, with the call that records it.
  In Shuyi Studio every desk of the map takes a press, and one that
  opens nothing says why in a line under it.
- `land` takes the worktree of a worker that followed its brief (0137):
  the brief has the worker write its report to `<git common
  dir>/shuyi-crew/reports/<branch>.json`, no longer to an uncommitted
  file in its worktree, which `land` refuses. `shuyi-crew report <item>`
  reads that file when `--file` is left out, and `land`'s refusal of a
  worktree with changes names them, at most 10 and then how many more.
- A landed item is never offered again (0182): `plan`, `step`, `status`
  and `course` drop an item the journal says landed, with no start
  since, whatever the project's `items` and `graph` still list (a
  checkout behind its main), and say so in one note each; `course
  --report` counts it landed, never ready to run, and counts the items
  being worked on. A new `journal start` opens it again.
- A detached landing's result belongs to its run (0175). `land
  --detach` admits under the same store lock as the `detached-start` it
  journals, so a second one at once starts nothing and names the first;
  a detached step is `starting`, `running`, `gone` or `finished`, read
  alike by admission, `step` and `status` (a start with no supervisor's
  record is `starting` for the command deadline, then `gone`, the only
  state replaced); `land --detached <item>` reads only the item's
  current run's landing. On a project that lands by pull request the
  worker's brief reads `land`'s exit 0 as a push: the worker ends once
  its checks are green, `ended-unfinished` waiting on the merge, never
  `finish landed`, and the conduct skill resumes no such run.
- A run whose pull request merged holds no slot (0183): for a project
  that lands by pull request, `course`, `step`, `status` and `plan`
  read which of this clone's open starts has a pull request merged at
  its branch's local tip (`land.pr_state`, else `gh`) and journal a
  `finish landed` for each, whoever started it, so a stale run of
  another session no longer fills the cap. A branch past its merged tip,
  pushed or not, stays a run; a read that fails is one note. A landed
  run that kept its claims is no longer listed as running by `status`
  nor paired by `watch`; its claims still hold their resources.
- `step` starts a ticket on the half of its model pair its harness runs
  (0180): the matrix knows `sonnet-5.5`, `haiku-5.5`, `fable-5.2`
  (Claude Code arguments checked 2026-12-21) and `gpt-6.2-sol`, and a
  word it doesn't know is passed over like a word with no argument
  there, named once in the answer's `notes` (`harness launch`: its
  `note`); only a pair with no member mapped is refused.
- `land` pushes only fast-forwards (0181), so a project whose pre-push
  hook refuses a forced update lands through it: each record of the
  land ref written while it is held is a child of the one it replaces,
  and a branch `origin` already has at a commit a rebase would leave
  out takes `main` by a merge instead. No push that carries code skips
  the hooks.
- Runs talk while they work (3730, `docs/messages.md`): `shuyi-crew
  say`, `reply` (overlap, tell-me, concern, ack), `choice`, `agree` and
  `post` journal `intent`, `reply`, `choice`, `agree` and `note` events
  (the journal schema's v1.2), each reaching the live runs whose
  claims, footprint or intents share its resources, or that take part
  in its thread, and naming them; `shuyi-crew inbox` prints a run's
  unread events by thread within a byte budget, marking read only what
  it printed (`--peek`, `--pr-lines` for the PR body's `Overlap:`
  lines, `--pointer` for the conductor), and `journal` takes `--for`,
  `--since`, `--on`, `--kind` and `--tag`. Every answer ends with the
  run's unread count. `claim --staged` refuses a commit on which a
  peer's concern waits for the run's ack or agreement, and a claim
  that takes or is refused on a resource another live run holds,
  outside a predicted footprint, records a synthesized overlap for the
  pair, once. An agreement is ownership, never a planner edge, and
  moves to the first live agreer when its owner goes before its item
  is done. `agree` quotes a read id; the rest change no item.
- The matrix knows `opus-5.6` and `sonnet-5.6` (0184), their Claude
  Code arguments checked 2026-12-21; `opus-5.5`, `sonnet-5.5` and
  `sonnet-5` stay, so a ticket that names one still starts on it.
- The conductor's context stays small (0122). `step --prose`, `watch
  --until-event --prose` and `course --harness <h> --prose` print the
  conductor's few lines of prose in place of JSON, the step's whole
  answer in the store's `steps/` folder and each launch's one-line
  prompt; `status --pane` with no `--json` is the pane in prose. Each,
  and `journal sessions`, prints at most 1,536 bytes, past which a count
  per kind and where the whole is; `status --pane --json` past 64 KiB
  prints its counts and the file of the whole snapshot (`--whole`, the
  mod's, prints it all). A launch's prompt is one line naming the brief,
  which holds the data line. `watch --until-event` no longer wakes the
  conductor for a worker's `report`, `land-step` or a problem that holds
  nothing. The worker's brief asks for a prose hand-back of at most 5
  lines and says a failure is the worker's to resolve. `harnesses.ron`
  has a `ConductorCompactPoint` row: Claude Code's own auto-compaction
  compacts the conductor's chat at about 400K tokens, and a user who set
  a larger window types `/compact`, as the Claude desktop app refuses
  Shuyi Studio's own call for it today (0143).
- Shuyi Studio for Grok Build (0049): the folder now holds Grok Build's
  manifest (`.cursor-plugin/plugin.json`) and, in `hooks/grok-build.json`,
  the claim rail (`beforeShellExecution` for a commit, `preToolUse` on
  `Write`). `hook grok-build`'s refusal carries both Grok Build's forms
  (`permission` and `grok`'s `decision`) and it reads `grok`'s camelCase
  input; `hook claude-code` says nothing where `grok` runs it, so a call
  is refused once. `studio install`'s Grok Build line drops `--trust`,
  and `harness grok-build` is titled "Grok Build (Cursor)", its
  sub-agent refusal `Known`.
- A conductor's unattended workers: `shuyi-crew harness allowlist
  <harness>` prints the allowlist proposed for them (yours to install;
  it writes no settings), and `hook claude-code PermissionRequest`,
  which that proposal names, denies a worker's call outside it while
  the mode is hands-off rather than leaving it at a prompt, journaled
  as `denied`. `shuyi-crew land <item> --detach` returns once the
  landing's `detached-start` is journaled and the landing writes its
  own `detached-finish` (`land --detached <item>` reads it); a `land`
  cut off past `retry.bound` in a row is refused and its item held by a
  blocking `tool` problem, and a run with a detached step open is never
  finished `capped:time`. A conductor's worker whose chat is compacted
  stops at its next checkpoint (`capped:context`) and a fresh one takes
  the run over from the progress note and the branch. `step` tells a
  restarted conductor to look for a start's worker before launching one
  (`unlaunched`'s `before`), or to ask the user where the harness can't
  list its sessions (`ask`), and names open detached landings.
  `status`'s clock block lists the kept worktrees with their disk use,
  the open detached landings and an open run's backstop. The conduct
  skill gains an example Claude Code workflow script
  (`scripts/wave.js`) (0142).
- A ticket the user adds during a course joins it in one call (0120):
  `shuyi-crew course --add <id>... [--group <name>=<ids>] --ack R<n>`
  adds the items, with every open item they wait on, to the course in
  force as a `course-added` event, keeping its goal, title, groups and
  lines; a `--group` puts its ids in that group beside the ones it
  holds. `--branch <item>=<branch>` (with `--pr <item>=<n>`), on `--add`
  or alone, gives an item the branch that already carries it: its
  worktree is made there, `step` starts it there and never on a new
  branch from `main`, and its brief tells the worker to push there and,
  with a pull request, to open no other. An item only that branch
  carries is planned: its `graph`, `items` and `footprint` are read in
  its worktree.
- `shuyi-crew mcp` is Shuyi Studio's MCP server for Codex, on stdin and
  stdout: Codex's terminal status line, a dot per piece in its state's
  colour, "3 of 13 landed" and "1 needs you", from the store alone and
  re-read about once a second; without a `shuyi-crew.ron` it offers no
  tool and an empty line. Shuyi Studio's folder now holds Codex's
  manifest (`plugin.json`), its server (`mcp.json`) and its hooks
  (`hooks/codex.json`, each calling `shuyi-crew hook codex <event>`), and
  `harness codex` its cells as re-checked (0048).
- `shuyi-crew journal --handoff` prints a worker's state, written from
  the journal and the claims, never the chat, and keeps it beside the
  store. `shuyi-crew hook` takes the compaction events (Claude Code's
  `PreCompact` and `SessionStart` on `compact`, Codex's `SessionStart`,
  Grok Build's `preCompact` and the `postToolUse` after it): the
  compaction is journaled, which expires the worker's read id, and the
  handoff is re-injected once. It takes the sub-agent ceiling too: a
  spawn past the item's `agents` less one is refused with the brief's
  sentence (Claude Code's `Agent`, Codex's `spawn_agent`, Grok Build's
  `subagentStart`), and `step` journals each item's `agents` on its
  `start` (0042).
- A `git add` word holding a shell expansion (`$`, a backtick, `%NAME%`)
  is never claimed as a path: the commit hook claims what the worktree
  stages. `claim` refuses a path holding one, naming it, and a run's next
  claim lets go of one an older version stored (0128).
- `watch --until-event` ends on a `conflict`, `cleared` or `overlap`
  only where one side is a run of the course in force (with no course, a run of
  this clone): the others are journaled and wake nobody, and the stop
  hook counts the same events. Past 40 events it prints a count per
  kind, not a line each. Under `--fetch`, a branch whose pull request is
  merged or closed at the tip `origin` has, with none open, is no other
  clone's run, though its claim ref is still on `origin` (0121).
- The watcher sees two runs on one file before either commits (0126):
  each pass reads each run's worktree (committed since its fork,
  staged, unstaged and untracked), maps the paths to resources as a
  claim does, and journals an `overlap` per pair state, marking which
  resources are uncommitted, add/add or mechanical, and
  `overlap-cleared` once the pair shares none. An `overlap` ends
  `watch --until-event`; the conduct skill tells both runs, and a
  paused run resumes after one pass, told of its overlaps still open.
- A speculative item is told what it was scored against (0125): `step`
  journals its start with `scored_against` (each item of its `Soft`
  edges and the resources the pair shares), its brief says to keep its
  changes there small and to merge main when told one of them landed,
  and `shuyi-crew context` prints the same in its item section, with a
  `Landed first:` line for each of those items that landed until its
  branch contains the landing. It lands when it passes, before or after
  them: the plan's `Soft` edge's line says `scored against`, no longer
  `lands after`.
- `shuyi-crew announce` run in a worktree whose branch has an open
  start finds its peers in the journal: every other open start of the
  course (of the clone when none runs) is told at the session handle its
  conductor recorded, with no `--sessions`, and `--me` defaults to the
  run's own handle, which wins over a `--me` naming another session. The
  course's conductor is never `me` nor told (`left_out`'s `conductor`),
  and a run it can't reach is listed under `unreachable` and named in a
  `Coordinated:` line, so `no peers` is written only when the journal
  and the list have none. The step's text tells a course's run to list
  no sessions, and the worker's brief to announce before its first edit
  (0124).
- `shuyi-crew init game` also writes the project's
  `.claude/settings.json` lines that offer Shuyi Studio to everyone who
  trusts the folder, its marketplace's auto-update on
  (`extraKnownMarketplaces`, `enabledPlugins`), and `shuyi-crew init
  studio` writes them in a project that has its `shuyi-crew.ron`. Every
  other key is kept as its text was; a file that isn't JSON, or whose
  entries say otherwise, is refused with nothing written (0116).
- A project's `shuyi-crew.ron` may name `crew`, its checkout's own build
  of `shuyi-crew` (`path`, `sources`, `build`): the installed
  `shuyi-crew` then hands every call to that build, arguments, streams
  and exit code as they are, so skills, hooks and Shuyi Studio run plain
  `shuyi-crew` while each worktree of Shuyi Crew runs the code it is
  changing. It never builds: where the build is missing it says so on
  standard error, names `build`, and answers itself; where a file under
  `sources` is newer, it says the build is older than its sources and
  runs it. `--version`, the help and `studio` always answer for the
  installed program (0115).
- In Claude Code, Shuyi Studio installs in one step and installs
  `shuyi-crew` itself: its band offers *Install Shuyi Crew <version>* where it isn't there and
  *Update Shuyi Crew to <version>* where it is older than the plugin, one
  press each (`cargo install shuyi-crew --version <plugin's> --locked`);
  it names rustup.rs where cargo is missing and shows cargo's last line
  where the install fails. Its Claude Code hooks start through git and the plugin's
  `hooks/rail.sh`, which exits 0 and prints nothing until `shuyi-crew` is
  installed, so no hook fails before. A copy installed from the
  marketplace asks once for its auto-update, and the plugin has an icon
  (0115).
- `announce --step` says the pull request that lands second in an agreed
  order is always a draft (`Waits on: #N (builds-on)`), even when its
  only work after the first lands is merging `origin/main`; it no longer
  says an agreement that leaves neither side work makes no draft (0114).
- `announce --step` says every session watches its own pull request once
  it opens it, waiter or not (`gh event listen --resource <its url>
  --event com.github.pull_request.state.changed.v1`), sends
  `[shuyi-landed]` to every session it told when it merges, and then
  answers no `[shuyi-intent]` and no `[shuyi-reply]` that asks nothing;
  a peer stops telling a session whose item landed and checks a peer's
  item before a follow-up; a non-overlapping `[shuyi-intent]` gets no
  answer (0113).
- A game keeps its work items (`work/W-NNNN.md`) and decisions
  (`decisions/D-NNNN.ron`) one file per entry. `new work <title>` and
  `new decision <rule> --by <who> --words <said>` write one, its id
  reserved as `id new` reserves one (local refs in a game with no
  remote); `list` prints them all, `ready` the items that can start;
  `check` lints both (a file that doesn't read, an id that isn't its
  file's, two entries with one id, a cycle, a blocker that is no item, a
  dangling `assumes` or `supersedes`, an item with no agent, a
  superseded decision still standing) and exits 1 on a problem (3709).
- `init game` writes a game's `shuyi-crew.ron` where none is, and its
  `work/` and `decisions/` folders: its `items` is `ready`, its
  `footprint` the new `touches <id>` (an item's own file and its
  `touches`), its `conflicts` the new `overlaps <id>...` (two items
  apart, trusted, when their `touches` can name one file), and its
  `checks` empty for the game to name. With a `shuyi-crew.ron` there it
  refuses, exit 1, writing nothing. It is the one subcommand of a project
  that runs without the file (0111).
- `status --pane --json` shows only the conductor's course: with a
  course in force its `runs` and `groups` are the course's items alone,
  whatever else the journal holds; with none, both are empty (the
  schema stays `v1`). Shuyi Studio's band draws nothing until the board
  holds a piece, and its pane draws its whole UI with no one at work
  (0110).
- `land <item>` holds an item whose open start on its branch journaled
  no `report` (exit 3, landing nothing, no retry counted), its last
  line naming `shuyi-crew report <item> --file <json>` to run first; an
  item with no start lands as before (0107).
- A `git commit` through Claude Code's `PowerShell` tool is claimed and
  checked before it runs, as one through `Bash` is: Shuyi Studio's hooks
  file runs `hook claude-code PreToolUse` for it, and the command is
  read with PowerShell's quoting (`\` in a path, backtick escapes,
  here-strings) (0105).
- `step --harness <h>` does the conductor's bookkeeping in one call,
  safe to repeat: it removes the landed items' worktrees (never forced),
  plans, and for each item admitted makes its worktree `.worktrees/<item>`
  and branch and journals its start; it prints each launch with a
  short prompt naming the worker's brief, which it writes to the store
  (`shuyi-crew/step/v1`). `watch --until-event
  --harness <h>` runs it before it exits and `course --harness <h>`
  answers with its plan, each printing its answer last. `journal
  sessions` journals the sub-agents' handles (`--handle
  <item>=<handle>`) and each ended session's usage (`--usage <handle>
  --tokens <n> --tool-calls <n> --wall-ms <n>`, keyed to that handle's
  start even after its `finish`), and plans nothing. The
  `graph` JSON's items take `branch`, `model`, `effort` and `agents`; a
  `start` event records the `harness` and `effort` its worker was
  launched at, and a `usage` event the `session` that gave it (0102).
- `hook`'s claims and checks are for the worktree a path is in, never
  the checkout the session's `cwd` names: an edit of a file under
  another worktree is checked for that worktree's branch, a commit's
  `cd` (`cd`, `pushd`, `Set-Location`...) moves it as `-C` does, and a
  `git add` of another worktree's path is never this commit's. A
  conductor's worker, whose hooks get the conductor's `cwd`, no longer
  leaves claims, and a run, on the local `main` (0101).
- `hook claude-code Stop` (and `stop-hook`, its old name) continues no
  conductor turn: Claude Code wakes the session when a background
  command exits, so the conductor's `watch --until-event` starts each
  short turn and the user can talk to it in between. A harness whose
  matrix row `NotifiesOnBackgroundExit` isn't `Known` (Codex) is
  continued as before (0098).
- `journal ask <item>` and `journal answered <item>` record that a
  run's worker put a question to the user in its own session and has
  the answer (new journal kinds `ask` and `answered`); `status --pane
  --json` reads such a run needs-you, with its `session`. Each run gains
  `at_work`, whether a session is at work on it (a run open, not idle),
  in the digest; Shuyi Studio draws a piece with none as an empty desk.
  Attended, `plan` keeps a worked sign-off item's slot rather than
  freeing it: its worker asks for the sign-off and lands it (0089).
- `journal start <item> --own <handle>`: a session the user started
  records its own handle, as a new journal kind, `own-session`, which
  `status --pane --json` gives as the run's `session`. It is journaled
  only on a run started with `--own` that no conductor's handle is on,
  so a conductor's worker that passes one never replaces or pre-empts
  its conductor's `--session`, in either order: it says "`--own`
  journaled nothing", exit 0 (0087).
- `status --pane --json` gives each run its `session`: the journal's
  handle for its open start (a successor's once one came), `null` with
  none, while idle, and for a queued or a landed run; a key, never
  drawn, in the digest. Shuyi Studio opens a worker clicked on the
  desktop map, or its dot on the terminal, by it (0086).
- `shuyi-crew fix claim|who|release|wait` gives a check that fails on
  `main` one owner: a claim, `refs/shuyi-crew/fixes/<key>`, keyed by the
  check's name as CI prints it, that every later session finds. The
  first claim wins (exit 3 `taken` names the owner), a branch whose pull
  request merged can't claim, a stale claim is taken over with a leased
  push, and `wait` returns 0 when the fix lands, 5 when nobody fixes it
  any more. `announce` prints the open claims in its text and its JSON
  (`fixes`), and `announce --step` says a landed session takes no new
  work, a red check is claimed or waited on, and the pull request agreed
  to land second is a draft until the first lands (0084).
- `status --pane --json` names the run of the worktree it runs in as
  `me` (its `item`), `null` on a branch with no open run or a detached
  `HEAD`; `me` is in the digest. Shuyi Studio's map draws that run's
  worker amber, in the waiting pose, after a refused edit, until the
  next snapshot that changes or about a minute (0080).
- Shuyi Studio for Claude Code ships beside it, in `studio/`: the
  plugin `shuyi-studio`, whose settings hooks call `shuyi-crew hook
  claude-code` before an edit, a `git` command and the conductor's
  stop, and whose mod docks the studio pane, the band and a refused
  edit's row from `status --pane --json`; this repository's
  `.claude-plugin/marketplace.json` lists it. `harness claude-code`
  says it can list and stop its sessions (0046).
- Stopping a command at its deadline (a `land.pr_state` look, a project
  command, a network git) ends on any process table: on Windows a
  reused process id could loop the walk for its descendants until memory
  ran out, and a process whose parent id was reused was stopped though
  it wasn't the command's. Each process is now taken once, only when it
  started no earlier than its parent, and never the stopper itself
  (0082).
- `status --json` validates against `schemas/status.v1.json` whatever
  holds an item: a held row's `code` takes every code the planner
  writes, `no-footprint`, `human`, `hands-off`, `parked`, `failed` and
  `off-course` included (0077).
- `announce` tells the other sessions what an item starts on: of the
  harness's session list, it picks the ones to tell, each with its
  `[shuyi-intent]` message from the item's footprint, says why each
  other one is left out (another repository, no item, done, itself),
  and prints the pull request's `Coordinated:` lines; which item a
  session works is the project's new optional `commands.sessions`, or
  its journal's open start. `announce --step` prints the step a
  project's `work-ticket` follows, so the prose is the pinned
  release's (0066).
- Shuyi Crew starts fewer git processes (0196): a simple landing 35 in
  place of 48, an edit's hook 2 in place of 5, a commit's 5 in place of
  10, `status` 3 in place of 8 and `journal` 1 in place of 3. The branch
  and the commit of an event are read in one process, each time anew, and
  the clone's git folder is asked for once a call. `watch` reads its
  worktree's commit at each pass: its events no longer carry the commit
  it was at when the watcher started.

### `shuyi-crew-plan`

- A course (3732): `unfold` is a goal's items and every open item they
  wait on, in waves; `Params` takes the `Course`, the user's
  `Attention`, the failed and signed-off items; `Item` says whether it
  needs the user (`Human`) or is parked. New codes: `Parked`, `Failed`,
  `OffCourse` and, hands-off, `HandsOff`. Attended, an item that needs a
  decision, a setup or a sign-off is offered to run, and its worker asks
  the user in its own session (0089).
- The pane (0045): `pane()` builds the snapshot, with its groups, lines
  and counts, and `check_plain` refuses a string a user reads that holds
  an id, a branch, a path or a hold code. A run names its session
  (0086), this worktree's run is named (0080), `at_work` says whether a
  session is at work on it (0089, 0186), and a landed count holds across
  a course set again (0156).
- A speculative item's `Soft` edge says `scored against`, no longer
  `lands after` (0125).
- `paths_overlap` is public: whether two footprint entries can name one
  file (0111).

## 0.2.0 — the loop, fixed and hardened

The 0.1.0 loop with its bugs fixed, and its claims, watcher, `plan`,
`land` and help hardened. The first release that wakes Shuyi Engine's
watcher (0006).

### `shuyi-crew`

- A call that never returns times out: network git calls and project
  commands run under deadlines set in `shuyi-crew.ron`'s `deadlines`,
  a claim that times out refuses its commit, and the store's lock waits
  up to a bound, then names its holder (0024). A call that timed out
  exits 1, never with the refusal code (0062).
- Network calls leave the store's lock: a claim pushes its refs, and a
  release deletes them, without holding the clone-wide lock, and two
  sessions still never claim one resource (0059).
- Claims say true things: a refusal names the live holders and the safe
  next steps, `release --holder` refuses a live run without `--force`
  and says what it freed, and a claim ref whose push was lost is cleaned
  up (0015).
- A refused claim is journaled as a `refused` event, and `plan` reads it
  as a discovered edge: the refused run waits on the holder's item
  (0016).
- The help says when to use each subcommand rather than its sibling and
  lists every accepted value; a refusal exits 3, apart from an error's 1,
  its last line the recovery (0029, 0061).
- Free text refuses a credential: every writer of free text into the
  journal or a committed file refuses known credential shapes, and never
  repeats the value (0028).
- Git probes say when git can't answer: a failed `show-ref`, `config`,
  `symbolic-ref` or `rev-parse` is an error, never "absent" or
  "detached", and the sweep never lets go of a run it couldn't check
  (0013).
- `plan` says when its inputs look wrong: an empty items output, a
  conflicts answer with missing pairs, an item with no footprint, dead
  runs and "all running" are each said (0018).
- A footprint can say a resource conflicts semantically,
  `{ "Semantic": <permille> }` (0021).
- The watcher compares against the `main` `land` lands on, fetched
  with `--fetch`, and marks a conflict in a `regenerated` resource
  mechanical, on which the conductor pauses nothing (0019).
- The watcher keeps watching past a pair it can't merge, and a run the
  sweep lets go of has its conflicts cleared (0017).
- `watch --fetch` sees other clones' runs, read-only: it merges each live
  branch against `origin`'s branches that hold claim refs or open pull
  requests (0020).
- `land` returns at once when its lock is held and says what frees it,
  judges an item by its target's config, and holds what no recorded
  answer may unlock yet (0031).
- A project command's standard error is kept in the store: one summary
  line on success, its tail on failure, not the whole of it in every
  answer (0026).
- The cap reads the harness's usage window (`usage record`), so a run
  slows before the subscription's limit and says why (0050).
- An item's own headings nest under its section in a context pack, so
  they can't read as the pack's sections (0072).
- `pinned-by`: which releases each project that pins Shuyi Crew is green
  on (0006).

### `shuyi-crew-plan`

- `Code::NoFootprint` and `no_footprint`, for an item held because its
  footprint couldn't be read (0018).
- An item may wait on another run's branch (`with_blocked_on_branch`),
  the discovered edge of a refused claim (0016).
- `LockVerdict::Queued` and `busy`: a held land lock with no wait left
  is queued (0031).

## 0.1.0 — the first release

The MVP: one chat runs several tickets at once, each on its own branch,
none on another's files, and lands each that passes the project's
checks.

### `shuyi-crew`

- Reads a project's `shuyi-crew.ron` and runs the commands it names;
  `checks` runs the project's checks (0002, 0007, 0008).
- `cap`: a run's agent cap, the lower of the agents asked for and what
  the machine can build at once (0003).
- Live state shared by every worktree of a clone, under
  `<git common dir>/shuyi-crew/`: a journal, claims that grow on first
  write, and a watcher that merges the live branches against each other
  (3703). `journal start` is safe to repeat (0014).
- `plan`: what can run now, from the ready items, their footprints, the
  project's conflict verdicts and the runs in flight, with a reason for
  each item held (0010).
- `land`: a local merge queue. One item at a time, rebased, renumbered,
  regenerated, re-blessed and checked through the project's commands,
  then pushed for its pull request or merged into the local `main`
  (3704, 0011, 0036, 0037, 0038, 0043).
- `id new`: a project's next id, reserved under `refs/shuyi-crew/ids/`,
  so parallel sessions never take the same one; `land` refuses an id not
  reserved for its branch (0034).
- `status` rebuilds a chat's working memory in one budgeted answer, and
  a state-changing call without a fresh `charter` read is refused
  (3705, 0040).
- `context <item>`: a budgeted pack for one item, saying what it cut
  (3706).
- The conductor: one chat runs waves of tickets with fresh workers,
  reloads itself from `status` after a compaction, and lands what passes
  (3708).

### `shuyi-crew-plan`

- The pure planner: `no_std`, no I/O, no clock, no floats. The work
  graph, the pairwise conflict score in fixed point, and waves with a
  reason for each item held (3701).
- The steps a landing takes, and the state and context packs' budgets
  (3704, 3705, 3706).
