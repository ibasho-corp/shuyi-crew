---
id: "0084"
title: "A landed session stays done, a red `main` has one owner that a fresh session claims and every later session finds, and the pull request agreed to land second is a draft until the first lands"
type: bug
milestone: "0.3.0"
model: opus-5.5 / gpt-6.1-sol
effort: high
status: done
blocked_by: []
nick_input: none
completed: 2026-12-18
---

# 0084 — A landed session stays done, and a red `main` has one owner

## Context

Nick, 2026-12-17, about the sessions working Shuyi Engine and Shuyi Crew
at once. He reported two defects and settled a third point:

1. **Sessions that start later never hear who is fixing `main`.** A session
   started to fix a red `main` tells the sessions alive at that moment,
   and they stop suggesting a fix. Sessions that start afterwards are
   not told. Each one reaches CI, finds the same failure and suggests
   the fix again. The fixing session gets their `[shuyi-intent]` and
   stays silent, as the step says, because no files overlap. Nick: it
   should answer like a teammate, "I am fixing this defect that will
   block you if you push now", in a structured form.
2. **A session whose pull request merged wakes up and fixes `main`.**
   Nick: an agentic workflow "should probably just discard the zombie
   sessions and push thru in an append only way", and this holds "not
   just on engine but in crew repo too (bootstrapped)". He keeps
   auto-archive after a merge off, so the fix is in the protocol, not
   an app setting.
3. **The merge order a pair of sessions agrees on is enforced by a
   draft.** Nick: "for right now I am merging everything, and I don't
   bother to figure out what merges first... probably it would be
   hygienic to mark the one that merges second as draft and turn to
   real PR when first one merges". In a fully conducted setup the
   sessions merge their own pull requests. Until then, the draft is
   what enforces the order.

**What happened here, on 2026-12-17.** #87 (0046) added
`studio/skills/conduct/SKILL.md`, a copy of the conduct skill, and a
test that fails when the copy differs from the original. #88 (0078)
changed the original. 0046's and 0078's sessions had agreed that
"whichever lands second copies the file". Nick merged #87, then #88,
both green, and `main` failed
`the_plugin_ships_the_conduct_skill_as_it_is_and_its_version_is_the_crates`.
Then the chain was:

- 0078's session was awake after its merge, as 0076 asks: 0079 waited
  on it, so it watched its own PR and sent `[shuyi-landed] 0078 merged
  65ce5de`. That much was right.
- 0079's PR #89 was red because `main` was. `work-ticket` step 6 says
  "One message goes to the session that owns #N (or must write the
  fix)", and nothing says who must write it. So 0079's session asked
  0078's session, the one whose PR had broken `main`.
- 0078's session agreed. Nothing says a session whose item landed is
  done, and the agreement "whichever lands second" still seemed to bind
  it. It wrote ticket 0083 and the fix on a new branch,
  `t0083-the-shipped-conduct-skill-matches-again`.
- On that branch it looked active again: `announce` counts a session's
  pull request only when its head is the session's own branch (Shuyi
  Engine's 3767), so 0080's session sent it its `[shuyi-intent]`.

**What exists, and what each piece lacks:**

- **0076** (done): the wait over a landing, with `[shuyi-landed]`. It
  wakes the publisher after its merge on purpose and says nothing about
  what the publisher may do after it publishes.
- **0053** (open): a `builds-on` pull request is a draft until its base
  lands. Its Scope says an `agree`'s implied wait "makes no draft",
  which is how #87 and #88 got through. Nick's own words that 0053
  quotes ("they make their PR a draft until the other is merged, so
  theirs doesn't go outside the agreed order") already ask for the
  draft. This ticket's PR amends that line (below).
- **`work-ticket` step 4** checks whether someone is fixing a red
  `main` by reading open pull requests and skipped ids. That reading is
  a guess, and nothing records the answer for a session that starts
  later.
- **engine#3755** (open in Shuyi Engine) designs one owner per shared
  failure for the engine's gates (`cargo xtask fix claim|who|wait|
  release`, a ref on `origin` that only one session can push first). It
  says it outright: "The ref is the truth, and a message is a courtesy".
  It computes a failure's key from the engine's gate output, which Shuyi
  Crew may not parse (`AGENTS.md` rule 4). This ticket builds the
  project-agnostic half in Shuyi Crew, keyed by the name of the failing
  check, and runs it on this repository first ("bootstrapped").
- **3730** (open) plans a journal `fix` event addressed to "every live
  run". This ticket's claims are what that event will carry. A claim
  still open when a run starts reaches that run too. The
  either-order clause is below.

The class (`AGENTS.md` rule 14): every request for a fix that goes to a
session chosen by who broke `main`, and every coordination fact that
lives only in a message. Today, a session that starts after the message
never sees it. Each fix in Scope names the guard that fails when the
class comes back.

## Nick input

None. His decisions above are recorded here: a landed session stays
done, the fix goes forward, and the second pull request of an agreed
order is a draft.

## Scope

**Touches:** `crates/shuyi-crew/src/fix.rs`, `crates/shuyi-crew/src/main.rs`,
`crates/shuyi-crew/src/lib.rs`, `crates/shuyi-crew/src/announce.rs`,
`crates/shuyi-crew/src/announce_cmd.rs`, `crates/shuyi-crew/src/announce_step.md`,
`crates/shuyi-crew/src/announce/tests.rs`, `crates/shuyi-crew/tests/fix.rs`,
`docs/fix.md`, `docs/live-state.md`, `.claude/skills/work-ticket/SKILL.md`,
`CHANGELOG.md`

**In:**

- **A landed session stays done** (Nick's decision 2): the announce
  step (`announce_step.md`, which `shuyi-crew announce --step` prints
  and the engine consumes from its pinned release) and `work-ticket`
  step 6 say it:
  - once its item has landed and its `[shuyi-landed]` lines are sent,
    a session takes no new work from a peer: no fix, no new ticket, no
    new branch. Only the user gives it new work;
  - a peer's request then gets one line and nothing more, `[shuyi-reply]
    <item>: done, merged <sha>; I take no new work: run shuyi-crew fix
    who <check>, and claim it in a fresh session if nobody has`;
  - a promise it made that still needed work after its own landing is
    given to whoever owns the fix. It never brings the session back.
- **One owner per failing check, found by every later session**: a
  `shuyi-crew fix` command, after engine#3755 with the key taken from
  the caller:
  - `fix claim <check> --seen <sha> --why <text> [--pr <n>]`: `<check>`
    is the failing check's own name, as CI or the test runner prints it
    (`shuyi-crew::hook
    the_plugin_ships_the_conduct_skill_as_it_is_and_its_version_is_the_crates`).
    The key is the name normalised (spaces collapsed, trimmed), hashed to
    12 hex digits, with a readable prefix of the name. The claim is a ref,
    `refs/shuyi-crew/fixes/<key>`, pushed to `origin` when the clone has
    one and kept local when it has none, as `docs/ids.md` does for
    reservations. It points at a commit reachable from no branch, whose
    message holds the check's name, the owner's branch, its pull
    request, the `main` commit the failure was seen on and the why.
    Pushing a new ref is atomic, so the first claim wins. A claim
    already held exits 3 (`taken`), naming the owner. A claim from a
    branch whose pull request has merged is refused: that branch is
    done, so the fix needs a new one;
  - `fix who [<check>]`: the owner, its branch, pull request, the commit
    it was seen on and its age, or `nobody`; with no check, every open
    claim. `--json` with a schema;
  - `fix release <check> (--landed <sha> | --gave-up)`: the owner's end.
    `--landed` deletes the ref once `<sha>` is on `origin/main`;
  - `fix wait <check> [--interval <secs>] [--timeout <secs>]`: returns
    when the claim is released, when its fix's commit is on
    `origin/main`, or when it goes stale. It is written to run in the
    background, and its exit wakes the session, as 0076's
    `wait-landed` does. It prints the next step (`git merge
    origin/main`, or `claim it: the owner gave up`);
  - **stale**: a claim whose branch has no open pull request and hasn't
    been pushed for 2 hours, or whose pull request closed unmerged, is
    stale. `who` and `wait` say so, and `claim` takes it over with a
    push leased on the old claim's commit (`--force-with-lease`), so of
    two takers one wins.
  - No network call runs under the store's lock (0059's rule).
- **Sessions that start later learn of a claim without a message**
  (defect 1):
  - `announce` reads the open claims (`fix who`'s answer). Its text and
    `--json` print each one, and the starting session's message gains
    no line for them: the claim is fact, not a peer's text. A session
    that starts after the claim learns it at its own announce, so it
    asks no one and suggests nothing;
  - the claim's owner answers every `[shuyi-intent]` it receives while
    its claim is open, whatever the files, in one line: `[shuyi-fix]
    <owner item> fixing <check> on main since <sha> (#<pr>): your push
    fails it until #<pr> lands; don't fix or suggest it; fix wait
    <check>`. The claim is the truth and this line is a courtesy: a
    session that never gets the line still finds the claim.
- **A red check is claimed or waited on, never asked of a person or a
  peer** (`work-ticket` steps 4 and 6, and the announce step): before
  writing, suggesting or asking for a fix of a check that fails on
  `main` too, a session runs `fix who <check>`. If someone owns it, the
  session makes its pull request a draft with `Waits on: #<pr> (fixes:
  <check>)`, runs `fix wait` in the background, and suggests no session
  to fix it. If nobody owns it, it claims the fix for a fresh session
  (its own ticket, its branch from the current `origin/main`) or fixes
  it on that branch itself when the fix is its own next step. It never
  asks the session whose pull request broke `main`.
  Step 6's "(or must write the fix)" goes.
- **An agreement names its order, and the pull request that lands
  second is a draft** (Nick's decision 3), in the announce step and
  `work-ticket` step 3:
  - a **me too** names who lands second, using the existing default
    owner (the session further along; a tie goes to the lower id). An
    agreement such as "whichever lands second does X" is refused, and a
    session that receives one answers with the order;
  - the session that lands second, when it has work to do once the
    first lands (copy a file, regenerate one, adapt to a signature),
    opens its pull request as a draft (`gh pr create --draft`) with
    `Waits on: #N (builds-on)` and subscribes as 0076 says. On
    `[shuyi-landed]` it runs `git merge origin/main` and the checks,
    pushes, then `gh pr ready`. Nick merges whatever is green and never
    picks an order;
  - an agreement that leaves neither side work after the other lands
    makes no draft. Nick's 2026-12-15 rule, "if the CI is green, I merge
    what I want", holds for every other pair.
- **0053's exception is amended in this ticket's PR.** "An `agree`'s
  implied `builds-on` wait makes no draft" becomes: an agreement that
  leaves the non-owner work after the owner lands makes the
  non-owner's pull request a draft, as this ticket's announce step
  says. One that leaves no such work makes none.
- **Docs:** `docs/fix.md` (the commands, the refs, staleness, the
  bootstrapping in this repository), and the refs' row in
  `docs/live-state.md`.
- **Either order with 3730:** if 3730 is done, add a `fix { key, check,
  owner, state }` event for each claim and release of `shuyi-crew fix`,
  addressed to every live run and to every run that starts while the
  claim is open. If not, nothing to do: 3730's clause for engine#3755
  names this ticket's claims as its source.

**Out (do not do):**

- Computing a key from a project's own output (the engine's gate
  output, a test runner's text): `AGENTS.md` rule 4. The caller names
  the check. A project command that computes keys is a later ticket if
  two sessions ever name one failure differently.
- The engine's `cargo xtask fix` (engine#3755) and its gates' summary
  line. Once this ships, the engine may consume `shuyi-crew fix` from
  its pinned release, as it did `announce` (0066). That is a request
  filed in the engine, not done here.
- An app setting (auto-archive after a merge): Nick keeps it off.
- The guard for the class behind this `main` failure: a check that
  compares two files two pull requests can each change, which two green
  pull requests break together (engine#3906's class). 0083 (#92) copied
  the file again and guards only that instance; the class is 0085's.
- Merging or marking a pull request ready for the user: `land` and
  0053 do that.

## Implementation steps

A suggested plan; say where order matters and why.

1. `fix.rs`: the key, the claim commit's message (written and read
   back), and the staleness rule, pure and unit-tested. Then the ref
   I/O, reusing `refs.rs` and `ids.rs`'s push-if-absent and leased
   rewrite.
2. The `fix` subcommands in `main.rs`, their `--json` and schema, the
   refusal exits (`taken` is 3, as every refusal is).
3. `announce`: read the open claims outside the lock, print them in
   text and JSON, and test that a session announcing after the claim
   gets it.
4. The prose: `announce_step.md`, `work-ticket` steps 3, 4 and 6, and
   0053's amended line. Write it after the commands so it names them as
   they shipped.
5. `docs/fix.md`, `docs/live-state.md`, `CHANGELOG.md`.

## Acceptance criteria

- [x] `fix claim` from two worktrees on one check: one wins, the other
      exits 3 naming the winner's branch and pull request.
- [x] `fix claim` from a branch whose pull request has merged is
      refused, naming the merge and saying to claim from a new branch.
- [x] `fix who` with no check lists every open claim; with a check, the
      owner or `nobody`; a stale claim says `stale` and why.
- [x] A stale claim is taken over with a leased push; of two takers one
      wins, and a renewal that lands first makes the takeover fail.
- [x] `fix wait` returns on release, on the fix's commit reaching
      `origin/main`, and on staleness, each with its next step; exit 0
      only when the fix landed.
- [x] `fix release --landed <sha>` refuses a `<sha>` not on
      `origin/main`.
- [x] `announce` run by a session that starts after a claim lists that
      claim in its text and `--json`. This is the guard for defect 1.
- [x] `announce --step` prints the landed-session rule, the claim-first
      rule for a red check, and the agreed-order draft rule. A test
      pins each by its command and message shape, so a step that drops
      one fails. This is the guard for defect 2 and the draft rule.
- [x] `work-ticket` steps 3, 4 and 6 follow the step: step 6 no longer
      says "(or must write the fix)", and step 4 runs `fix who` before
      it writes or asks for anything.
- [x] 0053's exception reads as Scope says.
- [x] No network call runs under the store's lock.
- [x] Works in a clone without a remote (local refs), as reservations do.
- [x] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- Unit: the key (normalisation, two spellings of one check give one
  key), the claim message's round trip, staleness at its edges.
- Integration (`tests/fix.rs`, a bare `origin` and two clones):
  claim-race, taken, refused from a merged branch, takeover-race,
  release, wait's three exits.
- `announce/tests.rs`: a late session sees an open claim; the step
  text's three rules.

**Estimated size:** about 900 lines, two thirds of them tests and docs.

## Completion notes

`shuyi-crew fix claim|who|release|wait` gives a check that fails on
`main` one owner: the ref `refs/shuyi-crew/fixes/<key>`, on `origin` or
local in a clone with no remote, keyed by the check's name as the caller
gives it (`crates/shuyi-crew/src/fix.rs`: the key, the claim's message
written and read back, the staleness rule, the leased ref I/O and the
wait's loop, all unit-tested). `announce` prints the claims in its text
and its JSON (`fixes`); its message gains no line for them. The announce
step now says a landed session takes no new work, a red check is
claimed or waited on and never asked of the session that broke `main`,
and an agreement names its order, the second's pull request a draft
when it has work left once the first lands. `work-ticket` steps 3, 4 and
6 follow it; step 6's "(or must write the fix)" is gone. Docs:
`docs/fix.md`, a refs table in `docs/live-state.md`, `fixes` in
`docs/announce.md`, `docs/schemas/fix-who.v1.json`.

Choices a reader wouldn't expect:

- The commands are in a new binary module, `fix_cmd.rs`: reading a pull
  request's state runs the project's `land.pr_state` (a binary-side
  `ProjectCommand`), else `gh pr list --head <branch>` when `origin` is
  on GitHub. For `fix`, `land.pr_state` may also print `none` (no pull
  request); a failure leaves the state unknown and the claim open.
- `fix wait` exits 0 when the fix landed, **5** when nobody fixes it any
  more (stale, given up, or never claimed: claim it), 4 at `--timeout`,
  1 after three failed looks. Exit 3 is kept for refusals.
- `release --gave-up` keeps the ref, its commit marked `Gave-up: yes`,
  rather than deleting it, so `wait` tells a give-up (exit 5) from a
  landing (the ref deleted after it was seen held, exit 0).
- A claim whose pull request merged, or whose branch's tip is on `main`
  past the commit it was seen on, stands **landed**, and the next
  `claim` takes it over at once, as it does a stale one.
- 0053's exception was already amended as Scope says by the pull request
  that wrote this ticket (#91); this one changes nothing there.
- 3730 is still open: no journal `fix` event (its clause names these
  claims as its source).

Coordinated: told 0080 (`local_e54578e9-f63a-458e-85a7-cc0f4d483ea8`) and 0085 (`local_7ed260da-88a6-400d-9a5a-5c8403b24667`) before the first edit
Coordinated: 0080 (CHANGELOG.md, adjacent bullets: 0080 lands first, 0084 second; no draft, nothing left after it lands)
Coordinated: 0085 (docs/live-state.md, separate sections: 0085 lands first, 0084 second; no draft, nothing left after it lands)

Guard: `a_session_announcing_after_a_claim_lists_it_in_its_text_and_json`
(defect 1) and `the_step_keeps_a_landed_session_done_a_red_check_claimed_and_the_second_a_draft`
(defect 2 and the draft rule), with
`of_two_claims_one_wins_and_the_other_is_taken_naming_the_winner` and
`a_claim_from_a_branch_whose_pull_request_merged_is_refused`.

Follow-ups: none (the engine consuming `shuyi-crew fix` from its pinned
release is a request for Shuyi Engine to ticket, as Out says).
