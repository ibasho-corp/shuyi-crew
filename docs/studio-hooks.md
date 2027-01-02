# Shuyi Studio's hooks: `shuyi-crew hook`

Every hook of Shuyi Studio's plugin, in every harness, is one call
(ticket 0044; the design is [`studio-plugins.md`](studio-plugins.md)):

```text
shuyi-crew hook <harness> <event>
```

It reads the harness's hook JSON on its standard input and answers in
that harness's JSON, or prints nothing. The plugin holds no logic
(ADR-0187 §6): the harness's I/O, finding the project's root, the
fail-open rule and the input cap are here, written once, with tests.
Later events join this command, not hooks of their own: 0042's
(compaction, the sub-agent ceiling), 3731's (messages), 3719's (the
floor before a `git push`) and 0050's (Codex's usage window).

## Harnesses and events

| `<harness>` | `<event>` | When | What it does |
| --- | --- | --- | --- |
| `claude-code`, `codex` | `PreToolUse` | before a tool | `Bash` (and Claude Code's `PowerShell`, 0105): the commit's claim; `Edit`, `Write`, `MultiEdit`, `NotebookEdit` (and Codex's `apply_patch`): the edit's check |
| `claude-code`, `codex` | `Stop` | the conductor's turn ends | 3732's stop hook ([`course.md`](course.md)); on a harness whose `NotifiesOnBackgroundExit` row is `Known` (Claude Code) it continues no turn, as the watcher's exit wakes the conductor (0098), but two: a worker's own chat with an open question that ends a turn on anything but its waiting line (0097), and the conductor's chat while a pull request of the course is open and no watcher runs, three times a turn at most (0257, [`course.md`](course.md#an-open-pull-request-nobody-watches-0257)). Codex gets that second one beside its others |
| `grok-build` | `preToolUse` | before a tool | `Write`: the edit's check; `Shell`: the commit's claim |
| `grok-build` | `beforeShellExecution` | before a shell command | the commit's claim |
| `claude-code`, `codex` | `PreToolUse` on `Agent`/`Task` (Codex: `spawn_agent`) | before a sub-agent is spawned | the sub-agent ceiling (0042, *Compaction and the ceiling*) |
| `claude-code` | `PreCompact` | before a compaction | writes the handoff (`journal --handoff`) |
| `claude-code`, `codex` | `SessionStart` | a session starts | on `source: "compact"`: journals the compaction and re-injects the handoff; any other source: nothing |
| `claude-code` | `PermissionRequest` | a call is about to ask for permission | a conductor's worker's, while the mode is hands-off: denied, not left waiting (0142, 0226, *A worker's permission request*). No plugin registers it: it is in the allowlist proposal the user installs |
| `claude-code` | `UserPromptSubmit` | a prompt is submitted: the user's, and also another session's message, a sub-agent's report, a scheduled task | while an item runs, records the prompt's digests and no text, for `scope amend` (0158, [`scope.md`](scope.md)); it prints nothing, and a failure is one line on standard error |
| `claude-code` | `SubagentStart` | a sub-agent starts | binds the spawn it was let through as to its id |
| `claude-code`, `codex` | `SubagentStop` | a sub-agent stops | its record goes |
| `grok-build` | `preCompact` | before a compaction (it only observes) | writes the handoff and records the compaction for the conversation |
| `grok-build` | `postToolUse` | after a tool | once after a recorded compaction: the re-inject, as `additional_context`, the record cleared; else nothing, having read only the record's absence |
| `grok-build` | `subagentStart`, `subagentStop` | a sub-agent starts, stops | the ceiling's refusal (`deny`), and its record |

The event word is the harness's own name for it. A harness or an event
it doesn't know prints nothing, exits 0, and says one line on standard
error. `cursor` is Grok Build's old name (until 2026-11-30): `harness`
and `harness launch` take it, `hook` takes `grok-build` only.
`shuyi-crew stop-hook` is the old name of `hook claude-code Stop`; the
Claude Code plugin's hooks file names the new one (0046), and the old
name stays an alias.

## What it reads

- **The input**, at most 8 MiB (2925 row 63, as 3731 cites it). Fields
  it reads: `cwd` (Grok Build: `cwd`, else its first `workspace_roots`),
  `session_id` (Grok Build: `conversation_id`), `tool_name`,
  `tool_input`, `stop_hook_active`, and Grok Build's `command`.
- **The root**: `git rev-parse --show-toplevel` from the input's `cwd`,
  or the process's folder when the input names none. A hook run from a
  subfolder, or whose `cwd` names another worktree, finds that
  worktree's root.
- **Which build answers** (0138), in a project whose `shuyi-crew.ron`
  names `crew` ([`shuyi-crew-ron.md`](shuyi-crew-ron.md), *Its own
  build*): the build of the checkout that same folder is in, not of the
  one the session was opened in, handed the input unchanged. A build that
  is missing or older than its sources isn't run for a hook: the
  installed `shuyi-crew` answers, and says so on standard error.
- **The shell command** (`tool_input.command`; Grok Build's `command`):
  each segment split on `&&`, `||`, `;`, `|` and newlines outside quotes,
  past env assignments (`A=b`) and `git`'s own options (`-C <dir>`, `-c
  <k=v>`, `--no-pager`). A segment whose first word isn't `git` is no git
  call: `echo git commit` isn't a commit. A `git push` claims nothing,
  is noted (*The main chat's branches*, below) and may be told its size (*A
  pull request's size*). A segment that changes folder (`cd`, `chdir`, `pushd`,
  `Set-Location`, `sl`, `Push-Location`) moves the git calls after it
  that run only where it ran, and their `-C` is taken from there (ticket
  0101). `&&` and `||` are read left to right at one precedence, as a
  shell does. A `cd` that follows an `||`, `|` or `&`, or has one
  between it and the call, or has a `;` between them while it ran on
  an earlier `&&` (`false && cd w; git commit`), leaves where the call
  runs unknown; so does one the reader can't follow (`cd` alone, `cd -`,
  `popd`, `~`, a variable), until an absolute `cd`. A call whose own
  `-C` is absolute runs there, whatever the `cd`s before it (ticket 0207).
  On Windows, where the `Bash` tool is Git Bash, a `cd` target, a `-C`
  folder or a `git add` path written `/d` or `/d/...` is the drive's,
  `D:/...` (ticket 0213). Git Bash's other mounts (`/tmp`, `/usr`) aren't
  followed, and a `PowerShell` command's `/d/...` stays as written.
- **PowerShell's quoting** (ticket 0105), for Claude Code's `PowerShell`
  tool, whose hooks file entry is the `Bash` one's twin (`matcher:
  "PowerShell"`, `if: "PowerShell(git *)"`, a 30 s timeout: an `if`
  names one tool, so each has its own handler). Its segments split as
  above. `\` is never an escape: on Windows it is a path's separator,
  so `git add src\a.rs` adds `src/a.rs`; a backtick escapes the next
  character, outside quotes and in `"..."`, and before a newline
  continues the line; `''` in `'...'` and `""` in `"..."` are the quote
  itself; a here-string (`@'` or `@"`, a newline, its text, a newline
  and `'@` or `"@`) is one word, so a commit message's `;` or `&&`
  splits nothing.
  A `$` in `"..."` is left as written, as no variable is expanded: a
  `cd` to one is lost, as in a POSIX shell. A script the command calls
  is not read, nor is `--%`.
- **An edit's paths**: `tool_input.file_path` (Claude Code's `Edit`,
  `Write`, `MultiEdit`; Grok Build's `Write`), `notebook_path`
  (`NotebookEdit`), or the file headers of Codex's `apply_patch` patch
  (`*** Add File:`, `*** Update File:`, `*** Delete File:`, `*** Move
  to:`), relative to the `cwd` when not absolute. A path outside every
  repository is not checked.

**Whose path it is** (ticket 0101). A path belongs to the worktree it is
in: the nearest folder at or above it with a `.git`, as git finds it,
never the checkout the `cwd` names. A conductor's worker runs as a
sub-agent of the conductor's session, so its hooks get the conductor's
`cwd`, the main checkout, while it writes in `.worktrees/<id>`: its edit
of `.worktrees/<id>/x` is checked for its own branch, with that
worktree's `shuyi-crew.ron`, and its `cd .worktrees/<id> && git add x &&
git commit` claims for that branch. A session's `cwd` alone never makes
its checkout a run. Only this clone's worktrees (one git common dir) are
checked: a path or a commit in another clone's checkout runs none of its
`shuyi-crew.ron`'s commands and is not checked. An edit over several
worktrees checks each, so one whose check fails never hides another's
refusal.

## Compaction and the ceiling

Ticket 0042. Each of these reads the store alone and runs no project
command, so it answers inside its short timeout.

**The handoff** (`shuyi-crew journal --handoff [--as <worker>]`) is
written from the journal and the claims, never from the chat: the
worker's open start, its `agents` sentence, whether it waits on the
user, its claims, its item's open problems, its last 8 events, and the
next step (a fresh read id, then `status`, then the ticket's
`## Progress` and the branch's commits). It is at most 4 KiB, printed,
and kept as `<git common dir>/shuyi-crew/hooks/handoff-<hash>`. A hook
whose input has an `agent_id` that a conductor recorded as an open
start's session handle works on that start (0101's worker as a
sub-agent).

**After a compaction**, `SessionStart` (`source: "compact"`) journals a
`compacted` event, which expires the worker's read ids, and re-injects
the handoff as `additionalContext`. It adds no rule, and never a budget
or usage figure. It points at `status` rather than running it: `status`
runs the project's commands. Grok Build's `preCompact` writes the
handoff and a record for the conversation; the next `postToolUse` takes
the record and injects the same text once.

**What the chat owes** (ticket 0136) follows the handoff in that answer:
the open `owed` lines ([`live-state.md`](live-state.md)) written on the
checkout's branch, the due ones first, each with the command that closes
it, at most 2 KiB, the last line saying how many more `status` shows.
With nothing owed it adds nothing. A worker sees only its own branch's
lines, also when it is a sub-agent hooking from its conductor's checkout:
the `agent_id` names its run, and the `compacted` event is that run's, so
it makes nothing of the conductor's due. A sub-agent whose run can't be
told, its handle not recorded or its run closed, gets the handoff alone:
no `compacted` is journaled for the checkout, and it is shown none of what
is owed there.

**A worker's permission request** (ticket 0142). A conductor's worker
runs unattended, and a call outside what the user allows would wait at
a prompt nobody answers. `shuyi-crew harness allowlist <harness>`
prints a proposal (JSON) for the user to add to their own settings: the
`shuyi-crew` subcommands a worker's brief names, git on its own branch
(status, diff, log, show, add, commit, merge of `origin`, and a fetch
of `origin` only as `git fetch origin` or `git fetch --prune origin`,
which can write no local branch; no push, which `land` makes), and, in
a project, its `shuyi-crew.ron`'s `checks` and its `crew.build`, each as
written and after `shuyi-crew run --` (never `run` with another command,
as it starts any). A check
it can't allow as written (a line of several commands, or one with
`{jobs}`, a number only when it runs) is listed under `omitted` with
why: without a rule of the user's own, a worker is denied it while the
user is away. For Claude Code it is given as
`permissions.allow` rules too, with one hook entry,
`shuyi-crew hook claude-code PermissionRequest`. The command writes no
file: the settings are the user's, and only they widen the list. The
plugin's hooks file never names `PermissionRequest` (0046's rule, which
its test and CI keep): the entry reaches a machine only by the user's
own hand.

The hook answers one case: a conductor's worker asks, and the mode in
force is hands-off, so nobody answers a prompt. The worker is the
sub-agent whose `agent_id` is the recorded handle of an open start; or,
with no `agent_id`, the session whose `cwd` is in the worktree of an open
start its conductor launched as a chat (0226). A session noted as the
conductor's is never one, nor is a run the user started. It then denies the call
(`hookSpecificOutput.decision.behavior: "deny"`), the message saying it
was denied, not paused, to go on without it, and to report a blocking
`tool` problem if the work can't; and it journals a `denied` event (the
item, its start, the tool, and the call's first line unless it has a
credential's shape). It waits at most 2 seconds for the journal's lock,
and denies the call even when the denial can't be journaled (it says so
on stderr), so the answer reaches the harness within the entry's
5-second timeout. In attended mode, for the conductor's own calls
and for any other sub-agent it prints nothing: the prompt is the
user's. It never allows a call. On a harness with no such event, a
waiting worker is the conductor's to hold (the conduct skill's
`journal-events.md`).

After a compaction of a conductor's worker (a start `step` made), the
re-injected hand-off's `next` line tells it to go on only to its next
checkpoint, then end its session with `shuyi-crew journal finish <item>
capped:context`: a fresh worker takes the run over
([`course.md`](course.md)). A session the user runs themself is told to
go on, as before.

**The ceiling.** `step` journals the slots each item reserves
(`agents` on its `start`). A spawn by that item's worker is refused,
with the brief's sentence, when its live sub-agents number its `agents`
less one. A spawn let through is recorded under
`hooks/subagents/<start>/`; Claude Code's `SubagentStart` binds the
child's id to the oldest unbound record, and `SubagentStop` removes the
record of that id, else the oldest of the worker's start. A start with
no `agents` has no ceiling. Two spawns in the same instant can swap
which record a child binds; `report`'s overrun note stays the check
after the fact.

## The rails

**Before a commit.** A shell command with a `git commit` in it runs the
work of `claim --staged` in process, over every path the worktree would
commit: staged, modified tracked, and untracked but not ignored (`git
status --porcelain --untracked-files=all`), and every path a `git add`
in the same command names, ignored or not. The hook runs before the
whole command, so in `git add new.rs && git commit -m x` the new file
isn't staged yet; the superset means a compound command can't slip it
past, and `git add -f ignored.rs && git commit` is checked too: a forced
add takes the ignored files its pathspecs match (a folder, `.`, a glob, or
the whole tree for `-fA`), as git matches them (`git ls-files --others
--ignored`, which only reads). A commit whose `cd` or `-C` names another
worktree is checked in that worktree, with its `shuyi-crew.ron`; one
that names no Crew worktree is not checked, nor one whose folder is
unknown. Every `git commit` of the command is checked, each in its own
worktree (ticket 0139). What another run holds refuses none (ticket
0151): the commit goes ahead, and the hook adds context, once per
resource and holder, that the branch can't land before that run does
([`live-state.md`](live-state.md#a-claim-holds-a-landing-not-a-commit)).
The first refusal, of a claim that made nothing (below), denies the whole
command, the claims made before it stand, and a commit passed
over, or whose check can't be made, never hides another's refusal. A
second commit in one worktree makes no second claim: the first took every
path the command could commit there. A `git add` counts only for the worktree it runs in, as git
resolves its folder (`rev-parse --show-toplevel --show-prefix`, a link
included), and a path
it names in another worktree (a nested `.worktrees/<id>`) is never this
commit's. During a merge, a path staged as the merged branch has it is
left out ([`live-state.md`](live-state.md), ticket 0145). A `git merge
--continue` commits that same index, so it is checked as a `git commit`
is (ticket 0200); any other `git merge` claims nothing. The claim is
made, as the commit would make it. A claim that made nothing (a push that
timed out, a pending claim that never finished) denies the call: `claim
--staged` refuses the commit then too.

**A pull request's size** (ticket 0273). In a project with a `pr_size`
section, a `git commit` or a `git push` that takes its branch past `warn` or
`limit` gets one line of context, after the claim's own if there is one
([`pr-size.md`](pr-size.md#told-before-the-commit)). It is counted after the
claim, for 10 seconds at most and never past the hook's twentieth, so the
size is given up before the claim is: what can't be counted says nothing. It
never denies.

**The main chat's branches** (ticket 0295). On Claude Code, a `git commit`
or a `git push` of the session that conducts, its sub-agents' included as
they have its session id, notes its branch in the store's `joined/`, a file
each, while a course is in force. A pull request of a noted branch then joins
the course by itself ([`live-state.md`](live-state.md#a-merge-heard-by-the-watcher)).

- The command hasn't run yet: a branch it makes is read from its `git
  switch -c`, `git checkout -b`, `git worktree add -b` or the push's own
  words. Where they don't say it, the folder is noted, and git's log of
  `HEAD` there tells the branch of the first commit since.
- The folder is the likely one, where a claim needs the sure one: a `cd`
  counts past a pipe or an `||` after it, and a variable that the command sets
  itself is read. One that can't be read is noted only for a push that names
  its branch.
- `main` and an item's branch are never noted. A note that can't be written
  is a line on standard error, and the command runs.

**On an edit.** The work of `claim --check` ([`live-state.md`](live-state.md),
*A check that claims nothing*): it denies only what a claim would
refuse. On `unknown` (`origin` can't be reached) it lets the edit go and
adds context saying the check couldn't be made and how old the last
fetch is. It never denies offline work and never reports `unknown` as
clear: the commit's claim and `land`'s check are the ones that count.

**With every hook off**, `land` checks claims before it lands
([`land.md`](land.md), *The claim check*).

## What it answers

A refusal has two texts: `agent` (what happened, the next step, that it
is not the user's question) and `user` (one calm line, with no event id,
read id, branch, path or hold code: a test checks every one the CLI can
write).

| Answer | Claude Code and Codex | Grok Build |
| --- | --- | --- |
| deny | `{"hookSpecificOutput": {"hookEventName": "PreToolUse", "permissionDecision": "deny", "permissionDecisionReason": <agent>}, "systemMessage": <user>}` | `{"permission": "deny", "user_message": <user>, "agent_message": <agent>}` |
| context | `{"hookSpecificOutput": {"hookEventName": "PreToolUse", "additionalContext": <agent>}}`, with `"systemMessage": <user>` when there is a user line | `{"additional_context": <agent>}` |
| continue (`Stop`; Claude Code's only for a waiting line, 0097, and an unwatched pull request, 0257) | `{"decision": "block", "reason": <next action>}` | none |
| nothing | no output | no output |

On `Stop`, which takes no context, a failure line is `systemMessage`
alone, and so is the line that a turn was let go with unwatched pull
requests (0257). A harness with no such hook here (Grok Build, a bare MCP
client) has only the lines `step` and `status` say of them
([`status.md`](status.md#pull-requests-that-arent-watched-live-0257)). The goldens are `crates/shuyi-crew/tests/golden/hook/`.

Its output is valid JSON or empty, never anything else: Grok Build's
permission hooks block on malformed JSON, even with exit 0. It never
answers `allow` or `ask`, and never prints `updatedPermissions` or
`setMode`: it only refuses or adds context, and the harness's permission
mode stays the user's. It exits 0 always.

## Failing open

- **No `shuyi-crew.ron`** at the root, or no root: it prints nothing,
  exits 0 (`AGENTS.md`, rule 6), from input that is valid, malformed or
  past the cap.
- **`git` can't run**: it looks for `shuyi-crew.ron` in the folder and its
  parents itself. Found, it gives the failure line below; not found, it
  prints nothing.
- **Input it can't read**, or past the cap, in a Crew repository: a
  hook that refuses (`PreToolUse`, `beforeShellExecution`) denies the
  call rather than let it through unchecked; `Stop` adds nothing.
- **It can't do its own work** in a Crew repository (an unreadable store,
  a failing `resources` command, a `shuyi-crew.ron` it can't read, git
  missing): it adds one line per session naming the checks that are off,
  and lets the call go. The session is the input's `session_id`,
  recorded under `<git common dir>/shuyi-crew/hooks/`; with git missing,
  or a record that can't be written, the line comes each time.
- **A checkout's own build fails** (0138): it exits non-zero, doesn't
  start, or prints no whole JSON object. The installed `shuyi-crew`
  exits 0, prints only an answer that is whole, and names on standard
  error the build, how it failed and the command that rebuilds it. In
  Claude Code `hooks/rail.sh` also exits 0 whatever `shuyi-crew`'s own
  exit code. So no exit code of a build blocks a call: a refusal is
  always JSON.
- **The CLI isn't installed**: no line can be printed. In Claude Code each
  hook starts through the plugin's `hooks/rail.sh`, which exits 0 and
  prints nothing while there is no `shuyi-crew` (0115), and the mod's
  band says which checks are off, with the one press that installs it,
  and looks again every 30 s, so both come back by themselves once it is
  there (0191); one that is there but doesn't answer is called that, and
  no install is offered;
  in Codex and Grok Build the harness reports a hook that fails to start
  (Codex in its TUI, Grok Build in its Hooks output channel).

## It sends nothing

No telemetry, and no network call but git's own: the commit's claim
(its refs pushed to `origin`), and the claim refs' fetch of an edit's
check.

## For the plugin

- `shuyi-crew harness --json` prints the capability matrix as JSON, and
  `harness <name> --json` one harness's row with each model word's
  argument there, so the plugin reads its own rows.
- `shuyi-crew studio install [--harness <name>]` prints the one line that
  installs Shuyi Studio for each harness found on `PATH` (`claude`,
  `codex`, `grok`), by looking in `PATH`'s folders: it runs nothing.

  ```text
  claude plugin install shuyi-studio --marketplace ibasho-corp/shuyi-crew
  codex plugin marketplace add ibasho-corp/shuyi-crew && codex plugin add shuyi-studio@shuyi-crew
  grok plugin marketplace add ibasho-corp/shuyi-crew && grok plugin install shuyi-studio
  ```

  The Codex line was checked against its CLI reference on 2026-12-19
  (0048: `codex plugin add <plugin[@marketplace]>`, the marketplace
  `shuyi-crew`); the Grok Build line against `grok`'s CLI reference on
  2026-12-20 (0049: `grok plugin marketplace add`, `grok plugin
  install`, and no `--trust`, which is `grok`'s launch flag for a
  project's own hooks). No real `grok` ran it yet: 0162.

## What each build ticket checks on its day

The hook JSON shapes above follow each harness's docs as read for 3721.
Each harness's build ticket (0046 Claude Code, 0048 Codex, 0049 Grok
Build) checks them again against a real hook run, and corrects this
command, its goldens and this page where they differ: notably Grok
Build's `preToolUse` path field (`tool_input.file_path` is read, with
`path` and `filePath` too), whether it shows `additional_context` on a
shell hook. Codex's (0048, 2026-12-19): `apply_patch` puts its patch in
`tool_input.command`, a string, as `Bash` puts its command (its
`pre-tool-use.command.input.schema.json` and hooks docs); the patch's
headers are read from it, or from an array there, or from `patch` or
`input`.
