# `shuyi-crew fix`: one owner per failing check

A check that fails on `main` blocks every session that pushes, and each
of them reaches CI, finds the same failure and wants it fixed. Ticket
0084 gives the failure **one owner**: the session that claims it. The
claim is a ref every session finds, the ones that start after it
included, so no session needs to have heard a message to know who fixes
it. A message (`[shuyi-fix]`) is a courtesy; the claim is the truth.

It is the project-agnostic half of Shuyi Engine's engine#3755 (`cargo
xtask fix claim|who|wait|release`), run first on this repository. The
engine's computes a failure's key from its gates' output; Shuyi Crew
reads no project's output (`AGENTS.md` rule 4), so the caller names the
check.

## The commands

```text
shuyi-crew fix claim <check> --seen <sha> --why <text> [--pr <n>]
shuyi-crew fix who [<check>] [--json]
shuyi-crew fix release <check> (--landed <sha> | --gave-up)
shuyi-crew fix wait <check> [--interval <secs>] [--timeout <secs>]
```

`<check>` is the failing check's own name, as CI or the test runner
prints it: `shuyi-crew::hook
the_plugin_ships_the_conduct_skill_as_it_is_and_its_version_is_the_crates`.

- **`claim`** takes the check for this branch. `--seen` is the `main`
  commit the failure was seen on (any name git resolves; the full id is
  kept), `--why` what fails, in a few words, `--pr` this branch's pull
  request once it has one. It prints the `[shuyi-fix]` line to answer
  each `[shuyi-intent]` with while the claim is open.
  - Exit 3 (`taken`) when another session's claim is open, naming its
    branch, pull request, item and age, with the next step: wait for it.
  - Exit 3 when this branch's pull request has merged: a landed branch
    takes no new work, so the fix needs a new branch. One that merged
    before the branch's open start is an earlier one's, as when a ticket is
    worked on the branch that first carried it, and doesn't count (ticket
    0215); nor does one from before the claim make the claim landed.
  - Run again from the owner's branch, it **renews** the claim (its time,
    `--seen`, `--why`, `--pr`).
  - A **stale** or **landed** claim (below) is **taken over**.
- **`who`** prints each claim on one line: the check, open, stale or
  landed and why, the owner, the commit it was seen on, its age. With a
  check, that one's, or `nobody: no session claims <check>`. `--json`
  answers `shuyi-crew/fix-who/v1` ([`schemas/fix-who.v1.json`](schemas/fix-who.v1.json)).
- **`release`** is the owner's end. `--landed <sha>` deletes the claim
  once `<sha>` is on `main` (exit 3 before); `--gave-up` keeps it,
  marked given up, so `who` and `wait` say it is stale and the next
  `claim` takes it at once. Only the claim's branch releases it (exit 3).
- **`wait`** looks every `--interval` seconds (120 by default, 30 at
  least) and returns, printing the next step on its last line:

  | Exit | When | Next |
  |---|---|---|
  | 0 | the claim, seen held, was released as landed; or its pull request merged; or its branch's tip is on `main` | `git merge origin/main`, the checks, push, `gh pr ready` |
  | 5 | the claim is stale or given up, or nobody claims the check | claim it |
  | 4 | `--timeout` ran out first | run it again, or ask |
  | 1 | three looks in a row failed | say what failed, and ask |

  It is written to run in the background: its exit wakes the session,
  as `cargo xtask tickets wait-landed` does (ticket 0076).

## The claim

The claim of a check is the ref `refs/shuyi-crew/fixes/<key>`:

- **The key** is the check's name normalised (each run of whitespace one
  space, trimmed), as a readable prefix (at most 40 of `a`–`z`, `0`–`9`
  and `_`, each run of any other character a `-`), then `-` and the first
  12 hex digits of the normalised name's SHA-256:
  `shuyi-crew-hook-the_plugin_ships_the_con-<12 hex digits>`. Two
  spellings that differ only in whitespace give one key; two that differ
  in anything else are two checks, so name a check as CI prints it.
- **The commit** it points at is made for it: the empty tree, no parent,
  reachable from no branch, so a claim publishes no file. Its message
  holds the check, the owner's branch, its item (the journal's start
  open on that branch, when there is one), its pull request, the `main`
  commit the failure was seen on, the why, `Gave-up: yes` once given up,
  and a nonce.
- **Where:** on `origin` when the clone has one, so every clone sees it;
  a local ref every worktree shares when it has none, as reservations
  are ([`ids.md`](ids.md)).
- **Writes are leased.** A claim is created with an empty lease (`git
  push --force-with-lease=<ref>: …`, or `git update-ref <ref> <new> ""`),
  so of two first claims one wins. A renewal, a takeover and a give-up
  replace the ref leased on the commit they read, and `--landed` deletes
  it leased on its own: of two takers one wins, and an owner's renewal
  that lands first makes a takeover fail.

### Where a claim stands

| Standing | When |
|---|---|
| landed | its branch's pull request merged, or its branch's tip is on `main` and past the commit it was seen on |
| stale | its owner gave up; its pull request closed unmerged; or its branch has no pull request and neither the claim nor the branch was pushed for 2 hours |
| open | anything else, a pull request that can't be read included: whether one is open is unknown |

A pull request's state is read by the project's `land.pr_state`
(`{branch}`, [`shuyi-crew-ron.md`](shuyi-crew-ron.md)) when the project
names one, else by Shuyi Crew itself, through `gh`, when `origin` is on
`github.com` (ticket 0254). A clone with no remote has no pull requests.
`land.pr_state` answers `open`, `merged` or `closed`; for `fix`, a line
`none` says the branch has no pull request, and a failure or any other
answer leaves the state unknown, so the claim stays open (it goes stale
by age only when "no pull request" is known).

No network call runs under the store's lock (0059's rule): `fix` takes
it only to journal, once the ref is written.

### The runs hear of it

Each `claim` (a renewal and a takeover too) and each `release` writes a
`fix` event in this clone's journal (ticket 0168): the check and its key,
the owner's branch, and the state, `claimed`, `released` (`--landed`) or
`gave-up` (`--gave-up`). Every live run reads it in its inbox, and so does
a run that starts later while the claim is still open
([`messages.md`](messages.md)). The ref stays the truth: a journal that
can't be written is a warning, and a fix claimed in another clone has no
event here (`fix who` and `announce` show it).

## Who claims, and who waits

The step `shuyi-crew announce --step` prints says it whole; in short:

- `shuyi-crew announce` prints every claim, in its text and its JSON
  (`fixes`), so a session that starts after a claim learns it at its own
  announce. The claim is a fact, not a peer's text: the message it sends
  gains no line for it.
- Before writing, suggesting or asking for a fix of a check that fails
  on `main` too, a session runs `fix who <check>`. Someone owns it: its
  pull request waits as a draft, `Waits on: #<pr> (fixes: <check>)`,
  `fix wait` runs in the background, and it asks no one. Nobody owns it:
  the session that will write the fix claims it from the fix's own
  branch, cut from the current `origin/main`. It never asks the session
  whose pull request broke `main`.
- A session whose item landed takes no new work from a peer, and `fix
  claim` refuses its branch.

## This repository

Shuyi Crew runs `fix` on itself first ("bootstrapped"): `shuyi-crew fix
who <check>`, which its `crew` hands to the checkout's own build. Its `shuyi-crew.ron`
names `land.pr_state`, so pull requests are read by that.

Shuyi Engine may consume `shuyi-crew fix` from its pinned release, as it
does `announce` (0066); that is a request filed in the engine.
