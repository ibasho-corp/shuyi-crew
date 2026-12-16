---
name: work-ticket
description: Pick up, implement, verify, archive and open a PR for exactly one ticket from tickets/open/. Use whenever asked to "work ticket NNNN", "do the next ticket", or start any implementation work in this repository.
---

# Work a ticket

One ticket = one branch = one PR. Do only what the ticket says; CI and
this page are the review.

1. **Choose.** A ticket the user named, or else the lowest id that is
   ready. Ready (`tickets/README.md`, *Blockers*): `status: todo`, not
   `Parked:`, and every `blocked_by` id done:
   - this repository's id: its file is in `tickets/done/`;
   - an `engine#NNNN`: Shuyi Engine's `main` has it in `tickets/done/`,
     read with
     `gh api repos/ibasho-corp/shuyi-engine/contents/tickets/done --jq '.[].name'`
     (a name starting `NNNN-`).

   **Unable to check an `engine#` id** (no `gh`, offline, an error):
   don't start the ticket; say why, and take the next ready one. A
   ticket the user named that isn't ready: say what it waits for, and
   ask. Never start a `Parked:` ticket. This selection holds until 0001
   and the planner exist.
2. **Start.** `git switch main && git pull --ff-only`, then
   `git switch -c t<NNNN>-<slug>`; set `status: in-progress`.
3. **Implement** the steps in order. A step that turns out wrong: deviate
   minimally and say so in the completion notes. Anything else worth
   doing becomes a ticket (`write-ticket`), never code in this PR. Keep
   `AGENTS.md`'s rules: no engine crate, no parsing of a project's files,
   state only under `refs/shuyi-crew/*` and `<git common dir>/shuyi-crew/`,
   the mod fails open, the planner pure. When the environment or the
   ticket, not the code, is what's wrong, report it (`shuyi-crew problem
   <item> --kind env|tool|ticket|other --what <text>`) and carry on with
   what doesn't depend on it, unless it is blocking, which stops you at
   your next checkpoint. In a problem, a report or any `--why`, name
   what is broken, never a secret value or a file's contents: a text
   with a known credential shape is refused.
   A commit refused because another run holds a resource it needs:
   follow the refusal's next steps. Never pass `--force` to `shuyi-crew
   release`: it is the user's, for a run they say is abandoned.
4. **Verify** before each push:

   ```sh
   cargo fmt --all --check
   cargo clippy --workspace --all-targets -- -D warnings
   cargo nextest run --workspace
   cargo test --workspace --doc
   cargo deny check
   cargo xtask ticket-lint
   ```

   Walk the acceptance criteria and tick each box honestly.
5. **Archive** in the same PR: fill in the completion notes (always a
   `Follow-ups:` line; a `bug` a `Guard:` line), set `status: done` and
   `completed: YYYY-MM-DD`, then
   `git mv tickets/open/<file>.md tickets/done/<file>.md`.
6. **Commit and open the PR**: commits `[NNNN] imperative summary`, the
   PR titled `[NNNN] <ticket title>`, its body the summary, the ticked
   criteria and the `Follow-ups:` line. No bare `@word` anywhere on
   GitHub. If CI fails, fix the branch; never weaken a gate.
7. **CodeRabbit**, only for a PR with 300 or more changed lines of
   shipping code, or 100 or more in the code that writes git state
   (`AGENTS.md` rule 10 says what counts): once the last planned push is in and the
   checks are green, post `@coderabbitai review`, once. Never `resume`,
   never again after a fix push, no retry when the limit is reached.
   Its comments are advice: fix, answer once, or ticket.
