---
id: "0289"
title: "Release 0.5.0 of shuyi-crew and shuyi-crew-plan: the features planned for it"
type: infra
milestone: "0.5.0"
release: "0.5.0"
model: sonnet-5.6 / gpt-6.1-terra
effort: medium
status: todo
blocked_by: ["0271", "0272", "0273", "0274", "0275", "0281", "0282", "0304"]
nick_input: setup
completed:
---

# 0289 — Release 0.5.0

## Context

0.4.0 (0225) was the last minor. `blocked_by` holds every open ticket whose
milestone is `"0.5.0"` on 2026-12-31:

- one ticket checker for every project, what it asks of a pull request, a
  pull request's size and a project's checks before a push (0271, 0272, 0273
  and 0275, which wait on each other in that order);
- finished work frees its build folders (0274);
- a course's order of priority, and "Up next" showing it (0281, 0282);
- the pull requests that are the user's to merge, shown in Studio (0304,
  added 2026-12-31).

A ticket that joins the milestone later joins `blocked_by`; one that leaves
it leaves both. A minor waits on no fix (`tickets/README.md`, *Releases*), so
no 0.4.1 ticket is here, whether 0.4.1 is out by then or not.

No Codex or Grok Build work holds this release (Nick, 2026-12-23;
`AGENTS.md` rule 3). The engine moves its pin when it chooses
(`docs/releasing.md`, *Who pins whom*): nothing here waits on it.

**A cheaper model**, as for 0225: the steps are written down.

## Nick input

**Setup:** publish the two crates with a crates.io token of your own,
scoped to them and short-lived, when the agent says they are ready, as
for 0.4.0 (the agent never handles the token):

1. `cargo publish -p shuyi-crew-plan`
2. `cargo publish -p shuyi-crew`

The agent gives both again with the commit to run them from.

## Scope

**Touches:** `Cargo.toml`, `crates/shuyi-crew/Cargo.toml`, `Cargo.lock`, `CHANGELOG.md`, `changelog/`, `.claude-plugin/marketplace.json`, `studio/plugin.json`, `studio/.claude-plugin/plugin.json`, `studio/.cursor-plugin/plugin.json`

**In:**
- The steps of `docs/releasing.md`, *The order of a release*, for
  0.5.0: the workspace version, `shuyi-crew`'s requirement on
  `shuyi-crew-plan` and Studio's three plugin manifests at `0.5.0`; the
  changelog's `0.5.0` section is collected from every file of
  `changelog/` with `cargo xtask changelog collect 0.5.0` (0206), and
  each ticket since the last release that changes a crate or Studio and
  landed without an entry gets its `changelog/<NNNN>.md` first.
- `cargo publish --dry-run` of both, in one command as 0060 found.
- `ci.yml` and `engine-profile.yml` (run by hand) green on the version
  PR's merge commit.
- The tag `v0.5.0` on the released commit, and a GitHub release
  carrying the changelog's section, whose publishing runs
  `notify-dependents.yml`.
- Studio's pointer in `.claude-plugin/marketplace.json` at `v0.5.0`,
  after the tag.

**Out (do not do):**
- The 0.4.1 fixes; one that lands before the version PR ships with it
  anyway, and its entry is collected.
- Moving the engine's pin: the engine's.
- A release workflow that publishes on its own (0005's *Out* holds).

## Implementation steps

The order is `docs/releasing.md`'s, and it matters: the crates are
published from a merged, green commit, and the pointer names a tag that
exists.

1. When `blocked_by` is done, bump the versions, run `cargo xtask
   changelog collect 0.5.0`, write that section's title and opening
   words, and dry-run both crates, in a PR that leaves this ticket open.
2. Once that PR merges, run `engine-profile.yml` on its merge commit
   (*Run workflow*) and wait for it and `ci.yml` to pass there. `git
   ls-tree -r --name-only <commit> changelog/` prints nothing.
3. Hand Nick the publish commands.
4. Tag the published commit and publish the GitHub release.
5. A second PR moves the marketplace's pointer to the tag, fills in the
   completion notes and moves this ticket to `done/`.

## Acceptance criteria

- [ ] Both crates are on crates.io at `0.5.0`, and `cargo install
      shuyi-crew --version 0.5.0 --locked` into a scratch root installs a
      `shuyi-crew` whose `--version` prints `0.5.0`.
- [ ] `CHANGELOG.md` has a `0.5.0` section naming its tickets.
- [ ] `ci.yml` and `engine-profile.yml` passed on the released commit.
- [ ] The tag `v0.5.0` and its GitHub release exist, and the release's
      `notify-dependents.yml` run passed.
- [ ] The marketplace names Studio at `v0.5.0`.
- [ ] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- The dry runs, in the completion notes.

## Completion notes

*(Filled in by the session that completes the ticket: what was done,
the choices a reader wouldn't expect (an interface or a format that
differs from what Scope names, a split), notes for Nick, and always a `Follow-ups:` line naming the
tickets it leaves, each already written and each item starting with its
id, or saying `Follow-ups: none`. A `bug` adds a `Guard:`
line: what now fails if the problem comes back, or `Guard: none, <why>`.
A criterion that wasn't done stays unticked, `- [ ] ~~…~~ (not done:
moved to NNNN)` or `(not done: dropped, <why>)`.)*
