---
id: "0015"
title: "Claims say true things: the refusal names live holders and safe next steps, `release --holder` refuses a live run without `--force` and says what it freed, and a claim ref whose push was lost is cleaned up"
type: bug
milestone: First release
model: opus-5.5 / gpt-6.1-sol
effort: medium
status: done
blocked_by: []
nick_input: none
completed: 2026-12-15
---

# 0015 — Claims say true things, and `release` refuses a live run

## Context

Found by the prompt-audit and harness-audit docs of "Unhobbling agent
harnesses" (claude.dev blog, 2026-12-08), second pass of 2026-12-13.

- **A refusal that hands over the guard's off-switch** (prompt-audit,
  a denial asking for a judgement the agent can't make). `claim`'s
  refusal reaches an unattended worker through the pre-commit hook and
  says "Wait for that run to land, or, once it is over, free its claims
  with `shuyi-crew release --holder <branch>`". The sweep already lets
  go of runs that are gone, so each holder named is live, unless its
  chat crashed, which the worker can't tell from a working run. And
  `release --holder` has no liveness check: it deletes the holder's
  refs, on origin too.
- **A false refusal line** (harness-audit, H4). `held_elsewhere` pushes
  the line when `c.exclusive || w.exclusive`, but it always reads
  "held exclusively by branch `<b>`", which is false when only this
  write needs exclusivity.
- **A release of nothing reads as success** (H4). `release --holder
  <b>` prints "released the claims of `<b>`" and exits 0 whatever it
  found, and writes no event when nothing was released. A mistyped
  branch reads as a release, and the agent's next claim is refused
  again.
- **A claim ref left on origin** (H4). When a push reaches origin but
  reports failure, `refs::create` finds the ref at our own commit and
  returns `Refused("... was not created")`; `repush` drops `Refused`
  without a note, and `release` deletes only `pushed: true` refs. The
  ref stays on origin, and other clones are refused that resource,
  naming a branch that let go. A claim taken while the clone had no
  `origin` stores `shared: None`, and `repush` never retries it.

A third pass of 2026-12-13, against Anthropic's shared skills
(`anthropics/skills`, commit c82f95b: `claude-api/shared/anthropic-cli.md`
and `claude-api/shared/managed-agents-onboarding.md`, where `--yes` is
the user's; `claude-api/shared/evals/eval-hillclimb.md`, an agent never
approves its own change; `claude-api/shared/harness-audit.md` H3,
denial messages), added one more:

- **`--force` reads as the agent's to use.** This ticket adds `--force`
  to free a live run's claims, but nothing says it is the user's flag.
  A refusal, the pre-commit hook's message or a skill that offers it to
  an unattended agent lets the agent approve its own override, and a
  forced release records neither a reason nor who asked.

## Nick input

None.

## Scope

**In:**
- The refusal names each holder and says it is live (its branch and
  worktree exist), or, for a holder in another clone, that its liveness
  can't be read here. It tells the worker to commit what doesn't need the
  resource, report a blocking problem (3708's `problem`) or wait, and
  says `release --holder` is for a run the user says is abandoned.
  The claim refusal the pre-commit hook shows never mentions `--force`.
- The line reads "held exclusively by branch `<b>`" when the holder's
  claim is exclusive, and "held by branch `<b>`; this write needs it
  exclusively" otherwise.
- `release --holder <b>` refuses a holder whose branch and worktree
  both exist unless `--force` is given. A holder whose liveness this
  clone can't read counts as live too: a branch that holds refs on
  origin but no claim here (a run in another clone, which needs no
  branch or worktree here), or a probe that fails (0013). Without
  `--force`, its refs on origin are kept and the refusal says its
  liveness can't be read here. It prints what it released
  ("released 3 claims of `<b>`; deleted 1 ref on origin"), or "`<b>`
  holds no claim here or on origin" and the holders that do exist.
  Exit 0 either way when nothing was refused.
- **`--force` is the user's.** `release --holder`'s refusal names
  `--force` only as the user's, for a run they say is abandoned.
  `--force` requires `--why <text>`, which goes into the `release`
  event. **Either order with 0028:** whichever lands second makes
  `--why` pass 0028's credential check before anything is released; a
  refused `--why` releases nothing and writes no event. The `work-ticket` skill never passes `--force`; **either order
  with 3708:** if 3708 is done, this ticket adds the same line to the
  conduct skill; if not, 3708 does.
- `refs::create` returns `Ok(())` when the ref is found at our own
  commit. `repush` notes a `Refused`, as `push_refs` does. `release`
  also tries the leased delete for `pushed: false` refs (the lease on
  our own commit makes it safe). An exclusive claim with `shared: None`
  gets a commit and a push at the next claim once `origin` exists.
- **From 3721 (done)** (`docs/research/3721-harness-plugins.md`, §10
  item 6, §6 item 13): the claim refusal carries two texts, both
  written by the CLI. The agent's is the refusal above: what happened,
  its next steps, and that it is not the user's question. The user's
  is one calm sentence in plain words ("Shadows is waiting for lighting
  to finish the shared shader. Nothing for you to do."), with no id,
  branch, path or hold code in it. It names the two pieces of work by
  the groups the conductor put them in (0045's `groups`), or by their
  items' titles where they have none.
  A resource may have a plain label,
  an optional `label` in the `resources` command's JSON, which the
  user's text uses. 0044's `claim --check --json` carries both texts,
  as `agent` and `user`, and Shuyi Studio's pane draws the user's
  (0046). **Either order with 0044:** if 0044 is done, rewrite its
  `agent` and `user` texts to this wording, keeping its user guard test
  passing; if not, 0044 carries this ticket's texts.

**Out (do not do):**
- Recording a refusal in the journal: 0016.
- The liveness probes themselves: 0013.

## Implementation steps

A suggested plan.

1. The refusal's wording, both cases.
2. `release --holder`'s liveness check, `--force` and its report.
3. The lost acknowledgement in `refs.rs` and `claim.rs`.

## Acceptance criteria

- [x] `release --holder` on a live fixture run is refused, naming it;
      with `--force` it releases. (Guard for the class: any route that
      frees another run's claims checks liveness first.)
- [x] `release --holder` of a branch that holds a ref on origin from
      another clone, with no branch, worktree or claim here, is refused
      and deletes nothing on origin; with `--force` it deletes the ref.
- [x] The refusal on a live holder names it as live and gives the three
      next steps; it names `release --holder` only for an abandoned run.
- [x] Each wording case of the refusal line has its own test.
- [x] Each wording case also has a user text, which uses a resource's
      `label` when the `resources` command gives one; a test over every
      case finds no id, branch, path or hold code in it.
- [x] The claim refusal the pre-commit hook shows contains no `--force`;
      `release --holder --force` without `--why` is refused; a forced
      release's `release` event carries the reason. Once 0028 is done,
      a `--why` holding a fixture token of each of its shapes is
      refused, and the holder's claims, its refs on origin and the
      journal are unchanged.
- [x] `release --holder` of a branch that holds nothing says so and
      lists the holders.
- [x] `refs::create` on a remote that already holds our commit is
      `Ok`; claim, a simulated lost acknowledgement, then release,
      leaves no ref on origin.
- [x] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- Unit: the refusal lines; `refs::create` with our own commit present;
  the hook's refusal has no `--force`; `--force` without `--why`.
- Integration: a bare remote and two worktrees: the live-holder
  refusal, `--force`, the release report, the lost acknowledgement; a
  bare remote and two clones: the refusal of a holder in the other
  clone, and `--force`.

## Completion notes

The refusal is built from `claim::Held`, one per resource held
elsewhere, with a `How` per wording case: held exclusively (live: the
sweep has let go of every run whose branch or worktree is gone), held
but this write needs it exclusively, an older exclusive `path:` claim,
and a ref on `origin` from another clone (liveness can't be read here).
`Held::line` is the agent's line; `claim::refusal` adds three next
steps (commit the rest, a blocking `problem`, wait) and names `release
--holder` only for a run the user says is abandoned, never `--force`.
`Held::user_text` is the user's sentence, the resource named by the
`resources` command's new optional `label`; 0044 and 0045 are open, so
it takes the two works' names from its caller and is not yet printed:
0044 carries it as `user` (it is marked `expect(dead_code)` with that
reason until then).

`release --holder <b>` is `claim::release_holder`: refused while `<b>`
has a claim here and its branch and worktree exist or can't be probed
(0013's probes, merged in while this PR was open: one `claim::gone` now
serves the sweep, the refusal and `release`), or has refs on `origin`
and no claim here, or `origin` can't be read; its own branch is never
refused. A refusal's holder whose probe fails reads "a run whose
liveness can't be read here", never "live", and the sweep's notes
follow the refusal. `--force` needs `--why` (refused at parse, exit 2) and
the `release` event's `why` reads `forced by the user: <reason>`. It
prints `released N claims of `b`; deleted M refs on origin`, or that
`<b>` holds nothing and the holders, exit 0. 0028 is open, so `--why`
gets no credential check here: 0028 adds it.

`refs::create` is `Ok` when the ref is found at our own commit (each
commit carries a nonce and is made for one push), which also helps the
land lock and the id reservations. `repush` notes a failed push and
makes and pushes a ref for an exclusive claim stored with `shared:
None`; `release` tries the leased delete of a ref recorded as not
pushed. The conduct skill (3708 is done) and the `work-ticket` skill say
`--force` is the user's. Deviation: `wave::unplannable`'s message, which
also offered `release --holder` to the conductor, now says it is for a
run that landed or that the user says is abandoned.

Guard: `claim::tests::the_refusal_gives_three_safe_steps_and_never_offers_force`,
`claim::tests::every_user_text_is_plain_words_with_no_id_branch_path_or_hold_code`,
`claim::tests::each_refusal_line_says_how_it_is_held_and_whether_the_holder_is_live`,
`live::tests::force_is_refused_without_a_why_and_a_holder`, and in
`tests/live.rs` `a_claim_on_what_another_branch_holds_exclusively_is_refused_naming_it`,
`a_holder_in_another_clone_is_freed_only_with_the_users_force`,
`a_release_of_nothing_says_so_and_lists_the_holders`,
`a_push_whose_acknowledgement_was_lost_leaves_no_ref_after_release` and
`an_exclusive_claim_taken_without_origin_is_pushed_once_origin_exists`.
Every route that frees another run's claims, the sweep and `release
--holder`, reads its liveness first.
Follow-ups: none (0028 adds the credential check of `--why`, 0044
prints the user text, 0045 gives it group names, as those tickets say).
