---
id: "0132"
title: "This repository's shuyi-crew.ron opts in to land.merge, so `shuyi-crew land` checks and merges each green pull request of a course item once follow-ups join the course, with a plain merge and never GitHub's auto-merge, and the skills and notes stop saying Nick merges each one"
type: feature
milestone: "0.4.0"
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: done
blocked_by: ["0131", "0055"]
nick_input: setup
completed: 2026-12-27
---

# 0132 — This repository's green PRs merge themselves

## Context

Nick, 2026-12-19 (quoted in full in 0131): "this shouldn't be necessary
anymore, as long as follow ups are automatically added to the course I
want this to change to the agent will merge (though this should be an
opt-in setting on our distributable, default off)".

0131 adds the opt-in, `land.merge`, off by default. This ticket turns it
on for this repository only, and only once 0055 has landed: Nick's
condition is that a worker's follow-ups join the running course on
their own, since closing them out is why he merges each pull request
today. So 0055 is a blocker, not a sentence: until it lands, Nick still
merges.

**A plain merge by `land`, not GitHub's auto-merge.** Nick,
2026-12-20, on the first draft's `gh pr merge {branch} --squash
--auto`: "I didn't ask for auto-merge (a toggle in GH to merge after
green CI) I asked for the agent to decide it's mergeable, and issue a
command to merge, it's not the same". So this repository's `land`
decides (0131's `land.pr_state` and `land.pr_ready`) and then runs
`gh pr merge {branch} --squash`, with no `--auto`.

**Only for tickets run through Shuyi Crew.** Nick, the same day: "I
only want this on for the tickets run thru shuyi crew not ALL my
projects". The opt-in is one field in this repository's
`shuyi-crew.ron`; the merge is issued only by `shuyi-crew land`, for
an item of a journaled run (0131). Nothing account-wide, nothing in
another project, and no blanket permission for `gh pr merge`.

**The harness's own check.** On 2026-12-20 the worker of 0124, in
Claude Code's auto mode, ran `gh pr merge` for pull request #121 and
the harness's own permission check refused it; Nick merged by hand.
That was an agent running `gh pr merge` itself. Whether the same check
lets `shuyi-crew land` run its opted-in merge (a child process of
`land`, which the user's project file asked for) is not known: this
ticket's worker finds out first (Scope). Only if it does not, Nick is
asked for the narrowest rule (Nick input). An agent never edits a
permission setting.

The opt-in is Nick's standing approval for the merge, set once in the
project file (0131's Context): this ticket's pull request changes
`shuyi-crew.ron`, so `land` never merges it, and Nick merges it himself,
which is the moment the approval is given.

## Nick input

Nick decided the opt-in on 2026-12-19; he merges this ticket's pull
request himself, as `land` refuses to merge a change to
`shuyi-crew.ron`.

**Setup:** only if the worker's check (Scope, *The harness's check*)
shows that Claude Code's auto mode refuses the merge `shuyi-crew land`
runs. Then the worker asks Nick, in its own session, to add one allow
rule, and gives him the exact line. The rule:
- goes in this repository's own Claude Code settings file
  (`.claude/settings.json` here), never in Nick's user settings, so it
  holds for this project alone;
- names `shuyi-crew land` (the command an agent runs), never `gh pr
  merge`: an agent's own `gh pr merge` stays refused;
- is Nick's to add, by his own hand. No agent edits a permission
  setting, proposes the edit as a commit or includes it in this
  ticket's pull request.
If the check shows `land`'s merge runs, there is no setup, and the
completion notes say so with what was observed.

## Scope

**Touches:** `shuyi-crew.ron`, `xtask/src/tickets.rs`, `docs/shuyi-crew-ron.md`, `.claude/skills/work-ticket/SKILL.md`, `AGENTS.md`

**In:**
- `shuyi-crew.ron`: `land.merge: Some("gh pr merge {branch}
  --squash --match-head-commit {head}")`, with no `--auto` (`{head}`, the
  commit `land` judged, came with 0131); a `land.pr_state` that prints 0131's
  one word (`open`, `draft`, `merged`, `closed`) for the branch's pull
  request; and a `land.pr_ready` that prints 0131's `ready`, `pending`
  or `not-ready` with its reason. The last two go through `cargo xtask
  tickets`, which maps `gh`'s own output; each field has a comment
  naming 0131, this ticket and Nick's two decisions.
- **What `ready` means here** (`land.pr_ready`): every check of the
  pull request has ended and passed; GitHub calls it mergeable (no
  conflict with `main`); it is not a draft; and its review is handled
  by `AGENTS.md` rule 10: a pull request that rule gives a CodeRabbit
  review has had its one review and the worker's answer to it, and one
  the rule gives none needs none. A check still running is `pending`;
  a failed check, a conflict or an open review is `not-ready` with
  which. A sign-off ticket is 0131's own hold and never reaches this.
- **The harness's check, found out first**, with nothing merged. In
  a temp clone with a fixture profile whose `land.merge` is `gh pr
  merge` of a pull request number that doesn't exist, the worker runs
  `shuyi-crew land` in auto mode: if the harness lets the merge
  command run, the host answers that there is no such pull request;
  if not, the harness's refusal is what comes back. It also reads
  Claude Code's docs on the day for how auto mode treats a command
  started by another command. It records what it saw. If `land`'s
  merge runs: nothing more. If not: *Nick input*'s setup, and the
  opt-in works only once Nick has added the rule; the completion
  notes and `docs/shuyi-crew-ron.md` say so, with the exact line.
- `docs/shuyi-crew-ron.md`, *This repository's own profile*: it merges
  its own green pull requests, and why.
- The `work-ticket` skill and `AGENTS.md`: where they say Nick merges
  each pull request, say `land` merges a green one that is not a draft,
  that no agent runs `gh pr merge` itself, and Nick merges only what
  `land` holds (a change to `shuyi-crew.ron`,
  a sign-off ticket, a draft he readies). The draft with its `Waits on:`
  line stays the only order (ticket 0114).

**Amended (Nick, 2026-12-27, before he merged it: "this is as long as all
feedback has been addressed etc right? not just green on CI but green on
the design if it needs me?", then "Add both fixes"):**
- **A change to how Studio looks always waits for Nick's yes**, even when
  its ticket's writer forgot `nick_input: sign-off`: told from the files the
  pull request changes, in `xtask`, never from the ticket's prose.
- **Feedback outside the review threads holds the merge:** `pr-ready` isn't
  `ready` while a person's review asks for changes, or a person's comment
  in the conversation or in a review's body is unanswered. Nick's account
  posts for the agents too, so his comments are told from theirs, or held.
  A bot's notice holds nothing; an answer that can't be read is no `ready`.

**Out (do not do):**
- GitHub's auto-merge toggle: `--auto`, or turning on "Allow
  auto-merge" in the repository's settings.
- Any edit by an agent to a Claude Code settings file, here or in
  Nick's user settings; any rule that allows `gh pr merge`; any rule
  outside this repository.
- `land.merge` itself: 0131. Review levels: 0054.
- Shuyi Engine's profile.

## Implementation steps

1. The harness's check: first, because its answer decides whether
   Nick has a setup step, and he should hear of it early.
2. The three fields in `shuyi-crew.ron`, and the `pr_state` and
   `pr_ready` commands.
3. The docs and skill lines.

## Acceptance criteria

- [x] `shuyi-crew check` accepts this repository's `shuyi-crew.ron`
      with `land.merge`, `land.pr_state` and `land.pr_ready`.
- [x] This repository's `land.merge` holds no `--auto` (a test reads
      the root `shuyi-crew.ron`).
- [x] The `pr_state` command prints `open`, `draft`, `merged` or
      `closed` for a pull request in each state (a test with a stand-in
      for `gh`).
- [x] The `pr_ready` command prints `ready` only with every check
      passed, no conflict, not a draft and the review handled;
      `pending` with a check running; `not-ready` naming a failed
      check, a conflict, or an open review (a test each, with a
      stand-in for `gh`).
- [x] The completion notes say what the harness's check showed, with
      the date and what was run or read; if a rule is needed, the
      notes and `docs/shuyi-crew-ron.md` give the exact line, it names
      `shuyi-crew land`, and the pull request's diff touches no
      Claude Code settings file.
- [x] No skill or `AGENTS.md` line still says Nick merges every pull
      request.
- [x] A branch that changes a file Studio draws with fails the ticket lint
      while its ticket isn't `sign-off`, and `graph` tells `land` of a
      sign-off the branch wrote (a test each, the forgotten one included).
- [x] `pr_ready` is `not-ready` with changes requested by a person, and
      with a person's comment or review text unanswered; a bot's notice
      holds nothing, and an answer that can't be read is no `ready` (a test
      each).
- [x] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- `check` on the root `shuyi-crew.ron` (the existing profile test).
- The `pr_state` and `pr_ready` commands' mapping, with a stand-in
  for `gh`.
- The root profile's `land.merge` without `--auto`.

## Completion notes

This repository names `land.merge`, so `shuyi-crew land` merges a run's
pull request once it is open, no draft, green and its review is handled.
What it never merges was built and tested by 0131 (`tests/land.rs`: a
draft, a sign-off item before Nick's yes, a change to `shuyi-crew.ron`, an
item of no run).

**The harness's check, 2026-12-27.** In a repository made for the test,
whose `origin` is a bare folder, `shuyi-crew land` was run by a sub-agent
in Claude Code's auto mode with this repository's own `land.merge`. The
harness let it run: `gh pr merge a --squash --match-head-commit <sha>`
started and `gh` answered "none of the git remotes configured for this
repository point to a known GitHub host". So no setup is asked of Nick.
Claude Code's docs that day (`permission-modes`, `auto-mode-config`): the
classifier judges the command an agent runs, with the session around it;
what they say of a command started by another is nothing; "merging a pull
request no human has approved" is blocked by default; and a narrow
`permissions.allow` rule is settled before the classifier. **Unseen:** a
`land` in auto mode whose pull request is a real one. If that is ever
refused, the line Nick adds is in `docs/shuyi-crew-ron.md`, *This
repository's own profile*: `"Bash(shuyi-crew land *)"`.

Choices a reader wouldn't expect:

- `pr-state` and `pr-ready` existed (0134, 0185). `pr-state` now says
  `draft`, which `land` needs to leave one alone.
- `pr-ready` counts the shipping code of rule 10 itself
  (`xtask/src/tickets/shipping.rs`), and says `not-ready` for a green
  change big enough for a `CodeRabbit` review nobody asked for. An asked
  review not delivered yet is `pending`, as before; one refused at the
  hourly limit holds nothing.
- `land/`, split from `land.rs` by 0131, counts as code that writes git
  state; `AGENTS.md` rule 10 says so now.
- `land` asks `land.pr_ready` last, after it looked at the branch on
  `origin`, so a comment is seen until about a second before the merge.
  GitHub takes no condition on comments, so that second stays open.
- No changelog entry: only this repository changes, but for that order.
- **The looks rule has no way out for a refactor**: Nick is shown it, and
  his yes ends it. `studio/`'s files count unless listed as drawing nothing
  (`xtask/src/looks.rs`), so a new one holds. The lint makes the ticket say
  `sign-off`; `land` holds as it did.
- `tickets graph` lists a sign-off ticket its branch has finished: without
  that, `land` read `main`'s copy, where the writer had forgotten it.
- **Nick's comments and the agents' are told apart by a mark** that agents
  leave (`xtask/src/tickets/feedback.rs`), as GitHub gives no difference.
  Without it a comment is a person's, so a mistake holds.
- Not covered: words the pane takes from `shuyi-crew`'s own answers, and
  the texts of the conduct skill; what CodeRabbit writes in its review's
  body beside its threads; a person's thread that somebody resolved without
  doing what it asks.

For Nick: merging this pull request turns it on. The next item's `land`
after that merges its own.

Coordinated: told 0152 (`a08c4ee4a08a22583`) before the first edit
Coordinated: 0242 only waits, not told
Coordinated: 0243 only waits, not told

Follow-ups: none
