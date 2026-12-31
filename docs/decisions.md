# Decisions

Nick's product decisions for Shuyi Crew, newest last. Technical choices
are the coding agent's and live in the tickets (`AGENTS.md`, *Who
decides what*).

## 2026-12-15: Shuyi Crew runs on its own repository, every ticket announces, and Crew vends the mechanism to the engine

Source: Nick, answering the questions in the announce-gap investigation
(a session working ticket 0062 here told no other session what it was
changing, while the engine's sessions do):

> "Should Shuyi Crew run on its own repo?" → "yes"

> "Until the real mechanism lands, should Crew's sessions copy the
> Engine's message-based step?" → "sure but we need a fast follow to
> make it a true dependency from Crew to Engine so that Engine doesn't
> have a copy of the responsibilities and is vended them by Crew"

> "Should announcing apply to every ticket, or only to conductor runs?"
> → "every ticket"

> "basically the idea is this is a core functionality of Crew and I am
> surprised it's not running in here and only in Engine........ so I
> want it to run in Crew natively, not just from a copied skill file but
> from a more robust mechanism we vend to Engine, then Engine can rm its
> custom solution and use Crew's vended solution......"

What follows:

- Crew runs on its own repository: a `shuyi-crew.ron` here and a way for
  a session to build and run this repository's own `shuyi-crew`
  (tickets 0022 and 0064).
- Until the real mechanism exists, every ticket's session announces its
  work as the engine's `work-ticket` does: the engine's message-based
  step, copied (ticket 0065). The copy is temporary.
- The fast follow is the vended mechanism: a `shuyi-crew` command the
  engine's sessions call, so the engine deletes its own copy (ticket
  0066, and an `engine#` ticket the engine writes). The direction is
  Crew gives, the engine consumes: the engine pins a Crew release, as it
  already does (`docs/crew-pins.md` in the engine). Crew still never
  depends on the engine (`AGENTS.md`, rule 4).
- 3730 and 3731 (`say`, `inbox`, and the hooks that deliver them) stay
  the journal-backed channel the mechanism moves to; 0066 keeps their
  message shapes.

## 2026-12-28: Shuyi Crew reads GitHub's pull requests itself, and watches each one live by default

Source: Nick, asking for live watching (ticket 0254 has the whole
request):

> "Make Shuyi Crew watch every open pull request of a course live, by
> default, and enforce it."

> "On by default. For a project on GitHub that lands by pull request,
> Crew watches with no project commands. `land.pr_state` and
> `land.pr_wait` stay as overrides for other hosts."

> "I want it in 0.4.0."

What follows:

- Where `origin` is on `github.com`, Shuyi Crew reads a pull request
  itself, through `gh` with the sign-in it has. This is the one exception
  to `AGENTS.md` rule 4, and it replaces the rule of ticket 0011 that Crew
  calls no host's API itself.
- A project's own commands win where it names them, on GitHub too, and are
  the only way on any other host.
- A merge gets no easier: `land.merge` still needs the project's own
  `land.pr_ready`.
- Tickets 0254 to 0261 carry it, all in 0.4.0.

## 2026-12-30: Shuyi Crew has the one ticket checker, and may read a project's ticket files for it

Source: Nick, asked whether the ticket checker, the pull request size
check and the checks before a push should move into Shuyi Crew:

> "PR size idk how we can have them separate as diff configs"

Told that the tools live in Shuyi Crew and each project keeps its own
limits and lists in its own `shuyi-crew.ron`, the ticket checker first, in
a release after 0.4.0, he said: "Write the tickets".

On 2026-12-31 he was asked whether Shuyi Crew may read a project's ticket
files, within these limits: only the ticket files, only in projects that
turn the checker on, a lookup of another project's ticket numbers on
GitHub, never code or game files. He answered:

> "Yes, within limits"

What follows:

- `shuyi-crew tickets lint` reads the `open/` and `done/` tickets of the
  folder a project's `tickets` section names, and no other file. Without
  the section it reads nothing. This is the second exception to `AGENTS.md`
  rule 4, and no wider than the limits above.
- What differs between projects is a setting of that section. A rule that
  reads anything else stays in the project's own command.
- Tickets 0271 (the checker), 0272 (what a pull request must do to its
  ticket), 0273 (size) and 0275 (the checks before a push) carry it. Shuyi
  Engine and the game move over when each is ready.
