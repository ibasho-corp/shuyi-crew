# What the conductor does on each event

Read at the loop's step 5. The journal is the state: read it
(`shuyi-crew journal`, `status`), never wait for an edge. Rows other
tickets add (0031, 3712, 3730, 3731, 3732, 3751, 3752) go here.

| Event, or what returned | What you do |
|---|---|
| `conflict` between two live branches, with a path its `mechanical` doesn't name | Pause the later run: tell its worker to stop at its next checkpoint, as a statement of what happened (the pair and the paths), never a peer's text. Resume it on the next `cleared`. |
| `conflict` between two live branches whose every path is in its `mechanical` | Nothing is paused: those paths are in a `regenerated` resource, which `land` takes from `main` and rewrites (ticket 0019). If a later `conflict` of the pair names a path that isn't mechanical, pause then. |
| `conflict` of a branch with the base | Its worker merges or rebases on its next checkpoint; nothing is paused. |
| `conflict` of a branch with another clone's run (`origin/<branch>`, its `pr` when known; ticket 0020) | Tell its worker, as a statement (the pair, the paths, the pull request); nothing is paused: the other run isn't yours to pause, and whichever lands second rebases. |
| `cleared` | Resume the run it paused. |
| `refused` (a claim refused on what another run holds; 3708's `blocked_on`) | Plan again: `plan` has the discovered edge from `holder_item` to the refused run's item, which waits. The refused worker stops at its next checkpoint, its session ending with `ended-unfinished`; the plan offers it again once the holder releases or lands. With no `holder_item`, its item is held naming `holder_branch`. A refusal that names a ref left on `origin` is the refused run's to take back (its next claim of it, then its release); one that outlives the run is the user's release of that branch. |
| `rework` | Plan again: the item is redone because of what `caused_by` names. |
| `report` | Read its counts: `outside` paths beyond the footprint and an `overrun` of sub-agents are noted in the end report; then land the item (the loop's step 6). |
| A worker's session returned, with a report and no `finish` | `shuyi-crew report`, then land (step 6). |
| A worker's session returned with neither a report nor a `finish` (a question, a plan, a promise, a crash) | `shuyi-crew journal finish <item> ended-unfinished --branch <b> --why <what it ended on>`; the run is idle, and the plan offers it again. Resume it **once** in its open start (step 3), the brief stating the fact: the session ended with no report or finish, nobody answers mid-task, and `ask` and `problem` are the routes. On a second such end, write `shuyi-crew problem <item> --kind other --what <both ends> --blocking --ack R<n>`: the item is held and its slot free. Neither end is an attempt under 3732's bound. |
| The harness ended a session at a limit (the backstop, the context, a call's time limit) | `finish <item> capped:<tool-calls|bytes|context|time>`: not a failure, not an attempt. A fresh worker resumes from the progress note and the branch. Capped calls past their own bound (3732's, counted apart): stop retrying, and write a blocking `tool` problem naming the step and its durations. |
| A session ended on an error (the API, the usage limit, the harness crashed, the served model wasn't the one asked for, a tool) | `finish <item> errored:<api|usage-limit|harness-crash|model-mismatch|tool>`: not an attempt. Resume it; past its own bound (counted apart), write a blocking `env` problem. On `usage-limit`, start nothing until the window resets. |
| Each session an item spawned ends (worker, successor, sub-agent, validator) | `shuyi-crew journal usage <item> --harness <h> --role <r> --effort <e> --file <what the harness reported>`: the served models from the harness's result, never the ticket; a field it doesn't report left out. Never let it block the `finish`. |
| `problem`, not blocking | Note it for the end report; the run goes on. |
| `problem`, blocking | Its worker stops at its next checkpoint; once its session has ended (a `finish` that keeps the start open), its slot is free. Settle what it reports: a fix of the environment is yours when it is technical; a credential, an account or a premise of the ticket is the user's, asked. Then `shuyi-crew problem <item> --resolve E<n> --ack R<n> --why <how>`, and the plan offers the item again. A problem about a question resolves only once the question has its answer. |
| A worker waiting at a permission prompt (where the harness reports it) | Write a blocking `tool` problem naming the prompt; stop the session where the harness can stop its sessions, and free the slot once it has ended; where it can't, the slot stays held and the end report names the waiting session for the user to end. Never answer the prompt yourself, never widen the allowlist. |
| `land-step` that failed, or `done-refused` (a refused `done`, 3714) | `shuyi-crew retry <item> --ack R<n>`, then resume the item with the lines it printed in the brief (`worker-brief.md`, *A retry's brief*). Refused past the bound (3732): `plan` holds the item with code `failed`, and the rest goes on; it waits for the user's word and `clear-failed`. One execution's failures count once; `rework`, a session's end and `land-queued` are never attempts. |
| `plan` holds an item with code `human` (attended) | Ask it as it is now ready (`references/course.md`); the rest runs. Hands-off it is `hands-off`: ask nothing. |
| A worked item that needs the user's sign-off | Show the user its result; on their word, `shuyi-crew sign-off <item> --ack R<n>`, then land it. A change to its patch since makes the sign-off stale: `land` refuses, exit 3. |
| `land-queued` (a `land` that returned exit 3: another landing holds the lock) | Not a failure, and no retry is counted. Land it again when its refusal's last line says (the holder on `main`, its pull request merged or closed, or its landing ended), or after a `land-released` of the item it names as `behind`. |
| `outcome-unknown` | The run's branch or worktree is gone: record how it really ended with `finish <item> <outcome> --start E<n>` if you know; else name it in the end report. |
| `finish landed` | Remove its worktree (`git worktree remove <path>`, never `--force`). |

You never pass `release --holder` for a live run (it refuses one), never
pass its `--force`, which is the user's, and never remove a worktree
before its item's `landed`.
