---
id: "0298"
title: "The release rules hold by themselves: no feature merges while a patch release is open, a change has its changelog entry, and a release closes with no ticket left on it"
type: bug
milestone: "0.4.2"
model: opus-5.6 / gpt-6.1-sol
effort: medium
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

It is this repository's own rule, so it lives in `xtask`, not in Shuyi Crew
(`AGENTS.md` rule 4). 0.4.1's own hold stays as 0292 has it.

**Beside 0271 (#253)**, which moves most of `ticket_lint.rs`: no blocker, as
the checks here sit in modules of their own. Whichever lands second merges.

**Ready on landing:** nothing has to come before it.

## Nick input

None.

## Scope

**Touches:** `xtask/src/tickets/ready.rs`, `xtask/src/tickets/hold.rs`, `xtask/src/tickets.rs`, `xtask/src/changelog.rs`, `xtask/src/main.rs`, `xtask/tests/release_rules.rs`, `tickets/README.md`, `docs/releasing.md`, `.claude/skills/work-ticket/SKILL.md`, `xtask/tests/skills.rs`

**In:**
- **The hold.** `cargo xtask tickets pr-ready` answers `pending: held until
  <version> is out` for a pull request that finishes a ticket whose kind is a
  feature, while the base's tip has an open ticket with `release:` naming a
  patch. The finished ticket is read from what the pull request changes under
  `tickets/`, not from the branch's name. `land` and every line of a verdict
  already go by that answer.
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
- Any of it in `shuyi-crew`: 0272 and 0273 are what a project can ask for.
- Nick's own installed Studio after a release.

## Implementation steps

1. The hold first: it is worth landing alone if the rest takes longer
   (`tickets/README.md`, *Splitting*).
2. The two checks of the `--base` pass.
3. Run them over the last 30 merged pull requests, and say in the notes what
   they would have stopped.

## Acceptance criteria

- [ ] **With nobody making a draft or knowing of a release**, a green feature
      is `pending` while a patch's ticket is open, and `ready` once that
      ticket is done (a test); a fix is never held; a minor's open ticket
      holds nothing.
- [ ] When the tickets of the base can't be read, the answer is `pending`,
      never `ready`.
- [ ] A finished ticket that changes the program with no entry fails; with the
      entry, or the `Changelog: none` line, it passes.
- [ ] Closing a release with a ticket left on it fails and names the ticket.
- [ ] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- Those named, in `xtask/tests/release_rules.rs`.

**Guard (planned):** the first.

**Estimated size:** small to medium.

## Completion notes

*(Filled in by the session that completes the ticket: what was done,
the choices a reader wouldn't expect (an interface or a format that
differs from what Scope names, a split), notes for Nick, and always a `Follow-ups:` line naming the
tickets it leaves, each already written and each item starting with its
id, or saying `Follow-ups: none`. A `bug` adds a `Guard:`
line: what now fails if the problem comes back, or `Guard: none, <why>`.
A criterion that wasn't done stays unticked, `- [ ] ~~…~~ (not done:
moved to NNNN)` or `(not done: dropped, <why>)`.)*
