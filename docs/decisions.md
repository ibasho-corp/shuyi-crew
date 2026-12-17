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
