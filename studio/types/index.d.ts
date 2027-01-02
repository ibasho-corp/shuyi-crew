// Shuyi Studio's state contract: what the mod keeps in `$.state` for the
// session. The snapshot is the CLI's answer, kept as it came; the mod
// holds no state of its own beyond what it last read (ADR-0187 §6), and
// the one fact no snapshot can carry: this session's last refused edit.

/** A run's state, as the snapshot gives it. */
export type RunState = 'working' | 'needs-you' | 'waiting' | 'snag' | 'landed' | 'queued'

/** One piece on the board; `item` is a key, never drawn. */
export type Run = {
  item: string
  title: string | null
  group: string | null
  state: RunState
  reason: string | null
  review: 'sign-off' | 'batch' | null
  /**
   * The session working it (0086): the id the harness opens its worker by,
   * a key never drawn nor said; null with none, or idle, queued or landed.
   * Absent from a CLI before it.
   */
  session?: string | null
  /**
   * Whether a worker is at work on it (0089, 0186): a run of it is open,
   * not idle, and not one `step` started that no worker's handle is on.
   * `state` is `working` only where it is true. With none, a piece that
   * needs the user draws as an empty desk, and one that waits has no desk
   * (0173). Absent from a CLI before it, read as at work.
   */
  at_work?: boolean
  /**
   * Its change, for the user to look at and say yes or no to (0166):
   * `loaded` in this pane, or at `url` where there is one; `waiting` behind
   * another's; `conflict` with the main branch, so not shown. Absent when
   * it has none, and from a CLI before it.
   */
  preview?: { state: 'loaded' | 'waiting' | 'conflict'; url: string | null }
}

/** One of the conductor's groups, with the CLI's counts. */
export type Group = {
  name: string | null
  ready: number
  running: number
  waiting: number
  landed: number
  line: string | null
  /** Its place by when it was first named, which no new order changes (0281); `null` for the items in no group, absent from a CLI before it. */
  named?: number | null
}

/** What is marked next (0281): an item, a key never drawn, or a group by name. */
export type NextMark = { item: string } | { group: string }

/** Two runs that talk (3730). */
export type Thread = { runs: string[]; unread: number }

/** The run's cap, as `status` gives it (0003, 0050). */
export type Cap = {
  cap: number
  agents: number | null
  sessions: number
  bound: 'agents' | 'machine' | 'usage'
  sessions_bound: 'cores' | 'memory' | 'disk' | 'commit'
  why?: string
}

/** An open pull request of the course that isn't watched live (0257): its number, null where nothing said it yet; why, in the CLI's words; and since when, in seconds since the epoch, absent where not known and from a CLI before 0260. */
export type Unwatched = { number: number | null; title: string | null; why: string; since?: number }

/** An open pull request that is ready and the person's to merge (0304): its title, null where it isn't plain; its address, null where it has none; and why `shuyi-crew land` doesn't merge it, never drawn. */
export type MergePr = { number: number; title: string | null; url: string | null; why: string }

/** The answer of `shuyi-crew status --pane --json` (`shuyi-crew/status-pane/v1`). */
export type Snapshot = {
  schema: 'shuyi-crew/status-pane/v1'
  digest: string
  cap: Cap | null
  goal: string | null
  /** The course's workers are chats of their own (0244); absent when they aren't, and from a CLI before it. */
  chats?: boolean
  level: string | null
  runs: Run[]
  threads: Thread[]
  questions: number
  reviews: { waiting: number; batch: number }
  /** In the course's order of priority (0281). */
  groups: Group[]
  /** What is marked next and hasn't started, the first first (0281); absent when nothing is, and from a CLI before it. */
  next?: NextMark[]
  plan_age: number | null
  /** The `item` of this worktree's run, a key never drawn (0080); absent from a CLI before it. */
  me?: string | null
  /** The id of the session that conducts, a key never drawn (0262); absent from a CLI before it. */
  conductor?: string | null
  /** The course's open pull requests that aren't watched live (0257); absent when none, and from a CLI before it. */
  unwatched?: Unwatched[]
  /** The course's pull requests that are the person's to merge (0304); absent when none, and from a CLI before it. */
  to_merge?: MergePr[]
}

/**
 * This session's last refused edit (0080), which the CLI's snapshot can't
 * show, as a refused check writes no journal event: the refresh it came
 * after, and the timer's ticks left before the map stops drawing it.
 */
export type Refusal = { since: number; ticks: number }

/**
 * Why the last press on a desk, or on the "needs you" button for it (0208),
 * opened nothing (0186): the line under the map, and the `item` pressed, a
 * key never drawn, whose desk the map rings while the line is there.
 */
export type Unopened = { item: string; line: string }

/**
 * What a look for `shuyi-crew` found (0191): it runs, the system found no
 * such program, or it didn't answer (a timeout, a nonzero exit, any other
 * error). Only `missing` is called not installed.
 */
export type CrewState = 'runs' | 'missing' | 'silent'

/** Why a look didn't find `shuyi-crew` running (0191). */
export type Reason = {
  crew: 'missing' | 'silent'
  /** The reason in plain words, for the band. */
  plain: string
  /** What the system gave: the error's own text, or the exit code with the last line on stderr. */
  system: string
}

/** A look that didn't find `shuyi-crew` running: its reason, and when, in milliseconds since the epoch. */
export type FailedLook = Reason & { at: number }

/**
 * Why a refresh of the pane failed (0197): the project's folder is gone,
 * `shuyi-crew` couldn't be started, didn't answer in time, answered with an
 * error, or gave an answer that couldn't be read.
 */
export type FailureKind = 'gone' | 'not-started' | 'slow' | 'error' | 'unreadable'

/** A failed refresh: its kind, and the system's own words, never drawn in the pane. */
export type Failure = { kind: FailureKind; system: string }

/** What the pane says of an old reading: why no newer one came, and when it was read, in words; null where not known. */
export type OldReading = { kind: FailureKind; from: string | null }

/** What the mod found in a Crew repository: at the session's start, and at each look since. */
export type Cli = {
  /** The repository's root, which holds `shuyi-crew.ron`; found again in the same clone when it is gone (0197). */
  root: string
  /** What the looks for `shuyi-crew` found; `runs` once one found it, for good (0191). */
  crew: CrewState
  /** Its version, when it ran. */
  crewVersion: string | null
  /** This plugin's own version. */
  pluginVersion: string | null
}

/**
 * The band's install or update of `shuyi-crew` (0115): while cargo runs,
 * the last line it wrote; when it failed, why; `no-cargo` where Rust's
 * cargo isn't there to run it; `no-answer` where the press's own look got
 * no answer, so nothing was installed (0191).
 */
export type Install = { state: 'running' | 'failed' | 'no-cargo' | 'no-answer'; line: string }

/** The band's line on a chat past its compaction point (0190): drawn, or hidden by the person. */
export type LongChat = 'said' | 'hidden'

/**
 * The notices kept from the conductor's chat until its next prompt (0262):
 * the agent of each that only waits, and one line for each event.
 */
export type HeldNotices = { waits: string[]; events: string[] }

/**
 * Why a notice that needs nothing got through all the same (0262): Crew
 * wasn't found, this chat isn't the one that conducts, no course or run is
 * on, no more can be kept, Crew said no, it took too long, or the call failed.
 */
export type WhyThrough = 'no-crew' | 'not-conductor' | 'no-course' | 'no-room' | 'refused' | 'too-slow' | 'failed'

/** One such notice: when, in milliseconds since the epoch, which, what it came from, why, and what Crew or the system said. */
export type LetThrough = { at: number; kind: string; from: string; why: WhyThrough; said?: string }

declare module 'claude-code' {
  interface PluginState {
    'shuyi-studio': {
      snapshot: Shaped<Snapshot | null>
      cli: Shaped<Cli | null>
      /** The session's first and last look that didn't find shuyi-crew running, kept once it is found (0191): `/studio crew` shows them. */
      failedLooks: Shaped<{ first: FailedLook; last: FailedLook } | null>
      /** The session's last failed refresh, and when, kept after a good one (0197): `/studio crew` shows it. */
      readFailure: Shaped<(Failure & { at: number }) | null>
      /** The pane's line on its old reading, while refreshes have failed for 30 s or more (0197). */
      oldReading: Shaped<OldReading | null>
      /** The pull requests the pane says aren't watched live: those unwatched for more than five minutes at the last reading (0260). */
      unwatched: Shaped<Unwatched[]>
      /** The CLI's user text of each refused edit, by its tool call's id. */
      refused: Shaped<Record<string, string>>
      /** This session's last refused edit, while the map still draws it amber. */
      refusal: Shaped<Refusal | null>
      /** The last press's line, where it opened nothing, until the next press or that run changes (0186). */
      unopened: Shaped<Unopened | null>
      /** The ids of this session's agents (`$.agent.list()`): the workers the map may open (0086). Keys, never drawn. */
      agents: Shaped<string[]>
      /** Whether the app lists `mcp__ccd_window__open_session_in`: the map then opens a worker of any handle (0096). */
      canSplit: boolean
      /** In a worker's own chat: the peers' messages kept while it waits for the person, for its next turn (0097). */
      heldPeers: Shaped<string[]>
      /** In the conductor's chat: the notices that need nothing, kept for its next prompt (0262). Kept with the chat, so a resume brings them back. */
      heldNotices: Shaped<HeldNotices>
      /** The latest notices that need nothing and got through all the same, each with why (0262): never drawn, and kept with the chat for a later look. */
      letThrough: Shaped<LetThrough[]>
      /** Whether the person hid the band's notice. */
      isNoticeHidden: boolean
      /** The band's install or update of shuyi-crew, while it runs or once it failed (0115). */
      install: Shaped<Install | null>
      /** Whether the band asks for the marketplace's auto-update: once, for a copy a marketplace installed (0115). */
      asksAutoUpdate: boolean
      /** Whether the desktop knob's region failed since this load (0109): the pane draws the stops' buttons in its place. */
      isKnobDown: boolean
      /** Whether this chat conducts: it ran the conduct skill, or Crew names it as the one that runs the course (0262). The mod compacts it at 400K tokens (0122). Kept with the chat, so a resume brings it back (0190). */
      isConductor: boolean
      /** Whether the band asks for `/compact`, as the mod can't shorten the chat, or the person hid that line; null under the point (0190). */
      longChat: Shaped<LongChat | null>
    }
  }
}
