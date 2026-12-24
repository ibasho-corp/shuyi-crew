---
id: "0164"
title: "Nick's versioning rule is enforced: a ticket names its kind of change (fix, feature or breaking), a release ticket waits only on tickets of its kind, and 0.3.1, the first patch, gets its release ticket"
type: infra
change: fix
milestone: "0.3.1"
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: done
blocked_by: []
nick_input: none
completed: 2026-12-24
---

# 0164 — A release collects only its kind of change

## Context

Nick, 2026-12-20, standing rule, verbatim: "I want that to be a
standing rule - polish & fixes = patch, features = minor, breaking =
major (though we won't touch major until I decide we're 1.0)". He said
it when the 0.3.0 course had grown about 20 polish and fix tickets that
are not blockers of the release ticket 0073: "polish and fixes can join
a patch release".

0.3.0 is out since (0073, done), and the pull request that added this
ticket moved every open ticket off it by hand: fixes, polish and process
work to `"0.3.1"`, features to `"0.4.0"`. Nothing keeps it so.
`milestone` is a free string (`"0.3.1"`, `"Engine: studio"`, `Later`), a
release ticket's `blocked_by` is the only thing that says what the
release waits on, and nothing checks that it waits on its own kind. A
fix added to a course lands in the running release by default, which is
how the 0.3.0 course grew.

`AGENTS.md` rule 14 and 0135 hold the principle: a rule Nick gives in
chat lives in the repository with a guard, and a sentence is no guard.
This ticket is that for versioning. It writes no rule into 0135's table
(0135 is open and amended by nobody here); when 0135 lands, its
completion notes add this as a ninth rule with this ticket's guard.

**The design.**

- **`change:`**, a new optional frontmatter field naming the kind of
  change the ticket makes: `fix` (a bug, a polish, a doc or a process
  fix: anything that ships in a patch), `feature` (new behaviour, a new
  command, a new option: a minor) or `breaking` (a removed or changed
  interface a user relies on: a major). When absent it is derived from
  `type`: `bug` is `fix`, everything else `feature`. A ticket whose
  type is `feature` but that only polishes says `change: fix`. The
  writer of the ticket chooses; `write-ticket` says how.
- **`release:`**, a new optional field on a release ticket, the version
  it publishes (`release: "0.3.1"`).
- **The lint** (`cargo xtask ticket-lint`, every ticket in `open/`):
  1. a ticket's `milestone` that is a version `X.Y.Z` agrees with its
     `change`: `fix` needs `Z` above 0, `feature` needs `Z` equal to 0
     and `Y` above 0 while the version is 0.x; a milestone that is not
     a version (`Engine: studio`, `Later`) is not read;
  2. a ticket with `change: breaking` has no version milestone, and no
     release ticket names a major (`X` above 0), until the lint's one
     constant `ONE_POINT_ZERO_DECLARED` is `true`, which changes only
     in a PR that cites Nick's decision of 1.0 in `docs/decisions.md`;
  3. a release ticket's `blocked_by` holds only tickets whose
     `milestone` is its `release` and whose `change` fits: a patch
     (`Z` above 0) waits only on `fix`; a minor waits on no `fix` and
     no `breaking`. Each failure names both tickets and says which
     release the blocker belongs in.
- **Where the rule is written**: `AGENTS.md`, one rule next to the
  ticket rules (the three kinds and who decides 1.0); `tickets/README.md`
  (*Frontmatter*, `change` and `release`, and a *Releases* paragraph);
  `tickets/TEMPLATE.md` (the two fields, `change` commented);
  `write-ticket` step 3 (choose `change`, and a fix or polish found
  during a course takes the next patch's milestone, never the running
  minor's); the `conduct` skill (a course scoped to a release takes the
  tickets of that release's kind and puts a polish or fix it finds
  under the next patch release instead of into the running course
  unless it blocks the release); `docs/releasing.md` (which release
  takes which kind). `xtask/tests/skills.rs` requires the sentence in
  the three skills and `AGENTS.md`, as 0114's tests do.

Builds on 0073 (the 0.3.0 release, done), 0060 (the release steps), 0114 (the
test that keeps skill text) and 0135 (the principle).

## Nick input

None.

## Scope

**Touches:** `AGENTS.md`, `tickets/README.md`, `tickets/TEMPLATE.md`, `docs/releasing.md`, `.claude/skills/write-ticket/SKILL.md`, `studio/skills/conduct/SKILL.md`, `xtask/src/ticket_lint.rs`, `xtask/src/main.rs`, `xtask/tests/ticket_lint.rs`, `xtask/tests/fixtures/`, `xtask/tests/skills.rs`, `tickets/open/`

**In:**
- The two fields and the three lint checks above, each with its
  message. The lint reads `change` and `release` from the frontmatter
  as it reads the others; `FIELDS` keeps the ten every ticket has, the
  two are optional and checked against their lists.
- The words in the files above, and the required phrases in
  `xtask/tests/skills.rs`.
- **The open tickets pass.** The milestones are set already (Context).
  Each open ticket in `"0.3.1"` whose `type` isn't `bug` gets `change:
  fix`, or moves to the next minor if it is a feature after all. The
  worker decides each case the lint names and lists them in the
  completion notes. No ticket in `done/` changes.
- `tickets/TEMPLATE.md`'s milestone, still `"0.3.0"`, names no released
  version.
- **The 0.3.1 release ticket**, written with `write-ticket` in this PR
  as a copy of 0073's shape and 0060's steps: `type: infra`,
  `milestone: "0.3.1"`, `release: "0.3.1"`, `blocked_by` the 0.3.1
  tickets that change a published crate or the shipped Studio, and the
  process-only fixes outside its list as 0073's Context does for its
  own. Its id is a real one, named
  here in the completion notes' `Follow-ups:` line.

**Out (do not do):**
- Computing the next version, bumping `Cargo.toml` or writing a
  changelog entry: the release tickets and `docs/releasing.md` do.
- Any major release, a 1.0 plan, or deciding what 1.0 means: Nick's.
- A change of `type` or of the ticket's lifecycle.
- A lint that reads a ticket's prose to guess its kind.
- Rewriting a ticket in `done/`, or 0135's text.

**Estimated size:** about 200 lines (code 60, tests and fixtures 80,
docs and skills 60), plus the `change:` lines and the 0.3.1 ticket.

## Implementation steps

1. The lint: parse the two fields, the three checks, their messages,
   fixtures and tests (a fix in a minor, a feature in a patch, a
   breaking with a version, a major release, a minor release waiting on
   a fix, a patch release waiting on a feature; each passing twin).
2. Run the lint on the open tickets and set `change:` until it passes.
   This step must follow step 1, since the lint is what finds them.
3. The 0.3.1 release ticket.
4. The words and the skills' required phrases.

## Acceptance criteria

- [x] `cargo xtask ticket-lint` fails, naming the ticket(s) and the
      expected release, for: a `fix` with a minor milestone, a `feature`
      with a patch milestone, a `breaking` ticket with a version
      milestone, a release ticket for a major, a minor release ticket
      that waits on a `fix`, and a patch release ticket that waits on a
      `feature` (a test with a fixture each), and passes each corrected
      twin.
- [x] While `ONE_POINT_ZERO_DECLARED` is `false` a test shows a `1.0.0`
      release ticket is refused; a test pins the constant's comment to
      `docs/decisions.md`.
- [x] `change` absent derives from `type` (a `bug` is `fix`, others
      `feature`), and the README says so.
- [x] Every open ticket passes the new checks, none names a released
      version, and the 0.3.1 release ticket exists with a real id and
      waits on fixes only.
- [x] `AGENTS.md`, `tickets/README.md`, `tickets/TEMPLATE.md`,
      `docs/releasing.md`, `write-ticket` and `conduct` say the rule;
      `xtask/tests/skills.rs` fails, naming the file, the phrase and
      0164, when the sentence is removed from `AGENTS.md`, `write-ticket`
      or `conduct`.
- [x] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- The lint: each failure and each corrected twin above, and the derived
  default of `change`.
- `xtask/tests/skills.rs`: the required phrases, with a removed phrase
  named with its file and 0164.

## Completion notes

The lint has the two fields and the three checks
(`check_release_kinds` in `xtask/src/ticket_lint.rs`), a fixture per
failure and one folder, `release-kinds`, with the corrected twins. The
rule is in the six files the Scope names. `xtask/src/main.rs` needed no
change.

- **Given `change: fix`** (each in 0.3.1, its type not `bug`): 0140 and
  0162 (checks of what 0.3.0 shipped; parked below), 0149, 0150 and 0187 (how this
  repository works), 0172 (0122's compaction point, finished for the
  other two harnesses), and this ticket.
- **Moved to 0.4.0**: 0147. It adds a new optional command to
  `shuyi-crew.ron`, a new option, so it is a feature.
- **The template's milestone is `Later`**, with a comment saying which
  version to choose: a version there goes stale at each release, as
  `"0.3.0"` did.
- **A fix a minor can't ship without** says `change: feature`
  (`tickets/README.md`, *Releases*): the lint refuses a `fix` in a
  minor's `blocked_by`, and Scope has the conductor keep one that blocks
  the release.
- **0.3.1's release ticket is 0210.**
- **Added scope: the Claude desktop app comes first.** Asked on
  2026-12-23 whether 0140 and 0162, which each need Nick's own setup,
  should move to the next patch, he answered: "ya prolly we can just
  focus hella on claude desktop for rn and drop support for these for the
  most part ok". So 0133, 0140, 0162 and 0172 are parked, with the
  milestone `Later`, and 0210 waits on none of them. 0172 is finished and
  not landed, on its branch, which its ticket names. `AGENTS.md` rule 3
  says the rule, with a phrase guard. No Codex or Grok Build code is
  removed.
- **What asked for either program:** the template and `write-ticket`
  don't. Of the 0.3.1 tickets, only 0134 names them, in a step that lets
  their row stay `ToVerify`, so nothing there was relaxed.
- **Its changelog entry is `changelog/0164.md`**, which 0206 collects at
  the release.
- **For 0135**, done since and so not edited: this is a rule Nick gave in
  chat, guarded by the lint and the phrase tests.

Guard: the lint's fixtures in `xtask/tests/ticket_lint.rs` and
`a_rule_of_0164_removed_is_named_with_its_file_and_the_ticket`.

Coordinated: told 0149 and 0198 before the first edit; 0150, 0154, 0172,
0179, 0199, 0201 and 0202 waiting, not messaged (0205).
Coordinated: 0149 (`xtask/src/main.rs`, its usage text only; not edited
here, no order).

Follow-ups: 0210 (the 0.3.1 release).
