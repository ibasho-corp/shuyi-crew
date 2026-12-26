// Shuyi Studio's mod: it draws, and holds no rule (docs/studio-plugins.md).
// The rails are the settings hooks in claude-code.json, which run under
// the mods guard too; this module only reads `shuyi-crew` and draws.
//
// - It fails open: `session.start` looks for `shuyi-crew.ron` at the
//   repository's root, and every other hook hands its event on untouched
//   until it has found one (0108). Elsewhere it draws nothing, denies
//   nothing and prints nothing.
// - It refreshes on a 5 s timer and at each turn's end, each time calling
//   the store-only `shuyi-crew status --pane --json`, never a project
//   command. One that never ends is given up, a folder that is gone is
//   found again in the same clone, and a reading that gets old says so
//   with the reason (0197).
// - Where shuyi-crew is missing, didn't answer or is older than this
//   plugin, it looks again every 30 s until that is over (0191).
// - A press that would change the studio's state (the level) puts the
//   person's words in the chat and does nothing else; so does a drop of
//   the desktop's level knob (0099), whose words go in without the
//   engine's consent, as a drag is no press it counts. The viewing
//   controls change only what the person sees. A click on a worker on the
//   desktop map, or on its dot on the terminal, opens that worker (0086):
//   `$.ui.view`, else the app's split view, else a drafted line in the
//   prompt box; it changes nothing in the store. A piece that needs the
//   person with no worker at work is an empty desk (0089): a press on it
//   drafts `What went wrong with <title, else group>?` for a snag, `What
//   do you need from me on <title, else group>?` for a question (0173). One
//   that only waits has no desk. A worker that can't be opened says why in
//   a line under the map (0186). A worker that needs the person and is a
//   session of the desktop app opens an answer box in the map's place
//   (0097): its question, a field, and Send, which shows that session and
//   puts the words in its message box, where the person's own Enter sends
//   them. The pane
//   draws no thread button (Nick, 2026-12-17). A session's id is never
//   drawn or said.
// - It sends nothing anywhere: no `$.http`, `$.telemetry` or `$.model`; it
//   answers no tool call itself, and never allows one or sets a mode. The
//   answer box's words go to one other session of the person's on this
//   machine, on their Send (0097: `$.session.send`), where this mod takes
//   the message and its model never reads it. The
//   one exception is a press the person makes (0115): where shuyi-crew
//   isn't installed, or is older than this plugin, the band's one press
//   runs `cargo install shuyi-crew` at this plugin's version, cargo's own
//   fetch from crates.io. On Windows, which refuses to replace a running
//   program's file, it builds first and then sets the old program aside
//   for the moment the install takes (0223).
// - Every press answers at once or within a moment (0223): the band's crew
//   row starts its work (`startPress`), any other goes through `answer`.

import { atom, read, update } from 'claude-code'
import type { Register } from 'claude-code'

import type { Answering, Cli, FailedLook, Failure, Install, LongChat, OldReading, Reason, Refusal, Run, Snapshot, Unopened } from '../types'
import {
  BAR_HEIGHT,
  CHIP_HEIGHT,
  NEXT_GAP,
  CHIP_ROW_GAP,
  afterRefusal,
  atDesk,
  cardSvg,
  chipSvg,
  chipWords,
  chips,
  columnsFor,
  hitButtons,
  legendItems,
  mapAlt,
  mapAspect,
  mapSvg,
  mapWidthFor,
  knobProps,
  nextBarSvg,
  SLIDER_HEIGHT,
  sliderSvg,
  upNextAlt,
} from './map'
import {
  AUTO_UPDATE_WHERE,
  BUILD_DIR,
  COLOR,
  CREW_FILE,
  EDIT_TOOLS,
  LEVELS,
  LOCK_FILE,
  REFUSED,
  NO_PIECE_ASKS,
  SCHEMA,
  answerIn,
  answerMessage,
  arrival,
  asideName,
  asideNames,
  asksAutoUpdate,
  asksHere,
  asksWords,
  atWork,
  canMeet,
  bandColumns,
  bandRow,
  buildArgv,
  capLine,
  cargoRoot,
  cloneDir,
  crewNeed,
  crewVersion,
  emptyDeskDraft,
  errorWords,
  failedLooksText,
  fillRefusal,
  groupCounts,
  groupName,
  hasChanged,
  hasPieces,
  hasSession,
  heldWords,
  holdsWords,
  installArgv,
  isDesktopSession,
  isOlder,
  lastLine,
  levelInForce,
  levelLine,
  lookExit,
  lookFailure,
  mainCheckout,
  needsYou,
  nextAsking,
  oldLine,
  ownFiles,
  ownsCrew,
  parseSnapshot,
  peerNote,
  placeArgv,
  askedOf,
  questionOf,
  readFailureText,
  readingTime,
  runFailure,
  runName,
  whyClosed,
} from './model'
import type { BandSegment } from './model'
import { COMPACT_INSTRUCTIONS, LONG_CHAT_LINE, asksForCompact, compactsNow, isConductSkill } from './compact'

/** How long a toast about what needs the person stays (0208), in milliseconds: long enough to read a sentence. */
const TOAST_MS = 8000

/** The pane's id, and the command that opens it. */
const PANE = 'studio'

/** How often the pane refreshes, in milliseconds. */
const EVERY_MS = 5000

/**
 * How many of the timer's ticks a refused edit keeps this session's worker
 * amber on the map, unless a changed snapshot comes first: about a minute.
 */
const REFUSAL_TICKS = 12

/** The longest `cargo install shuyi-crew` is waited for: the most `$.process.run` waits. */
const INSTALL_MS = 600000

/** How often a chat that updates `shuyi-crew` says it still does (0223), and how long after the last time it counts as gone. */
const LOCK_BEAT_MS = 20000
const LOCK_STALE_MS = 120000

/** How often a chat waiting for another's update looks whether it is over (0223). */
const LOCK_POLL_MS = 3000

/** How often the mod looks for `shuyi-crew` again while it is missing, silent or older than this plugin (0191). */
const LOOK_EVERY_MS = 30000

/** The longest one look waits for `shuyi-crew --version`. */
const LOOK_MS = 5000

/** The CLI's timeout for one store-only read. */
const READ_MS = 10000

/** How many ticks a refresh may take before it is given up (0197): 25 s, longer than its two reads' timeouts together. */
const GIVE_UP_TICKS = 5

/** How many ticks refreshes must have failed for before the pane says its reading is old (0197): 30 s. */
const OLD_TICKS = 6

/** How many ticks pass between two reads of shuyi-crew's version (0197): 10 minutes. */
const VERSION_TICKS = 120

/** The app's tool that shows a desktop session beside this one (0081): the second way to open a worker. */
const OPEN_SESSION = 'mcp__ccd_window__open_session_in'

/** The app's tool that reads a session's transcript (0097): a worker's question is in it. */
const READ_SESSION = 'mcp__ccd_session_mgmt__list_events'

/** How many of a worker's last messages are read for its question. */
const QUESTION_ROWS = 12

/** A window this many cells wide or more opens the pane on its own. */
const WIDE = 140

const snapshot = atom({ plugin: 'shuyi-studio', key: 'snapshot' } as const, null, { shape: 'snapshot-1' })
const cli = atom({ plugin: 'shuyi-studio', key: 'cli' } as const, null, { shape: 'cli-2' })
const failedLooks = atom({ plugin: 'shuyi-studio', key: 'failedLooks' } as const, null, { shape: 'failedLooks-1' })
const readFailure = atom({ plugin: 'shuyi-studio', key: 'readFailure' } as const, null, { shape: 'readFailure-1' })
const oldReading = atom({ plugin: 'shuyi-studio', key: 'oldReading' } as const, null, { shape: 'oldReading-1' })
const refused = atom({ plugin: 'shuyi-studio', key: 'refused' } as const, {}, { shape: 'refused-1' })
const refusal = atom({ plugin: 'shuyi-studio', key: 'refusal' } as const, null, { shape: 'refusal-1' })
const unopened = atom({ plugin: 'shuyi-studio', key: 'unopened' } as const, null, { shape: 'unopened-1' })
const agents = atom({ plugin: 'shuyi-studio', key: 'agents' } as const, [], { shape: 'agents-1' })
const canSplit = atom({ plugin: 'shuyi-studio', key: 'canSplit' } as const, false)
const canRead = atom({ plugin: 'shuyi-studio', key: 'canRead' } as const, false)
const answering = atom({ plugin: 'shuyi-studio', key: 'answering' } as const, null, { shape: 'answering-3' })
const unplaced = atom({ plugin: 'shuyi-studio', key: 'unplaced' } as const, null, { shape: 'unplaced-2' })
const heldPeers = atom({ plugin: 'shuyi-studio', key: 'heldPeers' } as const, [], { shape: 'heldPeers-1' })
const isNoticeHidden = atom({ plugin: 'shuyi-studio', key: 'isNoticeHidden' } as const, false)
const isKnobDown = atom({ plugin: 'shuyi-studio', key: 'isKnobDown' } as const, false)
const isConductor = atom({ plugin: 'shuyi-studio', key: 'isConductor' } as const, false)
const longChat = atom({ plugin: 'shuyi-studio', key: 'longChat' } as const, null, { shape: 'longChat-1' })
const install = atom({ plugin: 'shuyi-studio', key: 'install' } as const, null, { shape: 'install-1' })
const asksUpdates = atom({ plugin: 'shuyi-studio', key: 'asksAutoUpdate' } as const, false)

/** The store's key for the auto-update ask, answered once for every session (0115). */
const ASKED_KEY = 'autoUpdateAsked'

/**
 * What a drawing hook goes by (0109): `cli`, which `session.start` writes
 * once it has found a `shuyi-crew.ron`, null until then and for good
 * elsewhere. Read through the engine, so a site the app draws before the
 * start has finished, a pane restored with the window or reopened after a
 * reload, is drawn again by that write. A gate on a module variable reads
 * nothing: the app keeps the empty answer, and the pane stays blank.
 */
async function started($: any): Promise<Cli | null> {
  return read($, cli)
}

/** The folder above `dir`, or `dir` at the top. */
function parentOf(dir: string): string {
  const cut = Math.max(dir.lastIndexOf('/'), dir.lastIndexOf('\\'))
  return cut <= 0 || /^[A-Za-z]:[\\/]?$/.test(dir) ? dir : dir.slice(0, cut)
}

/** Whether `path` is a file. */
async function isFile($: any, path: string): Promise<boolean> {
  try {
    return (await $.fs.stat(path)).kind === 'file'
  } catch {
    return false
  }
}

/**
 * The repository's root when it holds a `shuyi-crew.ron`, else null. As
 * `shuyi-crew hook` finds it: git's top level; where git can't run, the
 * folder and its parents.
 */
async function crewRoot($: any, cwd: string): Promise<string | null> {
  try {
    const git = await $.process.run(['git', 'rev-parse', '--show-toplevel'], { cwd, timeoutMs: 5000 })
    if (git.exitCode === 0) {
      const root = git.stdout.trim()
      return (await isFile($, `${root}/shuyi-crew.ron`)) ? root : null
    }
  } catch {
    // git can't run: look for the file itself.
  }
  for (let dir = cwd; ; dir = parentOf(dir)) {
    if (await isFile($, `${dir}/shuyi-crew.ron`)) return dir
    if (parentOf(dir) === dir) return null
  }
}

/** This plugin's version, from its manifest. */
async function ownVersion($: any): Promise<string | null> {
  try {
    const manifest = JSON.parse(await $.fs.read(`${$.plugin.root}/.claude-plugin/plugin.json`))
    return typeof manifest.version === 'string' ? manifest.version : null
  } catch {
    return null
  }
}

/** A look's answer (0191): `shuyi-crew` runs, or why it wasn't found running. */
type Answer = { crew: 'runs'; version: string | null } | Reason

/** Asks `shuyi-crew --version` once. */
async function askCrew($: any, root: string): Promise<Answer> {
  try {
    // The folder may have been found again elsewhere since (0197).
    const ran = await $.process.run(['shuyi-crew', '--version'], { cwd: active?.root ?? root, timeoutMs: LOOK_MS })
    return ran.exitCode === 0 ? { crew: 'runs', version: crewVersion(ran.stdout) } : lookExit(ran.exitCode, ran.stderr)
  } catch (err) {
    return lookFailure(err instanceof Error ? err.message : String(err))
  }
}

/** The look under way, with what it writes; null between looks. */
let looking: Promise<Answer> | null = null

/** Looks for `shuyi-crew` and settles the answer (0191), after any look under way: they never overlap. An update cut short is mended first (0223). */
async function look($: any, root: string, plugin: string | null): Promise<Answer> {
  while (looking !== null) await looking.catch(() => {})
  const mine = (async () => {
    await mend($, root)
    const answer = await askCrew($, root)
    if (answer.crew !== 'runs') await keepReason($, answer)
    await settle($, root, plugin, answer)
    return answer
  })().finally(() => {
    looking = null
  })
  looking = mine
  return mine
}

/** Keeps why a look failed, beside the session's first; only in `$.state`, sent nowhere. */
async function keepReason($: any, why: Reason): Promise<void> {
  try {
    const last: FailedLook = { ...why, at: await $.clock.now() }
    await update($, failedLooks, kept => ({ first: kept?.first ?? last, last }))
  } catch {
    // Not kept: the look's answer still stands.
  }
}

/**
 * Writes what a look found: the band, and the studio, which starts once
 * Crew runs. The looking goes on while the band still needs something. A
 * Crew that ran stays so: a later look that fails only keeps its reason.
 */
async function settle($: any, start: string, plugin: string | null, answer: Answer): Promise<void> {
  const before = active
  const root = before?.root ?? start
  const hasRun = before?.crew === 'runs'
  const found: Cli =
    answer.crew === 'runs'
      ? { root, crew: 'runs', crewVersion: answer.version, pluginVersion: plugin }
      : hasRun
        ? before
        : { root, crew: answer.crew, crewVersion: null, pluginVersion: plugin }
  const isNew = before === null || found.crew !== before.crew || found.crewVersion !== before.crewVersion
  active = found
  if (isNew) await update($, cli, () => found)
  const need = crewNeed(found.crew, found.crewVersion, found.pluginVersion)
  const said: Install | null = await read($, install)
  const isOver = answer.crew === 'runs' && (isNew || need === null)
  if (said !== null && (isOver || (said.state === 'no-answer' && answer.crew !== 'silent'))) await update($, install, () => null)
  if (need === null) stopLooking()
  else keepLooking($, root, plugin)
  if (answer.crew === 'runs') startRefreshing($)
}

let lookTimer: { cancel: () => void } | null = null

/** Starts the slow look, once; a tick while a look or a press is under way starts none. */
function keepLooking($: any, root: string, plugin: string | null): void {
  if (lookTimer !== null) return
  lookTimer = $.clock.every(LOOK_EVERY_MS, () => {
    if (looking === null && !isPressed) void look($, root, plugin).catch(() => {})
  })
}

function stopLooking(): void {
  lookTimer?.cancel()
  lookTimer = null
}

/**
 * Whether the band asks for the marketplace's auto-update (0115): never
 * where it was answered or the settings turn it on, or for a copy no
 * marketplace installed.
 */
async function asksForUpdates($: any): Promise<boolean> {
  try {
    const isAnswered = (await $.store.get(ASKED_KEY)) === true
    let known: unknown = null
    try {
      known = await $.settings.get({ key: 'extraKnownMarketplaces' })
    } catch {
      // No settings read: the ask stands.
    }
    return asksAutoUpdate(String($.plugin.root), known, isAnswered)
  } catch {
    return false
  }
}

/** The auto-update ask, answered: never asked again, in any session. */
async function answerUpdates($: any): Promise<void> {
  await update($, asksUpdates, () => false)
  try {
    await $.store.set(ASKED_KEY, true)
  } catch {
    // Not kept: asked again next session.
  }
}

let isTimed = false

/** Starts the refresh timer once: at the start where shuyi-crew runs, or once a look finds it. */
function startRefreshing($: any): void {
  if (isTimed) return
  isTimed = true
  $.clock.every(EVERY_MS, () => beat($))
  void refresh($)
  void refreshAgents($)
}

/** Whether a press on the band's crew row is under way, its install with it: no other press or slow look starts then. */
let isPressed = false

/**
 * Starts the work of a press on the band's crew row and returns (0223): a
 * press whose handler waits past ten seconds is reported as failed. The
 * band and the toasts say how the work goes; `say` says an error in it.
 */
function startPress($: any, work: () => Promise<void>, say: (why: string) => unknown): void {
  if (isPressed) return
  isPressed = true
  void work()
    .catch(err => say(errorWords(err)))
    .catch(err => $.ui.toast(`Shuyi Studio couldn't finish that press: ${errorWords(err)}`))
    .finally(() => {
      isPressed = false
    })
}

/**
 * Runs any other press's work and answers once it is done, or after a
 * moment while it goes on (0223). An error in it is said in a toast.
 */
async function answer($: any, work: () => Promise<unknown>): Promise<void> {
  const done = work().catch(err => $.ui.toast(`That press didn't work: ${errorWords(err)}`))
  await Promise.race([done, $.clock.sleep(PRESS_WAIT_MS)])
}

/** The press "Look again" (0191): one look now, and never an install. */
async function lookNow($: any, root: string, plugin: string | null): Promise<void> {
  const answer = await look($, root, plugin)
  if (answer.crew === 'runs') sayHere($, answer.version, plugin)
}

/** Says Shuyi Crew was found with nothing installed, unless it is still too old. */
function sayHere($: any, version: string | null, plugin: string | null): void {
  if (crewNeed('runs', version, plugin) !== null) return
  $.ui.toast(`Shuyi Crew ${version ?? ''} is already here: the studio is on.`.replace('  ', ' '))
}

/** Cargo's root on Windows (0223); null on any other system, which lets a running program's file be replaced. */
async function windowsCargo($: any, cwd: string): Promise<string | null> {
  if ((await $.env.get('OS')) !== 'Windows_NT') return null
  return cargoRoot(await $.env.get('CARGO_INSTALL_ROOT'), await $.env.get('CARGO_HOME'), await $.env.get('USERPROFILE'), cwd)
}

/** What cargo's bin folder holds of Shuyi Crew's: whether the program is there, and the names set aside, the newest first. */
async function crewFiles($: any, cargo: string): Promise<{ isThere: boolean; aside: string[] }> {
  let names: string[] = []
  try {
    names = ((await $.fs.list(`${cargo}/bin`)) as { name: string }[]).map(entry => entry.name)
  } catch {
    // No such folder: nothing is installed.
  }
  return { isThere: names.includes(CREW_FILE), aside: asideNames(names) }
}

/** One chat's hold on the update (0223). */
type Lock = { isMine: () => Promise<boolean>; release: () => Promise<void> }

/**
 * Takes the update for this chat (0223), or null while another chat of
 * this computer has it: a file in cargo's root, written again every 20 s.
 * One not written for two minutes is a chat that ended, and is taken over.
 */
async function lockUpdate($: any, cargo: string): Promise<Lock | null> {
  const path = `${cargo}/${LOCK_FILE}`
  const words = 'Shuyi Studio is updating shuyi-crew.\n'
  let version = 0
  try {
    const held = await $.fs.stat(path)
    if (Math.abs((await $.clock.now()) - held.mtimeMs) < LOCK_STALE_MS) return null
    version = held.version ?? 0
  } catch {
    // None there.
  }
  const taken = await $.fs.write(path, words, { ifVersion: version })
  if (!taken.isSet) return null
  version = taken.version
  let isHeld = true
  let beating: Promise<void> = Promise.resolve()
  const beatOnce = () => {
    beating = beating.then(async () => {
      if (!isHeld) return
      try {
        const again = await $.fs.write(path, words, { ifVersion: version })
        isHeld = again.isSet
        version = again.version
      } catch {
        // Not written: the next time.
      }
    })
    return beating
  }
  const timer = $.clock.every(LOCK_BEAT_MS, beatOnce)
  return {
    isMine: async () => {
      await beatOnce()
      return isHeld
    },
    release: async () => {
      timer.cancel()
      await beating
      try {
        if (isHeld) await $.fs.remove(path, { ifVersion: version })
      } catch {
        // Left: it counts as gone after two minutes.
      }
    },
  }
}

/**
 * Puts right what an update cut short left (0223), its lock held: with no
 * program in place, the newest one set aside goes back; any other set
 * aside is removed, but for one Windows refuses, as something still runs it.
 */
async function putRight($: any, cargo: string): Promise<void> {
  let { isThere, aside } = await crewFiles($, cargo)
  for (const name of aside) {
    try {
      if (isThere) await $.fs.remove(`${cargo}/bin/${name}`)
      else {
        await $.fs.rename(`${cargo}/bin/${name}`, `${cargo}/bin/${CREW_FILE}`)
        isThere = true
      }
    } catch {
      // Refused: the next look tries again.
    }
  }
}

/** Mends an update cut short (0223), before each look; one under way, in this chat or another, is left alone. */
async function mend($: any, root: string): Promise<void> {
  try {
    const cargo = await windowsCargo($, root)
    if (cargo === null || (await crewFiles($, cargo)).aside.length === 0) return
    const lock = await lockUpdate($, cargo)
    if (lock === null) return
    try {
      await putRight($, cargo)
    } finally {
      await lock.release()
    }
  } catch {
    // Not mended: the look goes on, and the next one tries again.
  }
}

/** Runs one cargo command to its end: null when it went well, else why not, in the band's words. */
async function runCargo($: any, cwd: string, argv: string[]): Promise<string | null> {
  try {
    const ran = await $.process.run(argv, { cwd, timeoutMs: INSTALL_MS })
    return ran.exitCode === 0 ? null : lastLine(ran.stderr) || `cargo exited ${ran.exitCode}`
  } catch (err) {
    return `cargo didn't run: ${err instanceof Error ? err.message : String(err)}`
  }
}

/** Whether the program in cargo's bin folder is there and cargo's own record names it as `shuyi-crew`'s (0223). */
async function isCargos($: any, cwd: string, cargo: string): Promise<boolean> {
  if (!(await crewFiles($, cargo)).isThere) return false
  try {
    const ran = await $.process.run(['cargo', 'install', '--list'], { cwd, timeoutMs: READ_MS })
    return ran.exitCode === 0 && ownsCrew(ran.stdout)
  } catch {
    return false
  }
}

/**
 * The install on Windows, its lock held (0223). Windows refuses to replace
 * a running program's file but lets it be renamed, so an update builds in
 * full first, then sets the old program aside and has cargo install what
 * was built: only for that moment is there no `shuyi-crew`. A step that
 * fails puts the old one back. A failed build is kept for the next press.
 */
async function replaceCrew($: any, cwd: string, cargo: string, version: string | null, lock: Lock): Promise<string | null> {
  if (!(await isCargos($, cwd, cargo))) return runCargo($, cwd, installArgv(version))
  const unbuilt = await runCargo($, cwd, buildArgv(version, cargo))
  if (unbuilt !== null) return unbuilt
  if (!(await lock.isMine())) return 'another chat took the update over'
  const file = `${cargo}/bin/${CREW_FILE}`
  const aside = `${cargo}/bin/${asideName(await $.clock.now())}`
  try {
    await $.fs.rename(file, aside)
  } catch (err) {
    return `the old version couldn't be set aside: ${errorWords(err)}`
  }
  const unplaced = await runCargo($, cwd, placeArgv(version, cargo))
  if (unplaced !== null) {
    try {
      await $.fs.rename(aside, file)
    } catch {
      if (!(await crewFiles($, cargo)).isThere) return `${unplaced} (the old version isn't back yet: the next look tries again)`
    }
    return unplaced
  }
  try {
    // A bare name under `cwd`, so no path is ever quoted for `cmd`.
    await $.process.run(['cmd', '/d', '/c', 'rmdir', '/s', '/q', BUILD_DIR], { cwd: cargo, timeoutMs: 60000 })
  } catch {
    // Left: the next update builds in it, and removes it.
  }
  return null
}

/** `replaceCrew` for one chat at a time (0223): another chat's update is waited for, and this one runs only if it is still needed. */
async function installOnWindows($: any, cwd: string, cargo: string, version: string | null): Promise<string | null> {
  let lock = await lockUpdate($, cargo)
  const hasWaited = lock === null
  if (hasWaited) await update($, install, () => ({ state: 'running', line: 'another chat is installing it, and this one waits for it' }))
  while (lock === null) {
    await $.clock.sleep(LOCK_POLL_MS)
    lock = await lockUpdate($, cargo)
  }
  try {
    await putRight($, cargo)
    if (hasWaited) {
      const now = await askCrew($, cwd)
      if (now.crew === 'runs' && crewNeed('runs', now.version, version) === null) return null
      await update($, install, () => BUILDING)
    }
    return await replaceCrew($, cwd, cargo, version, lock)
  } finally {
    await lock.release()
  }
}

/** What the band says while cargo builds. */
const BUILDING: Install = { state: 'running', line: 'cargo is building it, which takes a few minutes' }

/**
 * The work of the band's one press (0115): looks first (0191), as a Crew that runs and
 * isn't older is never installed over, nor one that didn't answer; else
 * installs `shuyi-crew` at this plugin's version with cargo, the band
 * saying it runs. Once it runs, the studio starts as if it always had; where cargo is missing,
 * or the install fails, the band says why and offers the press again.
 */
async function installCrew($: any, root: string, version: string | null): Promise<void> {
  const here = await look($, root, version)
  if (here.crew === 'silent') {
    await update($, install, () => ({ state: 'no-answer', line: here.plain }))
    return
  }
  if (here.crew === 'runs' && crewNeed('runs', here.version, version) === null) {
    sayHere($, here.version, version)
    return
  }
  try {
    const cargo = await $.process.run(['cargo', '--version'], { cwd: root, timeoutMs: 10000 })
    if (cargo.exitCode !== 0) throw new Error('cargo failed')
  } catch {
    await update($, install, () => ({ state: 'no-cargo', line: '' }))
    return
  }
  await update($, install, () => BUILDING)
  const cargo = await windowsCargo($, root)
  const failure = cargo === null ? await runCargo($, root, installArgv(version)) : await installOnWindows($, root, cargo, version)
  if (failure !== null) {
    await update($, install, () => ({ state: 'failed', line: failure }))
    return
  }
  const now = await look($, root, version)
  if (now.crew !== 'runs') {
    const said: Install =
      now.crew === 'silent'
        ? { state: 'no-answer', line: now.plain }
        : {
            state: 'failed',
            line: "cargo installed it, but this app can't start it: add Cargo's bin folder to PATH and restart the app",
          }
    await update($, install, () => said)
    return
  }
  if (crewNeed('runs', now.version, version) !== null) {
    // Another file of the name comes first on PATH (0223): it isn't cargo's, so it isn't touched.
    const line = `cargo installed it, but this app starts another shuyi-crew, ${now.version}: put Cargo's bin folder first on PATH and restart the app`
    await update($, install, () => ({ state: 'failed', line }))
    return
  }
  await update($, install, () => null)
  $.ui.toast(`Shuyi Crew ${now.version ?? ''} is installed: the studio is on.`.replace('  ', ' '))
}

let lastUsage = ''
/** How many refreshes have started: a refusal lasts until one started after it brings a changed snapshot. */
let refreshes = 0

/** The timer's ticks since the refreshing began: what the bounds below count in, as no awaited call can hold it. */
let ticks = 0

/** One refresh under way (0197): once `reading` is no longer it, whatever it still gets changes nothing. */
type Reading = {
  id: number
  /** The tick it started at. */
  started: number
  /** The tick since which nothing was read: its own start, or that of the one it took the place of. */
  since: number
  /** What it waits on, in words, for the reason kept. */
  waitsOn: string
}

let reading: Reading | null = null
/** The tick since which every refresh failed; null after a good one. */
let failingSince: number | null = null
/** Why the last failed refresh failed. */
let lastFailure: Failure | null = null
/** When the last good refresh was, in milliseconds since the epoch. */
let lastRead: number | null = null
/** The clone's git folder, noted at the start: a folder found again must be of this clone (0197). */
let clone: string | null = null

/** One tick of the timer: gives up a refresh past its bound, reads again, and says so once the reading is old (0197). */
function beat($: any): void {
  ticks += 1
  if (reading !== null && ticks - reading.started >= GIVE_UP_TICKS) {
    const seconds = (GIVE_UP_TICKS * EVERY_MS) / 1000
    fail($, reading, { kind: 'slow', system: `given up after ${seconds} seconds, still waiting on ${reading.waitsOn}` })
  }
  void fadeRefusal($)
  void refresh($)
  void refreshAgents($)
  if (failingSince !== null && ticks - failingSince >= OLD_TICKS) void sayOld($).catch(() => {})
  if (ticks % VERSION_TICKS === 0) readVersion($)
}

/** Reads the version of a Crew that runs again (0197), unless a look or a press is under way: it may have been replaced. */
function readVersion($: any): void {
  if (active === null || looking !== null || isPressed) return
  void look($, active.root, active.pluginVersion).catch(() => {})
}

/** One tick of the timer: a refused edit's amber fades when its ticks run out. */
async function fadeRefusal($: any): Promise<void> {
  const now: Refusal | null = await read($, refusal)
  if (now === null) return
  await update($, refusal, () => (now.ticks <= 1 ? null : { ...now, ticks: now.ticks - 1 }))
}

/** Ends `mine` as failed (0197), unless it was given up or replaced before; what the pane drew stays. */
function fail($: any, mine: Reading, why: Failure): void {
  if (reading !== mine) return
  reading = null
  failingSince ??= mine.since
  lastFailure = why
  void keepFailure($, why)
}

/** Keeps the last failed refresh's reason, for `/studio crew`; only in `$.state`, sent nowhere (0197). */
async function keepFailure($: any, why: Failure): Promise<void> {
  try {
    const at: number = await $.clock.now()
    await update($, readFailure, () => ({ ...why, at }))
  } catch {
    // Not kept: the pane's line still says the reason.
  }
}

/** Has the pane say how old its reading is and why (0197). */
async function sayOld($: any): Promise<void> {
  const why = lastFailure
  if (why === null) return
  const now: number = await $.clock.now()
  const said: OldReading = { kind: why.kind, from: lastRead === null ? null : readingTime(lastRead, now) }
  const before: OldReading | null = await read($, oldReading)
  if (before !== null && before.kind === said.kind && before.from === said.from) return
  // A good read that came meanwhile wins.
  await update($, oldReading, kept => (failingSince === null ? kept : said))
}

/** The clone's common git folder as seen from `dir`, slashes forward; null where git can't say. */
async function cloneOf($: any, dir: string): Promise<string | null> {
  try {
    const ran = await $.process.run(['git', 'rev-parse', '--path-format=absolute', '--git-common-dir'], { cwd: dir, timeoutMs: 5000 })
    return ran.exitCode === 0 ? cloneDir(ran.stdout) : null
  } catch {
    return null
  }
}

/** Whether `root` is still a checkout: an emptied folder a removed worktree left behind is none. */
async function isCheckout($: any, root: string): Promise<boolean> {
  if (await isFile($, `${root}/shuyi-crew.ron`)) return true
  try {
    await $.fs.stat(`${root}/.git`)
    return true
  } catch {
    return false
  }
}

/**
 * The project's folder once `root` is gone (0197): from the session's
 * folder of now, else the clone's main checkout; null when neither is a
 * checkout of the same clone, as another project's course is never shown.
 */
async function findAgain($: any): Promise<string | null> {
  if (clone === null) return null
  let near: string | null = null
  try {
    near = await crewRoot($, await $.session.cwd())
  } catch {
    // No folder of the session's: the main checkout.
  }
  if (near !== null && (await cloneOf($, near)) === clone) return near
  const main = mainCheckout(clone)
  if (main === null || !(await isFile($, `${main}/shuyi-crew.ron`))) return null
  return (await cloneOf($, main)) === clone ? main : null
}

/** The usage window's hand-off under way: one that never settles is waited for once, by one refresh (0197). */
let handing: Promise<void> | null = null

/** Hands the session's usage window to the cap (0050) when it changed. */
async function handUsage($: any, root: string): Promise<void> {
  try {
    const usage = JSON.stringify(await $.session.usage())
    if (usage === lastUsage) return
    await $.process.run(['shuyi-crew', 'usage', 'record', '--harness', 'claude-code'], {
      cwd: root,
      stdin: usage,
      timeoutMs: READ_MS,
    })
    lastUsage = usage
  } catch {
    // No usage reading: the cap is the machine's.
  }
}

/**
 * Reads the snapshot again: first hands the session's usage window to the
 * cap (0050), then asks for the store-only snapshot. One runs at a time;
 * one the person asked for (`/studio`) takes the place of any under way
 * (0197). A failed one leaves what the pane drew, and keeps its reason.
 */
async function refresh($: any, isAsked = false): Promise<void> {
  if (active === null || (reading !== null && !isAsked)) return
  const mine: Reading = { id: ++refreshes, started: ticks, since: reading?.since ?? ticks, waitsOn: '' }
  reading = mine
  try {
    const why = await readStudio($, mine, active)
    if (why !== null) fail($, mine, why)
  } catch (err) {
    fail($, mine, { kind: 'unreadable', system: err instanceof Error ? err.message : String(err) })
  } finally {
    if (reading === mine) reading = null
  }
}

/** The work of one refresh: null when it went well or is no longer the one under way, else why it failed. */
async function readStudio($: any, mine: Reading, found: Cli): Promise<Failure | null> {
  const isOver = () => reading !== mine
  mine.waitsOn = "the project's folder"
  let root = found.root
  if (!(await isCheckout($, root))) {
    const again = await findAgain($)
    if (isOver()) return null
    if (again === null) return { kind: 'gone', system: `no checkout at ${root}, and none of its clone found` }
    root = again
    active = { ...(active ?? found), root }
    await update($, cli, () => active)
    if (isOver()) return null
  }
  mine.waitsOn = 'the usage window'
  if (handing === null) {
    handing = handUsage($, root).finally(() => {
      handing = null
    })
    await handing
    if (isOver()) return null
  }
  mine.waitsOn = 'what the pane drew'
  const before: Snapshot | null = await read($, snapshot)
  if (isOver()) return null
  // `--whole`: the mod reads the snapshot past the conductor's bound (0122).
  const argv = ['shuyi-crew', 'status', '--pane', '--json', '--whole']
  if (before !== null) argv.push('--since', before.digest)
  mine.waitsOn = 'shuyi-crew status'
  let ran: { exitCode: number; stdout: string; stderr: string }
  try {
    ran = await $.process.run(argv, { cwd: root, timeoutMs: READ_MS })
  } catch (err) {
    return runFailure(err instanceof Error ? err.message : String(err))
  }
  if (isOver()) return null
  if (ran.exitCode !== 0) return { kind: 'error', system: lookExit(ran.exitCode, ran.stderr).system }
  const answer = parseSnapshot(ran.stdout)
  if (answer === null) return { kind: 'unreadable', system: `${ran.stdout.length} characters that are no ${SCHEMA}` }
  mine.waitsOn = 'drawing the answer'
  const at: number = await $.clock.now()
  if (isOver()) return null
  if (answer !== 'unchanged') await update($, snapshot, (kept: Snapshot | null) => (isOver() ? kept : answer))
  if (isOver()) return null
  lastRead = at
  failingSince = null
  if ((await read($, oldReading)) !== null && !isOver()) await update($, oldReading, () => null)
  if (answer === 'unchanged' || isOver()) return null
  // A press's line goes once its run reads otherwise (0186).
  const said: Unopened | null = await read($, unopened)
  if (said !== null && !isOver() && hasChanged(said.item, before, answer)) await update($, unopened, () => null)
  // The answer box goes once its piece needs nothing more, or another worker has it (0097).
  const box: Answering | null = await read($, answering)
  if (box !== null && !isOver()) {
    const of = (board: Snapshot | null) => board?.runs.find(run => run.item === box.item)
    const run = of(answer)
    if (run?.state !== 'needs-you' || run.session !== of(before)?.session) {
      // Words handed over answered this question, not its next one.
      if (box.sent !== null) typed.delete(box.item)
      await closeBox($)
    }
  }
  // The next snapshot that changes ends a refused edit's amber (0080).
  const held: Refusal | null = await read($, refusal)
  if (held !== null && !isOver() && mine.id > held.since && answer.digest !== before?.digest) await update($, refusal, () => null)
  // The toast names what came, and the button's next press goes there (0208).
  const came = before === null || isOver() ? null : arrival(before, answer)
  if (came !== null) {
    if (came.item !== null) arrived = came.item
    $.ui.toast(came.text, { timeoutMs: TOAST_MS })
  }
  return null
}

/** The CLI's user text for a refused edit of `path`, or null. */
async function userText($: any, root: string, path: string): Promise<string | null> {
  try {
    const ran = await $.process.run(['shuyi-crew', 'claim', '--check', path, '--json'], {
      cwd: root,
      timeoutMs: 15000,
    })
    const answer = JSON.parse(ran.stdout)
    return typeof answer.user === 'string' && answer.user !== '' ? answer.user : null
  } catch {
    return null
  }
}

/**
 * Reads this session's agents again (0086), the ids `$.agent.list()` gives,
 * and whether the app lists its split view (0096): a worker opens when its
 * `session` is among the agents, or, with the split view listed, when it is
 * any other handle, such as a desktop session the user started.
 */
async function refreshAgents($: any): Promise<void> {
  try {
    const ids = ((await $.agent.list()) as { id: string }[]).map(a => a.id).sort()
    const before: string[] = await read($, agents)
    if (ids.join('\n') !== before.join('\n')) await update($, agents, () => ids)
  } catch {
    // No list: no helper is drawn as one to open.
  }
  try {
    const names = ((await $.tool.list()) as { name: string }[]).map(t => t.name)
    const listed = names.includes(OPEN_SESSION)
    if (listed !== (await read($, canSplit))) await update($, canSplit, () => listed)
    const reads = names.includes(READ_SESSION)
    if (reads !== (await read($, canRead))) await update($, canRead, () => reads)
  } catch {
    // No list: only a helper is drawn as one to open.
  }
}

/**
 * Opens the worker of `run` (0086), on a press: its conversation in view
 * (`$.ui.view`, which only a press may move); on a deny, the app's split
 * view where the tool is listed (a desktop session's id, which no agent
 * holds, is denied the view: Claude Code's `UiViewResult`, 0096); else, or when that fails, a draft in the
 * prompt box naming the worker by its title or group, never its id, and
 * the line saying why nothing opened (0186). On
 * the terminal a toast says how to come back, as the viewed worker takes
 * the prompt's next Enter. Answers null once something opened, else the line.
 */
async function open($: any, run: Run, surface: string): Promise<string | null> {
  const name = runName(run)
  const session = run.session
  if (typeof session === 'string' && session !== '') {
    try {
      const viewed = await $.ui.view({ agentId: session })
      if (viewed?.deny === undefined) {
        if (surface === 'terminal') {
          $.ui.toast(`Showing ${name}: your next prompt goes to it. Pick the main conversation in the tasks list to come back.`)
        }
        return null
      }
    } catch {
      // Not viewed: the next way.
    }
    if (await showBeside($, run)) return null
  }
  const line = await sayWhy($, run)
  await $.prompt.fill({ text: `open the session of ${name}` })
  return line
}

/** Shows the desktop session of `run` in the app's split view; whether it did. */
async function showBeside($: any, run: Run): Promise<boolean> {
  try {
    const tools = (await $.tool.list()) as { name: string }[]
    if (!tools.some(t => t.name === OPEN_SESSION)) return false
    const ran = await $.tool.call({
      tool: OPEN_SESSION,
      session_id: run.session,
      target: 'split',
      consent: `Pressed ${runName(run)} in Shuyi Studio`,
    })
    return ran?.deny === undefined && ran?.isError !== true
  } catch {
    return false
  }
}

/** The words typed in the answer box and not yet sent, by the piece's `item`: Back and a second press lose none (0097). */
const typed = new Map<string, string>()

/** Whether a press on `run` opens the answer box (0097): it needs the person, and its worker is a session of the desktop app that can be shown and read. */
async function hasBox($: any, run: Run): Promise<boolean> {
  return run.state === 'needs-you' && isDesktopSession(run) && (await read($, canSplit)) && (await read($, canRead))
}

/** The question `run`'s worker gave Crew, and the answers it offers (0097); null when it gave none. */
async function askedCrew($: any, run: Run): Promise<ReturnType<typeof askedOf>> {
  if (active === null) return null
  try {
    const ran = await $.process.run(['shuyi-crew', 'journal', 'question', run.item], { cwd: active.root, timeoutMs: LOOK_MS })
    return ran.exitCode === 0 ? askedOf(ran.stdout) : null
  } catch {
    return null
  }
}

/** The question read in the chat of `run`'s worker, for one that gave Crew none (0097); null when it can't be read. */
async function askedChat($: any, run: Run): Promise<string | null> {
  try {
    const ran = await $.tool.call({
      tool: READ_SESSION,
      session_id: run.session,
      limit: QUESTION_ROWS,
      consent: `Pressed ${runName(run)} in Shuyi Studio`,
    })
    if (ran?.deny === undefined && ran?.isError !== true && typeof ran?.text === 'string') return questionOf(ran.text)
  } catch {
    // Not read: the box says where the question is.
  }
  return null
}

/** Opens the answer box on `run` (0097): its question from Crew, else from the worker's own chat, never from the conductor's. */
async function openBox($: any, run: Run): Promise<void> {
  const asked = await askedCrew($, run)
  const question = asked?.question ?? (await askedChat($, run))
  await update($, answering, () => ({ item: run.item, question, choices: asked?.choices ?? [], words: typed.get(run.item) ?? '', failure: null, sent: null }))
}

/** Closes the answer box: the pane draws the map again. */
async function closeBox($: any): Promise<void> {
  if ((await read($, answering)) !== null) await update($, answering, () => null)
}

/**
 * Send, in the answer box (0097). No call of the engine submits to another
 * session as its user (Claude Code 2.1.355: `$.session.send` is framed as
 * a peer's, and `$.prompt.submit` is this session's own), and a receiver
 * may key no guard on who a message says it is from. So the words only
 * ever become a draft: the worker's chat is shown beside this one, this
 * mod there puts them in its message box (`session.receive`, below), and
 * the person's own Enter sends them. Shown first, as a session with no box
 * drawn takes no draft. Delivered isn't yet in the box, and this chat can't
 * see that one's: so the words stay here either way, until its worker goes on.
 */
async function sendAnswer($: any, run: Run, value: string): Promise<void> {
  const words = value.trim()
  if (words === '') return
  typed.set(run.item, words)
  let failure: string | null = "Its chat couldn't be shown, so your words are still here."
  if (await showBeside($, run)) {
    failure = "Its chat is open, but your words couldn't be put there: copy them over."
    try {
      const sent = await $.session.send({ to: run.session, text: answerMessage(words) })
      if (sent?.isDelivered === true) failure = null
    } catch {
      // Not sent: the box says so.
    }
  }
  const why = failure
  await update($, answering, (box: Answering | null) => (box === null ? null : { ...box, words, failure: why, sent: why === null ? words : null }))
}

/**
 * The gaps between the tries to put an answer in this chat's message box
 * (0097), in milliseconds, about 25 s in all: a chat shown a moment ago may
 * draw its box late.
 */
const FILL_GAPS_MS = [250, 500, 1000, 2000, 4000, 7000, 10000]

/** Which answer is on its way into the message box: a newer one, or a prompt sent, ends the older one's tries. */
let placing = 0

/**
 * Puts the person's answer in this chat's message box as a draft, trying
 * again while the box can't take it (0097), and never twice: it reads the
 * box before each try, as one that got no answer may have landed. Words it
 * can't place are kept in the band, with a button that sends them.
 */
async function place($: any, words: string): Promise<void> {
  const mine = ++placing
  const isOver = () => mine !== placing
  let was: string | null = null
  let refusal = 'unknown'
  await update($, unplaced, () => null)
  for (const gap of [0, ...FILL_GAPS_MS]) {
    if (gap > 0) await $.clock.sleep(gap)
    if (isOver()) return
    try {
      const { text } = await $.prompt.read()
      if (isOver()) return
      if (holdsWords(text, words, was)) return placed($)
      const filled = await $.prompt.fill(text.trim() === '' ? { text: words } : { text: `\n${words}`, mode: 'append' })
      if (filled.isFilled) return isOver() ? undefined : placed($)
      const said = fillRefusal(filled)
      refusal = said.why
      was = said.mayHaveLanded ? text : null
    } catch (err) {
      refusal = errorWords(err)
    }
    // The cause, never the person's words.
    $.ui.log(`Shuyi Studio: the answer isn't in the message box yet: ${refusal}`, { to: 'debug' })
  }
  if (isOver()) return
  if (was !== null) {
    const { text } = await $.prompt.read()
    if (isOver()) return
    if (holdsWords(text, words, was)) return placed($)
  }
  $.ui.log(`Shuyi Studio: the answer couldn't be put in the message box: ${refusal}`, { to: 'debug' })
  const why = refusal
  await update($, unplaced, () => ({ words, why }))
}

/** Says that the answer waits in the message box. */
function placed($: any): void {
  $.ui.toast('Your answer is in the message box: press Enter to send it.', { timeoutMs: TOAST_MS })
}

/**
 * Sends the answer the message box didn't take, on the person's press on the
 * button beside it in this very chat (0097): the engine counts a turn that
 * such a press starts as theirs, and the button's row shows the whole words.
 */
async function sendUnplaced($: any, words: string): Promise<void> {
  const sent = await $.prompt.submit({ text: words, asUser: true, consent: 'Pressed Send beside the answer in Shuyi Studio' })
  if (sent?.drop === undefined) await update($, unplaced, () => null)
  else $.ui.toast("Your answer wasn't sent: try again, or type it.", { timeoutMs: TOAST_MS })
}

/** Whether a prompt from `origin` is the person's: typed here or in a client of theirs, through the app, or by a press of theirs on a plugin's button. */
function isThePersons(origin: { kind: string; asUser?: boolean } | undefined): boolean {
  return origin === undefined || ['composer', 'bridge', 'sdk'].includes(origin.kind) || (origin.kind === 'plugin' && origin.asUser === true)
}

/** This run's own files, once Crew said them, by its `item`: read once, as they are its footprint. */
let mineFiles: { item: string; files: string[] } | null = null

/** This run's own files (0097); null where Crew names none. */
async function filesHere($: any, item: string): Promise<string[] | null> {
  if (mineFiles?.item === item) return mineFiles.files
  if (active === null) return null
  try {
    const ran = await $.process.run(['shuyi-crew', 'announce', item, '--json'], { cwd: active.root, timeoutMs: FILES_MS })
    const files = ran.exitCode === 0 ? ownFiles(ran.stdout) : null
    if (files !== null) mineFiles = { item, files }
    return files
  } catch {
    return null
  }
}

/** The longest a peer's message waits for this run's files: under a hook's time. */
const FILES_MS = 6000

/**
 * Whether a peer's message can wait for this chat's next turn (0097): its
 * run waits for the person, and the message says only that a peer landed or
 * started on files that aren't this run's. In doubt it goes on, and wakes
 * the chat as before.
 */
async function canHold($: any, text: string): Promise<boolean> {
  const note = peerNote(text)
  if (note === null || note.files === null) return false
  if (!asksHere(await read($, snapshot))) await refresh($, true)
  const now: Snapshot | null = await read($, snapshot)
  if (!asksHere(now) || now?.me == null) return false
  if (note.files.length === 0) return true
  const ours = await filesHere($, now.me)
  return ours !== null && !canMeet(note.files, ours)
}

/** Leaves the line under the map that says why the press on `run` opened nothing (0186), and with it the ring round its desk (0208); the line. */
async function sayWhy($: any, run: Run): Promise<string> {
  const line = whyClosed(run)
  await update($, unopened, () => ({ item: run.item, line }))
  return line
}

/**
 * Which workers a press may open: a run whose session is one of this
 * session's agents (0086), or any other, such as a desktop session the
 * user started, where the app lists its split view (0096). The ids are
 * keys, never drawn. The map's desks and the band's button both ask it (0208).
 */
async function openable($: any): Promise<(run: Run) => boolean> {
  const ids = new Set<string>(await read($, agents))
  const isSplit: boolean = await read($, canSplit)
  return run => hasSession(run) && (isSplit || ids.has(run.session!))
}

/**
 * A press on a piece at a desk, which always answers (0186): the worker
 * of one that can be opened is opened; an empty desk (0089), with no
 * worker to open, drafts its question in the prompt box (0173), naming it
 * by its title or group, never its id. One that opened nothing leaves the
 * line saying why. The last press's line goes first. Answers null once
 * something opened, else that line.
 */
async function press($: any, run: Run, surface: string, canOpen: (run: Run) => boolean): Promise<string | null> {
  await clearWhy($)
  if (await hasBox($, run)) {
    await openBox($, run)
    return null
  }
  if (canOpen(run)) return open($, run, surface)
  const line = await sayWhy($, run)
  if (!atWork(run)) await $.prompt.fill({ text: emptyDeskDraft(run) })
  return line
}

/** The piece the "needs you" button last went to, and the one the last arrival's toast named, until a press (0208): keys, never drawn. */
let lastAsked: string | null = null
let arrived: string | null = null

/**
 * A press on the "needs you" button (0208): the press on the desk of the
 * next piece that needs the person. Where that opened nothing, or no piece
 * holds the question, it opens the pane and says why in a toast too, as
 * the pane may be open already or scrolled.
 */
async function pressNeeds($: any, board: Snapshot, surface: string, canOpen: (run: Run) => boolean): Promise<void> {
  const run = nextAsking(board.runs, lastAsked, arrived)
  arrived = null
  let line: string | null = NO_PIECE_ASKS
  if (run === null) await clearWhy($)
  else {
    lastAsked = run.item
    line = await press($, run, surface, canOpen)
  }
  // The answer box is in the pane, which may be closed (0097).
  if (line === null && (await read($, answering)) !== null) await $.ui.open({ id: PANE, title: 'Shuyi Studio' })
  if (line === null) return
  $.ui.toast(line, { timeoutMs: TOAST_MS })
  await $.ui.open({ id: PANE, title: 'Shuyi Studio' })
}

/** Takes the last press's line away (0186): a press of any kind in the pane does. */
async function clearWhy($: any): Promise<void> {
  if ((await read($, unopened)) !== null) await update($, unopened, () => null)
}

/**
 * The latest press's words while they are still on their way in (0103),
 * held by a turn under way; null once they are in.
 */
let waitingWords: { seq: number; text: string } | null = null
let lastPress = 0

/**
 * Puts the person's words in the chat, and does nothing else (0103). The
 * submit is made in the press, so `consent` counts it as the person's act,
 * and the press answers once the words are in or after a moment (`answer`),
 * as the knob's drop does: a submit waits for the conversation to be idle, which a
 * turn under way holds past a hook's time. Every press made during a turn
 * comes in, in order, so the latest decides; one that repeats the latest
 * press still waiting adds nothing. A waiting submit can't be taken back,
 * and a plugin's own hooks never hear its prompt, so an earlier press of
 * another stop still comes in.
 */
async function say($: any, text: string, pressed: string): Promise<void> {
  await clearWhy($)
  if (waitingWords?.text === text) return
  const seq = ++lastPress
  waitingWords = { seq, text }
  const sent = (async () => {
    try {
      await $.prompt.submit({ text, asUser: true, consent: `Pressed ${pressed} in the Shuyi Studio pane` })
    } catch {
      // Dropped or refused: nothing more to say.
    } finally {
      if (waitingWords?.seq === seq) waitingWords = null
    }
  })()
  await sent
}

/**
 * The four stops as a row of plain buttons, the level in force lit: the
 * terminal's, which has no `Svg`, and VS Code's under the slider, where a
 * card over the bar would draw as its label (0099).
 */
function stopButtons(ui: { Box: any; Text: any; Button: any }, $: any, level: string | null) {
  const { Box, Text, Button } = ui
  const { index } = levelInForce(level)
  return (
    <Box flexDirection="row" columnGap={2}>
      {LEVELS.map((stop, i) => (
        <Button key={`level-${stop.word}`} plain label={stop.label} onPress={() => answer($, () => say($, `Set the level to ${stop.label}.`, stop.label))}>
          <Text color={i === index ? stop.color : 'text-secondary'} bold={i === index}>
            {stop.label}
          </Text>
        </Button>
      ))}
    </Box>
  )
}

/**
 * The level the person last dropped the desktop's knob on (0099), and the
 * snapshot's level then: a drop on the level in force, or on this one while
 * the snapshot hasn't changed, says nothing.
 */
let dropped: { level: string | null; index: number } | null = null

/** The latest choice not yet sent, and whether a send is on its way in. */
let waiting: string | null = null
let isSending = false

/**
 * Puts the person's latest choice in the chat (0099). A drop isn't a press
 * the engine counts as the person's act, so the words go in as the person's
 * (`asUser`) with no `consent`: the transcript names the plugin. A send
 * waits while a turn is under way; drops made meanwhile replace one
 * another, so a run of them comes in as one line, not a queue.
 */
function choose($: any, text: string): Promise<void> {
  waiting = text
  if (isSending) return Promise.resolve()
  isSending = true
  return (async () => {
    try {
      while (waiting !== null) {
        const next = waiting
        waiting = null
        await $.prompt.submit({ text: next, asUser: true })
      }
    } catch {
      waiting = null
    } finally {
      isSending = false
    }
  })()
}

/** How long the knob's drop waits on its words before it answers, in milliseconds: under a hook's time. */
const DROP_WAIT_MS = 2000

/** How long a press waits on its work before it answers, in milliseconds: under a hook's time (0103, 0223). */
const PRESS_WAIT_MS = DROP_WAIT_MS

/**
 * What `session.start` found (0108): the repository's root with its
 * `shuyi-crew.ron`, and what the looks for `shuyi-crew` found (0191). Null
 * until then, and for good in any other repository, where every hook hands its event on
 * untouched.
 */
let active: Cli | null = null
/** Whether a conductor's compaction is under way, so a second turn's end asks for none. */
let isCompacting = false
/** How many turns' ends in a row the call failed at (0190). */
let failures = 0
/** Whether the chat was compacted since its last turn's end: its size reads stale until the next answer (0190). */
let isJustCompacted = false

/** The chat is under its point again, or was just compacted: the band's line goes (0190). */
async function clearLongChat($: any): Promise<void> {
  failures = 0
  if ((await read($, longChat)) !== null) await update($, longChat, () => null)
}

/**
 * Compacts the conductor's chat (0122) at the end of a turn of its main
 * loop (`agentId` absent) once its context holds CONDUCTOR_COMPACT_TOKENS:
 * `/compact`'s call, on the main conversation alone. One that fails (a
 * turn already under way) is asked again at the next turn's end, and the
 * band says so once it can't be counted on (0190, `asksForCompact`).
 */
async function compactConductor($: any, agentId: string | undefined): Promise<void> {
  if (isCompacting || agentId !== undefined) return
  try {
    // `/clear` drops the mark: a line left from before goes with it.
    if (!(await read($, isConductor))) return await clearLongChat($)
    const usage = await $.session.usage()
    const wasJustCompacted = isJustCompacted
    isJustCompacted = false
    if (wasJustCompacted) return
    if (!compactsNow(true, agentId, usage?.context?.tokens)) return await clearLongChat($)
    isCompacting = true
    let error: string | null = null
    try {
      const done = await $.session.compact({ instructions: COMPACT_INSTRUCTIONS })
      // A hook's veto leaves the chat as long as it was.
      if (done?.skip !== undefined) error = String(done.skip)
    } catch (err) {
      error = err instanceof Error ? err.message : String(err)
    }
    if (error === null) return await clearLongChat($)
    failures += 1
    if (asksForCompact(error, failures)) await update($, longChat, (now: LongChat | null) => now ?? 'said')
  } catch {
    // The size or the mark didn't read: the next turn's end asks again.
  } finally {
    isCompacting = false
  }
}

/** Set as `session.start` finds the root, before its awaits, so a second start opens nothing twice. */
let isStarting = false
let hasOpenedPane = false

/** A part of the row of pieces that takes no press (0179): a dot, a state's count or "N of M landed". */
function rowText(Text: any, part: BandSegment, i: number) {
  if (part.kind === 'dot') return <Text key={`dot-${i}`} color={COLOR[part.run.state]}>{part.text}</Text>
  if (part.kind !== 'count') return <Text key="landed" dimColor>{part.text}</Text>
  return (
    <Text key={`count-${part.state}`}>
      <Text color={COLOR[part.state]}>{part.text}</Text>
      {part.words}
    </Text>
  )
}

// Every hook is registered here, at the top of `register` (0108): a hook
// registered in another's body declares `$`, `e` and `next` again, which
// Claude Code's checker refuses. Each one but `session.start` hands its
// event on untouched until `session.start` has found a `shuyi-crew.ron`;
// the drawing hooks know it by `started` (0109), so the start's write
// draws again a site drawn before it.
export const register: Register = on => {
  on('session.start', async ($, e, next) => {
    const started = await next(e)
    if (isStarting) return started
    const root = await crewRoot($, e.cwd)
    if (root === null || isStarting) return started
    isStarting = true
    void cloneOf($, root).then(dir => {
      clone = dir
    })
    // A load starts the knob afresh: a module that failed may load now.
    await update($, isKnobDown, () => false)
    await look($, root, await ownVersion($))
    if (await asksForUpdates($)) await update($, asksUpdates, () => true)
    await $.command.register({ name: 'studio', description: 'Open the Shuyi Studio pane beside the chat; "/studio crew" says why Shuyi Crew was not found' })
    return started
  })

  on('command.run', { command: 'studio' }, async ($, e, next) => {
    if (active === null) return next(e)
    // For the person alone: the system's words go in no request (0191).
    if (e.args.trim() === 'crew') {
      const text = `${failedLooksText(await read($, failedLooks))}\n${readFailureText(await read($, readFailure))}`
      return { text, isTextDisplayOnly: true }
    }
    // It reads again at once, in place of a read that hangs (0197).
    if (active.crew === 'runs') {
      void refresh($, true)
      readVersion($)
    }
    await $.ui.open({ id: PANE, title: 'Shuyi Studio' })
    return { text: 'The studio pane is open.' }
  })

  on('turn.complete', async ($, e, next) => {
    const done = await next(e)
    if (active === null) return done
    // The conductor's own turn compacts it past its point (0122).
    void compactConductor($, e.agentId)
    if (active.crew !== 'runs') return done
    void refresh($)
    void refreshAgents($)
    return done
  })

  // The chat was compacted, by Claude Code, the person or the mod (0190):
  // the band's line goes, and the next turn's end asks for no second one.
  // A `precompute` changes nothing yet, and a sub-agent's is its own.
  on('session.compact', async ($, e, next) => {
    const done = await next(e)
    if (active === null || e.agentId !== undefined || e.trigger === 'precompute' || done.skip !== undefined) return done
    isJustCompacted = true
    await clearLongChat($)
    return done
  }).catch(($, e, next) => next(e))

  // A session that ran the conduct skill is the conductor (0122): typed
  // `/conduct`, the Skill tool's, or the plugin's `shuyi-studio:conduct`.
  // The mark stays with the chat, so a resume brings it back (0190).
  on('skill.prompt', async ($, e, next) => {
    const prompted = await next(e)
    if (active !== null && isConductSkill(e.skill)) await update($, isConductor, () => true, { lasts: 'transcript' })
    return prompted
  })

  on('tool.call', async ($, e, next) => {
    const ran = await next(e)
    const found = active
    if (found?.crew !== 'runs') return ran
    if (!EDIT_TOOLS.includes(String(e.tool))) return ran
    const result = ran as { isError?: boolean; text?: string; deny?: string }
    const said = result.deny ?? result.text ?? ''
    if (result.isError !== true && result.deny === undefined) return ran
    if (!said.includes(REFUSED)) return ran
    const input = e as { file_path?: string; notebook_path?: string }
    const path = input.file_path ?? input.notebook_path
    if (path === undefined) return ran
    // The map draws this session's worker amber, waiting, until the
    // next snapshot that changes or its ticks run out (0080).
    await update($, refusal, () => ({ since: refreshes, ticks: REFUSAL_TICKS }))
    const text = await userText($, found.root, path)
    if (text !== null) {
      await update($, refused, rows => ({ ...Object.fromEntries(Object.entries(rows).slice(-49)), [e.tool_use_id]: text }))
    }
    return ran
  }).catch(($, e, next) => next(e))

  on('ui.render', { component: 'ToolUse' }, async ($, e, next) => {
    if ((await started($)) === null || e.surface === 'mobile' || e.props.isExpanded === true) return next(e)
    const text = (await read($, refused))[e.requestId]
    if (text === undefined) return next(e)
    const { Box, Text } = $.ui.resolve(e)
    return (
      <Box flexDirection="row">
        <Text color={COLOR.waiting}>⧗ </Text>
        <Text dimColor>{text}</Text>
      </Box>
    )
  })

  on('ui.render', { component: 'AbovePrompt' }, async ($, e, next) => {
    const state = await started($)
    if (state === null || e.surface === 'mobile' || e.props.hasSurvey === true) return next(e)
    const { Box, Text, Button } = $.ui.resolve(e)
    const need = crewNeed(state.crew, state.crewVersion, state.pluginVersion)
    const target = state.pluginVersion
    const installing: Install | null = await read($, install)
    const onInstall = () =>
      startPress(
        $,
        () => installCrew($, state.root, target),
        line => update($, install, () => ({ state: 'failed', line })),
      )
    const onLook = () =>
      startPress(
        $,
        () => lookNow($, state.root, target),
        why => $.ui.toast(`The look for Shuyi Crew failed: ${why}`),
      )
    const isHidden: boolean = await read($, isNoticeHidden)
    const isSilent = installing?.state !== 'running' && (need === 'look' || installing?.state === 'no-answer')
    const silence = isSilent ? ((await read($, failedLooks))?.last.plain ?? installing?.line) : undefined
    // shuyi-crew isn't there, or is older than this plugin (0115): one
    // press installs it, and the band says how it goes.
    const crewRow =
      installing?.state === 'running' ? (
        <Box key="crew" flexDirection="row">
          <Text color={COLOR.working}>
            {need === 'update' ? 'Updating' : 'Installing'} Shuyi Crew{target === null ? '' : ` ${target}`}: {installing.line}
          </Text>
        </Box>
      ) : isSilent ? (
        // It may well be installed (0191): no install is offered.
        isHidden ? null : (
          <Box key="crew" flexDirection="row">
            <Text color={COLOR.waiting}>
              Shuyi Crew didn't answer{silence === undefined ? '' : ` (${silence})`}
              {state.crew === 'runs' ? '' : ', so the studio is empty for now'}. It is looking again by itself.{' '}
            </Text>
            <Button key="look" plain label="Look again" onPress={onLook} />
            <Text> </Text>
            <Button key="hide" plain label="Hide" onPress={() => answer($, () => update($, isNoticeHidden, () => true))} />
          </Box>
        )
      ) : installing?.state === 'no-cargo' ? (
        <Box key="crew" flexDirection="row">
          <Text color={COLOR.waiting}>
            Shuyi Crew installs with Rust's cargo, which isn't here: install Rust (rustup.rs), then press again.{' '}
          </Text>
          <Button key="install" plain label="Try again" onPress={onInstall} />
        </Box>
      ) : installing?.state === 'failed' ? (
        <Box key="crew" flexDirection="row">
          <Text color={COLOR.snag}>Shuyi Crew didn't install: {installing.line} </Text>
          <Button key="install" plain label="Try again" onPress={onInstall} />
        </Box>
      ) : need === 'install' ? (
        <Box key="crew" flexDirection="row">
          <Text color={COLOR.waiting}>
            Shuyi Crew isn't installed here (this app finds no such program), so the studio is empty and its checks before an edit and a commit are off.{' '}
          </Text>
          <Button key="install" plain label={`Install Shuyi Crew${target === null ? '' : ` ${target}`}`} onPress={onInstall} />
          <Text> </Text>
          <Button key="hide" plain label="Hide" onPress={() => answer($, () => update($, isNoticeHidden, () => true))} />
        </Box>
      ) : need === 'update' ? (
        <Box key="crew" flexDirection="row">
          <Text color={COLOR.waiting}>Shuyi Crew {state.crewVersion} is older than Shuyi Studio. </Text>
          <Button key="install" plain label={`Update Shuyi Crew to ${target}`} onPress={onInstall} />
        </Box>
      ) : null
    // The conductor's chat is past its point and the mod can't compact it (0190).
    const longRow =
      (await read($, longChat)) === 'said' && (await read($, isConductor)) ? (
        <Box key="long-chat" flexDirection="row">
          <Text color={COLOR.waiting}>{LONG_CHAT_LINE} </Text>
          <Button key="hide-long-chat" plain label="Hide" onPress={() => answer($, () => update($, longChat, () => 'hidden' as const))} />
        </Box>
      ) : null
    if (state.crew !== 'runs') {
      const shown = installing === null && isHidden ? null : crewRow
      if (longRow === null) return shown ?? next(e)
      return shown === null ? longRow : <Box flexDirection="column">{[longRow, shown]}</Box>
    }
    const askRow = (await read($, asksUpdates)) ? (
      <Box key="updates" flexDirection="row">
        <Text dimColor>Keep Shuyi Studio up to date by itself: {AUTO_UPDATE_WHERE}. </Text>
        <Button key="auto-update" plain label="Done" onPress={() => answer($, () => answerUpdates($))} />
      </Box>
    ) : null
    const now: Snapshot | null = await read($, snapshot)
    const wide = e.viewport?.isFullscreen === true && (e.viewport?.columns ?? 0) >= WIDE
    if (now !== null && wide && !hasOpenedPane) {
      hasOpenedPane = true
      void $.ui.open({ id: PANE, title: 'Shuyi Studio' })
    }
    const isStale =
      state.crewVersion !== null && state.pluginVersion !== null && isOlder(state.pluginVersion, state.crewVersion)
    const staleRow = isStale ? (
      <Box key="stale" flexDirection="row">
        <Text color={COLOR.waiting}>
          Shuyi Studio is older than the shuyi-crew it calls: it updates itself once auto-update is on ({AUTO_UPDATE_WHERE}).
        </Text>
      </Box>
    ) : null
    // In a worker's own chat, the answer its message box didn't take (0097).
    const kept: { words: string; why: string } | null = asksHere(now) ? await read($, unplaced) : null
    const keptRow =
      kept === null ? null : (
        <Box key="unplaced" flexDirection="column">
          <Text color={COLOR['needs-you']} wrap="wrap">{`Your answer couldn't be put in the message box: ${kept.words}`}</Text>
          {/* The debug log, which names it too, is off in the desktop app. */}
          <Text dimColor wrap="wrap">{`The app's reason: ${kept.why}`}</Text>
          <Button key="send-unplaced" label="Send this answer" onPress={() => answer($, () => sendUnplaced($, kept.words))} />
        </Box>
      )
    const notes = [keptRow, longRow, crewRow, staleRow, askRow].filter((row): row is NonNullable<typeof row> => row != null)
    // No course, no piece (0110): the band counts nothing, so draws only
    // its notes.
    if (now === null || !hasPieces(now)) {
      if (notes.length === 0) return next(e)
      const [only] = notes
      return notes.length === 1 && only !== undefined ? only : <Box flexDirection="column">{notes}</Box>
    }
    const asks = needsYou(now)
    // One row, never wider than the band (0179).
    const row = bandRow(now, bandColumns(e.props.bodyColumns, e.viewport?.columns), true)
    const canOpen = await openable($)
    if (row.length === 0 && notes.length === 0) return next(e)
    const dots = (
      <Box key="dots" flexDirection="row">
        {row.map((part, i) =>
          part.kind === 'pill' ? (
            <Button key="needs" plain label={asksWords(asks)} onPress={() => answer($, () => pressNeeds($, now, e.surface, canOpen))}>
              <Text color={COLOR['needs-you']}>{part.text}</Text>
            </Button>
          ) : (
            rowText(Text, part, i)
          ),
        )}
      </Box>
    )
    return notes.length === 0 ? dots : <Box flexDirection="column">{[dots, ...notes]}</Box>
  })

  // The answer box's words, on their way in from the conductor's chat
  // (0097). Who sent a message is only what it says, so this gives them no
  // weight: they become a draft in this chat's message box, after what is
  // there, only while this chat's own run waits for an answer, and the
  // person sends them or not. Any other message goes on untouched.
  on('session.receive', async ($, e, next) => {
    if (active?.crew !== 'runs' || e.agentId !== undefined) return next(e)
    const words = answerIn(e.text)
    if (words === null) {
      if (e.origin?.kind !== 'peer' || !(await canHold($, e.text))) return next(e)
      await update($, heldPeers, (held: string[]) => [...held, e.text])
      return { consumed: 'kept for the next turn, as this chat waits for its user' }
    }
    if (!asksHere(await read($, snapshot))) await refresh($, true)
    if (!asksHere(await read($, snapshot))) return next(e)
    // Its tries outlast a hook's time, so they go on after it.
    void place($, words).catch(err => update($, unplaced, () => ({ words, why: errorWords(err) })))
    return { consumed: 'goes into the message box as a draft' }
  }).catch(($, e, next) => next(e))

  // A prompt entered (0097): the peers' messages kept while the chat waited
  // go beside it, and after the person's own no answer is on its way.
  on('prompt.submit', async ($, e, next) => {
    // A command may never reach the model, nor answer anything.
    if (e.command !== undefined) return next(e)
    const held: string[] = active === null ? [] : await read($, heldPeers)
    const done = await next(held.length === 0 ? e : { ...e, context: [...(e.context ?? []), heldWords(held)] })
    if (active === null || done.drop !== undefined) return done
    if (held.length > 0) await update($, heldPeers, (all: string[]) => all.slice(held.length))
    // Only the person's own prompt answers: a peer's ends no try.
    if (!isThePersons(e.origin)) return done
    placing++
    if ((await read($, unplaced)) !== null) await update($, unplaced, () => null)
    return done
  }).catch(($, e, next) => next(e))

  // The desktop knob's drop (0099): the stop it lands on, as the region
  // posts it. Plain data from code, so checked; a stop that isn't one, or
  // the level already in force, says nothing.
  on('ui.message', async ($, e) => {
    if (active === null || e.element !== 'level-knob') return {}
    const data = e.data as { type?: unknown; stop?: unknown }
    const stop = typeof data?.stop === 'number' && Number.isInteger(data.stop) ? LEVELS[data.stop] : undefined
    if (data?.type !== 'drop' || stop === undefined) return {}
    const now: Snapshot | null = await read($, snapshot)
    const level = now?.level ?? null
    const inForce = dropped !== null && dropped.level === level ? dropped.index : levelInForce(level).index
    if (data.stop === inForce) return {}
    dropped = { level, index: data.stop as number }
    // Answer once the words are in, or after a moment if a turn holds them.
    await Promise.race([choose($, `Set the level to ${stop.label}.`), $.clock.sleep(DROP_WAIT_MS)])
    return {}
  })

  // The knob's region failed on a surface (0109): its module didn't load,
  // or its drawing or code failed. The app then draws the pane again, and
  // the pane draws the stops' buttons in the knob's place, so the rest of
  // it still draws.
  on('ui.fault', async ($, e, next) => {
    if (e.element === 'level-knob' && (await started($)) !== null) await update($, isKnobDown, () => true)
    return next(e)
  })

  on('ui.render', { component: 'Pane', requestId: PANE }, async ($, e, next) => {
    const state = await started($)
    if (state === null) return next(e)
    const { Box, Text, Button } = $.ui.resolve(e)
    if (e.surface === 'mobile') return <Box />
    const fresh: Snapshot | null = await read($, snapshot)
    const now = fresh !== null && (await read($, refusal)) !== null ? afterRefusal(fresh) : fresh
    // How old the reading is and why, once reads have failed for a while (0197).
    const old: OldReading | null = await read($, oldReading)
    if (now === null) {
      const why = state.crew === 'runs' ? (old === null ? 'Reading the studio…' : oldLine(old, false)) : state.crew === 'silent' ? "Shuyi Crew didn't answer: looking again." : "shuyi-crew can't run here."
      return <Text dimColor>{why}</Text>
    }
    const cap = capLine(now.cap)
    // The map leaves the pane's scrollbar its room, so no room runs past the
    // pane's right edge (0119). The header and the "Up next" bar end where
    // it does (0173); the terminal has no map, so its header takes it all.
    const mapWidth = mapWidthFor(e.props.bodyColumns)
    const edge = e.surface === 'terminal' ? {} : { width: columnsFor(mapWidth) }
    // The goal is never in the limit's row (0199): however long, it wraps
    // on the header's whole width, under the caption and the limit.
    const head = now.goal === null && cap === null && old === null ? null : (
      <Box key="header" flexDirection="column" {...edge}>
        <Box key="caption" flexDirection="row" justifyContent="space-between" flexWrap="wrap" columnGap={2}>
          {now.goal !== null && <Text dimColor>Today's goal</Text>}
          {cap !== null && <Text dimColor wrap="wrap">{cap}</Text>}
        </Box>
        {now.goal !== null && <Text key="goal" bold wrap="wrap">{now.goal}</Text>}
        {old !== null && <Text key="old" color={COLOR.waiting} wrap="wrap">{oldLine(old, true)}</Text>}
      </Box>
    )
    // The answer box takes the map's place until Send or Back (0097).
    const box: Answering | null = await read($, answering)
    const asked = box === null ? undefined : now.runs.find(run => run.item === box.item)
    if (box !== null && asked !== undefined) {
      const { Input } = $.ui.resolve(e)
      return (
        <Box flexDirection="column" gap={1}>
          {head}
          <Box key="answer-box" flexDirection="column" gap={1} {...edge}>
            <Text key="asks" bold color={COLOR['needs-you']} wrap="wrap">{`${runName(asked)} asks you`}</Text>
            <Text key="question" wrap="wrap">{box.question ?? "Its question couldn't be read here: open its chat to see it."}</Text>
            {box.choices.length > 0 && (
              <Box key="answer-choices" flexDirection="row" flexWrap="wrap" columnGap={2} rowGap={1}>
                {box.choices.map((choice, i) => (
                  <Button key={`answer-choice-${i}`} label={choice} onPress={() => answer($, () => sendAnswer($, asked, choice))} />
                ))}
              </Box>
            )}
            <Input
              key="answer"
              rows={4}
              autoFocus
              value={box.words}
              placeholder={box.choices.length > 0 ? 'Another answer' : 'Your answer'}
              submitLabel="Send"
              onInput={(value: string) => {
                typed.set(asked.item, value)
              }}
              onSubmit={(value: string) => answer($, () => sendAnswer($, asked, value))}
            />
            {box.sent !== null && (
              <Text key="sent" color={COLOR['needs-you']} wrap="wrap">{`Now press Enter in its chat to send: ${box.sent}`}</Text>
            )}
            {box.failure !== null && <Text key="failure" color={COLOR.waiting} wrap="wrap">{box.failure}</Text>}
            <Box key="answer-buttons" flexDirection="row" columnGap={2}>
              <Button key="answer-open" plain label="Open its chat" onPress={() => answer($, () => showBeside($, asked))} />
              <Button key="answer-back" plain label="Back to the map" onPress={() => answer($, () => closeBox($))} />
            </Box>
            <Text key="answer-how" dimColor wrap="wrap">
              {box.sent === null
                ? 'Your answer goes into the message box of its chat, which opens. Press Enter there to send it.'
                : "If the message box there stays empty, press Send this answer above it, or copy your answer from here. This closes by itself once its worker goes on."}
            </Text>
          </Box>
        </Box>
      )
    }
    const asks = needsYou(now)
    const canOpen = await openable($)
    // Why the last press on a desk opened nothing (0186), its desk marked (0208).
    const why: Unopened | null = await read($, unopened)
    const whyLine = why === null ? null : <Text color={COLOR.waiting} wrap="wrap">{why.line}</Text>
    if (e.surface === 'terminal') {
      return (
        <Box flexDirection="column">
          {head}
          <Box flexDirection="row">
            {bandRow(now, bandColumns(e.props.bodyColumns, undefined), false).map((part, i) =>
              part.kind === 'dot' && atDesk(part.run) ? (
                <Button key={`open-${part.run.item}`} plain label={runName(part.run)} onPress={() => answer($, () => press($, part.run, 'terminal', canOpen))}>
                  <Text color={COLOR[part.run.state]} {...(part.run.item === why?.item ? { bold: true, inverse: true } : {})}>
                    {part.text}
                  </Text>
                </Button>
              ) : (
                rowText(Text, part, i)
              ),
            )}
          </Box>
          {whyLine}
          {now.groups.map((g, i) => (
            <Text key={`group-${i}`}>
              {groupName(g.name)} · {groupCounts(g)}
              {g.line === null ? '' : ` · ${g.line}`}
            </Text>
          ))}
          {asks > 0 && <Text color={COLOR['needs-you']}>{asksWords(asks)}: {asks === 1 ? 'its worker asks in its own session' : 'each worker asks in its own session'}.</Text>}
          <Text>{`How much I ask you: ${LEVELS[levelInForce(now.level).index]!.label}${levelInForce(now.level).isDefault ? ' (the default)' : ''}`}</Text>
          {stopButtons({ Box, Text, Button }, $, now.level)}
          <Text dimColor>{levelLine(now.level)}</Text>
        </Box>
      )
    }
    const { Svg, Client } = $.ui.resolve(e) as any
    const level = levelInForce(now.level)
    // The knob's region, on the desktop while it hasn't failed (0109);
    // anywhere else the drawing has the knob and the stops' buttons under it.
    const hasKnob = e.surface === 'desktop' && Client !== undefined && !(await read($, isKnobDown))
    // An interactive Svg's frame is as tall as its `height`, else a
    // default the drawing shrinks into, so each is given one: the map
    // the pane's width and its own proportion, the bar and the slider
    // their fixed thickness (the size probes and Nick's review).
    const mapHeight = Math.round(mapWidth * mapAspect(now, mapWidth))
    // On the desktop only, an invisible button over each desk (0086,
    // 0186): VS Code would draw a card as its label over the map.
    const buttons = e.surface === 'desktop' ? hitButtons(now, mapWidth, mapHeight) : []
    return (
      <Box flexDirection="column" gap={1}>
        {head}
        <Box flexDirection="column">
          <Box key="map" alignSelf="flex-start" flexDirection="column">
            <Svg source={mapSvg(now, mapWidth, why?.item ?? null)} alt={mapAlt(now)} isInteractive width={mapWidth} height={mapHeight} />
            {buttons.map(b => (
              <Box
                key={`hit-${b.item}`}
                position="absolute"
                top={0}
                left={0}
                width={b.span.width}
                height={b.span.height}
                flexDirection="column"
                justifyContent="flex-end"
                alignItems="flex-end"
              >
                <Box key={`worker-${b.item}`}>
                  <Button key={`open-${b.item}`} plain label={runName(b.run)} onPress={() => answer($, () => press($, b.run, 'desktop', canOpen))}>
                    <Svg source={cardSvg(b.card.width, b.card.height)} alt={runName(b.run)} width={b.card.width} height={b.card.height} />
                  </Button>
                  <Box
                    position="absolute"
                    top={0}
                    {...(b.hover.side === 'right' ? { left: b.hover.offset } : { right: b.hover.offset })}
                    width={b.hover.width}
                    display="none"
                    hover={{ display: 'flex' }}
                    borderStyle="round"
                    borderColor={COLOR[b.run.state]}
                    backgroundColor="#2C2C2A"
                    paddingX={1}
                  >
                    <Text color="#F1EFE8" wrap="wrap">
                      {b.hover.words}
                    </Text>
                  </Box>
                </Box>
              </Box>
            ))}
          </Box>
          {whyLine}
          {/* Only the states some piece is in; no row with nothing to draw (0156). */}
          {legendItems(now).length > 0 && (
          <Box key="legend" flexDirection="row" flexWrap="wrap" columnGap={2} rowGap={CHIP_ROW_GAP}>
            {legendItems(now).map((item, i) => (
              <Svg key={`legend-${i}`} source={item.source} alt={item.alt} width={item.width} height={CHIP_HEIGHT} />
            ))}
          </Box>
          )}
        </Box>
        <Box flexDirection="column">
          <Text dimColor>Up next</Text>
          {/* The bar and its chips with a gap between them (0119: Nick's
              review saw them touch, whatever the bar's frame does with the
              room under the bar in its drawing). */}
          <Box key="next" flexDirection="column" rowGap={NEXT_GAP}>
            <Svg source={nextBarSvg(now)} alt={upNextAlt(now)} isInteractive width={mapWidth} height={BAR_HEIGHT} />
            <Box key="chips" flexDirection="row" flexWrap="wrap" columnGap={1} rowGap={CHIP_ROW_GAP} {...edge}>
              {chips(now).map(({ group, index }) => {
                // A still Svg keeps the width it is given: each chip stays
                // its own small size, and the row wraps at the map's right edge.
                const chip = chipSvg(group, index)
                return <Svg key={`chip-${index}`} source={chip.source} alt={chipWords(group)} width={chip.width} height={CHIP_HEIGHT} />
              })}
            </Box>
          </Box>
        </Box>
        <Box flexDirection="column">
          <Text dimColor>How much I ask you</Text>
          {/* The bar is the control (0099). On the desktop the drawing has
              no knob: a region over it (knob.tsx) draws the knob and the
              fill, follows the pointer, and posts the stop it is dropped
              on. VS Code has no such region, nor has a desktop whose region
              failed (0109), so that drawing has the knob and a row of the
              stops' buttons under it. */}
          <Box key="slider" alignSelf="flex-start" flexDirection="column">
            <Svg
              source={sliderSvg(mapWidth, level.index, level.isDefault, !hasKnob)}
              alt={`How much I ask you: ${LEVELS[level.index]!.label}${level.isDefault ? ', the default' : ''}`}
              isInteractive
              width={mapWidth}
              height={SLIDER_HEIGHT}
            />
            {hasKnob && (
              <Box key="knob-over" position="absolute" top={0} left={0} width="100%" height="100%">
                <Client key="level-knob" module="./knob.tsx" props={knobProps(mapWidth, level.index, level.isDefault)} width="100%" height={2} />
              </Box>
            )}
          </Box>
          {!hasKnob && stopButtons({ Box, Text, Button }, $, now.level)}
          <Text dimColor>{levelLine(now.level)}</Text>
        </Box>
      </Box>
    )
  })
}
