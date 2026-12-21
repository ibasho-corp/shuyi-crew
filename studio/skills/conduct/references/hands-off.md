# Hands-off

Read at the step that names it. The user is away: nobody answers a
question during the run (ticket 3732, [`docs/course.md`](../../../../docs/course.md)).

Set it on the user's word: `shuyi-crew mode hands-off --ack R<n>`; back
with `shuyi-crew mode attended --ack R<n>`. Then:

- every item that needs the user (a decision, a setup, a sign-off) is
  held by `plan` with code `hands-off`: ask nothing, assume no answer of
  a design decision, and go on with the rest; a parked ticket stays held
  with code `parked`;
- a floor action (money, accounts, publishing, licenses, anything that
  leaves the machine) is never taken: its item is held with a blocking
  problem naming what waits for the user;
- a permission prompt is never answered for the user: its worker is
  held as `journal-events.md` says. Where the user installed the
  proposed allowlist's hook (`shuyi-crew harness allowlist <harness>`),
  a worker's call outside the list is denied at once instead of
  waiting, journaled as `denied`, and the worker goes on (ticket 0142);
- the end report (`shuyi-crew course --report`) lists what waits on the
  user, the one that frees the most first.

It differs from `one-shot` (3712): one-shot assumes and tells; hands-off
holds. It never lowers the review level (0054). When the mode returns to
attended, plan again: the held items run, and each worker asks its
question in its own session (ticket 0089), never this chat.

The data line of [`worker-brief.md`](worker-brief.md) goes in every
brief.
