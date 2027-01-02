# Releasing Shuyi Crew

How a release of `shuyi-crew` and `shuyi-crew-plan` is made, and how it
reaches the projects that pin it (ticket 0006).

## Who pins whom

Shuyi Crew pins nothing. The projects that use it pin it: Shuyi Engine
pins a Shuyi Crew commit in its `shuyi-crew.rev` (`engine#3772`), and the
game runs the Shuyi Crew its pinned engine pins, with no pin of its own
(Nick, 2026-12-12). A release reaches the game only through the engine.

Those pins lag on purpose ("game on crew v1 engine on crew v50 crew on
v100 at head", Nick, 2026-12-12). **No step of a release waits for a
project to move its pin**, and a project moves its pin when it chooses.

## Which release takes which change

Polish and fixes ship in a patch release, features in a minor, breaking
changes in a major, and there is no major until Nick declares 1.0
(ticket 0164). Each ticket's `change` says its kind, and its `milestone`
the release. A release has a ticket with `release: "<version>"`, whose
`blocked_by` names only that release's own tickets; the ticket lint
checks all three (`tickets/README.md`, *Releases*). A release waits only
on the tickets that change a published crate or the Studio it ships.

## The order of a release

1. **The version and the changelog.** One PR, titled `Release <version>:
   …` as it leaves the release's ticket open (ticket 0272), sets the shared version in
   the workspace's `Cargo.toml`, the `shuyi-crew-plan` requirement in
   `crates/shuyi-crew/Cargo.toml` to the same version (it doesn't follow
   the workspace's), and the same version in Studio's three plugin
   manifests (`studio/.claude-plugin/plugin.json`, `studio/plugin.json`
   and `studio/.cursor-plugin/plugin.json`; tests hold each to the
   crate's), and collects the changelog: `cargo xtask changelog collect
   <version>` turns every ticket's entry, `changelog/<NNNN>.md`, into a
   new section `## <version>` of `CHANGELOG.md` under an empty
   `## Unreleased`, and removes those files (ticket 0206). The PR's
   author then writes the section's title and opening words. Once tagged
   (step 4), that section reads as it did at its tag: the ticket lint
   fails any change to it, and asks for `## Unreleased` first (ticket
   0071).
2. **That merged commit is green.** This repository's CI (`ci.yml`)
   passes on the version PR's merge commit on `main`, and so does the run
   of Shuyi Engine's commands at the engine's `main`
   (`engine-profile.yml`, ticket 0002), run by hand (*Run workflow*) on
   that commit, as the nightly run is older than it. No entry is left
   out of it: `git ls-tree -r --name-only <commit> changelog/` prints
   nothing. A file it names landed after the collection, so its code
   ships in this release: another PR moves the entry into the section,
   not tagged yet, and that PR's merge commit is the one released. These
   checks are what gate a release; nothing a pinning project does is.
3. **Publish** both crates from `main`, the planner first, as ticket
   0005 did (`cargo publish -p shuyi-crew-plan`, then
   `cargo publish -p shuyi-crew`). This is Nick's, with his own
   crates.io token.
4. **Tag** the published commit `v<version>` (annotated), push the tag,
   and publish a GitHub release from it carrying the changelog's section.
5. **Studio's pointer moves to the tag.** Teammates get only released
   versions of Shuyi Studio (Nick, 2026-12-19; ticket 0117): the
   marketplace, `.claude-plugin/marketplace.json`, names the plugin at
   the newest release tag whose tree holds `studio/`, as a `git-subdir`
   source (`"ref": "v<version>"`). Right after the tag is pushed, a PR
   titled `[NNNN] …`, which also closes the release's ticket `NNNN`,
   sets that `ref` to it; until then the ticket lint fails on every
   branch, so the release isn't left half done. Never before the tag: a
   `ref` naming a tag that doesn't exist breaks every teammate's update.
   `cargo xtask ticket-lint` prints the source it wants in full.
6. **The watchers are woken.** Publishing the release runs
   `notify-dependents.yml`: it starts each `DEPENDENT_WORKFLOWS` line's
   watcher (today the engine's `crew-watch.yml`) with `crew_sha`, the
   tagged commit. Each push to `main` does the same, so before a
   release, and between releases, a pinning project still sees the head.
   A watcher that can't be started is a warning in that run, never a red
   `main` here; without the `DEPENDENTS_DISPATCH_TOKEN` secret the run
   says so in a notice and passes.

Then the release is done. What each project does with the notice is its
own: its watcher files an issue, and one of its sessions moves its pin
when the project chooses. No workflow here opens a PR on another
repository.

## Which releases each project is green on

A project that pins Shuyi Crew sets a commit status, its context the
project's name (`shuyi-engine`), on the Shuyi Crew commit it pins, once
its own `main` is green there (`engine#3772`).

```text
shuyi-crew pinned-by [--repo <owner/repo>]
```

reads the statuses on each release tag (`gh api
repos/ibasho-corp/shuyi-crew/commits/<tag>/statuses`) and prints, per
project, the newest release whose latest status is `success`, and how
many releases behind the newest release that is:

```text
newest release: v0.5.0
shuyi-engine: green on v0.3.0, 2 releases behind v0.5.0
```

A project with only `pending`, `failure` or `error` statuses is green on
no release. Tags not shaped `vX.Y.Z` are left out, with a note. It needs
no `shuyi-crew.ron` and `gh` signed in (reading a public repository's
statuses needs no scope). It reports: it exits 0 whatever it finds, and
1 only when GitHub can't answer.

## The setup

The workflow needs, once (Nick's; an agent never makes a token or changes
a setting):

- a fine-grained token, resource owner `ibasho-corp`, only the
  repository `ibasho-corp/shuyi-engine`, the repository permission
  *Actions: Read and write* and nothing else, an expiry of a year;
- the environment `dependents` in this repository, its deployment
  branches and tags `main` and `v*`, with that token as its secret
  `DEPENDENTS_DISPATCH_TOKEN`;
- a tag ruleset on this repository (*Settings → Rules → Rulesets → New
  ruleset → New tag ruleset*), *Enforcement status* *Active*, targeting
  `v*`, with *Restrict creations*, *Restrict updates* and *Restrict
  deletions*, and only the *Repository admin* role in its bypass list:
  the environment trusts a `v*` tag by name, so only those who may
  publish may make one;
- the repository variable `DEPENDENT_WORKFLOWS`, one
  `owner/repo workflow-file` a line: today
  `ibasho-corp/shuyi-engine crew-watch.yml`.

Before the token expires, a new one is made the same way and replaces
the secret.
