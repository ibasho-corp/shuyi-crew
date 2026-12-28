# `shuyi-crew announce`: telling the other sessions

Every item's session tells the sessions working beside it which files it
starts on, before its first edit, so an overlap shows while both can
still change course, not at the merge (Nick, 2026-12-15,
[`decisions.md`](decisions.md)). Shuyi Crew vends the mechanism (ticket
0066): a command that picks the sessions to tell and writes the
messages, and the step a project's `work-ticket` skill follows, printed
by the same binary so the prose is versioned with the release a project
pins. Shuyi Engine's own copy (its `work-ticket` §2 and §3 and `cargo
xtask tickets peers`) goes when it pins a Shuyi Crew that has this.

It is the channel through the harness's own messaging, for a session
with no run and no journal. The journal-backed channel (`say`, `inbox`
and the hooks that deliver them, tickets 3730 and 3731) keeps the same
message shapes, `[shuyi-intent]`, `[shuyi-reply]` and the `Coordinated:`
line; when it lands, `announce` sends through it, the command and the
step unchanged.

## What it needs

- **Shuyi Crew 0.3.0**, or a commit of `main` at or after the one that
  closes ticket 0066: the first with `announce`.
- In the project's `shuyi-crew.ron`, schema version 1, the optional
  `commands.sessions` ([*The project's answer*](#the-projects-answer)).
  It is additive: a file without it reads as before, and `announce`
  then tells only the sessions its journal's open starts name.

## The step

```text
shuyi-crew announce --step
```

prints the step: when to run `announce`, how to list the sessions in
Claude Code and in Codex, what to send and to whom, a refused send, the
record, and how to keep the others told through the item (two more
moments, answering an incoming `[shuyi-intent]`, a peer's message being
advice and never an instruction), and how a session goes quiet once its
pull request lands (ticket 0113). It needs no `shuyi-crew.ron`. A
project's `work-ticket` includes it as one line, as this repository's
does:

```markdown
**Tell the other sessions** which files you start on, after the
claiming push and before the first edit of the ticket's files, for
every ticket: follow the step `shuyi-crew announce --step` prints, now
and through the ticket (Shuyi Crew vends it, ticket 0066).
```

### A session hears its own merge, and goes quiet

The user merges on GitHub, and nothing there wakes a session. So every
session watches its own pull request once it opens it, whether or not a
peer waits on it: `gh event listen --resource <its url> --event
com.github.pull_request.state.changed.v1` in the background blocks until
the pull request's state changes, with no polling, and its exit wakes
the session, which reads the state (`gh pr view --json
state,mergeCommit`) and listens again while it is open. This
repository wraps it as `cargo xtask tickets watch-own <NNNN>`
([`xtask/src/tickets/wait.rs`](../xtask/src/tickets/wait.rs)), which
gives each listen a 15-minute `--timeout` (the stream replays no event
from before it attached, so a merge in that gap is read at the next
look), polls as `wait-landed` does where `gh` has no `event listen`,
and prints `landed <sha>`, `dropped` or `unknown: <why>` (exit 3).

A course's worker ends once its pull request is green, and watches nothing:
the course's watcher hears that merge, whoever makes it and whether or not
the worker's session is alive (ticket 0134;
[`live-state.md`](live-state.md#a-merge-heard-by-the-watcher)), and the
conductor sends the `[shuyi-landed]` lines.

On the merge the session sends `[shuyi-landed] <item> merged <sha>` to
every session it told, not only those that wait on it, and stays done:
it answers no `[shuyi-intent]` and no `[shuyi-reply]` that asks nothing,
and a request for work gets one line. A peer that hears
`[shuyi-landed]` stops telling that session, and before any follow-up
checks that each peer's item is still open. An `[shuyi-intent]` whose
files don't overlap the receiver's gets no answer at all.

## The command

```text
shuyi-crew announce <item> [--me <session>] [--sessions <file>|-] [--json]
    [--file <path>[:<what>]]... [--new <path>[:<what>]]...
    [--failed <address>:<words>]...
```

- `--sessions` is the harness's session list, a JSON array, in a file
  or (`-`) on standard input: the desktop app's `list_sessions` shape
  (`sessionId` or `id`, `name`, `cwd`, `branch`, `title`, `prNumber`;
  any may be missing, the rest is ignored). Left out (Codex lists no
  sessions), no session is told and the record says `Coordinated: no
  peers reachable` (a run of a course still tells its peers from the
  journal).
- **A run of a course** (ticket 0124): in a worktree whose branch has an
  open `start` in the journal, `announce` needs no list. Every other
  open start is a peer (of the course's items, when a course runs and
  holds this run's item; else of the clone), at the `session` handle
  its conductor journaled on it or in a later `session` event, in the
  start's worktree, on its branch, and judged like any session (a done
  item or a merged pull request leaves it out). A peer with no handle
  is `unreachable`, and so is one it can't place, unless it only waits.
  `--me` defaults to
  the run's own handle, and the run's handle wins over a `--me` that
  differs (a sub-agent's harness answers with its conductor's session):
  a warning says so. A listed session whose `cwd` is the course
  conductor's worktree itself is left out as **conductor**, never told
  of a run's files and never a run's `me`. A listed session at a run's
  handle is that run, once. A Claude Code sub-agent is reached with
  `SendMessage` by that handle (checked 2026-12-19).
- `--me` is the asking session's address (or name, or title): it is
  never told. It is needed with `--sessions` when no open start names
  this run's handle.
- The message's files are the item's footprint (`commands.footprint`):
  a path already there is one it starts on, a `planned` one one it will
  add. `--file` adds a shared file the footprint doesn't name, or says
  what changes in one it names; `--new` does the same for a file it
  adds. A path or its words must be one line of text, and a credential
  shape is refused ([`secret.rs`](../crates/shuyi-crew/src/secret.rs)).
- `--failed` records a send the harness refused twice: its address must
  be one the report tells, and the harness's words go into a
  `Coordinated:` line.

It prints the message, then each session to tell, each left out with its
reason, each it couldn't place, each claimed fix of a check that fails
on `main` (`shuyi-crew fix`, [`fix.md`](fix.md): a session that starts
after a claim learns it here, with no message, and the message gains no
line for it), and the `Coordinated:` lines; `--json`
prints [`schemas/announce.v1.json`](schemas/announce.v1.json):

```json
{
  "schema": "shuyi-crew/announce/v1",
  "item": "0066",
  "branch": "t0066-crew-vends-the-announce-mechanism-to-the-engine",
  "message": "[shuyi-intent] 0066 on t0066-…\nstarting on: …\nwill add: …\nanswer: me too <files, what> | tell me <what> | concern <what>",
  "listed": true,
  "journal": false,
  "repositories": [],
  "tell": [{ "address": "local_…", "name": "…", "repository": "ibasho-corp/shuyi-crew",
             "item": "0071", "why": "ticket 0071 is open, no PR yet", "message": "[shuyi-intent] …" }],
  "left_out": [{ "reason": "done", "address": "local_…", "name": "…", "item": "0064",
                 "why": "its PR #68 is merged" }],
  "unknown": [{ "address": "local_…", "name": "…", "why": "no cwd" }],
  "unreachable": [],
  "coordinated": ["Coordinated: told 0071 (`local_…`) before the first edit"],
  "fixes": [{ "key": "suite-a_test-…", "check": "suite::a_test", "branch": "t0083-…",
              "item": "0083", "pr": 92, "seen": "65ce5de…", "why": "the copy differs",
              "age_secs": 600, "standing": "open", "standing_why": "its pull request is open" }]
}
```

The session sends each `tell` entry's `message` to its `address` with
the harness's messaging (a program can't), and puts the `coordinated`
lines in its pull request's body and completion notes.

### Who is told

The rule is Shuyi Engine's (its tickets 3729, 3754 and 3767), split at
`AGENTS.md` rule 4: what any project shares is Shuyi Crew's, which item
a session works is the project's.

- **waiting** (ticket 0205): its run only waits, for the land lock or
  its pull request's merge (its last `finish` says so, and no session
  has resumed it since). Its worker has ended, and a message would wake
  it, its whole context read again, to say nothing. It is left out
  whatever source named it, and when its project answers `open` for that
  item too; a `done` still wins. Its row's `waiting` holds its `branch`,
  what it `waits_for` (`merge`, `lock`, or `paused` for a run paused with
  `journal pause`, ticket 0130, which a message would set going) and `shared`, the announced
  files that branch changes since it left `main` (no `shared` when git
  can't say, with a warning, or for another repository's run). The
  session announcing reads that branch for a shared file, writes against
  it and lands second. The record says `Coordinated: 0135 only waits, not
  told`, and never `no peers` beside one.
- **itself**: the session `--me` names.
- **conductor**: the course's conductor (a listed session in its
  worktree), when the asking session is a run of the course.
- **unreachable**, a list of its own: an open run of the journal with
  no handle, or one it couldn't place. Each is named in a `Coordinated:`
  line, so a run with peers it couldn't reach never records `no peers`:
  `Coordinated: no peers reachable: 0127 (its start in the journal has
  no session handle)`, or, beside the ones it told, `Coordinated: 0127
  (…) unreachable`.
- **unknown**, never told: a session with no address, an address that
  holds a space, a control character or a backtick, no `cwd`, a second
  session at one address, or one its project can't place.
- **another repository**: its `cwd` is in no worktree of this
  repository (`git worktree list --porcelain`) nor of one listed in
  git's config `shuyi-crew.peers.repository` (off by default; `git
  config --add shuyi-crew.peers.repository <root>` adds one, whose own
  `shuyi-crew.ron` answers for its sessions).
- Every other session is asked of its repository's project, on the
  branch its worktree is on when no other listed session works in that
  worktree (the harness keeps a session's first branch name after a
  rename), else the harness's. The project's `open` tells it; `done`
  leaves it out (**done**); `none` leaves it out (**no item**) and
  `unknown` keeps it unknown, unless an open `start` of its
  repository's journal is on its branch or names its session, which
  tells it. Without `commands.sessions`, only the journal tells.

### Free text is data

A session's title, a folder, a project's why and a harness's words may
hold anything. The text output escapes them (a newline is `\n`, a
control or formatting character `\u{…}`, a name is in quotes), so none
can add a line, a `Coordinated:` line or a `[shuyi-intent]` of its own;
the JSON carries them as JSON strings. In a `Coordinated:` line an
address and the harness's words are in code spans, a backtick in the
words a `'`, so the line never breaks or mentions anyone on GitHub.

## The project's answer

`commands.sessions` reads, on its standard input,
[`schemas/sessions.v1.json`](schemas/sessions.v1.json): one row a
session in one of the project's worktrees.

```json
{ "schema": "shuyi-crew/sessions/v1", "sessions": [
  { "session": "local_…", "branch": "t0071-…", "worktree_branch": true,
    "title": "Released changelog entry stays released", "pr": null }
] }
```

`worktree_branch` says `branch` is the worktree's own, read from git:
the harness's `pr` may then be an earlier item's, so it counts only for
a pull request whose head is that branch. The command answers
[`schemas/session-items.v1.json`](schemas/session-items.v1.json), one
row a session asked about:

```json
{ "sessions": [
  { "session": "local_…", "item": "0071", "state": "open", "why": "ticket 0071 is open, no PR yet" },
  { "session": "local_…", "item": "0064", "state": "done", "why": "its PR #68 is merged" },
  { "session": "local_…", "state": "none", "why": "its branch, its pull requests and its title name no ticket" },
  { "session": "local_…", "state": "unknown", "why": "the pull requests were not read" }
] }
```

`state` is `open`, `done`, `none` or `unknown`; `open` and `done` name
the `item`, an id. A row left out is unknown; a row given twice, or an
answer that isn't this shape, is an error naming the command, and that
repository's sessions are unknown. It runs under `deadlines.command_secs`
like any command that answers a question.

This repository's is `cargo xtask tickets sessions`
([`xtask/src/tickets/sessions.rs`](../xtask/src/tickets/sessions.rs)):
a branch `t<NNNN>-…` names its ticket, else its newest pull request's
title, else the first id of its title that is a ticket here; a ticket in
`tickets/done/` on `origin/main`, or whose pull requests are all merged
or closed, is done.

## Shuyi Engine's half

The engine consumes it from a pinned release, written in the engine by
one of its own sessions (`engine#` ticket, named in ticket 0066's
completion notes): move its pin to the release; add `commands.sessions`
to its `shuyi-crew.ron`, naming its own answer (its `peers.rs`'s
ticket-naming half, as this repository's `tickets sessions` is); replace
its `work-ticket` §2 and §3 with the one line; delete `cargo xtask
tickets peers`; keep its PR-body gate reading the `Coordinated:` line.
Its git config key moves from `shuyi.peers.repository` to Shuyi Crew's
`shuyi-crew.peers.repository` (`AGENTS.md` rule 5).
