---
id: "0006"
title: "A Shuyi Crew release reaches the engine that pins it: it is tested against Shuyi Engine's main, wakes the engine's watcher, and lists which releases the engine is green on"
type: infra
milestone: First release
model: sonnet-5 / gpt-6.1-terra
effort: medium
status: done
blocked_by: []
nick_input: setup
completed: 2026-12-16
---

# 0006 — A release reaches the projects that pin Shuyi Crew

## Context

Nick decided on 2026-12-12 (Shuyi Engine's `docs/decisions.md`, *Shuyi
Crew is required to develop the engine and the game, and optional to use
the engine*): "as far as developing the engine - it is required, as far
as using the engine - optional", and the engine pins Shuyi Crew, as the
game pins the engine (`engine#3772`). The game keeps no pin of its own:
it runs the Shuyi Crew its pinned engine pins, read from the engine's
`shuyi-crew.rev` (Nick, the same day: "the game will just use the ver of
shuyi crew the pinned engine distributes"), so a release reaches the
game only through the engine. This ticket is Shuyi Crew's side of the
engine's pin, as the engine's `notify-dependents.yml` is the engine's
side of the game's.

(This ticket first said Shuyi Crew pins the engine. It doesn't: the
projects that use Shuyi Crew pin it. Its nightly run against the
engine's `main`, 0002's, stays the early warning.)

A workflow's own `GITHUB_TOKEN` reaches only this repository, so waking
another repository's watcher needs a token of its own, as the engine's
`DEPENDENTS_DISPATCH_TOKEN` does for the game.

**Either order with `engine#3770`:** if `engine#3770` is done, 0002's
nightly run checks each command's answer against the schema version it
names; if not, nothing to do (`engine#3770` adds the versions, and
0002 reads them once they exist).

## Nick input

**Setup** (Nick's own clicks; an agent never makes a token or changes a
setting). The session writes these steps in its PR body, checked against
GitHub's pages on the day, and checks the result read-only after:

1. At `https://github.com/settings/personal-access-tokens/new`, make a
   fine-grained token: resource owner `ibasho-corp`; *Only select
   repositories*: `ibasho-corp/shuyi-engine` alone; repository
   permission *Actions*:
   *Read and write*, and nothing else; an expiry of a year.
2. At `https://github.com/ibasho-corp/shuyi-crew/settings/environments`,
   *New environment* `dependents`; under *Deployment branches and tags*,
   *Selected branches and tags* with `main` and the tags `v*`; add the
   environment secret `DEPENDENTS_DISPATCH_TOKEN` with the token.
3. At `https://github.com/ibasho-corp/shuyi-crew/settings/variables/actions`,
   add the repository variable `DEPENDENT_WORKFLOWS`:
   `ibasho-corp/shuyi-engine crew-watch.yml` (one `owner/repo
   workflow-file` a line, should another project ever pin Shuyi Crew
   itself).
4. Before the token expires, make a new one the same way and replace the
   secret.

Until the secret exists, the workflow prints a notice and passes.

## Scope

**In:**
- **`.github/workflows/notify-dependents.yml`**, copied from Shuyi
  Engine's (with a line saying where from): on a push to `main` (before
  the first release) and on a published release, it starts each
  `DEPENDENT_WORKFLOWS` line's watcher with `gh workflow run <file>
  --repo <repo> --ref main -f crew_sha=<sha>`, in the `dependents`
  environment, `permissions: {}`. A dependent's problem is a warning,
  never a red `main` here.
- **The projects that pin it lag on purpose** (Nick, 2026-12-12: "game
  on crew v1 engine on crew v50 crew on v100 at head"), so a release
  never waits for one of them to pin it. What gates a release is this
  repository's own CI, and 0002's run of the engine's commands at the
  engine's `main`, green on the commit it tags.
- **Which releases each project is green on**: Shuyi Engine's CI sets a
  commit status `shuyi-engine` on the Shuyi Crew commit it pins, once
  its own `main` is green there (`engine#3772`). `shuyi-crew
  pinned-by` reads it (`gh api
  repos/ibasho-corp/shuyi-crew/commits/<sha>/statuses` for each release
  tag) and prints the newest release the engine is green on and how
  many releases behind the head that is. It reports; it fails
  nothing.
- `docs/releasing.md`: the order of a release (CI and the engine run
  green on `main`, tag, 0005's publish, the watchers woken), and that a
  pinned project moves its pin when it chooses.

**Out (do not do):**
- The engine's pin, its watcher and its ledger: `engine#3772`. The
  game's use of Shuyi Crew: a game ticket, through the engine's pin.
- Opening pin PRs in another repository: a pin PR opened by a workflow's
  token starts no CI there, so each project's watcher files an issue and
  a session moves its pin.
- A pin of Shuyi Engine here: Shuyi Crew tests against the engine's
  `main` (0002) and is pinned, not pinning.

**Estimated size:** about 500 lines (code 150, tests 100, workflows
100, docs 150).

## Implementation steps

1. `notify-dependents.yml`, its actions pinned by hash as the rest of
   CI's.
2. `shuyi-crew pinned-by`, its `gh` call behind a trait so tests feed
   it statuses.
3. `docs/releasing.md`.
4. Nick's setup steps in the PR body; after the merge, one push to
   `main` that starts the engine's watcher (its run linked in the
   completion notes).

## Acceptance criteria

- [ ] ~~A push to `main` with the secret set starts the engine's
      `crew-watch.yml` with `crew_sha` (its run linked); without the
      secret, the workflow passes with a notice.~~ (not done: waits for
      Nick's setup; the first push to `main` after it is the run, and the
      merge's own push shows the notice, unsecreted)
- [x] `pinned-by` prints, per project, the newest release with its
      `success` status and how far behind the head it is, and exits 0
      whatever it finds (tests with fed statuses).
- [x] `docs/releasing.md` gives the order of a release, and no step of
      it waits for a project to move its pin.
- [x] `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`,
      `cargo test --workspace` and `cargo deny check` pass.

## Tests required

- Unit: `pinned-by` on fed statuses (none, `pending`, `failure`,
  `success` on an old release and none since).
- The workflow: one run after the merge, by hand, in the completion
  notes.

## Completion notes

What was done:

- **`.github/workflows/notify-dependents.yml`**, copied from Shuyi
  Engine's (its header says so): on a push to `main`, a published
  release (its `v*` tag's commit) or by hand, it runs `gh workflow run
  <file> --repo <repo> --ref main -f crew_sha=<sha>` for each
  `DEPENDENT_WORKFLOWS` line, in the `dependents` environment, with
  `permissions: {}`. A dependent that can't be started is a warning; no
  secret or no list is a notice, and the run passes. It runs no action,
  so there is nothing to pin by hash.
- **`shuyi-crew pinned-by [--repo <owner/repo>]`**
  (`crates/shuyi-crew/src/pinned.rs`): reads the release tags and each
  one's commit statuses with `gh api` behind the `Statuses` trait, and
  prints, per status context (project), the newest `vX.Y.Z` release
  whose latest status is `success` and how many releases behind the
  newest it is. Exit 0 whatever it finds, 1 only when GitHub can't
  answer. It needs no `shuyi-crew.ron` (dispatched before the config is
  read, as `cap` and `harness` are). Run on 2026-12-16:
  `shuyi-engine: green on v0.1.0, the newest`.
- **`docs/releasing.md`**: who pins whom, the order of a release (CI
  and the engine run green, version and changelog, publish, tag and
  GitHub release, the watchers woken), `pinned-by`, and the setup. No
  step waits for a project to move its pin. The README links it.
- **`engine#3770` is done**, so the ticket's "either order" clause
  applied: the nightly `engine-profile.yml` now saves each JSON answer
  (`footprint`, `conflicts`, and `commands.doubts`) and checks it with
  the new `cargo xtask answer-schema`, which validates an answer against
  `tools/ticket-commands/<command>.v<N>.schema.json` as its `schema`
  field names (`xtask/src/answer_schema.rs`, unit-tested; `jsonschema`
  is now an xtask dependency too, already in the lockfile, no default
  features).

Deviations:

- `pinned-by` reports each project that has set a status on a release,
  named by its status context, rather than a fixed list: a new project
  pinning Shuyi Crew shows up with no change here.
- The first criterion can't be met in this PR: it needs Nick's setup
  (the PR body has the steps, checked against GitHub's docs on
  2026-12-16). Note for Nick: the first run after the merge creates the
  `dependents` environment itself, unprotected and with no secret, so
  step 2 may find it there: open it and set its branches, tags and
  secret.

Follow-ups: none (the first criterion's run is the setup's, and the
engine's watcher is `engine#3772`'s).
