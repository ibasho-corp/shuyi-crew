# `shuyi-crew.ron`: how Shuyi Crew reaches a project

Shuyi Crew knows no project (`AGENTS.md`, rule 4). A project tells it,
in one file at its root, `shuyi-crew.ron`, which of its own commands
answer Shuyi Crew's questions. Without the file, Shuyi Crew does
nothing there, and Shuyi Studio's hooks exit 0 (rule 6).

`shuyi-crew` reads it from the current folder, the project's root
(ticket 0002). With no `shuyi-crew.ron` there, every subcommand says so
on standard error and exits 0, doing nothing, but those that need none:
`init game` writes a game's (ticket 0111), and the help, `cap`, `harness`,
`pinned-by`, `hook`, `studio` and `announce --step` read none.

## The schema, version 1

```ron
(
    version: 1,
    commands: (
        // Lists the work items ready to start, one a line, its id first.
        items: String,
        // The line `items` prints when no item is ready.
        items_none: Option<String>,
        // A work item's footprint, as JSON: the files and shared
        // resources it is expected to change. `{id}` is the item.
        footprint: String,
        // Which items may run together, as JSON. `{ids}` is the items,
        // separated by spaces.
        conflicts: String,
        // The doubts about the items' dependencies, warnings only.
        doubts: Option<String>,
        // The project's own allocator, run by `shuyi-crew id new <word>`
        // in place of the built-in one (docs/ids.md). `{block}` is the
        // word; `--count <n>` and `--dry-run`, when given, follow the line.
        new_id: Option<String>,
        // The resources some paths write, as JSON. The paths come on its
        // standard input, one a line.
        resources: Option<String>,
        // The checks a branch passes before it lands; exit 0 is a pass.
        // `{jobs}`, if present, is the cores this session's build may use
        // (*A build's share of the machine*, below).
        checks: [String],
        // The standing rules, as text: `shuyi-crew charter` prints them
        // verbatim with a read id (docs/charter.md). Left out, the
        // charter is empty and read ids still guard each call.
        charter: Option<String>,
        // The brief (a game's) or north star line (the engine's), as
        // text: the first thing `shuyi-crew status` shows (docs/status.md).
        brief: Option<String>,
        // Every open item, ready or not, as JSON (`graph` v1, below):
        // what each waits for, what it needs of the user, whether it is
        // parked. `course` unfolds a goal through it, and `plan` reads
        // each item's need from it (ticket 3732, docs/course.md).
        graph: Option<String>,
        // Which item each of the harness's sessions works, and whether it
        // is done, as JSON (`session-items` v1); the sessions come on its
        // standard input (`sessions` v1). `announce` tells a session only
        // when its item is open (ticket 0066, docs/announce.md).
        sessions: Option<String>,
        // The items done on the main branch, one a line, its id first.
        // `watch --fetch` takes a claim ref on `origin` whose item it
        // names for no live run (ticket 0147, docs/live-state.md).
        done: Option<String>,
    ),
    // What one building session needs; the default when absent. A
    // field left out is its default.
    session: Option<(
        cores: u32,       // logical cores, default 2
        memory_mib: u64,  // memory; left out, learned here, or 4096
        disk_mib: u64,    // disk for a worktree and its build, default 10240
        // Committed memory, weighed against Windows' commit limit (ticket
        // 0220); left out, or on another system, that limit isn't weighed.
        commit_mib: Option<u64>,
        // The environment variables a command that builds hears its share
        // of the cores in, default none (ticket 0229).
        jobs_env: [String, ...],
        // The folders of a worktree that a build writes again, such as
        // "target", default none: a finished run's are deleted (ticket
        // 0274, *The build folders of finished work*).
        build_folders: [String, ...],
        // Its priority, default `BelowNormal`.
        priority: Normal | BelowNormal,
    )>,
    // How `shuyi-crew land` lands an item (docs/land.md); left out, or
    // any field left out, is its default. `land` reads `to` and `main`
    // from the worktree's file, and everything else (these commands, the
    // checks, `ids`, `deadlines`) from the file of the main it lands on,
    // never from the item's branch (ticket 0031).
    land: (
        // `LocalMain` (the default): merged into the local `main`, with or
        // without a remote. `PullRequest`: its branch pushed for its pull
        // request, which merges it into origin's `main`.
        to: LocalMain | PullRequest,
        main: String,                 // the main branch, default "main"
        // The project's own steps, each optional, run in this order after
        // the rebase; what each rewrites is committed on the branch.
        renumber: Option<String>,     // renumbers what `main` took
        regenerate: Option<String>,   // rewrites what the project generates
        bless: Option<String>,        // re-blesses goldens, re-runs replays
        // The item's checks; `commands.checks` when left out.
        checks: Option<String>,
        // Which of the paths a rebase conflicts in (on its standard input,
        // one a line) the steps above write again: it prints those, and
        // their conflict is taken from `main`. Without it, any conflict
        // fails the landing. It prints the paths of the resources the
        // `resources` command marks `regenerated`, so the watcher's
        // mechanical conflicts are the ones a landing resolves.
        mechanical: Option<String>,
        // The state of the pull request of the branch `{branch}`, one
        // word: `open`, `draft`, `merged` or `closed`, any case. A draft
        // is open to everything but `merge`. A lander that sees
        // a pushed land lock runs it. Left out, Shuyi Crew reads it itself
        // where `origin` is on github.com (*Pull requests on GitHub*,
        // below), and only origin's branches are read anywhere else
        // (docs/land.md, *The stale-lock rule*). Only by pull request.
        pr_state: Option<String>,
        // Whether the pull request of the branch `{branch}` can be merged
        // now (*The verdict of a pull request*, below; ticket 0185). Named,
        // the watcher, `step` and `status` answer for the course's open
        // pull requests; left out, Shuyi Crew judges them itself on
        // github.com, and `shuyi-crew pr` never says `ready` elsewhere.
        pr_ready: Option<String>,
        // Merges the pull request of the branch `{branch}` (`{item}`'s, at
        // the commit `{head}`) now, or fails: named, `land` merges it once it is ready
        // (*Having `land` merge*, below; ticket 0131). Left out, the
        // default, the user merges. Only by pull request, with
        // `pr_ready`, and with `pr_state` unless on github.com.
        merge: Option<String>,
        // Starts a private preview of an item the user signs off
        // (*Having `land` show a change*, below; ticket 0166). Only by
        // pull request, and with `pr_ready`.
        preview: Option<String>,
        // Blocks until something about the pull request of the branch
        // `{branch}` changes, or a time of its own runs out, then exits
        // (*Hearing a merge*, below; ticket 0134). Only by pull request,
        // and with `pr_state`.
        pr_wait: Option<String>,
        // What the project does of its own once `{item}` (its branch
        // `{branch}`) landed: `step` runs it once a landing, in the
        // conductor's checkout. Its failure is a note.
        landed: Option<String>,
        // The project's host runs its checks on each pull request (ticket
        // 0211): finished items land side by side, each pushed at once
        // with no land lock, and `land` runs `checks` alone, if named,
        // never `commands.checks` (docs/land.md, *Side by side*). Default
        // false; refused with `LocalMain`.
        host_checks: bool,
        // Globs (`*` within a folder, `**` across) of what every check
        // rests on, such as the toolchain or the lockfile: a merge that
        // changed one sends each waiting pull request round again (*What
        // merged since*, below; ticket 0212). Default none; refused
        // without `host_checks`.
        rerun_on: [String],
        // How many landings of one clone run the project's commands, or a
        // push's pre-push hook, at the same time, with `host_checks`
        // (docs/land.md, *Side by side*; ticket 0212). Default 1; 0 is
        // refused.
        local_at_once: u32,
    ),
    // The ids the project numbers, each reserved before it is used
    // (docs/ids.md): `shuyi-crew id`, and `land`'s guard. Left out, the
    // project numbers nothing, and nothing changes.
    ids: Option<(
        // Which paths are ids: the paths on its standard input, one a
        // line; it prints `<kind> <number> <path>` for each that is one.
        of: String,
        // Each kind: its name, the digits it is written with, and the
        // range new ones come from (ids outside it are read, never given).
        kinds: [(
            name: String,        // letters, digits, `_` and `-`: `ticket`
            digits: u32,         // 1 to 9: `4` writes `0032`
            from: u32,           // the first id given, default 1
            below: Option<u32>,  // the first not given, default none
        )],
        // The open changes, as JSON (docs/ids.md). Left out, a warning
        // says they aren't read.
        open: Option<String>,
    )>,
    // The rules of the project's tickets, for `shuyi-crew tickets lint`:
    // its settings and their defaults are docs/tickets.md's (ticket 0271).
    // Left out, Shuyi Crew reads no ticket file. A `shuyi-crew` from before
    // this section refuses a file that has it.
    tickets: Option<(...)>,
    // How big a pull request may be, for `shuyi-crew pr-size` and Shuyi
    // Studio's hook: its settings and their defaults are docs/pr-size.md's
    // (ticket 0273). Left out, none is measured. A `shuyi-crew` from before
    // this section refuses a file that has it.
    pr_size: Option<(...)>,
    // The checks before a push, for `shuyi-crew gates`: its settings and
    // their defaults are docs/gates.md's (ticket 0275). Left out, none is
    // run. A `shuyi-crew` from before this section refuses a file that has
    // it.
    gates: Option<(...)>,
    // The commands behind `shuyi-crew context`'s sections (docs/context.md),
    // each optional. Left out, `decisions`, `outlines` or `docs` is the
    // item's paths only, and `item` is the item's id and a line to read it
    // yourself (the rules come from `commands.charter`). Each but `item`
    // gets the item's paths on its standard input, one a line, and in
    // `{paths}`, each double-quoted; `{id}` is the item.
    context: Option<(
        item: Option<String>,       // the item and its acceptance, as JSON; has `{id}`
        amend: Option<String>,      // writes the user's words, on its standard input,
                                    // into the item's scope; has `{event}` (docs/scope.md)
        decisions: Option<String>,  // the decisions governing its paths, as text
        outlines: Option<String>,   // its files' outlines (items, line ranges), as text
        docs: Option<String>,       // the docs hits at the pinned revision, as text
    )>,
    // How long a call that may never return is waited for, in whole
    // seconds (below, *Deadlines*); left out, or any field left out, is
    // its default.
    deadlines: (
        network_git_secs: u64,  // a `push`, `fetch` or `ls-remote`, default 60
        push_secs: u64,         // a push that runs your pre-push hook, default 1200
        command_secs: u64,      // a command that answers a question, default 600
        checks_secs: u64,       // a command that builds, default 3600
        lock_wait_secs: u64,    // the wait for the store's lock, default 120
    ),
    // How often a failing item is retried before `plan` holds it with
    // code `failed` (ticket 3732, docs/course.md); left out, the default.
    retry: (
        bound: u32,             // fix attempts after its first run, default 2
    ),
    // How far a course follows the tickets its own work leaves (ticket
    // 0055, docs/course.md, *Follow-ups join it*); left out, the default.
    course: (
        follow_up_generations: u32, // past it they are held, default 2
    ),
    // Only in a checkout of Shuyi Crew itself: its own build of
    // `shuyi-crew`, which the installed one hands each call to (below).
    crew: Option<(
        path: String,           // the build, from the root
        sources: [String],      // what it is built from; default none
        build: String,          // the command that builds it
    )>,
)
```

What the program checks when it reads the file:

- `version` is `1`; no other field than these, at any level.
- Every command is a string that isn't blank; `checks` may be `[]`.
- `footprint` has `{id}`, `conflicts` has `{ids}`; `new_id`, when
  given, has `{block}`, `land.pr_state`, `land.pr_ready`, `land.merge` and
  `land.pr_wait`, when given, `{branch}`, `land.landed`, when given,
  `{item}`, and `context.item`, when given, `{id}`, `context.amend`
  `{event}`.
- `land.pr_wait` goes with `to: PullRequest` and `land.pr_state`;
  `land.merge` with `to: PullRequest` and `land.pr_ready`, and it has
  `{head}` too (that it has `land.pr_state` where `origin` isn't on
  `github.com`, `checks` and `land` check);
  `land.preview` with `to: PullRequest` and `land.pr_ready`.
- `items_none`, when given, isn't blank.
- `ids`, when given, has at least one kind; each kind's `name` is
  letters, digits, `_` and `-`, and given once; `digits` is 1 to 9; `from`
  is below `below` and below what `digits` writes, and `below` at most
  that.
- `session`'s fields, when given, are at least 1; so are `deadlines`'.
- `tickets.folder` is a folder inside the project; a sibling's `LookUp` is
  `<owner>/<repository>`; each `since` is a date;
  `types`, `nick_input` and `models.now` aren't empty; each form of
  `pull_requests.works`, and its `branch`, has one `{id}`.
- `pr_size.limit` isn't below `warn`; `over_limit: NeedsReason` goes with a
  `tickets` section; no glob is empty.
- Each check of `gates.list` has a `name` of its own, and either `run` or
  `ci_only`; `when` names something, and `Groups` goes with `gates.groups`;
  `dir` is a folder inside the project.
- No `read_id_uses`, at any level: a read id's uses are an eval arm's
  setting, never a project's ([`charter.md`](charter.md)).
- `items_none`, `doubts`, `new_id`, `resources`, `charter`, `brief`,
  `graph`, `sessions`, `done`,
  `session`, `ids` and `context` (and each of its commands)
  (and its `open`, and a kind's `below`) are written `Some(...)` or
  `None`, or left out: `session: Some((cores: 4,
  memory_mib: 8192))`. So are
  `session`'s `commit_mib` and `land`'s commands; `land` itself is written
  `(...)`: `land: (to: PullRequest, bless: Some("cargo xtask bless"))`,
  and so is `deadlines`: `deadlines: (network_git_secs: 120)`.
- `land.main` is a branch name: letters, digits, `.`, `_`, `-` and `/`,
  not starting with `-` or `/`.

A bad file is an error (exit 1) that starts with the field that is
wrong, then says where and why:

```text
shuyi-crew: shuyi-crew.ron: commands.footprint: 5:20-5:21: Expected string
shuyi-crew: shuyi-crew.ron: commands.conflicts: has no `{ids}` placeholder
shuyi-crew: shuyi-crew.ron: commands.checks[1]: is empty: a command is needed
shuyi-crew: shuyi-crew.ron: session.memory_mib: is 0; a session needs at least 1
```

## Running the commands

Each command is run in the project's root by the platform's shell
(`sh -c` on Linux and macOS, `cmd /D /S /C` on Windows), with its
placeholders replaced. Shuyi Crew reads only its exit code and its
standard output. An exit other than 0 is an error naming the command's
field and line. A command that runs past its deadline is stopped, with
all it started, and is an error naming it ([*Deadlines*](#deadlines)).

An id is letters, digits, `.`, `_` and `-`, so a placeholder never needs
quoting in a shell. An id given to `shuyi-crew` that isn't one is bad
usage (exit 2); a line of `items` whose id isn't one is left out with
a warning naming it, and the other lines are read, but an output none of
whose lines is an item is an error naming the command and the first
line (ticket 0018).

| Subcommand | Runs | Reads its output as | Prints |
|---|---|---|---|
| `shuyi-crew items` | `items` | the lines up to the first blank line after the first item, each an item: its first word the id, the rest a description; an output whose only non-blank line is `items_none` (trimmed) is no item; an empty output is an error naming the none line when `items_none` is given, and no item with a warning when it isn't | each item, its id first, then two spaces and the rest; nothing, exit 0, when there is none |
| `shuyi-crew footprint <id>` | `footprint`, `{id}` the id | JSON | the JSON, pretty |
| `shuyi-crew conflicts <id>...` | `conflicts`, `{ids}` the ids | JSON | the JSON, pretty |
| `shuyi-crew claim --staged`, `claim <path>... --ack R<n>` | `charter` (for `--ack`), then `resources`, the paths on its standard input, one a line | JSON: `{"resources": [{"id": "rules", "exclusive": true, "paths": ["rules.txt"], "label": "the rules table", "regenerated": false}]}`; `exclusive`, `paths`, `label` and `regenerated` may be left out (`false`, none, none, `false`); `label` is the resource's plain name in the user's text of a refusal; `regenerated` (v1.1, ticket 0019; an answer without it reads unchanged) says `land` rewrites the resource (`land.regenerate`), so the watcher marks a conflict in it mechanical, and `land.mechanical` prints its paths | `claimed  <resource>` for each new claim, or the refusal; [`live-state.md`](live-state.md) |
| `shuyi-crew watch [--base <ref>] [--fetch] ...` | `resources`, the paths both sides of a conflicting pair changed on its standard input; with `--fetch`, `done`, when a claim ref on `origin` names an item | `resources`: the same JSON; `done`: each line's first word, a done item's id, and no output is none done | the `conflict` and `cleared` events it journals; [`live-state.md`](live-state.md), *The watcher* |
| `shuyi-crew plan [--agents <n>] [--usage <file>] [--json]` | `items`, then `footprint` for each item, then `conflicts` once for all of them (not with fewer than two); on a course without `--fill`, for the course's items and the running ones only | the footprint and conflicts JSON, v1 (below) | the items to run, the speculative ones, then each held item with its why; `--json`, the plan as JSON; `nothing is ready` when no item is; `nothing to start: N running (ids)` when every ready item is already running (`--json` prints its empty plan as before) |
| `shuyi-crew land <item> --ack R<n>` | `charter` (for `--ack`), the target's `resources` on the branch's changed paths (its claim check, ticket 0044), then, as the target's `shuyi-crew.ron` names them (`origin/<main>`'s or `<main>`'s, never the item's), `land.renumber`, `land.regenerate`, `land.bless`, then `land.checks` or each of `commands.checks` (with `land.host_checks`, `land.checks` alone), each named one in turn; `land.mechanical` on a rebase's conflicts, the paths on its standard input | exit codes, and `mechanical`'s lines; each one's output is kept. While a pushed lock holds it, `land.pr_state` too, `{branch}` the lock's branch: one word, `open`, `merged` or `closed` | the steps as they run; `landed <item> on main at <commit>`, or `pushed <item> ...`; while another landing holds the lock (never with `land.host_checks`), exit 3, queued, and what frees it; [`land.md`](land.md) |
| `shuyi-crew id new <kind> [--count <n>] [--dry-run]` | `ids.of` (the paths of `main`, its history, the checkout and the open changes on its standard input), `ids.open`; or `new_id` instead, when named | `of`: `<kind> <number> <path>` lines; `open`: JSON ([`ids.md`](ids.md)) | the next ids, one a line, each reserved for this branch; [`ids.md`](ids.md) |
| `shuyi-crew id reserve <kind> <number> [--for <head>]` | `ids.of`, `ids.open` | as above | `reserved <ref> for <head>`, or who holds the id |
| `shuyi-crew id check [--base <rev>] [--head <head>]` | `ids.of` | as above | each new id not reserved for the head; exit 1 with `--base` |
| `shuyi-crew charter [--as <worker>]` | `charter` | text, verbatim | the rules in their canonical text, `---`, their digest and a read id; [`charter.md`](charter.md) |
| `shuyi-crew status [--json] [--budget <bytes>] [--since <digest>] [--agents <n>] [--usage <file>]` | `brief`, `charter`, then what `plan` runs | text; `charter`'s rules are its list lines led by a code span | the state in one budgeted answer; [`status.md`](status.md) |
| `shuyi-crew context <item> [--budget <bytes>] [--since <digest>] [--as <worker>] [--json]` | `footprint`, `context.item`, `charter`, then `context.decisions`, `context.outlines` and `context.docs`, the item's paths on their standard input, one a line, and in `{paths}` | `footprint`: JSON; `context.item`: JSON ([`schemas/item.v1.json`](schemas/item.v1.json)); the rest: text, taken as given | what the item needs in one pack within the budget, and a read id; [`context.md`](context.md) |
| `shuyi-crew report <item> [--file <json>] [--agents <n>] [--branch <b>]` | `footprint`, `{id}` the item; `resources`, each changed path on its standard input | JSON | the paths the branch changed against the `main` it lands on (`land.main`, `origin/` before it for a pull request) and how many fall outside the item's footprint, journaled as a `report` event (ticket 3708) |
| `shuyi-crew course <goal>... [--fill] [--title <words>] [--group <name>=<ids>]... --ack R<n>` | `charter` (for `--ack`), `graph`, then what `plan` runs | JSON, graph v1 | the course: each item with its wave, or its hold and why; [`course.md`](course.md) |
| `shuyi-crew course --report` | what `plan` runs, `graph` | as `plan` | the end report, for the user |
| `shuyi-crew hook claude-code\|codex Stop` (`stop-hook`, its old name) | what `plan` runs, while a course is set | as `plan` | the hook's decision to continue the conductor's turn, or nothing; exit 0 always |
| `shuyi-crew hook <harness> <event>` (an edit or a commit) | `resources` | as `claim` | the harness's JSON: a deny, context, or nothing ([`studio-hooks.md`](studio-hooks.md)); exit 0 always |
| `shuyi-crew claim --check <path>...` | `resources` | as `claim` | whether a claim would be granted, claiming nothing ([`live-state.md`](live-state.md)) |
| `shuyi-crew announce <item> --me <session> --sessions <file>\|- [--json]` | `footprint`, `{id}` the item; then `sessions` once for each repository with sessions in its worktrees, the sessions on its standard input as JSON, `sessions` v1 | `footprint`: JSON; `sessions`: JSON, `session-items` v1 ([`announce.md`](announce.md)) | the `[shuyi-intent]` message, the sessions to tell, each left out with why, and the `Coordinated:` lines; `--json`, [`schemas/announce.v1.json`](schemas/announce.v1.json) |
| `shuyi-crew announce --step` | nothing | | the step a project's `work-ticket` follows to announce; needs no `shuyi-crew.ron` |
| `shuyi-crew pr <item>` | `land.pr_state`, then `land.pr_ready`, `{branch}` the run's branch, the second not while its worker is at work; on `github.com`, `gh` for each one not named | *The verdict of a pull request*, below | one line, at most 300 bytes: the item, its pull request, and `ready` (with the command's note), `waiting: <on what>`, `needs a fix: <what>`, `merged` (with its commit) or `closed` |
| `shuyi-crew checks` | each of `checks`, on this session's share of the machine (*A build's share of the machine*, below), its output shown | exit codes only | `pass  <line>` or `fail  <line>  (exited with N)` for each; exit 1 when one failed |
| `shuyi-crew gates` | `gates.groups`, the changed paths on its standard input; then the steps of each check of `gates.list` that the call and the changes ask for, until one fails, what they print on standard error | `groups`: words; the steps: exit codes only | a table of the checks; exit 1 when one failed; [`gates.md`](gates.md) |
| `shuyi-crew run -- <command> [<argument>...]` | nothing | | runs the command on this session's share of the machine (*A build's share of the machine*, below), in the folder it is called in; its streams and its exit code are the command's own; needs no `shuyi-crew.ron` |
| `shuyi-crew run --report` | nothing | | the commands `run` kept, by the CPU they took, biggest first (*What a command took*, below) |
| `shuyi-crew init game` | nothing | | writes a game's `shuyi-crew.ron` naming Shuyi Crew's own game commands, and its `work/` and `decisions/` folders; needs no `shuyi-crew.ron`, and refuses (exit 1, writing nothing) when one is there ([`game-items.md`](game-items.md), ticket 0111) |

Output that isn't JSON where JSON is read is an error naming the
command. `footprint` and `conflicts` print the project's JSON as it is;
`plan` reads it as the v1 contract below. `land`'s commands also get
`{item}`, `{onto}`, `{fork}`, `{before}` and `{jobs}`
([`land.md`](land.md), *The steps*). `doubts` is read and checked, and
no subcommand runs it yet; `new_id` runs in place of the built-in `id
new` ([`ids.md`](ids.md)), and `land` runs the guard of reserved ids
before its checks when `ids` is given. Without a `resources`
command, each path is its own resource and none is exclusive, so a claim
is never refused, but while another branch holds a `path:` resource
exclusively, which only an older version could claim
([`live-state.md`](live-state.md)).

### The verdict of a pull request

`land.pr_ready` (ticket 0185) prints, on its first line, one word and a
reason:

| Word | Means | The reason |
|---|---|---|
| `ready` | it can be merged now | a note to pass on, or nothing |
| `pending` | it waits, and nobody has to do anything | on what |
| `not-ready` | it needs a fix | which |

A `pending` that waits on nothing but the host working out whether the
branch merges has the word `settling` alone on the second line: after a
merge, the watcher reads such a one again every few seconds, for 90 s at
most. Shuyi Crew adds what only its journal knows (a run whose worker
is at work, or ended without handing it back, is `waiting`), and never
says `ready` for a command that failed, ran past `command_secs` or
printed another word. Several may run at once, one per pull request, so
the command changes nothing they share. Its standard error isn't kept: a
failure's line has its last one.

This repository's (`cargo xtask tickets pr-ready <branch>`) answers
`ready` only with the pull request open and no draft, every check run and
commit status passed or skipped and one of the code's own passed, the last
`CodeRabbit` review asked for delivered or refused at its limit, one asked
for where `AGENTS.md` rule 10 gives the change one (it counts the lines of
shipping code, ticket 0132), no review
thread unresolved, no feedback of a person open outside them (*Feedback
outside the threads*, below), and no conflict **with the base as it is now**. GitHub
works a merge out in the background, so its answer counts only when the
pull request's test merge commit has the base's tip on `origin` as its
first parent; for any other answer, `CONFLICTING` too, git merges the two
in memory, and a conflict there is a fix while a clean merge is
`settling`. Checks from before the base last moved count, with a note that
says so.

#### Pull requests on GitHub

Where `origin` is on `github.com` (by its URL's host, never by a folder or
a longer name that has it), Shuyi Crew reads the course's pull requests
itself, through `gh` with the sign-in it has, a few at a time (tickets 0254
and 0294). A project names nothing for it. Each of `land.pr_state`
and `land.pr_ready` that is named is asked in place of that reading; a
project on another host names both, else nobody reads its pull requests,
and Crew says so once.

Before a verdict, `shuyi-crew pr` reads where the pull request stands, so
one that ended is `merged` with its commit, or `closed`, and never `ready`.
One that can't be read is `waiting: couldn't read it (<why>)`. For an open
one, the first of these that holds is the answer:

| Verdict | When |
|---|---|
| `waiting` | it is a draft |
| `needs a fix` | it conflicts with the base as it is now, a check failed, or a review asks for changes |
| `waiting` | a check is still running, or the checks can't all be read |
| `waiting` | no check has reported on its newest commit, for the first two minutes after the push |
| `waiting` | it needs a review, or GitHub's rules for the branch hold it back |
| `waiting` | the host hasn't worked out yet whether it merges |
| `ready` | none of these; the note says when no check ran on it |

Checks count only for the commit that is the head now, and GitHub's word on
a conflict only where it tested that head on the base's tip; for any other,
git merges the two in memory. What a project asks beyond this (a review by
a tool, comments answered) is for its own `land.pr_ready`, and `land.merge`
always needs one.

#### What merged since

With `land.host_checks`, a `ready` whose checks ran before the base moved
is looked at once more (ticket 0212), from git's objects alone. What merged
is the change from the merge base of the branch's pushed tip and the base,
to the base's tip. The checks depend on it when it changed

1. a path the branch changed too, even where git merges the two cleanly:
   neither side's checks saw the file as it will be; or
2. a path a glob of `land.rerun_on` names.

Then the verdict is `needs a fix: take in the base: #161 changed <path>,
which its checks depend on` (the first path, and how many more). Otherwise
it is the command's `ready` and its note, word for word, and nothing runs
again. A question git can't answer (a commit that can't be fetched, no
shared history) is `waiting`, saying why, never `ready`.

`step` offers the run under `resume`, with the line as the reason, for this
and for a conflict; `shuyi-crew land <item>` takes the base in and pushes.
What merged is then empty, and the new checks decide.

Shuyi Crew knows no project's files, so a merge that breaks a branch it
shares no path with is seen only by the checks on the base. Name in
`rerun_on` what every check rests on.

### Having `land` merge

`land.merge` (ticket 0131) is the project's opt-in, off by default: it is
the user's standing yes to one action, `land` merging the pull request of
an item it pushed. For a project on GitHub:

```ron
merge: Some("gh pr merge {branch} --squash --match-head-commit {head}"),
```

`{head}`, which the command must have, is the commit `land` pushed and
judged. The command must merge that commit or fail, even when somebody
pushes to the branch at that moment: on GitHub, `--match-head-commit`.

The command merges now, or fails. It must not arm a merge for later, such
as GitHub's `--auto`: `land` decides when, and reads `land.pr_state` again
after it, whatever its exit. A command that exits 0 with the pull request
still open failed; one that fails with it merged merged it.
It runs under `command_secs`.

`land` merges on two answers: `land.pr_state` says `open`, never `draft`,
and `land.pr_ready` says `ready`. The first may be Shuyi Crew's own reading
on `github.com`; the second is always the project's. It asks right
after its push, so `pr_ready` must answer `pending` while the host has not
started the checks of the newest commit; "no check failed" isn't enough.
What `land` never merges, and what it says and journals, is in
[`land.md`](land.md#merging-a-green-pull-request). `land` reads the opt-in
from the `main` it lands on, never from the item's branch.

### Having `land` show a change

`land.preview` (ticket 0166) starts a preview of an item the user signs
off, for a project whose changes are seen in a page or a UI of its own. For
a web project:

```ron
preview: Some("npm run dev -- --host localhost"),
```

It runs in a worktree of the item's branch merged with `main`, freshly
checked out, so it installs what it needs itself; `{item}` and `{branch}`
are filled in where it has them. The first line it prints that is an
address, alone on the line, is where the user looks:

- `http://localhost:<port>/...` (or `127.0.0.1`, `[::1]`): a server, which
  goes on running until the user answered, three days at most. It must
  listen on this machine alone.
- `private https://claude.ai/...`: an artifact it built, which only the
  user can open. The word `private` is the project's promise: the command
  never shares or publishes it. It may end once it printed the address.

Any other address is refused, and nothing is shown. It has ten
minutes to print one, or `checks_secs` if that is less. When it is shown, and what the user's answer does, is in
[`land.md`](land.md#the-users-look).

### Hearing a merge

With `land.pr_state` named, or on `github.com`, `watch --until-event` hears a pull request of
the course merge or close by itself (ticket 0134;
[`live-state.md`](live-state.md#a-merge-heard-by-the-watcher)). Its answer
is one word, `open`, `draft` (read as open), `merged`, `closed` or `none`. After `merged`, a second
line `head <commit>` names the pull request's commit that merged, where it merged into
the main branch: by it `land` lets go of a lock whose recorded push is older than what merged
([`land.md`](land.md#the-stale-lock-rule)). The word alone still works: `land` then
counts a merge only where `origin` shows it has the push, and keeps the lock where it doesn't. `land.pr_wait` makes it
at once: the watcher keeps one running beside each open pull request, and
its exit 0 says only "look now", whatever it heard and even when its own
time ran out. Its output isn't read. A failure 3 times in a row leaves that
branch to the timed read, with one note. It has no deadline: it should end
by itself within minutes, and one still running after an hour is stopped
and started again. `land.landed` runs under `command_secs`.

On `github.com` neither is needed: with no `land.pr_state` named, Shuyi Crew
listens by itself through `gh` 2.105.0 or later (ticket 0255). A project that
names `land.pr_state` there and no `land.pr_wait` has only the timed read.

This repository names neither (ticket 0261): its courses run on that
default. Its `landed` is `cargo xtask tickets landed <id>`, which removes
the conductor's untracked copy of a ticket that is done on `origin/main`.

### Standard error

A command's standard error is never parsed, and it isn't pasted into
every answer either: `plan` runs `footprint` once per item it reads, and a
command that builds first writes pages of progress (ticket 0026). It is
kept in the store, `<git common dir>/shuyi-crew/stderr/<run>/<field>.log`
(`<run>` is one call of `shuyi-crew`: `<seconds since the Unix
epoch it started>-<its pid>`),
each call's text under a `== <command line>` header, colour codes and
all. The command writes it there itself, so a command stopped at its
deadline leaves it too. What is shown:

- **A command that passed and wrote to it:** one line per command, not
  per call, once `shuyi-crew` is done (once a pass, for `watch`):

  ```text
  shuyi-crew: commands.footprint wrote 300 stderr lines in 3 calls: <git common dir>/shuyi-crew/stderr/1765843200-4242/commands.footprint.log
  ```

- **A command that failed or timed out:** its error's first line is its
  exit (or the timeout), and the lines after it are its last 20 lines
  of standard error, colour codes stripped and a redrawn progress line
  only its last drawing, under the file that has all of it:

  ```text
  shuyi-crew: `commands.footprint` (`cargo xtask tickets footprint 0002`) exited with 1
  its last 20 of 412 stderr lines (all of it in <git common dir>/shuyi-crew/stderr/1765843200-4242/commands.footprint.log):
    error[E0425]: cannot find value `x` in this scope
    ...
  ```

  Where the answer is one line an item: `plan`'s held item keeps the
  first line, the rest said on standard error; `checks` prints the rest
  under its `fail` line.
- **A command that wrote nothing to it:** nothing.

`shuyi-crew --verbose <subcommand>` shows every command's standard error
as it writes it instead, and keeps none. `--verbose` comes before the
subcommand, never after. The kept files are not cleaned up: they are
local and small. `land`'s steps keep theirs in their own logs
([`land.md`](land.md)).

## The footprint and conflicts JSON, version 1

What `footprint` and `conflicts` answer is Shuyi Crew's own contract,
not any project's. Version 1 takes the shape Shuyi Engine's ticket
commands answer in, so the engine's profile works unchanged; a project
whose commands print the same shape works the same. The schemas are
[`schemas/footprint.v1.json`](schemas/footprint.v1.json) and
[`schemas/conflicts.v1.json`](schemas/conflicts.v1.json), generated from
the Rust types: a test fails when one drifts from its type.

A footprint, an item's files and shared resources:

```json
{
  "paths": [{ "path": "src/a.rs", "planned": false, "reasons": ["named"] }],
  "resources": [
    { "id": "registry", "kind": "Exclusive", "reasons": [] },
    { "id": "index", "kind": "Append", "reasons": [] },
    { "id": "manifest", "kind": { "Ordinary": 120 }, "reasons": [] },
    { "id": "save-format", "kind": { "Semantic": 300 }, "reasons": [] }
  ]
}
```

- A path is a file (`a/b.rs`), a folder (`a/b/`) or a glob
  (`a/*/c.rs`); `planned` is a path not in the repository yet.
- A resource's `id` never starts `path:`, which names a path: a path
  goes in `paths`.
- `kind` is `"Exclusive"` (never two at once), `"Append"` (they merge
  mechanically), `{ "Ordinary": <permille> }` (a text merge that
  conflicted in that many pairs of 1,000, at most 1000) or
  `{ "Semantic": <permille> }` (the text may merge cleanly and the
  result still break the checks, in that many pairs of 1,000, at most
  1000). `Semantic` came in version 1.1, an addition: a footprint that
  never says it reads as before. The engine's profile doesn't say it.

A conflicts answer, a row for each pair of the items given:

```json
{
  "pairs": [
    { "a": "0001", "b": "0002", "together": false, "score_permille": 1000,
      "reasons": ["both write registry (exclusive)"], "trusted": true }
  ]
}
```

A field the contract doesn't name is ignored: a project may say more
(the engine's `schema`, `ticket`, `lift_words`, `trust`). A field missing
or of the wrong type is an error, exit 1, naming the command, the item
and the field's path:

```text
shuyi-crew: `commands.footprint` (`cargo xtask tickets footprint 0002 --json`) printed a footprint of 0002 that isn't footprint v1 (docs/shuyi-crew-ron.md): at `.`: missing field `resources`
```

### How `plan` reads them

- With a course in force and no `--fill`, `footprint` is run only for
  the ready items that are on the course or that a live run works, and
  `conflicts` is given those alone. Any other ready item is listed, held
  `off-course`, its footprint unread: a `footprint` that would fail for
  it isn't seen, and a kind it alone would give a shared resource isn't
  counted. With `--fill`, or no course, every ready item is read. The
  journal is read again after the commands: a run that started
  meanwhile has its item's footprint read then, and `conflicts` run once
  more with it. Whatever plans does the same: `course`, `step`, the
  watcher's step, `status` and `plan` (ticket 0192).
- Each item's paths are `path:` resources and its resources are
  declared with the mode their `kind` names. A resource two footprints
  give two kinds takes the stricter, in either order: `Exclusive`; else,
  when either is `Semantic`, `Semantic` at the higher of the two rates
  (an `Ordinary` rate counts, `Append` has none); else the higher
  `Ordinary` rate; else `Append`.
- A pair both writing an `Ordinary` or a `Semantic` resource is scored
  with its rate, as long as `conflicts` gives the pair no row: a row is
  the project's word on its pair, and the planner takes it over its own
  score. A project whose `conflicts` answers every pair puts the
  semantic risk in its rows.
- A row `together: false` that is `trusted` holds its pair apart, even
  when their footprints share nothing. One that isn't trusted lets them
  run together at its score, so a high score runs the later item only
  as speculative, scored against the other. A speculative item lands
  when it passes, before or after the items it was scored against: a
  `Soft` edge orders nothing at landing, and `land` merges the new main
  and reruns the checks either way (ticket 0125). Its start, its brief
  and its `context` name those items and what the pair shares. A row `together: true` lets
  them run together. A row naming anything but two of the items planned
  (an open pull request, `#812`) is left out.
- A pair of the items given with no row (`{"pairs": []}` has none) is
  planned on its footprints alone, with a warning naming the command,
  how many pairs have no row and the first few. It is not an error: a
  project's `conflicts` may answer only the pairs it knows about.
- An item whose footprint names no path and no resource shares
  nothing, so nothing holds it apart: `plan` plans it and says so on
  its standard error, `note: <id>'s footprint names no path and no
  resource` (ticket 0022).
- An item whose `footprint` command fails or whose
  answer isn't footprint v1 is held, code `no-footprint`, its why naming
  the command and the error, and the other items are planned: what it
  writes is unknown, so it is never started. When every ready item's
  footprint is read and none can be, `plan` fails (exit 1) naming the
  command. A
  failing `items` command, and a `conflicts` answer that can't be read,
  fail `plan` as before.
- An item whose `finish landed` in the journal has no `start` after it
  is dropped, though `items` or `graph` still lists it (they read a
  checkout that can be behind its main): `plan`, and all that plans
  (`step`, `status`, `course`), says so on its standard error, `note:
  <id> landed at E<n>`, once for each item `items` lists. A `journal
  start` of it opens it again (ticket 0182).
- The runs in flight are the journal's open `start`s
  ([`live-state.md`](live-state.md)), read through the store under its
  lock: each is its item, with every resource its branch claims, a claim
  held exclusively making its resource `Exclusive`. An item a run has
  started isn't run again. Two branches that started one item are one
  running item holding both branches' claims, and the second takes a
  slot off the cap. A branch that holds claims with no open start (it
  claimed before it started, or kept its claims after it finished) is a
  run too, `branch:<branch>`, taking no slot, so nothing a claim would
  refuse beside it is planned. So is a run that only waits, for its pull
  request's merge or the land lock, under its own item (ticket 0195; with
  `land.host_checks` nobody waits for the lock, ticket 0211): it
  isn't offered, and `plan` prints a `waiting` line for it on its text
  form. A `path:` resource held exclusively, which
  only an older version could claim, stops `plan` (exit 1) until its
  branch lets go of it. The cap in a why's `cap: n of m running`
  counts these branches on both sides.
- `plan` is a reader: it checks each run's branch and worktree
  (read-only, with git and the file system) and never sweeps. A run
  whose branch or worktree is gone still counts as running, with a
  warning naming it, what is gone, and that `shuyi-crew watch --once`
  lets go of it; one whose liveness can't be read is said too.
- The cap is `cap`'s: the lowest of the building sessions the machine
  fits, the usage window's share and the user's count: `--agents`, else
  the limit the course in force keeps (below; [`course.md`](course.md),
  *The user's limit*).
- The planner's weights and thresholds are its defaults: nothing
  learned yet.
- The planner's `check` runs on the graph first; an item a problem names
  is left out of the plan, with a warning.

`plan --json` prints the plan,
[`schemas/plan.v1.json`](schemas/plan.v1.json), the form the conductor
reads:

```json
{
  "schema": "shuyi-crew/plan/v1",
  "run": ["0001", "0002"],
  "speculative": [],
  "held": [{ "item": "0003", "why": { "code": "exclusive",
    "line": "0003 waits: apart from 0001: both write registry" } }],
  "edges": [{ "from": "0001", "to": "0003", "kind": "InferredExclusive",
    "why": { "code": "exclusive", "line": "0003 waits: apart from 0001: both write registry" },
    "doubted": false }]
}
```

## The graph JSON, version 1

`commands.graph`, when given, prints every open item, ready or not, as
`shuyi-crew/graph/v1` ([`schemas/graph.v1.json`](schemas/graph.v1.json),
ticket 3732). It is how Shuyi Crew learns what an item waits for and
what it needs of the user without parsing a ticket file: the project
says, and nothing else is read of it.

```json
{ "items": [
  { "id": "0040", "title": "Lighting", "milestone": "3D", "waits_for": ["0039"] },
  { "id": "0041", "title": "Art style", "milestone": "3D", "human": "decision" },
  { "id": "0042", "title": "An idea", "parked": true },
  { "id": "0043", "title": "Shadows", "reason": "in progress" }
] }
```

- `id` is the item as `items` and `footprint` name it; `title` and
  `milestone` are optional, the milestone what a course's goal may name, and what
  keeps a follow-up planned for another one off a course
  ([`course.md`](course.md#follow-ups-join-it)).
- `waits_for` lists the ids it still waits for, not done, whatever
  repository they are in (`game#1300`); left out, none.
- `human`, when given, is `decision` or `setup` (asked before its work
  starts) or `sign-off` (asked once worked, before it lands): attended,
  by its worker in its own session (ticket 0089); hands-off, held. For
  the engine, a ticket's `nick_input`.
- `parked`, when `true`, holds it with code `parked`; it is never
  started.
- `reason` is why it isn't ready when that is neither a wait nor
  parked, as the project says it.
- `branch`, `model`, `effort` and `agents` say how `shuyi-crew step`
  starts it (ticket 0102, [`course.md`](course.md)): the branch its
  worker works on, made from the `main` it lands on; the model pair
  (`<claude word> / <openai word>`) and the effort word `harness launch`
  takes; and the slots it reserves, one when left out. An item without
  `model` and `effort` is planned as any other, but `step` starts it
  not, saying why; without `branch`, its branch is `crew/<id>`. For the
  engine, a ticket's `model:`, `effort:` and `agents:` lines, and the
  `t<NNNN>-<slug>` branch `cargo xtask ticket start` names.

`course` needs it ([`course.md`](course.md)); without it, no item needs
the user and no course can be set. `plan`, `status` and `land` run it
when it is given: `plan` reads each ready item's need from it, and adds
a course's items that aren't ready, each waiting for what it says;
`land` reads whether the item is a `sign-off` one.

## A run's cap and `session`

A run starts at most as many building sessions at once as the machine
fits: its logical cores, its free memory and the free disk on the
worktrees' volume, each divided by what `session` says one session needs
(each at least 1), and the lowest of them; on Windows, with
`session.commit_mib`, the commit limit too ([below](#the-commit-limit)).
The cap is automatic: the user names a goal, never a count. An agent count the user
volunteers caps it again, and a course keeps it (`shuyi-crew cap --agents <n>` prints both and
why, and whose need it used: the `shuyi-crew.ron` in the current
folder's, or the default when there is no file or it sets no
`session`).

`session.memory_mib` left out is learned ([below](#the-memory-a-session-needs)).

This repository's own `session.memory_mib` and `commit_mib` were measured
once, phase by phase, alone and beside other workers:
[`research/0187-worker-memory.md`](research/0187-worker-memory.md)
(ticket 0187).

A running worker counts once (ticket 0188). It takes a slot, and the
memory and disk it holds are no longer free, so they are added back
before the division, each up to one session's need:

```text
21504 MiB free + 12288 MiB the running workers hold / 4096 MiB a session = 8
```

Here 4 workers hold 3 GiB each: 8 fit in all, so 4 more may start. One
that holds less than its need keeps the rest set aside; one that holds
more adds only its need. What a run holds is:

- **memory:** the resident memory of the processes whose working folder
  or program is in its worktree, and of what they started. A process is
  the deepest worktree's, so one in a worktree inside the main checkout
  is that worktree's alone, and its own folder wins over its parent's.
  One that can't be read counts nothing.
- **committed memory:** the private bytes of the same processes, read on
  Windows alone.
- **disk:** its worktree's size, without the worktrees inside it, when it
  lies on the volume whose free disk is read. `plan`, `status`, `step`
  and `cap` walk it, up to the need; the pane, which walks nothing, reads
  what the last plan kept for the same volume. On Unix a sparse file
  counts what is allocated to it and a file with several links counts
  once; on Windows a file counts its length, so linked build output may
  count twice, never past the need. A size stands for ten minutes, kept
  in the store's `sizes.json`. `plan`, `status` and `step` walk none
  while the free disk alone fits more sessions than another resource
  does, whatever the workers hold of that one: what they hold of the disk
  then changes no cap (ticket 0234).

A run that takes no slot adds nothing: an idle one, one that only waits
for its merge or the land lock, one that waits for the user's sign-off
with its slot freed. With no run, or when no process can be listed, the
cap is what is free alone.

### The memory a session needs

The memory is the first of these (ticket 0189): `session.memory_mib`; what
was learned here; 4096 MiB. A `session` that sets only other fields
leaves it to the last two. `cap` says which it is:

```text
memory:   3584 MiB, learned from 7 runs here
```

While `land` or `shuyi-crew checks` runs all the project's checks, Shuyi
Crew reads once a second what the worktree's processes hold resident, and
keeps the peak; a pass of the watcher reads each run at work too, which
only raises the peak its checks leave. A run counts once, when its checks
all passed. From 5 on, the need is the highest peak of the last 20 and a
quarter, rounded up to 256 MiB. One that finds less than itself free still
lets one session build where 4096 MiB would.

With `land.host_checks`, `land` runs only the quick checks, which say too
little: a landing there isn't counted, and `shuyi-crew checks` run by a
worker is.

The peaks are kept in the store's `session-need.json`, for this clone on
this machine: with another system, core count or memory it starts over,
and deleting it forgets them. Where a run writes it in that same moment,
its old peaks can come back: `cap` says how many runs are in, and deleting
it again forgets them. A sample that fails is dropped, and changes
nothing of the checks.

### The commit limit

Windows refuses memory at its commit limit (the machine's memory and its
page file) whatever is still free, and a build may commit far more than it
holds. `session.commit_mib` says what one session commits at its peak
(ticket 0220). Where it is set, on Windows, the room left under the limit
is a fourth quotient, with what the running workers have committed added
back as for memory, and the lowest still wins:

```text
building: 4 sessions fit at once
  cores   24 / 2 a session = 12
  memory  37098 MiB free / 5888 MiB a session = 6
  disk    512000 MiB free / 10240 MiB a session = 50
  commit  56885 MiB free / 12288 MiB a session = 4
cap:      4: what the machine fits; commit binds
```

Without the field, or on Linux and macOS, whose own limits aren't read,
the cap is as above.

### The usage window

Where the harness reports its subscription's usage window, the cap
slows before the harness refuses (ticket 0050). `shuyi-crew usage record
--harness <name>` reads the harness's JSON on its standard input (64 KiB
at most; more is refused) and keeps the latest reading in `<git common
dir>/shuyi-crew/usage-window.json` ([`live-state.md`](live-state.md)),
with the time it was recorded; input with no window keeps nothing and
exits 0, so a hook that calls it never stalls. It reads:

- **Claude Code** (`claude-code`): the status line's input,
  `rate_limits.five_hour` and `rate_limits.seven_day`, each a
  `used_percentage` and a `resets_at` in epoch seconds; or the same
  windows at the top of the JSON, as the mod passes `$.session.usage()`'s
  answer (snake or camel case, `resets_at` an RFC 3339 string too). The
  mod calls it on its refresh (0046).
- **Codex** (`codex`): nothing. No hook input carries a window, only
  `token_usage`; its cap is the machine's.

A percentage is a whole number, rounded up, read from the JSON number's
text without a float (`79.2` is 80), and clamped to 0..=100. A window
whose reset is more than eight days away is skipped, with a warning.

A reading counts only before its window's `resets_at`. At 100% it stays
in force until then, whatever its age; under 100% it counts while it is
also under 30 minutes old. For each window that counts, with `fit` the
machine's fit and `u` the percentage used, the window's share is:

| `u` | share |
|---|---|
| under 50 | no bound |
| 50 to 99 | `max(1, fit * (100 - u) / 50)`, rounded down |
| 100 | 0: paused until `resets_at` |

At a fit of 10, 50% used leaves 10, 60% 8, 80% 4, 90% 2, 99% 1. The
cap is the lowest of the fit, each window's share and the user's count.
The lower window binds, the weekly one on a tie; on a tie with the
machine or the user's count, those bind. `cap`, `plan` and `status` read
the kept reading, or the file `--usage <file>` names. `cap` prints each
window that counts on a `usage:` line, and the bound in plain words on
its `cap:` line: `slowing down: 80% of this week's usage used, resets in
2 days`, or at 0, `paused: this week's usage is used up, resets in
4h10m`. `plan` says it on its standard error. With no reading, all three
print what they did before.

### A build's share of the machine

A command that builds (each of `checks`, each step of `gates`, `land`'s
`renumber`, `regenerate`, `bless` and `checks`, and whatever `shuyi-crew
run --` starts) takes this session's share of the machine (ticket 0229), so ten
builds don't each claim every core:

- **The cores** divided by the runs at work in the journal, this
  worktree's own included, rounded down, never less than 2 (or the cores,
  where there are fewer). A run at work is one that takes a slot of the
  cap: not one whose session ended, or that waits for a merge or a
  sign-off. With no other run at work, without a journal or outside a
  project, all of them. The share is read when the command starts and
  isn't changed after.
- **How a tool hears it** is the project's to say: `{jobs}` in the
  command (`cargo build --jobs {jobs}`), and each environment variable
  `session.jobs_env` names. A variable already set where `shuyi-crew` is
  called stays as it is. A command with neither runs as written.
- **The priority** is `session.priority`: `BelowNormal` (the default) is
  Windows' below-normal class, and `nice -n 5` elsewhere, and every
  process the command starts inherits it; `Normal` leaves it at that of
  the `shuyi-crew` that starts it. A project whose tests fail for their
  time windows on a busy machine may need `Normal`.

Inside one of these, `shuyi-crew gates` keeps the share it was given, and
takes no second one (ticket 0275): `SHUYI_CREW_JOBS`, set for each command
that gets a share, tells it the cores.

`shuyi-crew run -- <command>` takes a program and its arguments, not a
shell line: for one, `shuyi-crew run -- sh -c '<line>'`. It has no
deadline: whoever calls it stops it, and on Windows all it started ends
with it, however it is stopped. Elsewhere `run` passes a hangup, an
interrupt, a quit and a termination on to the command, and ends by the
signal that ended it; a `run` that is killed outright (`kill -9`) leaves
the command running. An interrupt or a quit sent to `run` alone while it
is in its terminal's foreground isn't passed on: there a Ctrl-C reaches
the command by itself, and a second one would cut its clean-up short. A
termination reaches the command also where `run`'s caller ignores it. A
command ended by a signal that `run`'s caller blocks gives exit code 1. The
command may rebuild the `shuyi-crew` it runs from: on
Windows `run` first makes the hard link `land` makes
([`land.md`](land.md), *The program it runs from*). The project is the one of the folder it is called in, or of a
folder above; a `shuyi-crew.ron` that doesn't read is an error, and the
command doesn't run. Commands that answer a question (`items`,
`land.pr_state`) take no share: someone waits on them.

### The build folders of finished work

Finished work that waits for its merge needs its code, not what it built.
`session.build_folders` names the folders a build writes again, and `step`
deletes them from the worktrees of finished runs (ticket 0274). Without it
none is deleted before its worktree goes.

- **What it names** is a folder inside the worktree, a relative path with
  `/`: `target`, `web/node_modules`. An absolute path, `..`, `.git`, an
  empty one and a glob are refused. It is read from the conductor's
  checkout, never from an item's branch.
- **When** a folder goes, and what keeps it, is in
  [`live-state.md`](live-state.md) (*When a finished run's build folders
  go*).
- **What it costs.** Work that comes back to such a worktree builds once
  from nothing. Whatever else a worker left in a build folder is gone, so a
  file to keep doesn't belong there.
- A `shuyi-crew` older than this field refuses a file that has it.

### What a command took

After each command under `shuyi-crew run`, one row goes to the store's
`effort.json` (ticket 0230): the command, the CPU it and all it
started used, its wall time, its share and the other runs at work. Only
in a project whose clone has a journal; the last 20 rows of each command
line stay, for the 200 command lines run last. Of the command line a row
keeps the program's name, the names of its flags, a short hash that tells
it from the others, and after a few build tools (`cargo`, `npm`, `make` and
their like) the subcommand. Every other argument is a `…`, as it may be a
password: `cargo test -p …`, `curl --user …`.

One line on standard error says so when a command looks odd, and nothing
otherwise:

- it took more than twice the median of its earlier rows, from the fifth
  row on, and more than 60 s of CPU; or
- over its whole time it used more than half of the machine, for more
  than a minute, while other runs were at work.

It never stops a command or changes its exit code, and a row that can't
be written or read is passed over in silence. `shuyi-crew run --report`
prints the 40 biggest rows, and where the rest are.

The CPU is the system's own count, processes that ended included: a job
object's on Windows, the children's usage (`getrusage`) elsewhere. There a
process that leaves its parent, or whose parent doesn't wait for it, isn't
counted. Where the system gives no count, the row has none, and the report
says how many it left out.

## Deadlines

A call that never returns times out (ticket 0024). Each of these runs
under a wall-clock deadline; past it the call's process, and every
process it started, is stopped, and the call is an error:

```text
timed out after 60s: `git push --porcelain --no-verify --force-with-lease=refs/shuyi-crew/claims/res/<h>: origin <commit>:refs/shuyi-crew/claims/res/<h>`
timed out after 600s: `commands.items` (`cargo xtask tickets ready`)
```

| What | Deadline |
|---|---|
| A network git call: every `push`, `fetch` and `ls-remote` Shuyi Crew runs (a claim's ref, a release, `land`'s fetches, `id`'s reservations), but the next row's | `network_git_secs` |
| A push that runs the project's pre-push hook: `land`'s and `push-main`'s, in a clone where git finds one (`core.hooksPath` counts). With no such hook they are the row above's, as is every push with `--no-verify` (ticket 0198) | `push_secs` |
| A project command that answers a question: `items`, `footprint`, `conflicts`, `resources`, `new_id`, `charter`, `brief`, `sessions`, `done`, `ids.*`, `context.*`, `land.mechanical`, `land.pr_ready` (all of a course's at once, one deadline) | `command_secs` |
| A project command that builds: each of `checks`, each step of `gates`, and `land.renumber`, `land.regenerate`, `land.bless` and `land.checks` | `checks_secs` |
| The wait for the store's lock ([`live-state.md`](live-state.md)) | `lock_wait_secs` |

`land.pr_state` keeps its own limit, `land --wait` ([`land.md`](land.md));
the watcher reads a course's at once, under one `network_git_secs`.
A git call that doesn't reach a remote has no deadline, but in the pass of
`watch --until-event` (ticket 0291): `command_secs`.

A push under `push_secs` that has run for `network_git_secs` says once,
on standard error, that the pre-push hook may still be running, and until
when it is waited for. The error of a push that timed out ends with the
field that set its limit. When it ran the hook, every process the hook
started is stopped too, also one whose parent had ended; one that can't
be stopped is named in the error, and so, on Linux and macOS in a terminal,
is one that may be the hook's. A Ctrl-C stops such a push the same way.

**What the error means.** A call that timed out didn't answer: what it
would have said is unknown. It is in ticket 0013's "git can't answer"
class, so it is never read as "absent" or "gone", and never frees
anything:

- A `claim` a push or a read of which timed out refuses (exit 1), and
  the commit with it: nothing is claimed, and each ref this claim pushed,
  the one whose push timed out too, is taken back
  ([`live-state.md`](live-state.md)).
- A `release`, or the sweep's release of a run that is gone, a delete of
  which timed out releases nothing; the sweep keeps that run whole, its
  claims and its open starts, with a warning.
- `land`'s push and `push-main`'s that timed out may have reached
  `origin` all the same, so `origin` is read once they are stopped: there,
  the push is a success; not there, a failure; and when that can't be
  read, it "may or may not have reached" `origin` ([`land.md`](land.md)).
- In `plan`, an `items` or `conflicts` command that times out fails the
  plan. So does a `footprint` command until ticket 0018 holds such an
  item; then it is a footprint command that failed, which holds only its
  own item.
- `checks` that times out is an error (exit 1).

A watcher pass runs no project command; its network calls are the
sweep's releases, above.

### The defaults and where they come from

Each default is sized from measured durations of these calls. None is
a model assumption; each is a margin over what was measured, and a
project sets its own when its calls are slower.

| Field | Default | Measured | Who, on what, when |
|---|---|---|---|
| `network_git_secs` | 60 | `ls-remote` 0.20–0.27 s, `fetch` of `main` 0.29–0.53 s, `push --dry-run` 0.90–1.47 s, a whole clone (the largest fetch, an `--unshallow`'s worst) 1.1 s (this repository) and 1.9 s (Shuyi Engine, 28 MiB); about 30 times the slowest | ticket 0024's agent, Nick's machine (Windows 11) to GitHub, this repository at 77aaaa0 and Shuyi Engine at 54df538, 2026-12-15 |
| `push_secs` | 1200 | Shuyi Engine's pre-push hook (`gates --fast`): about 20 s on an idle machine, 60 to 90 s with six workers building; `land`'s five push steps stopped at 60 s took 67 to 120 s whole; ten times the slowest | Shuyi Engine's journal and its conductor's report, Nick's machine, 2026-12-23 |
| `command_secs` | 600 | Shuyi Engine's `tickets ready` 2.7 s warm, 15.8 s with xtask's build; `tickets footprint` 0.7–0.9 s; `tickets conflicts` of two 0.7–1.0 s; `tickets doubt` 15.4–18.4 s; about 30 times the slowest | ticket 0024's agent, Nick's machine, Shuyi Engine at 54df538, 2026-12-15 |
| `checks_secs` | 3600 | Shuyi Engine's `gates --fast` 9 s on a clean `main` (it runs what a diff needs); its CI's slowest test job 20 min 32 s (macOS) and its Windows test shards 10.5 min each; about 3 times the slowest | ticket 0024's agent: the gates on Nick's machine, the CI times from Shuyi Engine's run 49693236741 on `main`, 2026-12-15 |
| `lock_wait_secs` | 120 | the lock's longest holder is a `claim`: 0.38–0.54 s whole with a local `origin`, plus a push to GitHub (0.90–1.47 s, above) for each exclusive resource; 120 s is two network deadlines, about what a claim whose push stalls held it for (the push, then the leased take-back of its ref). Since ticket 0059 no network call runs under the lock, so its holders are local and short; the bound is unchanged, and also bounds a claim's wait for a resource pending for its own holder in another process ([`live-state.md`](live-state.md#pending-claims)) | ticket 0024's agent, Nick's machine, this repository's release build on a scratch clone, 2026-12-15 |

## Example: Shuyi Engine's profile

Shuyi Engine's commands, as they are on its `main` today
(2026-12-16), are [`profiles/shuyi-engine.ron`](profiles/shuyi-engine.ron).
Its items are `tickets/open/` (`cargo xtask tickets ready` lists the
ready ones), and each of its commands is one of the engine's `cargo
xtask` commands: `tickets footprint`, `tickets conflicts` and `tickets
doubt` (as JSON), `next-id ticket` for a new id, `charter`, `gates
--fast` as its checks, and a context pack's sections from `tickets
show`, `adrs-for`, `outline` and `tickets docs`. The engine keeps its own
`shuyi-crew.ron`, the same commands run as `cargo xtask-process`; the
nightly job `engine-profile.yml` writes this profile over it in a
checkout of the engine's `main` and runs `items`, `footprint`,
`conflicts`, `plan` and `context` on it, so a change to the engine's
commands shows here first, red in Shuyi Crew's CI only. A test keeps
that it parses and reads as said below. The page links the file and
copies none of it, so there is one profile to change (ticket 0085).

It lands by pull request, side by side (`host_checks`, ticket 0211),
with no check of `land`'s own, as its pre-push hook runs its quick gates;
the engine's own file sets the field once it runs a release that has it.
Its `renumber`,
`regenerate` and `bless` are the engine's to write
([`land.md`](land.md), *Shuyi Engine's half*). Its context packs and
`charter` take every section from the engine's own commands
([`context.md`](context.md), *Shuyi Engine's half*): the ticket from
`tickets show`, a short charter from `charter` (not the whole
standing-rules page), the decisions governing a ticket's paths from
`adrs-for`, the paths' outlines from `outline` (the paths on its standard
input) and the docs hits from `tickets docs`.

The engine's `tickets ready` prints `No ticket is ready.` when none is:
its `items_none` (ticket 0008), so that day lists no item, and the
nightly job says so in a notice and runs neither `footprint` nor
`conflicts`. Its `tickets conflicts` needs two ids or more.

## This repository's own profile

Shuyi Crew plans its own tickets (ticket 0022): its root's
[`shuyi-crew.ron`](../shuyi-crew.ron) names `cargo xtask tickets`
commands and `AGENTS.md` rule 9's checks, and lands by pull request, side
by side (`host_checks`, ticket 0211): `land` runs `shuyi-crew gates --fast`
(the format check, the ticket lint and the size, ticket 0275), and CI the
rest.

It names `land.merge` (ticket 0132), so `land` merges a run's pull request
once GitHub says it is open and no draft, which Shuyi Crew reads itself (it
names no `land.pr_state` or `land.pr_wait`, ticket 0261), and `tickets
pr-ready` says `ready`:
Nick merged each one only to close out its follow-ups, and those join the
course by themselves now (ticket 0055). The merge is a plain one that `land`
decides on, never GitHub's auto-merge. A change to `shuyi-crew.ron` and a
sign-off ticket stay his, as everywhere ([`land.md`](land.md#merging-a-green-pull-request)).

**A change to how Studio looks is always a sign-off** (ticket 0132). The
ticket lint, run by `land` and by CI, fails a branch that changes one of
Studio's files the user sees something of while a ticket it works isn't
`nick_input: sign-off`, or while it works none. Every file under `studio/`
counts, a new one too, but for `skills/`, `tests/`, `types/`, `README.md`
and `hooks/rail.sh`; a `.json` file counts only when a text a harness
shows of it changes (a name, a description, a `statusMessage`), so a
release's version doesn't. A refactor has no way out: Nick is shown it like
any other. Words the pane takes from `shuyi-crew`'s own answers aren't seen
by this rule.

**The ticket lint is Shuyi Crew's own checker** (ticket 0271,
[`tickets.md`](tickets.md)): `cargo xtask ticket-lint` runs it by the
`tickets` section, then the rules only this repository has. With `--base`,
as CI runs it, it also holds the pull request to its title (ticket 0272):
`[NNNN] …` finishes that ticket, `Ticket NNNN: …` and `Tickets NNNN, NNNN:
…` change only tickets, `Release …` and the bots' branches have none.

**A pull request's size is only shown here** (ticket 0273,
[`pr-size.md`](pr-size.md)): the `pr_size` section names no number, as
`tickets/README.md`'s *Splitting* says a line count alone is no reason to
cut, and counts the tickets apart. CI's `tickets` job prints it. It is
another count than `tickets pr-ready`'s, which says whether a review is due.

### Feedback outside the threads

`tickets pr-ready` answers `not-ready`, naming the first, while on the pull
request (ticket 0132)

- a person's last review asks for changes: only their approval, or its
  dismissal, ends that;
- a review is begun and not sent;
- a person's comment in the conversation, or the text of a person's
  review, isn't answered.

A comment is **answered** by a later one of an agent's with a line that
links it (its address, `…#issuecomment-…` or `…#pullrequestreview-…`) and
says in three words or more what was done. A quoted line doesn't count, and
a comment edited after its answer is open again. What GitHub calls a bot,
and a comment that only asks CodeRabbit for a review, hold nothing.

**Nick's comments and the agents' come from one account**, and GitHub shows
no difference between them. So an agent ends each comment it writes with
this line, which GitHub doesn't display:

```text
<!-- shuyi-crew: agent -->
```

A comment without it is a person's, and so is one from another account than
the pull request's, or one edited since: a forgotten mark holds the merge
and never lets one through. An answer of GitHub's that can't be read, or
that has more than 100 of any of these, is never `ready`.

### The harness's own check

Claude Code's auto mode refuses an agent's own merge of a pull request no
person approved. It let the one `land` runs through on 2026-12-27, in a
repository made for the test, without a pull request to merge. If it ever
refuses `shuyi-crew land` itself, the rule that allows it is one line under
`permissions.allow` in this repository's `.claude/settings.json`, which only
Nick adds:

```json
"Bash(shuyi-crew land *)"
```

### Its commands

- `tickets ready` lists the ready tickets by `tickets/README.md`'s
  *Blockers*, or `No ticket is ready.`, leaving out a ticket another
  session has taken (ticket 0078): origin has a branch `t<NNNN>-*` (as
  last fetched) or an open pull request is titled `[NNNN] …` (`gh pr
  list`), unless that branch is checked out in a worktree of this clone,
  which is this clone's own run. `plan` sees only this clone's runs, so
  this is what keeps another clone's start out of its wave. Without
  `gh`, it answers from the branches with one warning: it fails open.
  `cargo xtask ticket taken <id>` answers the same rule for one ticket,
  and the `conduct` skill runs it before it makes an item's worktree.
- `tickets footprint <id>` is the ticket's `**Touches:**` line (the
  top of its Scope: the files, folders and globs it expects to change),
  each path mapped through the resources below. A ticket without the
  line has an empty footprint, with a warning, and `plan`'s note.
- `tickets amend <id> <event>` is `context.amend` (ticket 0158): the
  words on its standard input, quoted under an `**Amended (E<n>):**` line
  at the end of the ticket's Scope, once per event.
- `tickets item <id>` is `context.item` (ticket 0150): the ticket in the
  worktree it runs in as item v1
  ([`schemas/item.v1.json`](schemas/item.v1.json)), its Context, Scope,
  steps and tests as the text and each acceptance box as one line. A
  ticket its branch has already moved to `tickets/done/` answers too, for
  a run resumed to land it. The profile names no other `context` command,
  so a pack's decisions, outlines and docs are the paths only.
- `tickets resources` has two exclusive resources, each a closed enum
  and the schema generated from it, which two tickets adding a variant
  each both rewrite: `journal-schema` (`crates/shuyi-crew/src/store.rs`
  and `crates/shuyi-crew/schemas/journal-event.v1.json`) and
  `plan-schema` (`crates/shuyi-crew-plan/src/model.rs` and
  `docs/schemas/plan.v1.json`). Every other path is its own resource,
  ordinary.
- `tickets conflicts` answers no pair: each is planned on its
  footprints alone, with `plan`'s warning saying so.
- `tickets graph` is every open ticket as graph v1 (ticket 0075), and each
  sign-off ticket done here and not on `origin/main` yet, so `land` hears
  of a sign-off the branch itself wrote (ticket 0132), from
  its frontmatter: `waits_for` is its `blocked_by` ids not done, read as
  `tickets ready` reads them (an `engine#` id stays as written until
  Shuyi Engine's `main` has it done; one that can't be checked waits,
  with a warning); `human` is its `nick_input` other than `none`;
  `parked` a `Parked:` title; and `reason`, for a ticket not parked, is
  `taken: origin/<branch>` or `in review: #<n>` for one another session
  has taken (as `tickets ready` reads it), else `in progress` or
  `status: blocked` for one with that status, else `waits on <slug>, not
  yet a ticket` for one whose `blocked_by` names a ticket not yet written
  (`engine#?<slug>`, ticket 0079), which stays in its `waits_for` too. So `course`
  sets a course on this repository's tickets, and `plan` holds one that
  needs Nick.
- `tickets sessions` names the ticket each session works for
  `announce`: a branch `t<NNNN>-…`, else its pull request's title, else
  an id in its title; done when it is in `tickets/done/` on
  `origin/main` or its pull requests are all merged or closed
  ([`announce.md`](announce.md)).
- `tickets done` is the id of each ticket in `tickets/done/` on
  `origin/main`, as last fetched (ticket 0147), which `watch --fetch` has
  just done. A branch that archived its own ticket isn't done by that.

### Its own build: `crew`

Every skill, hook and the Studio mod run plain `shuyi-crew`, the one
Studio installs (ticket 0115). Here, `crew` names this checkout's own
build, `target/debug/shuyi-crew`, so the installed `shuyi-crew` hands each
call to it, its arguments and streams as they are, and exits with its
code: each worktree runs the code it is changing. `--version`, the help
and `studio` answer for the installed one.

The hand-off never builds, as a hook has seconds and the pane asks every
few. Where the build isn't there, it says so on standard error, names
`crew.build` (`cargo xtask crew`), and the installed one answers; where a
file under `crew.sources` is newer than the build, it says the build is
older than its sources, names the same command, and runs the older build.
Run that command when it says so. A hook differs (ticket 0138): it goes
by the folder its input names, the installed one answers it where the
build is stale, and it exits 0 however the build ends
([`studio-hooks.md`](studio-hooks.md)). The `cargo nextest` gate builds it too,
also while a landing runs from it: on Windows, `land` keeps a second name
for its program, `<build>.land-<seconds>-<pid>` beside the build, which the
next landing removes ([`land.md`](land.md), *The program it runs from*).

`cargo xtask tickets overlaps <id> <ids>...` is not Crew's: the
`work-ticket` skill runs it to skip a ticket whose `**Touches:**`
overlap one on another clone's `origin/t*` branch, which `plan`, reading
only this clone's journal, can't see.
