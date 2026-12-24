# 0187: what a worker of this repository takes in memory

Measured once, for ticket 0187, on 2026-12-24 between 14:21 and 15:05
(UTC-5), on Nick's machine. The script is
[`0187-worker-memory.ps1`](0187-worker-memory.ps1), beside this file.

**The answer.** `session.memory_mib` is **6144** (6 GiB), not the 4096
nobody had measured. A worker peaks in a cold build, at 4307 MiB resident,
which with the harness's share and a quarter gives 5888. It commits far more
at its peak, 9344 MiB, and at 5888 the cap could start more workers than the
commit limit has room for; 6144 is the first step at which it couldn't, in
any reading here (*The need*, below).

## The machine and the commit

- Intel Core Ultra 9 275HX, 24 logical cores; 64957 MiB of memory; a
  commit limit of 98749 MiB.
- Windows 11 Pro, build 26300; PowerShell 7.7.1.
- Rust 1.100.0, `x86_64-pc-windows-gnu`; cargo-nextest 0.9.152.
- The code of `1e9124ce` (`main`); the commits measured, `e12280a6` and,
  for the last phase, `5c5c6310`, add only the ticket's start and the script.

## How each figure was read

- **The worktrees** were the script's own, detached at the commit, each with
  its own `target/`, and are gone.
- **The phases**, in this order, each started in all the worktrees of its
  count at the same moment, and the next only once all had ended:
  - *build*: `cargo build --workspace --all-targets --locked`, from no
    `target/`;
  - *clippy*: `cargo clippy --workspace --all-targets --locked -- -D
    warnings`, on what the build left;
  - *nextest*: `cargo nextest run --workspace --locked --no-fail-fast`, on
    what both left.
- **No compiler cache.** Nick's machine has `sccache` for its builds, and a
  cold build served from it takes far less. The script gives its processes
  an empty `RUSTC_WRAPPER`; no `sccache` was among the processes it read.
- **Which processes.** Each worktree's command runs in a Windows job object
  of its own, so all it starts is counted, also once a parent has ended,
  and the script can end those and nothing else.
- **Resident and private.** Once a second (the longest gap between two
  readings was 3.0 s, in the build of 4), the sum over the job's processes
  of `WorkingSet64` and of `PrivateMemorySize64`. A page two processes share
  is resident in both, so the resident sum is a little high. A peak is the
  highest sum of one worktree; the two peaks are not at the same second.
- **Job's commit peak:** `PeakJobMemoryUsed`, kept by Windows itself, which
  also sees what falls between two readings. It checks the private figure
  and isn't used for the need.
- **Available and committed:** `GetPerformanceInfo`, for the whole machine,
  Nick's other programs included.
- **Other builds.** Before each phase the script waits until the machine has
  been quiet for 20 s, with at least 24 GiB available. A phase is dropped
  and run again once when a compiler or a test of another worktree of this
  clone runs, or more than 4 compilers of another project at once (a sixth
  of the cores; fewer leave them to the phase). That limit of 4 was set
  before any figure was read, because Nick's game was compiling almost
  without a break, one to three compilers at a time.

## The peaks

MiB, one figure per worktree.

| At once | Phase | Seconds | Resident | Private | Job's commit peak | Least available | Most committed |
|---|---|---|---|---|---|---|---|
| 1 | build | 65 | 3916 | 7495 | 8769 | 33757 | 48711 |
| 1 | clippy | 27 | 1748 | 4243 | 5313 | 36140 | 45143 |
| 1 | nextest | 172 | 1290 | 464 | 483 | 35402 | 42976 |
| 2 | build | 83 | 3183, 3732 | 9299, 8311 | 9375, 8473 | 31158 | 59618 |
| 2 | clippy | 33 | 2051, 2029 | 4622, 4445 | 5229, 5052 | 34417 | 48050 |
| 2 | nextest | 297 | 1229, 1260 | 310, 349 | 391, 439 | 35547 | 43344 |
| 4 | build | 123 | 3772, 3520, 4307, 4032 | 9162, **9344**, 8250, 7867 | 9479, 9366, 8266, 7905 | 24509 | 76854 |
| 4 | clippy | 41 | 1582, 1798, 2080, 2083 | 2952, 3375, 4161, 4069 | 4981, 5300, 4616, 4647 | 31609 | 55666 |
| 4 | nextest | none | none | none | none | none | none |

- **nextest in 4 worktrees has no figure**: another project built during it,
  twice (below). The need doesn't hang on it: at 1 and at 2 nextest takes a
  third of a build's resident memory and a twentieth of its private bytes.
- No other compiler ran during any phase in the table with a figure.
- Before each of them 35.9 to 36.6 GiB was available and about 41 GiB
  committed.
- At its resident peak a build is 24 `rustc` (2185 to 3535 MiB) and 6 to 15
  `ld` (251 to 971 MiB).
- One worktree's peak hardly grows with the count: the builds share the
  cores, but each still starts 24 compilers. What grows is the time, and
  the sum: 4 builds took 12.3 GiB of the available memory and 34 GiB of
  commit, and left 21 GiB under the commit limit.

## The harness's share

Read with `-Harness`, during this ticket's own course: each open Claude Code
session's process and the helpers it keeps running (its MCP servers),
without its shells and what they run, which are the builds.

| Session, both of this repository | Resident | Private |
|---|---|---|
| no sub-agent open (its last was on 2026-12-19) | 190 | 288 |
| one open, this ticket's worker, during the run | 325 | 472 |

A sub-agent runs inside its session's process. The ticket divides the tree
by the number open, here one: **472 MiB private**, 325 resident. That counts
the whole session, which is also right for a worker with a session of its
own; the sub-agent alone added at most about 184 private, two sessions'
difference and not one session read twice. With one sub-agent open, nothing
here says what a second one adds. The desktop app itself is no worker's
share.

## The need

**The rule was changed.** The ticket's was: private bytes in place of
resident memory when they peak above it by more than a quarter. They do
(9344 against 4307), and it gave 12288:

```text
resident  (4307 + 325) MiB + a quarter = 5790, rounded up to 256: 5888
private   (9344 + 472) MiB + a quarter = 12270, rounded up to 256: 12288
```

But `shuyi-crew cap` divides the machine's free *physical* memory by the
need, and committed memory has another limit. At 12288 it fits 2 workers
with 32 GiB free, where 4 at once ran their builds in 12.3 GiB of it. So the
course's conductor overruled the rule on 2026-12-24: the need comes from the
resident peak, and is raised only as far as the commit limit asks.

**The check against the commit limit.** The most workers the cap would start
on free memory, at 9344 MiB of commit each, against what was free under the
limit at the same moment. The rows are the readings before the phases that
come nearest to it either way, and the whole machine, as if nothing else
ran:

| Available | Free commit | At 5888 | Commit | At 6144 | Commit |
|---|---|---|---|---|---|
| 34305 | 52776 | 5 | 46720 | 5 | 46720 |
| 35826 | 54687 | 6 | 56064, **over** | 5 | 46720 |
| 37098 | 56885 | 6 | 56064 | 6 | 56064 |
| 37457 | 57836 | 6 | 56064 | 6 | 56064 |
| 64957 (all) | 98749 (all) | 11 | 102784, **over** | 10 | 93440 |

5888 doesn't hold, and the next step of 256 does, in all of the readings:
the need is **6144**. The cap it gave was 5, with 34 GiB free.

**How thin that is.** At 6 workers 821 MiB of commit is left in the nearest
reading, with no harness's share counted, and only if all 6 builds peak in
the same second: the 4 measured together took 34990 MiB, 8748 each and not
9344. Another program that commits much and holds little breaks the check
unseen, because the cap doesn't read the commit limit. Ticket
[0220](../../tickets/open/0220-the-cap-weighs-committed-memory-against-the-commit-limit.md)
brings that in, and the need can then go back to 5888.

**For 0189**, whose samples are resident memory: compare them with the 5888
above. Nothing here speaks against its margin of a quarter: one worktree's
resident peak in a build went from 3183 to 4307 MiB, 35 % apart, so a single
sample needs it.

## What was tried, stopped or repeated

- **The trial of the floor**, before the run: `-Counts 1 -Phases build
  -FloorGiB 200`, a floor no machine here has. The script made its worktree
  and started the build, read 25 processes a second later, and stopped with
  "available memory 36738 MiB is under the floor of 200 GiB". One second
  after that its job was ended and its worktree and temporary folder were
  gone; the clone's list of worktrees was as long as before. It ends
  processes only through its job, so it can reach no other.
- **A first start failed at once** (a sum too large for a 32-bit number) and
  removed what it had made. Nothing of it is in the table.
- **nextest in 4 worktrees was begun three times and never finished.** The
  script itself failed 6.4 minutes into the first, at about 490 of 1316
  tests, on a process that ended while it was being read, and cleaned up.
  Fixed, it built 4 worktrees again without measuring and began that phase
  alone: dropped after 93 s (11 compilers of Nick's game at once), begun
  again, and dropped after 384 s at about 470 tests (5 compilers). Once
  again is what the ticket allows, so it stopped there, 44 minutes after
  the run began. For what they are worth, and used nowhere: the highest
  readings of the three were 1382 MiB resident and 391 private for one
  worktree, about nextest's at 1 and 2.
- **Two of the 4 worktrees of that first try failed one test**, which gives
  a pre-push hook 10 s to start: ticket
  [0219](../../tickets/open/0219-a-stopped-hooks-test-waits-for-its-hook.md).
