---
id: "0298"
title: "The release rules hold by themselves: no feature merges while a patch release is open, a change has its changelog entry, and a release closes with no ticket left on it"
type: bug
milestone: "0.4.2"
model: opus-5.6 / gpt-6.1-sol
effort: high
status: todo
blocked_by: []
nick_input: none
completed:
---

# 0298 — The release rules hold by themselves

## Context

**Third of 0296 to 0304 by harm to Nick:** a feature in a patch release breaks
his rule of 2026-12-20 (ticket 0164), and can't be taken back once published.

**Why code.** Nick, 2026-12-31, on a step that lived only in a skill and was
forgotten three times that day: "stop adding this shit to memory add it as a
deterministic hook or mod". An audit of every such step that day found this one
(`AGENTS.md` rule 2, ticket 0135).

**What exists.** The ticket lint holds a ticket's milestone to its kind, and a
release's `blocked_by` to its tickets. What *merges* is held by nobody:

- For 0.4.1 (0292) the two finished features, #253 and #255, were made drafts
  by hand, with a `Waits on:` line in words, and 0292's step 6 lifts that by
  hand again. A feature finished meanwhile depends on its worker knowing.
- A ticket that changes the program without `changelog/<id>.md` passes the
  lint, which reads only the entries that are there. 0292's worker is told to
  look for the missing ones.
- 0292's step 7 moves the tickets left on 0.4.1 to 0.4.2 by hand.

**What is held can hold up the release** (found 2026-12-31, doing it by hand).
0281, finished and waiting as draft #255 for 0.4.1, still held its claim on the
exclusive `journal-schema` (`crates/shuyi-crew/src/store.rs`). So `step` held
0291, a blocker of 0292, "apart from 0281: both write journal-schema": 0281
waited for the release, the release for 0291, and 0291 for 0281. It was broken
by hand: 0281 `blocked_by: 0292` in the conductor's checkout alone, and its run
journaled `abandoned` (E6266), to be picked up again with `course --branch` and
`--pr`.

**Where that belongs**, read at f0201cbf. Not in the plan alone. `live_runs`
(`plan.rs`) gives a run that waits for its merge the claims its branch has in
the store, and that is right for an ordinary wait (0195): the merge is near,
and the claim keeps a second writer off. `claim` (`held_elsewhere`) and `land`
(`claims_clear`) read the same store, so a plan that looked past the claim
would start 0291 only to have its first write refused. What is wrong is that
a run held for a release keeps the claim at all.

The release rules are this repository's own, so they live in `xtask`
(`AGENTS.md` rule 4). Shuyi Crew learns only that a pull request is held, from
`land.pr_ready`, and what that does to its claims. 0.4.1's own hold stays as
0292 has it.

**Beside 0271 (#253)**, which moves most of `ticket_lint.rs`: no blocker, as
the checks here sit in modules of their own. Whichever lands second merges.

**Ready on landing:** nothing has to come before it.

## Nick input

None.

## Scope

**Touches:** `xtask/src/tickets/ready.rs`, `xtask/src/tickets/hold.rs`, `xtask/src/tickets.rs`, `xtask/src/changelog.rs`, `xtask/src/main.rs`, `xtask/tests/release_rules.rs`, `tickets/README.md`, `docs/releasing.md`, `.claude/skills/work-ticket/SKILL.md`, `xtask/tests/skills.rs`, `crates/shuyi-crew/src/ready.rs`, `crates/shuyi-crew/src/claim.rs`, `crates/shuyi-crew/src/step.rs`, `crates/shuyi-crew/src/waiting.rs`, `crates/shuyi-crew/tests/held.rs`, `docs/shuyi-crew-ron.md`, `docs/live-state.md`, `changelog/0298.md`

**In:**
- **The hold.** `cargo xtask tickets pr-ready` answers `pending: held until
  <version> is out` for a pull request that finishes a ticket whose kind is a
  feature, while the base's tip has an open ticket with `release:` naming a
  patch. The finished ticket is read from what the pull request changes under
  `tickets/`, not from the branch's name. `land` and every line of a verdict
  already go by that answer.
- **Held work holds nothing back.** That answer has the word `held` alone on
  its second line, as `settling` has today; any project's `land.pr_ready` may
  say it. It comes before a draft, a conflict or a running check. When `step`
  reads it for a run that waits for its merge with no worker at work, it
  releases the branch's claims, here and on `origin`, as for a landed run
  (`release_landed`), with its own reason in the journal. Plan, `claim` and
  `land` then agree with no rule of their own. The run stays open, with its
  branch, worktree and pull request.
- **Held work isn't offered** under `resume` while it is held, not for a
  conflict either: a worker would only take the claims back.
- **It goes on by itself** once the answer is no longer `held`: the same run,
  on the same branch. If the base has to be taken in, `step` offers it under
  `resume` as today (0212), and its worker claims again what it writes; if it
  is `ready`, it is landed as any other is (0297). Another run that has the
  resource by then goes first, by the claim check `land` already makes.
- **It lifts itself** when the release's ticket is done on the base. No draft,
  and no message.
- **So a patch's release ticket is written when the patch is to go out**, not
  months ahead: `docs/releasing.md` says that its being open is the hold.
- **The changelog entry.** The lint's `--base` pass fails a pull request that
  finishes a ticket and changes `crates/*/src/` or `studio/` (its tests and
  skills aside) with no `changelog/<id>.md`. A change no user sees says so in
  its completion notes, `Changelog: none, <why>`.
- **The leftovers.** The same pass fails a pull request that moves a release's
  ticket to `done/` while another open ticket has that version as its
  milestone, naming each.
- The line of the `work-ticket` skill that asks for the entry says only its
  form.

**Out (do not do):**
- Release branches: a patch is cut from `main`, as today.
- The release rules in `shuyi-crew`: it knows `held`, never a release or why.
  0272 and 0273 are what a project can ask for.
- The claims of a run that waits for its merge and isn't held: kept, as today.
- Nick's own installed Studio after a release.

## Implementation steps

1. The hold first: it is worth landing alone if the rest takes longer
   (`tickets/README.md`, *Splitting*).
2. `held` in Shuyi Crew, in the same pull request as the hold: the hold
   without it makes the deadlock above.
3. The two checks of the `--base` pass.
4. Run them over the last 30 merged pull requests, and say in the notes what
   they would have stopped.

## Acceptance criteria

- [ ] **With nobody making a draft or knowing of a release**, a green feature
      is `pending` while a patch's ticket is open, and `ready` once that
      ticket is done (a test); a fix is never held; a minor's open ticket
      holds nothing.
- [ ] **The case of 2026-12-31, with nobody doing anything by hand:** a
      finished feature is held for a patch release and has the claim on an
      exclusive resource; a blocker of that release writes the same resource.
      The next step starts the blocker, whose claim is granted and which
      lands. Once the release is done, the feature's own run (the same
      `start`, branch and pull request) is offered again, takes the base in
      and lands (a test on the stand-in host).
- [ ] A run that waits for its merge and isn't held keeps its claims; so does
      a held one whose worker is at work, and one whose verdict couldn't be
      read (a test each).
- [ ] A held run with a conflict isn't offered under `resume` until the hold
      lifts.
- [ ] When the tickets of the base can't be read, the answer is `pending`,
      never `ready`.
- [ ] A finished ticket that changes the program with no entry fails; with the
      entry, or the `Changelog: none` line, it passes.
- [ ] Closing a release with a ticket left on it fails and names the ticket.
- [ ] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- Those named: the release rules in `xtask/tests/release_rules.rs`, what
  `held` does in `crates/shuyi-crew/tests/held.rs`.

**Guard (planned):** the first two.

**Estimated size:** medium.

## Completion notes

*(Filled in by the session that completes the ticket: what was done,
the choices a reader wouldn't expect (an interface or a format that
differs from what Scope names, a split), notes for Nick, and always a `Follow-ups:` line naming the
tickets it leaves, each already written and each item starting with its
id, or saying `Follow-ups: none`. A `bug` adds a `Guard:`
line: what now fails if the problem comes back, or `Guard: none, <why>`.
A criterion that wasn't done stays unticked, `- [ ] ~~…~~ (not done:
moved to NNNN)` or `(not done: dropped, <why>)`.)*
