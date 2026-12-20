---
id: "0117"
title: Teammates get only released versions of Shuyi Studio, never what is merged on main between releases
type: feature
milestone: "0.3.0"
model: opus-5.5 / gpt-6.1-sol
effort: medium
status: done
blocked_by: []
nick_input: none
completed: 2026-12-20
---

# 0117 — Teammates get only released versions of Shuyi Studio

## Context

0115 vends Shuyi Studio from this repository's own marketplace, and
0116's project settings (`extraKnownMarketplaces`, `enabledPlugins`)
offer it to every teammate with auto-update on. Today the marketplace's
plugin is `"source": "./studio"`, read from the default branch, so a
teammate gets whatever `main` holds: work merged since the last release,
with a manifest still saying the released version. The band then
installs the `shuyi-crew` of that version from crates.io, which lacks
what the newer plugin calls.

Nick, 2026-12-19, asked whether teammates get only released versions or
always the newest: **"Released only"**. Studio then changes for a
teammate only when a version is released, and the plugin a teammate runs
is always the one whose `shuyi-crew` the band installs.

The pin belongs in one place this repository moves at each release, not
in every project's settings: the marketplace's own manifest
(`.claude-plugin/marketplace.json`) names the plugin at the release's
tag, `v<version>`. The projects' settings stay as 0116 writes them
(no `ref`), so a release never asks a project to change a file. If
Claude Code's plugin sources can't name a folder of a repository at a
tag (check its marketplace docs on the day: the `github`, `git-subdir`
or `url` sources and their `ref`/`sha`), the fallback is a `ref` on the
marketplace entry 0116 writes, `init studio` moving an older release's
`ref` forward; say which in the completion notes.

A tag exists only once the release is published (`docs/releasing.md`,
step 4), so the pointer moves after the tag, in the release's second PR
(0073's step 4), never before: a manifest naming a tag that doesn't
exist yet would break every teammate's update meanwhile.

The first release teammates get through the settings is 0.3.0, so 0073
waits on this ticket.

## Nick input

None. (Decided 2026-12-19: released only.)

## Scope

**Touches:** `.claude-plugin/marketplace.json`, `crates/shuyi-crew/tests/install_story.rs`, `docs/releasing.md`, `docs/studio-plugins.md`, `studio/README.md`, `tickets/open/0073-the-0-3-0-release.md`

**In:**
- The marketplace serves Studio from the newest release's tag, not from
  `main`.
- `docs/releasing.md`'s order of a release gains the step that moves the
  pointer, after the tag.
- A guard: the pointer names the tag of the newest released section of
  `CHANGELOG.md` (until 0.3.0 is tagged, `v0.2.0`'s Studio has no plugin,
  so the guard says what holds before the first release with one: the
  implementer decides, and says so).
- The docs say teammates get released versions only.
- 0073's steps name moving the pointer, and its `blocked_by` this ticket.

**Out (do not do):**
- A `ref` in each project's settings when the manifest can carry it.
- Codex and Grok Build (0048, 0049).
- A release workflow that moves the pointer on its own (0005's *Out*).

## Implementation steps

1. Read Claude Code's marketplace docs on the day: which plugin source
   names a subfolder of a repository at a tag.
2. Point the plugin there for the current release, or decide the
   fallback; write the guard.
3. The release step, the docs, 0073.

## Acceptance criteria

- [x] A teammate whose settings 0116 wrote gets Studio from the newest
      release's tag; a merge to `main` changes nothing for them until the
      next release moves the pointer. (In force from 0.3.0, the first
      release that holds Studio; the lint holds the pointer to it.)
- [x] `docs/releasing.md` moves the pointer after the tag, and 0073 says
      so.
- [x] A test fails when the pointer names another version than the
      newest released one.
- [x] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- `tests/install_story.rs`: the pointer against `CHANGELOG.md`, and a
  planted wrong one fails.

## Completion notes

Worked in the PR that wrote this ticket (Nick, 2026-12-19: "do 0117 in
same pr").

- **The pointer** lives in the marketplace's manifest. Claude Code's
  marketplace docs (read 2026-12-19) list a `git-subdir` plugin source
  (`url`, `path`, `ref`, `sha`) that installs one folder of a repository
  at a branch or tag. Studio's entry becomes `{"source": "git-subdir",
  "url": "https://github.com/ibasho-corp/shuyi-crew.git", "path":
  "studio", "ref": "v<version>"}` at a release. The projects' settings
  stay as 0116 writes them. The fallback (a `ref` in each project's
  settings) wasn't needed.
- **Before the first release that holds Studio**, nothing released
  exists to name: `v0.2.0` has no `studio/`. So the entry stays
  `./studio` until 0.3.0 is tagged, and 0073's pointer PR switches it.
- **The guard is in the ticket lint** (`xtask/src/marketplace.rs`), not
  in `tests/install_story.rs` as Scope guessed. It reads the release
  tags, which the lint already reads for the changelog. It doesn't read
  the changelog, which names a version before its tag exists. The lint
  wants the source above at the newest tag whose tree holds
  `studio/.claude-plugin/plugin.json`, or `./studio` where none does. So
  once a release tag is pushed, every branch's lint fails until the
  pointer PR lands: the release can't stop half done. Its tests plant a
  stale pointer, an early one and versions that sort wrong as text.
- **For Nick:** after tagging 0.3.0, one small PR moves the pointer (the
  lint prints the exact line). Until it merges, other PRs' lint is red.

Follow-ups: none
