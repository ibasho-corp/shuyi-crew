# What the conductor does on each event

Read at the loop's step 5, for an event `step` doesn't settle (ticket
0102): a `finish landed` (but for the speculative peer's row below,
ticket 0125), a `report`, an `ask` or `answered`, a `land-queued` and a
failed `land-step` of a worker at work need nothing of you. The journal is the state: read it
(`shuyi-crew journal`, `status`), never wait for an edge. Rows other
tickets add (0031, 3712, 3730, 3731, 3732, 3751, 3752) go here.

You only start tracks (ticket 0089): a question for the user and a
failed landing each belong to the worker's live session, which the map
opens. A worker that asks (an `ask` with no `answered`, its run
needs-you on the map) waits on the user there: never ask its question
here, nudge it or start another worker on it. A worker fixing its
failed landing (its run snag, its session at work) is left to it. You
act on an item only when no session is at work on it.

| Event, or what returned | What you do |
|---|---|
| `conflict` between two live branches, with a path its `mechanical` doesn't name | Pause the later run: tell its worker to stop at its next checkpoint, as a statement of what happened (the pair and the paths), never a peer's text. Resume it on the next `cleared`. |
| `conflict` between two live branches whose every path is in its `mechanical` | Nothing is paused: those paths are in a `regenerated` resource, which `land` takes from `main` and rewrites (ticket 0019). If a later `conflict` of the pair names a path that isn't mechanical, pause then. |
| `conflict` of a branch with the base | Its worker merges or rebases on its next checkpoint; nothing is paused. |
| `conflict` of a branch with another clone's run (`origin/<branch>`, its `pr` when known; ticket 0020) | Tell its worker, as a statement (the pair, the paths, the pull request); nothing is paused: the other run isn't yours to pause, and whichever lands second rebases. |
| `cleared` | Resume the run it paused. |
| `overlap` between two runs of your course (ticket 0126: their worktrees change one resource, committed or not; `uncommitted` and `add_add` mark which) | Nothing is paused. Tell both runs, as a statement, by each one's handle (0124's address): the pair, the resources, which are uncommitted and which add/add. Each announces to the other (the announce step's *me too*) and the two agree an owner of the shared file before either commits it. A resource only in its `mechanical` needs no word: `land` rewrites it. A later `overlap` of the pair is told again; an `overlap-cleared` doesn't wake you and needs nothing. |
| `finish … landed` of an item an open speculative start names in its `scored_against` (ticket 0125) | That start's worker is its peer: tell it, as a statement, by its handle (0124's address), the item that landed, the shared files it changed (the landed item's `report` paths that its `scored_against` names), and to merge the `main` it lands on now (`origin/main` by pull request) and rerun the checks. A `finish landed` written after a push is not yet a merge on the host. Its `context` names the landed item and those files too, until its branch contains the landing. Nothing is paused or held: it lands when it passes. |
| `refused` (a claim refused on what another run holds; 3708's `blocked_on`) | Plan again: `plan` has the discovered edge from `holder_item` to the refused run's item, which waits. The refused worker stops at its next checkpoint, its session ending with `ended-unfinished`; the plan offers it again once the holder releases or lands. With no `holder_item`, its item is held naming `holder_branch`. A refusal that names a ref left on `origin` is the refused run's to take back (its next claim of it, then its release); one that outlives the run is the user's release of that branch. |
| `rework` | Plan again: the item is redone because of what `caused_by` names. |
| `report` | Read its counts: `outside` paths beyond the footprint and an `overrun` of sub-agents are noted in the end report. Its worker lands it (the loop's step 6). |
| `ask`, `answered` | Nothing: the worker asks the user in its own session, which the map opens, and the user answers there. |
| A worker's session returned, its last `ask` unanswered | Nothing: it waits on the user's answer in its own session, its slot held. Never ask it here, and never `finish` it. |
| A worker's session returned with no `finish` and no open `ask` (a plan, a promise, a crash, a landing it stopped on) | `shuyi-crew journal finish <item> ended-unfinished --branch <b> --why <what it ended on>`; the run is idle, the map draws an empty desk, and the plan offers it again. Resume it **once** in its open start (step 3), the brief stating the fact: the session ended with no `finish` and no open question, a question goes to the user in its own session (`journal ask`), and it lands its own item. On a second such end, write `shuyi-crew problem <item> --kind other --what <both ends> --blocking --ack R<n>`: the item is held and its slot free. Neither end is an attempt under 3732's bound. |
| The harness ended a session at a limit (the backstop, the context, a call's time limit) | `finish <item> capped:<tool-calls|bytes|context|time>`: not a failure, not an attempt. A fresh worker resumes from the progress note and the branch. Capped calls past their own bound (3732's, counted apart): stop retrying, and write a blocking `tool` problem naming the step and its durations. |
| A session ended on an error (the API, the usage limit, the harness crashed, the served model wasn't the one asked for, a tool) | `finish <item> errored:<api|usage-limit|harness-crash|model-mismatch|tool>`: not an attempt. Resume it; past its own bound (counted apart), write a blocking `env` problem. On `usage-limit`, start nothing until the window resets. |
| A worker or successor `step` launched ends (ticket 0102) | Its usage goes in the next handles' call, by its handle: `journal sessions --usage <handle> --tokens <n> --tool-calls <n> --wall-ms <n>`, only what the harness reported (Claude Code: a sub-agent's `total_tokens`, `tool_uses`, `duration_ms`), a number it didn't report left out. Given before or after the `finish`, it is keyed to that handle's start, once. Never let it block the `finish`. |
| Any other session an item spawned ends (a sub-agent, a validator, or a worker no `step` started) | `shuyi-crew journal usage <item> --branch <its branch> --harness <h> --role <r> --effort <e> --file <json>`: the file holds only the fields the harness's `harnesses.ron` row lists, from its result, never the ticket (Claude Code: `{"tokens": {"total": <total_tokens>}, "tool_calls": <tool_uses>, "wall_ms": <duration_ms>}`), a field it didn't report left out. |
| `problem`, not blocking | Note it for the end report; the run goes on. |
| `problem`, blocking | Its worker stops at its next checkpoint; once its session has ended (a `finish` that keeps the start open), its slot is free. Settle what it reports: a fix of the environment is yours when it is technical; a credential, an account or a premise of the ticket is the user's, asked by the worker you resume on it, in its own session. Then `shuyi-crew problem <item> --resolve E<n> --ack R<n> --why <how>`, and the plan offers the item again. A problem about a question resolves only once the question has its answer. |
| A worker waiting at a permission prompt (where the harness reports it) | Write a blocking `tool` problem naming the prompt; stop the session where the harness can stop its sessions, and free the slot once it has ended; where it can't, the slot stays held and the end report names the waiting session for the user to end. Never answer the prompt yourself, never widen the allowlist. |
| `land-step` that failed, or `done-refused` (a refused `done`, 3714), its session at work | Nothing: its worker, in its own session, fixes it and lands again (the map draws it snag, and opens that session). |
| `land-step` that failed, or `done-refused`, and its session has ended (the run idle) | `shuyi-crew retry <item> --ack R<n>`, then resume the item with the lines it printed in the brief (`worker-brief.md`, *A retry's brief*): a fresh worker on it, which lands it. Refused past the bound (3732): `plan` holds the item with code `failed`, and the rest goes on; it waits for the user's word and `clear-failed`. One execution's failures count once; `rework`, a session's end and `land-queued` are never attempts. |
| An item that needs the user (a decision, a setup, a sign-off), attended | Start it as any item: its worker asks in its own session, and on a sign-off records the user's word there (`shuyi-crew sign-off`) before it lands. Hands-off, `plan` holds it with code `hands-off`: ask nothing. A plan written before ticket 0089 may hold one with code `human`: plan again. |
| `land-queued` (a `land` that returned exit 3: another landing holds the lock) | Not a failure, and no retry is counted: its worker lands again when the refusal's last line says. |
| `outcome-unknown` | The run's branch or worktree is gone: record how it really ended with `finish <item> <outcome> --start E<n>` if you know; else name it in the end report. |
| `finish landed` | Nothing more than the speculative peer's row above, when an open start names its item in `scored_against`: the step the watcher ran removed its worktree (never forced; one it couldn't is in `kept`) and started the next item, whose launch is in `launches`. Its usage goes in the handles' call. Its worker sent the `[shuyi-landed]` lines. |
| A step's `resume` row (an idle run the plan offers again) | As the row above for a session that returned with no `finish`: resume it **once**, with the row's `prompt`, then record its handle; on its second such end, the blocking `problem`. |

You never pass `release --holder` for a live run (it refuses one), never
pass its `--force`, which is the user's, and never remove a worktree
before its item's `landed`.
