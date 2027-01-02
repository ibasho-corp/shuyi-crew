---
id: "0317"
title: "The test of a pushed lock's state runs again when a loaded machine cuts the fetch of the claims, rather than failing"
type: bug
change: fix
milestone: "0.4.2"
model: opus-5.6 / gpt-6.1-sol
effort: medium
status: todo
blocked_by: []
nick_input: none
completed:
---

# 0317 — A cut fetch of the claims is no queued landing

## Context

`a_projects_pr_state_says_whether_a_pushed_lock_is_merged_or_closed`
(`crates/shuyi-crew/tests/land.rs`) failed once on Windows on 2027-01-02, in
0275's local run beside other work. It passed alone right after, and in the
next whole run. `land` exited 1, and the test wants 3:

```text
timed out after 10s: `git fetch origin refs/shuyi-crew/claims/*`: so whether
another run holds what this branch changed is unknown [...] nothing landed.
```

The helper `kept_saying` runs `land` again with twice the `--wait` when a
slow git cut each look (0057). But `kept`, which it calls, asserts exit 3
first, and a landing whose fetch of the claims was cut ends with 1 before its
first look. That the 10 seconds come from the test's `--wait` is inferred
from `GRACE_READ_WAIT`, not traced.

## Nick input

None.

## Scope

**Touches:** `crates/shuyi-crew/tests/land.rs`

**In:**
- A landing in `kept_saying` that ends because its time cut the fetch of the
  claims counts as a run that read nothing, and is run again with the wider
  `--wait`, within the same five runs.
- The other helpers of the file that give `land` a short `--wait` are checked
  for the same.

**Out (do not do):**
- A retry for any other failure.
- `land` itself: refusing to land on stale claims is right.

## Implementation steps

1. Make the fetch of the claims slow for a trial, and see the test fail as
   above.
2. Tell that end apart in the helper, and see it pass.

## Acceptance criteria

- [ ] With the first fetch of the claims slower than the first `--wait`, the
      test passes, and the unchanged one fails.
- [ ] Any other exit than 3 still fails at once.
- [ ] The checks in `AGENTS.md` rule 9 pass.

## Tests required

- The test itself.

**Estimated size:** about 20 lines.

## Completion notes

*(Filled in by the session that completes the ticket: what was done,
the choices a reader wouldn't expect (an interface or a format that
differs from what Scope names, a split), notes for Nick, and always a `Follow-ups:` line naming the
tickets it leaves, each already written and each item starting with its
id, or saying `Follow-ups: none`. A `bug` adds a `Guard:`
line: what now fails if the problem comes back, or `Guard: none, <why>`.
A criterion that wasn't done stays unticked, `- [ ] ~~…~~ (not done:
moved to NNNN)` or `(not done: dropped, <why>)`.)*
