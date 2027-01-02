# Shuyi Studio in the harnesses

> Drafted in ticket 3721; the evidence is
> [`research/3721-harness-plugins.md`](research/3721-harness-plugins.md).
> **Built for Claude Code** in ticket 0046 ([`studio/`](../studio/README.md)),
> **for Codex** in 0048 ([*Codex*](#codex), below), **and for Grok
> Build** in 0049 ([*Grok Build*](#grok-build), below). Each build
> ticket checks its harness's docs again on the day it starts, because
> every vendor ships weekly.

Shuyi Studio is one package, `shuyi-studio`, in [`studio/`](../studio/README.md).
It makes the harness the user already works in the one pane for Shuyi
Crew's work. It holds no state and no logic of its own: every surface
reads a `shuyi-crew` answer, and every rail asks `shuyi-crew` (Shuyi
Engine's ADR-0187 §6).

## Three parts

1. **The rails: the harness's settings hooks.** Each hook is one call,
   `shuyi-crew hook <harness> <event>`, reading the harness's JSON on
   stdin and answering in the harness's JSON. The command finds the
   project's root from the hook's `cwd`; where that checkout names its
   own build (`crew`), that build answers, never the one of the folder
   the session was opened in (0138).
   - In a repository without a `shuyi-crew.ron` it prints nothing and
     exits 0 (`AGENTS.md`, rule 6).
   - Where `shuyi-crew` starts but can't do its work (an unreadable
     store, a failing `resources` command, git missing), it exits 0
     and adds one line per session naming the checks that are off
     (3731).
   - Where `shuyi-crew` isn't installed, the hook can't print that
     line. In Claude Code each hook starts through the plugin's
     `hooks/rail.sh`, which then exits 0 and prints nothing, so no hook
     fails (0115). Where a `shuyi-crew.ron` exists, the mod looks for
     the CLI (`shuyi-crew --version` through `$.process`) at
     `session.start`, and again every 30 s until it runs and isn't older
     than the plugin (0191). Where the system finds no such program, the
     band says which checks are off and offers the one press that
     installs it. Where it didn't answer (a timeout, a nonzero exit, any
     other error), the band says that and why, with a *Look again* press
     and no install. In Codex and Grok Build the harness
     reports a hook that fails to start (Codex in its TUI, Grok Build in
     its Hooks output channel), and that is the warning there.
   - A hook only refuses (`deny`) or adds context. It never allows,
     never asks and never changes the permission mode. The refusal's
     words are the CLI's.
   - Every hook sets a short `timeout`. A command hook's default is
     600 s in Claude Code and in Codex.
2. **The pane: Claude Code's mod** (a hooks module in the same plugin).
   It draws and holds no rule. Under the mods guard (managed settings,
   or a Team or Enterprise login) a user's mod hooks on settings events
   don't run, which is why the rails are part 1 and not the mod.
3. **Skills.** Shuyi Crew's `conduct` skill, shipped in the plugin, so
   a project that installs the plugin has it. It lives there once:
   this repository's `.claude/skills/conduct/SKILL.md` only points at
   it, so there is no copy to keep equal (ticket 0085).

## The rails

| Rail | Event (Claude Code; Codex the same; Grok Build in brackets) | Asks the CLI | Built by |
| --- | --- | --- | --- |
| Claims before a commit | `PreToolUse` `Bash` whose command is `git commit` (`beforeShellExecution`) | `claim --staged` | 0046 (built; Grok Build 0049) |
| Claims on an edit | `PreToolUse` `Edit\|Write\|MultiEdit\|NotebookEdit` (`apply_patch`; `preToolUse` `Write`) | `claim --check <path>`: denies only what a claim would refuse | 0046 (built; Grok Build 0049) |
| The course's loop | `Stop` on the conductor's chat | 3732's stop hook | 0046 (built) |
| Re-inject after a compaction | `SessionStart` `compact`, `PreCompact` (`preCompact` records; the next `postToolUse` injects) | `journal --compacted`, `journal --handoff`, `status` | 0042 |
| Sub-agent ceiling | `PreToolUse` `Agent` (`spawn_agent`; `subagentStart`) | 0042's count | 0042 |
| Messages | `PreToolUse` on edits, `UserPromptSubmit`, `PostToolUse`, `Stop`, `SubagentStop` | `say --auto`, `inbox --hook` | 3731 |
| Floor | `PreToolUse` `Bash` whose command is `git push` | 3719's floor query | 3719 |

**No per-edit checks.** A game's own template hook runs its checks
after each edit (engine#3486). The plugin doesn't run them a second
time.

**Writes inside `Bash`** escape every edit hook, and the commit's claim
holds only where its hook runs. With hooks off, a Codex hook awaiting
re-trust, or a `Bash` write committed by a command the hook doesn't
read as `git commit` (a script that commits), the guard that holds is
`land`'s (0044): it runs the same claim check on the branch's changed
paths before it lands, and refuses a path whose exclusive resource
another live run holds ([`land.md`](land.md), *The claim check*).

What each hook reads and answers, per harness, is
[`studio-hooks.md`](studio-hooks.md).

**In Claude Code** (0046) the hooks are `studio/hooks/claude-code.json`,
which the manifest names, each `shuyi-crew hook claude-code <event>`
started in exec form through git and the plugin's `hooks/rail.sh`
(`"command": "git"`, `"args": ["-c", "alias.shuyi-studio-rail=!sh
\"$CLAUDE_PLUGIN_ROOT/hooks/rail.sh\"", "shuyi-studio-rail", "<event>"]`),
so a machine with no `shuyi-crew` yet runs no failing hook (0115). The
commit's hook matches `Bash` with `"if": "Bash(git *)"`, so only a `git`
command starts it, and the CLI reads the rest (a command that isn't a
commit prints nothing); its `timeout` is 30 s, since its claim is pushed.
The edit's is 5 s, `Stop`'s 60 s (it plans). A `git commit` the `if`
doesn't see, such as one inside a script, is still `land`'s to check.

## The pane (Claude Code)

Nick signed off the sketch
[`research/3721-pane-sketches/pane-v4.html`](research/3721-pane-sketches/pane-v4.html)
on 2026-12-15. The pane is built to look like it; refinement comes after
it ships. The user names a goal in the chat ("let's work on 3D rendering
today"), never a count: the cap is the machine's fit. The judgment is the
conductor's: it picks the goal's tickets from the open ones, writes the
course's title in the user's words, names its groups and writes a plain
line for a group or a waiting item. The CLI records those choices and
counts; the pane draws them.

| Section | Reads | A button does |
| --- | --- | --- |
| Today's goal, with "automatic, up to N at once" | the course's title, which the conductor writes in the user's words and `course` records (3732), the cap | nothing |
| The studio map: today's goal at the hub, ringed by one segment per piece; a room per group with a desk; pixel workers in each room, in their state's pose and colour; a speech bubble beside each of two workers that talk (0227); under it, a legend of every emote at a fixed size | the store-only snapshot (`status --pane --json`): runs, states, the conductor's groups, unread threads | a click on a worker opens it, on the desktop (0086), one that needs the person too, in whose chat its question waits (0097), and a click on an empty desk drafts a question (0089, 0173); hovering a room or a worker says what it is |
| Needs you: the question, both options playing in step, what the answer frees | `questions --json` (3751, which adds this card), each option's clip from the project's clip command (0047) | puts the person's answer in the chat as their own words; "Full size" opens the real video beside the chat |
| Up next, in the order workers are given (0282): what is marked next, then each group in the course's order, one not started included, then "Other". A bar as wide as the map, and a small chip per group with work to come, wrapping by the pane's width. The one ticket title it draws is that of a ticket marked next, cut to fit, on a chip of its own | the snapshot's `groups`: the CLI's count of each group's ready, running, waiting and landed work, with the conductor's line ("Shadows · 3 next · after your answer"), and `named`, which keeps each room's colour, icon and place through a new order; its `next`, what is marked, which the order of the chips alone shows ("Soft light falloff", then "Shadows · 3 next") | nothing |
| How much I ask you: a slider, its track, four labelled, colour-coded stops and a knob on the level in force; with none set, on Director, marked as the default | `status` (3710's `direction`) | on the desktop, a drag of the knob, or a press anywhere on the bar, puts "Set the level to <the nearest stop>." in the chat (0099) |

States and their colours, everywhere: working blue, needs you coral,
waiting amber, snag red, landed gray.
The user never reads an event id, a branch, a file path, a ticket id or
a hold code: a test checks every string the pane draws.

- **Where it shows.** A pane docked beside the transcript, opened with
  `/studio` or on its own when the window is wide enough. A one-line
  band above the prompt, never wider than its room (0179): one dot per
  piece in its state's colour while they fit, otherwise a dot and a count
  per state ("● 3 at work ● 104 waiting"), then "3 of 13 landed" and a
  "1 needs you" pill ("2 need you"), cut to its hand and number where it
  is tight. The terminal pane's dots do the same.
- **The "needs you" pill is a button** (Nick, 2026-12-23; built by 0208).
  A press does what a press on that piece's desk does, through the same
  function: it opens the worker, and leaves the pane alone. With several,
  each press goes to the next in the board's order, counted from the one
  it last went to, and starts again after the last. Where the worker can't
  be opened, the press also opens the pane and says the pane's line in a
  toast; with a question that no piece holds, it opens the pane and a
  toast says so. When a question arrives, a toast names the piece, or how
  many came, and points at the button, as a toast takes no press; the
  button's next press goes to the piece that came.
- **Only the conductor's course** (Nick, 2026-12-19; ticket 0110). The
  studio is the conductor's view: its pieces are the course's items, and
  only them, whatever else the journal holds. With no course in force the
  CLI answers an empty board (no runs, no groups), and the pane draws its
  whole UI with no one at work: the map's ring alone, at
  "0/0" (0227), every count 0, up next empty, the cap and the level slider as
  always, ready for a course to start, never "Reading the studio…" or a
  blank. The band, which only counts pieces, draws nothing until a course
  has one.
- **How it draws.** The map, the clips and the slider are each one `Svg`
  with `isInteractive`, so CSS and SMIL animation run at the screen's
  rate. The sprites are `<symbol>`s drawn once and reused, since one
  `Svg` holds at most 131,072 characters. The terminal has no `Svg`: it
  shows the band's dots, a line per group, the question, and the level
  in force (or the default) with its four stops as buttons, as text.
- **The level slider is the control** (Nick's review, 2026-12-18; built
  by 0099, shaped with him on a preview). One `Svg` as wide as the map
  draws the track, the four stops' rings in their colours with their
  labels under them, and, with the snapshot's `level` null, a dashed
  ring and "default" on Director, the level 3710 reads a project with
  none set as; the line under it says it is the default and how to
  change it. On the desktop the knob is a `Client` region over it
  (`hooks/knob.tsx`): it draws the knob and the track's fill up to it,
  in the colour of the stop the knob is nearest and in pieces that stop
  short of each ring, and follows the pointer frame by frame, since the
  pane doesn't redraw while the pointer is held. Let go, or press
  anywhere on the bar, and the knob snaps to the nearest stop and the
  region posts it; the hooks module puts "Set the level to <stop>." in
  the chat. A drop isn't a press the engine counts as the person's act,
  so the words go in as theirs (`asUser`) with no `consent`, and the
  transcript names the plugin (Nick chose no Enter over a drafted line).
  A drop on the level in force says nothing, and drops made while a turn
  is under way replace one another, so a run of them comes in as one
  line. The region reads each stop's centre from `knobProps`, the layout
  the drawing reads (`sliderLayout`), and a test fails if they ever
  differ. A desktop cell is 7.54 CSS pixels to the region (`CELL_PX`,
  measured against the drawing), its row 21. VS Code has no `Client`:
  its drawing has the knob, and the stops are a row of buttons under it,
  as on the terminal.
- **How it refreshes.** A `$.clock` timer and `turn.complete`, each
  calling one store-only `shuyi-crew` command, never the project's
  commands. `/studio` reads again at once, in place of a read under way.
- **Crew is asked only when something changed** (0232). Each refresh first
  looks at the time and size of the files the board hangs on, which starts
  no process: the store's `journal.jsonl` and `pane/plan.json`, and the
  checkout's `HEAD`. When all are as they were before the last good read,
  that reading still holds, as of now, and nothing starts. It asks all the
  same a minute after it last did, as the cap moves with the machine and no
  file says so, and whenever a look or the last read failed. A peer's
  message to a chat that isn't waiting (0097) looks first too. A journal or a
  plan nobody has written yet is no failed look; a missing `HEAD` is one.
  Git is asked for the folders at the start, and again only for another
  root or, at most once a minute, while a look fails. Idle, that is one
  `shuyi-crew status` a minute for each open chat in place of twelve.
- **A reading never gets old unsaid** (0197). A refresh that hasn't ended
  after 25 s (five ticks, longer than its reads' timeouts together) is
  given up, and the next tick reads again; what the old one still gets is
  never drawn. When the project's folder is gone (a removed worktree), the
  mod looks from the session's folder of now, then in the clone's main
  checkout, and takes only a checkout of the same clone. Once reads have
  failed for about 30 s, a line under the goal says "This is from 21:10."
  and why: the folder is gone, Shuyi Crew couldn't be started, didn't
  answer in time, answered with an error, or its answer couldn't be read.
  The next good read takes the line away. The last failure stays in the
  mod's session state (`readFailure`), and `/studio crew` shows it.
- **A pull request that is the person's to merge is a line under "Needs
  you"** (0304): "Merge #253: <its title>", a link to its page, from the
  snapshot's `to_merge` ([`docs/status.md`](status.md)). The pill counts
  each. The band lists the first three, the pane all, at its top under the
  words "Needs you", which a change to sign off over them says already. One
  that comes has one notice with the same words, and several at once are
  counted in one. It goes by itself once it merged, closed or is no longer
  ready. With no question waiting, a press on the pill opens the pane. An
  address that is no `https` one is drawn as plain text.
- **A pull request that isn't watched live is said in one row** under the
  map once it has gone unwatched for more than five minutes (0260): "Not
  watched live: #12", by count past three, where the numbers don't fit, or
  where one has none yet. The short gap between two watchers is no problem of
  anyone's, so it is never said (Nick, 2026-12-30: "an ok feature if it
  presents info of a real problem"). It is the snapshot's `unwatched`
  ([`docs/status.md`](status.md)), whose `since` the mod compares with when
  it last asked the CLI; one without it, as from an older CLI, isn't said.
  Its hover card gives each reason in the CLI's words. The card opens upward, as a hidden Box is
  painted only over what is drawn before it. It takes no press, and the band
  leaves it out: the conductor puts it right by itself, so it is none of the
  person's "Needs you". With none, nothing is drawn and no room is kept.
- **Crew's version is read again** about every 10 minutes and on
  `/studio` (0197), so the band's lines on an older Crew or an older
  Studio hold when Crew is replaced while the session runs.
- **Why buttons write into the chat.** The CLI can't tell a call the mod
  made from one the agent made: both run as the same user. A state
  change therefore goes through the chat, which holds the read id
  (ADR-0187 §4), and is recorded with `via: conductor-chat`. Whether a
  pane button can carry a floor answer is 3712's decision, and until
  Nick makes it, it can't.
- **Clips.** In the pane, both options play in one animated `Svg`, in
  step, at the screen's rate, with pause and half speed. "Full size"
  opens a page `shuyi-crew` serves on `127.0.0.1` in the desktop app's
  built-in browser, where the real video plays. A clip is never
  published as an artifact unless the person says yes, because that
  uploads it.
- **A refusal has two texts.** The agent reads what happened and what
  to do next. The person sees one calm line on the tool's row ("Shadows
  is waiting for lighting to finish the shared shader. Nothing for you
  to do.") and that worker turns amber. The CLI writes both.
- **Fails open.** `register` hooks only `session.start`, which checks
  for `shuyi-crew.ron` and only then opens the rest. A hook that throws
  is skipped alone.
- **Two workers that talk each have a speech bubble at their own desk**
  (Nick, 2026-12-25; built by 0227, in place of the dashed threads across
  the map). A pair of the snapshot's `threads` draws only while both runs
  have a live worker at a desk: one small bubble with three dots beside
  each one's head, over its screen and clear of its state's mark. So there
  are never more bubbles than workers, and never one alone; a thread to an
  empty desk or to a piece with no desk draws nothing. The legend says
  "talking to each other" while a bubble is drawn.
  No count and no "unread" is said: Nick read it as a notice for him, and
  it is the agents' mail. The pane draws no thread button (Nick's review,
  2026-12-17).
- **A talking worker's lines show while the pointer is on it** (Nick,
  2026-12-25; built by 0227, on the desktop only). At rest the map has no
  line. On a worker with a bubble, one line runs from its desk to each
  worker it talks with; nothing is drawn round a bubble. The way is the
  floor: under the desks, up or down a room's left edge, between the rooms
  and round the hub, so it crosses no title, worker, mark or crate, which
  a test holds. They are thin bars, each a still `Svg` in a hidden Box of
  the worker's own keyed Box, shown as a hover card is, so no hook runs.
  Three things Nick's probe of 2026-12-25 showed: hidden Boxes of a hover
  group (`hover.scope`) never appear in the app; a hidden Box in the
  worker's own does; and a picture is drawn no wider than its Box, which
  without a `width` gets only what its parent leaves it, so each bar's Box
  has its own `width` in columns, or it shrinks to the worker's desk. Such
  a Box takes no `key`, as it would then wait for a pointer on itself. The
  bars are thin because a shown Box takes the pointer over all it spans.
  A talking worker has a small card with its name and state, at the nearest
  place over nothing drawn, often beside the ring; where there is none, in
  room the pane keeps under the map.
- **A click on a worker opens it** (Nick's choice, 2026-12-17; built by
  0086). Each run in the snapshot carries `session`, the handle the
  conductor recorded for its worker (the Agent tool's `agentId`), a key
  never drawn. The map is an `Svg`, which takes no press, so on the
  desktop it sits in a Box its own size, and over it lies one
  near-invisible card `Button` per desk (0186). It opens a worker whose
  `session` is among `$.agent.list()`'s ids, or, where the app lists
  `open_session_in`, one with any `session`, such as a session the user
  started with `/work-ticket` (0096). The card is a still `Svg` of one rect at 0.01 opacity, the
  size of the worker's slot. Each hangs at the far corner of an absolute
  Box placed by percentages of the map, from `hitMap`, the same layout
  (`placeMap`) the map is drawn from; a test fails if the two ever
  differ. An absolute Box takes the pointer over all it spans, so they
  are painted from the map's far corner first and none covers a button
  painted before it. A press puts that worker's conversation in view
  (`$.ui.view`), else opens its session beside the chat
  (`open_session_in`, when listed; `$.ui.view` denies an id no agent
  holds, so a desktop session's goes on to it), else drafts `open the session of
  <its title, else its group>` in the prompt box; a session's id is in
  no text. A hover card one clear column beside the worker, never
  inside the button, says the map's words for it and its state. The
  terminal's dots are buttons that do the same, with a toast on how to
  come back, as the viewed worker takes the prompt's next Enter; VS
  Code draws the map as before, with no click. The landed crates and
  the queued pieces take no click.
- **A needs-you worker is answered in its own chat** (Nick, 2026-12-25;
  0097). A press on its desk, or on the "needs you" pill, opens that chat
  at once, as for any worker. In the desktop app the worker shows its
  question there in the app's card, with a button for each answer: a click
  on one sends it as the person's own message.
  - **No answer box in the pane.** 0097 built one and Nick dropped it: no
    call submits to another session as its user (Claude Code 2.1.358), so
    the pane could only draft the words in that chat's message box, and the
    person had to go there and press Enter, where the card takes one click.
    A press here can't be the answer through the journal either: the mod
    writes it by running `shuyi-crew`, as any agent can, so the worker
    couldn't tell it from an agent's write.
  - **The question stays the last thing in the chat.** While it waits for
    its person, the mod keeps an `[shuyi-landed]`, and an `[shuyi-intent]`
    whose files can't meet its run's (`announce <item> --json` names them),
    for the next prompt, which carries them as context. Any other message,
    one with a line more than those shapes, or files it can't compare, goes
    on and wakes the chat, which then shows its card again.
- **A desk only where a press does something** (Nick, 2026-12-22; built
  by 0173). A piece has a desk when a live worker is on it, in any state,
  or when it needs the user with none on it (`needs-you` or `snag`, an
  empty desk). One that only waits has none, whatever it waits for: the
  legend, its group's "Up next" chip and its segment of the ring count
  it. One function, `atDesk`, says so for the drawing, the rooms' sizes,
  the buttons and the terminal, whose dots still count every piece.
- **A room is as big as it needs** (0173): at most as wide as its desks
  at full size with its crates, or its name on one line, and as tall as
  its name and its rows of desks; a row narrower than the map is centred.
  The header, the map, the "Up next" bar and the slider end at one right
  edge.
- **A room only with a desk** (Nick, 2026-12-25; built by 0227). A group
  whose pieces all wait, are queued or have landed has no room: the legend
  and its "Up next" chip count what waits, the ring what landed, and the
  map's text for a screen reader names every group. The other rooms take
  the space, in the same order and colours. With no desk anywhere the ring
  stands alone. Messages never change the map's size.
- **A click on a desk always answers** (Nick, 2026-12-21; built by
  0186). A press on a worker that can't be opened leaves one line under
  the map (under the dots on the terminal), naming the piece by its title,
  else its group: its session wasn't recorded; or it is recorded, but the
  app no longer lists it or refused to open it, beside the draft where the
  pane tried; or no worker is running on it (an empty desk), beside the
  question the press drafts (0208). While the line is there, that desk and
  no other has a ring on the map, and its dot is inverse on the terminal
  (0208). The line goes at the next press, or when that run's part of the
  snapshot changes, and the ring with it.
- **A change to sign off is shown, not listed** (Nick, 2026-12-20; built
  by 0166). A run whose snapshot has a `loaded` `preview` is one line in the
  band and at the top of the pane, "Needs you: <its title>", in the
  needs-you colour (Nick's words, 2026-12-27). With a `url` its link follows,
  "Open it"; else the change is loaded in the pane itself, and a press on
  the band's line opens it. The line stands for the item: the "needs you"
  pill, the counts by the dots and the legend's number leave it out. A
  press on its desk drafts no question, and says that it needs a yes or no
  in the main chat. No checklist is drawn. For a change of the pane, the
  mod tells Crew its own folder
  (`shuyi-crew preview --mod <$.plugin.root>`) at `session.start`, when
  the conduct skill runs and when Crew's answer first names the chat as
  the one that conducts (0262): only in the conductor's chat, and only for a
  copy under `.claude/dev-mods/`, which is that chat's alone. An installed
  plugin is shared by every chat, so Crew never changes one. What Crew does
  there is in [`land.md`](land.md#the-users-look).
- **Every piece that needs attention is a live session** (Nick's
  choice, 2026-12-18; built by 0089). The conductor only starts tracks.
  A piece that needs the user runs like any other, and its worker asks
  in its own session (`journal ask`), so its needs-you worker opens onto
  the question, answered there; a worker lands its own item and fixes a
  failed landing in its session, so its snag worker opens onto that.
  With no worker at work (the snapshot's `at_work` false: a run idle or
  never launched, or a hold with no run open) such a piece is an empty desk (`chibi-desk`) in its
  state's colour with its state's mark, never a person, placed by
  `placeMap` like a worker so 0086's guard holds it. A press on a snag's
  empty desk drafts `What went wrong with <its title, else its group>?`
  in the prompt box, and on a needs-you one's `What do you need from me on
  <its title, else its group>?` (0173). A CLI before 0089
  says nothing of `at_work`, and every piece is drawn a person. How each way fared on screen:
  [`research/0081-clickable-map.md`](research/0081-clickable-map.md).
- **A refused edit's row.** The edit's hook denies with the CLI's agent
  text; the mod then asks `claim --check <path> --json` for the user's
  text and draws the row with it, display-only, in amber. Turning the
  refused worker amber on the map waits for the snapshot to say which
  run is this session's (0080).
- **Sends nothing.** No `$.http`, no `$.telemetry`, no `$.model`, and
  `network: { hosts: [] }` in the manifest. The build ticket checks
  `claude plugin validate`'s `calls:` line. The one fetch is cargo's,
  when the person presses *Install Shuyi Crew* (0115).

## Codex

Built in ticket 0048, from Codex's docs and source as read on
2026-12-19 (`main` after `rust-v0.177.4`). The same `studio/` folder
holds it beside Claude Code's files, and neither harness reads the
other's:

- **The manifest** is `studio/plugin.json` at the folder's root, in the
  Agent Plugins format, which Codex reads first (`.codex-plugin/plugin.json`
  is only its fallback). Its `extensions["com.openai"].hooks` names
  `hooks/codex.json`, so Codex never reads Claude Code's
  `hooks/claude-code.json`, and its MCP server is `studio/mcp.json`
  (Codex's file; Claude Code reads `.mcp.json`). Claude Code reads only
  `.claude-plugin/plugin.json`: `claude plugin validate --strict studio`
  lists none of Codex's files. Codex finds the plugin through this
  repository's `.claude-plugin/marketplace.json`, which it reads as a
  legacy marketplace; its install line is `codex plugin marketplace add
  ibasho-corp/shuyi-crew && codex plugin add shuyi-studio@shuyi-crew`
  (`shuyi-crew studio install`). Its public directory refuses a plugin
  with hooks, so the marketplace is the only way in.
- **The rails**, `hooks/codex.json`: `PreToolUse` on `^apply_patch$`
  (5 s) and on `^Bash$` (30 s), each the one line `shuyi-crew hook codex
  PreToolUse`. Codex's matcher is a regex on the tool's name with no
  `if`, so every `Bash` call starts the hook, and the CLI prints nothing
  for a command that isn't a `git commit`. Both tools put a string in
  `tool_input.command` (its `pre-tool-use` input schema): the patch, or
  the shell command. A hook only denies, as
  `hookSpecificOutput.permissionDecision: "deny"` with `systemMessage`;
  Codex supports no `ask`. Each runs only once the user trusts it, and
  Codex records trust against the hook's hash, so a change to the file
  asks again; as every hook is one line, an update of `shuyi-crew` alone
  changes nothing Codex hashes. Where `shuyi-crew` isn't on `PATH`, the
  hook fails to start, Codex says so, and the action goes on. 0042's
  `SessionStart` and `spawn_agent` hooks, 3731's message hooks (whose
  `Stop` also runs the course's loop, the same `hook codex Stop`) and
  3719's floor hook join this file in the same one-line form.
- **The status line**, `shuyi-crew mcp`, a stdio MCP server with no
  async runtime and no MCP crate. Its one tool, `status_line`, carries
  `_meta["openai/ui"]: {"entrypoints": [{"type": "statusline",
  "resourceUri": "ui://shuyi-studio/status-line"}]}`, which Codex's
  `/statusline` lists as
  *Shuyi Studio*; Codex then reads that resource about once a second
  (300 ms after a change of thread, 1 s after each read) and draws the
  UI tree it answers: a `row` of one `badge` per state holding a dot per
  piece (working `info`, needs you `danger`, waiting `warning`, a snag a
  cross in `danger`, landed `success`, queued `secondary`: Codex offers
  five named colours, not the pane's six), then "3 of 13 landed", then a
  `danger` badge "1 needs you" ("2 need you"). It reads the same store-only board as
  `status --pane --json` (ticket 0045) and runs none of the project's
  commands. The project is the one of the `cwd` in the thread's state
  Codex hands each read (`_meta["com.openai/codex-statusline-state"]`),
  else the server's own folder. With no piece on the board the tree is
  `null`, which clears the line; in a repository without a
  `shuyi-crew.ron` the server offers no tool and its line is empty. It
  sends nothing off the machine and changes no state: a read never makes
  the store a project doesn't have yet, and a folder that comes to lie
  in another checkout is asked of git again, so the line never draws the
  board of the project it was in before.
- **The waiting questions as forms** wait for 3751's `questions --json`:
  3751 adds them to this server, as elicitation forms, one at a time,
  through a tool the chat calls, offering only the questions marked
  `posted: true`, and returning the person's answer for the chat to
  record with `answer` (`via: conductor-chat`); 0051 adds each form's
  context, effects and titles. Elicitation reaches the user under
  Codex's default `on-request` policy.
- **The desktop thread panel is not built.** Neither Codex nor the
  ChatGPT desktop app was installed on the machine this was built on,
  and installing either needs an OpenAI sign-in, which is the user's to
  give, so whether a locally installed plugin's MCP Apps `thread` panel
  renders in a Codex thread is still unknown. Until someone sees it
  render, the status line is Codex's only view.
- `codex queue` delivers a pointer to a waiting session (3731).

What was checked, and what wasn't: the hooks' input and output against
Codex's docs and its input schema, and the server against the
statusline protocol its `create-statusline` skill states, each by the
tests in `crates/shuyi-crew/tests/hook.rs` and `tests/mcp.rs`; a real
Codex run of either was not made, for the same reason as the panel.

## Grok Build

Built in ticket 0049, from Grok Build's hooks, plugins, third-party
hooks and Terminal UI docs, and `grok`'s CLI reference, as read on
2026-12-20. Grok Build (Cursor until 2026-11-30) has three surfaces: the
Agents Window, the classic editor (a VS Code fork) and the `grok`
terminal UI. A Grok Build plugin carries hooks, rules, skills and MCP,
and no UI, so it has no pane; a VS Code extension for its editor waits
for 3717's eval.

- **The manifest** is `studio/.cursor-plugin/plugin.json`. Its `hooks`
  names `hooks/grok-build.json`, and its `mcpServers` is empty: a
  manifest's field replaces Grok Build's folder discovery, which would
  otherwise start Codex's `studio/mcp.json` (no MCP in Grok Build, Scope
  of 0049). Each hooks file is named by its own harness's manifest
  alone, and each of its commands names that harness (a test holds
  both).
- **The claim rail**: `beforeShellExecution` (30 s), whose `command` a
  `git commit` makes `claim --staged`, and `preToolUse` matcher `Write`
  (5 s), the write's `claim --check`. 0042's `preCompact`,
  `postToolUse`, `subagentStart` and `subagentStop` stay as it wrote
  them. Every hook is the one line `shuyi-crew hook grok-build <event>`.
- **Its answers.** A refusal is `permission: "deny"` with
  `user_message` and `agent_message` (the Agents Window and the editor),
  and `decision: "deny"` with `reason` (`grok`'s own hooks), in one
  object, so each surface finds its own; nothing else is ever printed but
  0042's `additional_context`. A permission hook that prints malformed
  JSON blocks even with exit 0, so every path prints one well-formed
  answer or nothing, and the no-`shuyi-crew.ron` path nothing at all; the
  docs list "no output" as blocking only under `failClosed`, which no
  hook sets.
- **Its input**: the Agents Window's snake_case (`conversation_id`,
  `workspace_roots`, `cwd`, `tool_name`, `tool_input`, a shell hook's
  `command`), and `grok`'s camelCase (`sessionId`, `workspaceRoot`,
  `toolName`, `toolInput`), both read. The `Write` tool's path field is
  named in neither doc; the hook reads `file_path`, `path`,
  `target_file` and the other names an edit's path takes.
- **`grok` and Claude Code's plugin.** `grok` reads Claude Code's
  plugins, marketplaces and hooks with no setup, so it may run both of
  Studio's manifests. Where it runs `hook claude-code` (its
  `GROK_HOOK_EVENT` in the environment, or a camelCase `hookEventName`
  input), that hook says nothing, and the Grok Build plugin's answers: one
  held write, one refusal.
- **No hook in a project's settings.** Grok Build imports the hooks in
  `.claude/settings.json` (and `.claude/settings.local.json`) by default,
  so a Studio hook there would run each rail twice; no file of the plugin
  names it.
- **Install**, in `grok`: `grok plugin marketplace add
  ibasho-corp/shuyi-crew && grok plugin install shuyi-studio`
  (`studio install` prints it). Its CLI reference lists no `--trust` for
  `plugin install`: `--trust` and `/hooks-trust` are for a project's own
  hooks.

What was checked, and what wasn't: each hook's input and answer against
the docs, by the tests in `crates/shuyi-crew/tests/hook.rs`. No real
Grok Build ran them: it isn't installed on the machine this was built
on, and installing it needs a Grok Build sign-in, the user's to give.
Which manifest each surface reads in the one folder, whether `grok` runs
the Grok Build plugin's hooks as well as Claude Code's, the `Write`
path's field, and whether 0042's re-inject reaches the agent in `grok`
(whose docs say a passive event's output is ignored) are 0162's.

## Install and update

Shuyi Studio is vended from this repository's own marketplace, not
Anthropic's plugin directory (Nick, 2026-12-19). Teammates get only
released versions (Nick, 2026-12-19): the marketplace names the plugin
at the newest release's tag, and a merge to `main` reaches nobody until
the next release moves that pointer (`docs/releasing.md`, step 5;
ticket 0117). Installing it is one step, and it then installs and
updates `shuyi-crew` itself (0115):

```sh
claude plugin install shuyi-studio --marketplace ibasho-corp/shuyi-crew
```

That line adds the marketplace and installs the plugin together; in a
session it is `/plugin install shuyi-studio --marketplace
ibasho-corp/shuyi-crew`, and in the desktop app + next to the prompt,
Plugins, Add marketplace `ibasho-corp/shuyi-crew`, Add plugin. Then, in a
repository with a `shuyi-crew.ron`:

- **`shuyi-crew`**: where it isn't installed, the band above the prompt
  offers *Install Shuyi Crew <version>*, and one press runs `cargo
  install shuyi-crew --version <version> --locked`, the plugin's own
  version, as `$.process` (up to ten minutes); where it is older than
  the plugin, *Update Shuyi Crew to <version>* does the same. Each press
  looks first, and runs no cargo where `shuyi-crew` by then runs and
  isn't older, or doesn't answer (0191). The band
  says it runs, names rustup.rs where cargo is missing, and shows
  cargo's last line where the install fails, with the press again. A
  press answers at once and its work goes on (0223). On Windows, which
  refuses to replace a running program's file but lets it be renamed, an
  update has two steps (0223): it builds in full in a folder of its own,
  `shuyi-studio` in cargo's root, then renames the old program to
  `shuyi-crew.exe.studio-<time>` and has cargo install what it built, so
  `shuyi-crew` is gone for a moment (0.3 s measured), and cargo's record names the new
  version. A step that fails puts the old program back. One cut short is
  mended by the next look, in any chat, which also removes a program set
  aside once nothing runs it. A second chat's press waits for the first
  one's (`shuyi-studio.lock` in cargo's root). Only the program cargo's
  own record names is set aside; another `shuyi-crew` first on `PATH` is
  left alone, and the band says so. Once
  it runs, however it got there, the studio starts with no restart.
  `/studio crew` shows the session's first and last look that didn't
  find it running, and the pane's last failed read (0197), each with its time and the system's own words. They
  are kept in the mod's session state (`failedLooks`) alone, also once
  it was found, and the command's answer is for the person only: it goes
  in no request to the model. The plugin's version moves with the
  crate's (a test holds them equal).
- **The plugin**: Claude Code leaves a third-party marketplace's
  auto-update off until it is turned on, and neither manifest can ask
  for it. A copy installed from the marketplace asks once in the band:
  `/plugin, Marketplaces, shuyi-crew, Enable auto-update`. A project
  can turn it on for every teammate instead (*For every teammate*,
  below), and the band then doesn't ask. Where the plugin is older than
  the `shuyi-crew` it calls, the band says auto-update brings it level.
- **The rails** start through git (`git -c alias.shuyi-studio-rail=...`)
  and the plugin's `hooks/rail.sh`, which runs `shuyi-crew hook
  claude-code <event>` once it is installed and does nothing before, so
  no hook fails on the way. It exits 0 whatever that call's exit code,
  so a broken build blocks no tool call (0138). Every Crew project has git, and git its
  shell, on Windows too.

### For every teammate

A project offers Studio to everyone who works in it, kept up to date,
with these lines in its `.claude/settings.json` (0116), committed:

```json
{
  "extraKnownMarketplaces": {
    "shuyi-crew": {
      "source": {
        "source": "github",
        "repo": "ibasho-corp/shuyi-crew"
      },
      "autoUpdate": true
    }
  },
  "enabledPlugins": {
    "shuyi-studio@shuyi-crew": true
  }
}
```

`shuyi-crew init game` writes them with a game's `shuyi-crew.ron`, and
`shuyi-crew init studio` in a project that has its `shuyi-crew.ron`
already (this repository, Shuyi Engine). Each makes the file where there
is none; where there is one, it adds only these two entries and keeps
every other key and value as its text was. It writes nothing, and says
why, where the file isn't JSON (Claude Code's settings are strict JSON:
no comment, no trailing comma) or where an entry already says otherwise,
such as `"autoUpdate": false`; a second run says the lines are there.
It never writes a person's own settings (`~/.claude`).

Claude Code reads a project's `extraKnownMarketplaces` only once the
person has trusted the folder; until then it ignores them, with no
message (its settings docs, read 2026-12-19). From then on the
marketplace is known with its auto-update on, and `enabledPlugins` turns
Studio on for the project; the docs say such a line doesn't install the
plugin itself, so a teammate who hasn't installed it yet does so once,
with the line above.

The plugin pins `engines.claude-code` at `>=2.1.345`, the build the spike
passed on. CI validates it with `claude plugin validate --strict` (the
icon, `.claude-plugin/icon.png`, is the map's own worker at a desk) and
runs `claude plugin test` over the terminal, desktop, VS Code and mobile
surfaces. A test in `crates/shuyi-crew/tests/install_story.rs` holds
every page to this one account of installing, updating and running.
