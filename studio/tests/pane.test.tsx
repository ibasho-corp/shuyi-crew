import { expect, test } from 'claude-code/testing'

import { CELL_PX, CHIP_ROW_GAP, MAP_MIN, MIN_DESK, NEXT_GAP, PX_PER_COLUMN, SLIDER_HEIGHT, columnsFor, hitButtons, hitMap, knobProps, legendItems, mapAspect, mapWidthFor, placeMap } from '../hooks/map'
import { BAND_MIN, LEVELS, arrival, bandColumns, bandRow, canMeet, gitFolders, longUnwatched, mergeArrival, mergeUrl, needsYou, nextAsking, ownFiles, peerNote, previewFolder, rowColumns, textColumns, unwatchedLine } from '../hooks/model'
import { BETWEEN, HELD, LARGEST, MARKED, MINE, NO_COURSE, NO_GOAL, RESUMED, SCREENSHOT, SKETCH, courseOf, sessionOf, unwatchedOf, withSessions } from './fixtures'
import { leaks, strings } from './plain'
import { register } from '../hooks/register'
import { COLOR } from '../hooks/model'
import { PAUSED } from './fixtures'
import type { Run, Snapshot } from '../types'

const ROOT = 'D:/game'

const PANE = {
  plugin: 'shuyi-studio',
  component: 'Pane',
  requestId: 'studio',
  props: {
    title: 'Shuyi Studio',
    isFocused: false,
    bodyColumns: 60,
    placement: 'dock',
    scroll: { offset: 0, bodyRows: 40 },
    view: {},
  },
} as const

const BAND = {
  plugin: 'shuyi-studio',
  component: 'AbovePrompt',
  requestId: 'band',
  props: { hasSurvey: false, isCollapsed: false, isWorking: false, maxRows: 4, bodyColumns: 80, view: {} },
} as const

const SURFACES = ['terminal', 'desktop', 'vscode', 'mobile'] as const

type Machine = {
  /** Whether the repository holds a shuyi-crew.ron. */
  hasRon?: boolean
  /** Whether shuyi-crew starts. */
  canRun?: boolean
  /** How a look at `shuyi-crew --version` fails instead (0191): it times out, or exits nonzero. */
  silence?: 'timeout' | 'exit'
  /** Where given, each look waits here until the test lets it answer (0191). */
  held?: (() => void)[]
  /** Where given, `cargo install` waits here until the test lets it end (0191). */
  building?: (() => void)[]
  /** The mod's 30 s timer, each period waiting for the test to end it with `tickLook` (0191). */
  periods?: (() => void)[]
  /** The mod's 5 s timer, each period waiting for the test to end it with `beat` (0197). */
  beats?: (() => void)[]
  /** The time the machine's clock says, in milliseconds; the end of 2026-12-22 when left out. */
  now?: number
  /** The call to leave open once, by the name `isHeld` is asked with; the test may let it go with `letGo` (0197). */
  hold?: string
  /** How many calls of that name go through before the one held. */
  passing?: number
  /** Whether the test holds a call of `$.state` too. */
  hasStateHeld?: boolean
  letGo?: () => void
  /** The session's usage; empty when left out. */
  usage?: unknown
  /** The folders that are checkouts, each with its clone's git folder; the game's alone when left out (0197). */
  checkouts?: Record<string, string>
  /**
   * The files the board hangs on (0232), each by its size; 'missing' where
   * there is none, 'unreadable' where the look fails. All fail when left out.
   */
  files?: Record<'journal' | 'plan' | 'head', number | 'missing' | 'unreadable'>
  /** The session's folder of now; the game's when left out. */
  cwd?: string
  /** How `shuyi-crew status` answers instead (0197). */
  status?: { deny: string } | { value: { exitCode: number; stdout: string; stderr: string } }
  /** Every folder `shuyi-crew status` ran in. */
  readIn?: string[]
  /** The version `shuyi-crew --version` prints; 0.2.0, the plugin's, when left out. */
  crewVersion?: string
  /** What `cargo` does (0115): installs, isn't there, or fails with its last line. */
  cargo?: 'installs' | 'missing' | 'fails'
  /** What `shuyi-crew announce` prints (0097). */
  announced?: string
  /** Each prompt that entered, with what went beside it (0097). */
  entered?: { text: string; context?: string[] }[]
  /** The snapshot status answers. */
  board?: unknown
  /** Every command the mod ran. */
  ran: string[][]
  /** Every prompt the mod submitted. */
  said: { text: string; asUser?: boolean }[]
  /**
   * Where given, a turn is under way (0103): `TURN` holds each prompt until
   * the test ends the turn, calling these.
   */
  turn?: (() => void)[]
  /** The level presses whose `onPress` answered, in order (0103). */
  answered?: string[]
  /** This session's agents' ids, as `$.agent.list()` answers (0086). */
  agents?: string[]
  /** Every `$.ui.view` call's agent, and whether the view is denied. */
  views?: (string | undefined)[]
  isViewDenied?: boolean
  /** The tools `$.tool.list()` answers; whether the split view refuses. */
  tools?: string[]
  isSplitRefused?: boolean
  /** Every split view asked for, every draft filled, every toast raised. */
  splits?: unknown[]
  filled?: string[]
  toasts?: string[]
  /** Every command the mod registered, and every pane it opened (0108). */
  commands?: string[]
  opened?: string[]
  /** Where given, the machine is Windows, with this in cargo's root (0223); any other system when left out. */
  windows?: Windows
  /** Whether every call that can be slow is left open for good, from when it is set (0223). */
  isStuck?: boolean
}

/** Cargo's root on a Windows machine (0223). */
type Windows = {
  /** The files in its bin folder, each with the version in it. */
  bin: Record<string, string>
  /** The version of the program something still runs: its file can be renamed, never removed or replaced. */
  running?: string
  /** Whether cargo's record names the program as `shuyi-crew`'s; true when left out. */
  isCargos?: boolean
  /** Whether cargo's build is there for the install to take. */
  isBuilt?: boolean
  /** The step that fails, until the test clears it. */
  fails?: 'build' | 'aside' | 'place' | 'back'
  /** The file that says a chat is updating, when one is. */
  lock?: { version: number; mtimeMs: number }
  /** What the update did, in order, each with whether a `shuyi-crew.exe` was there as it began. */
  steps: string[]
}

/** Never comes back while the machine is stuck (0223). */
async function stuck(m: Machine): Promise<void> {
  if (m.isStuck === true) await new Promise<void>(() => {})
}

const CREW = 'shuyi-crew.exe'
const CARGO = 'D:/cargo'

/** The name in cargo's bin folder that `path` ends in, or null. */
function binName(path: string): string | null {
  return path.replace(/\\/g, '/').match(/\/cargo\/bin\/([^/]+)$/)?.[1] ?? null
}

/** What `cargo install` does on a Windows machine: to the installed program only as Windows lets it. */
function cargoOnWindows(m: Machine, w: Windows, args: string[]) {
  const done = { value: { exitCode: 0, stdout: '', stderr: '  Installed package\n' } }
  const failed = (line: string) => ({ value: { exitCode: 101, stdout: '', stderr: `error: failed\n\nCaused by:\n  ${line}\n` } })
  const version = args[args.indexOf('--version') + 1]!
  const there = w.bin[CREW] !== undefined
  if (args.includes('--list')) {
    const owner = w.isCargos === false ? 'my-crew v9.0.0' : 'shuyi-crew v0.1.0'
    return { value: { exitCode: 0, stdout: `ripgrep v14.0.0:\n    rg.exe\n${owner}:\n${there ? `    ${CREW}\n` : ''}shuyi-crew v0.1.5:\n`, stderr: '' } }
  }
  if (args.includes('--root')) {
    w.steps.push(`build, ${there ? 'there' : 'gone'}`)
    if (w.fails === 'build') return failed('linker `cc` not found')
    w.isBuilt = true
    return done
  }
  w.steps.push(`install, ${there ? 'there' : 'gone'}`)
  if (args.includes('--offline') && w.isBuilt !== true) return failed('nothing is built')
  if (w.fails === 'place' || w.fails === 'back') return failed('the disk is full')
  // The report of 2026-12-24: cargo can't replace a program that runs.
  if (there && w.bin[CREW] === w.running) return failed('Access is denied. (os error 5)')
  w.bin[CREW] = version
  return done
}

/** The file calls the mod makes in cargo's root (0223). */
function cargoFiles(on: any, m: Machine) {
  const w = () => m.windows
  on('env.get', async (_: unknown, e: { name: string }) => {
    await stuck(m)
    const env: Record<string, string> = w() === undefined ? {} : { OS: 'Windows_NT', CARGO_HOME: CARGO, USERPROFILE: 'C:/Users/n' }
    return { value: env[e.name] }
  })
  on('fs.list', async (_: unknown, e: { path?: string }) => {
    await stuck(m)
    const names = Object.keys(w()?.bin ?? {})
    if (w() === undefined || !String(e.path).replace(/\\/g, '/').endsWith('/cargo/bin')) return { deny: 'ENOENT' }
    return { value: names.map(name => ({ name, kind: 'file', size: 1, mtimeMs: 0, isLink: false })) }
  })
  on('fs.rename', async (_: unknown, e: { from: string; to: string }) => {
    await stuck(m)
    const at = w()!
    const [from, to] = [binName(e.from)!, binName(e.to)!]
    const isAside = from === CREW
    at.steps.push(isAside ? 'set aside' : 'put back')
    if (at.fails === (isAside ? 'aside' : 'back')) return { deny: 'EPERM' }
    if (at.bin[from] === undefined) return { deny: 'ENOENT' }
    at.bin[to] = at.bin[from]!
    delete at.bin[from]
    return { value: undefined }
  })
  on('fs.remove', async (_: unknown, e: { path: string; ifVersion?: number }) => {
    await stuck(m)
    const at = w()!
    const name = binName(e.path)
    if (name === null) {
      const isDeleted = at.lock?.version === e.ifVersion
      if (isDeleted) at.lock = undefined
      return { value: { isDeleted, version: at.lock?.version ?? 0 } }
    }
    if (at.bin[name] === at.running) return { deny: 'EPERM' }
    delete at.bin[name]
    return { value: undefined }
  })
  on('fs.write', async (_: unknown, e: { path: string; ifVersion?: number }) => {
    await stuck(m)
    const at = w()!
    const isSet = (at.lock?.version ?? 0) === e.ifVersion
    if (isSet) at.lock = { version: e.ifVersion! + 1, mtimeMs: m.now ?? NOW }
    return { value: { isSet, version: at.lock?.version ?? 0 } }
  })
}

/** The game's clone: its git folder. */
const CLONE = `${ROOT}/.git`

/** Leaves the call `name` open where the test holds it, once: until `letGo`, or for good. */
async function isHeld(m: Machine, name: string): Promise<void> {
  if (m.hold !== name) return
  if ((m.passing ?? 0) > 0) {
    m.passing! -= 1
    return
  }
  m.hold = undefined
  await new Promise<void>(r => (m.letGo = r))
}

/** The checkout `path` ends in (the engine resolves a path for this system), or undefined. */
function checkoutOf(m: Machine, path: string): string | undefined {
  const known = Object.keys(m.checkouts ?? { [ROOT]: CLONE })
  return known.find(dir => path.replace(/\\/g, '/').endsWith(dir.replace(/^D:/, '')))
}

/** Stands for the engine and the machine beneath the mod. */
function machine(on: any, m: Machine) {
  machineNow = m
  cargoFiles(on, m)
  on('session.start', (_: unknown, e: { cwd: string }) => ({ cwd: e.cwd }))
  on('command.register', (_: unknown, e: { name?: string }) => {
    m.commands?.push(String(e.name))
    return { value: { command: 'studio' } }
  })
  on('ui.open', async (_: unknown, e: { id?: string }) => {
    await stuck(m)
    m.opened?.push(String(e.id))
    return { value: { isPlaced: true } }
  })
  on('ui.toast', (_: unknown, e: { text?: string }) => {
    m.toasts?.push(String(e.text ?? JSON.stringify(e)))
    return { value: undefined }
  })
  on('agent.list', () => ({
    value: (m.agents ?? []).map(id => ({ id, description: 'a worker', isTeammate: false, isRunning: true })),
  }))
  on('ui.view', async (_: unknown, e: { agentId?: string }) => {
    await stuck(m)
    m.views?.push(e.agentId)
    if (m.isViewDenied === true) return { value: { deny: 'the app had no Button pressed in it' } }
    // As Claude Code answers an id no agent holds (`UiViewResult`, 0096).
    if (e.agentId !== undefined && !(m.agents ?? []).includes(e.agentId)) return { value: { deny: 'no agent holds the id' } }
    return { value: {} }
  })
  on('tool.list', async () => {
    await stuck(m)
    return { value: (m.tools ?? []).map(name => ({ name, description: 'a tool', isMcp: true })) }
  })
  on('prompt.fill', async (_: unknown, e: { text: string }) => {
    await stuck(m)
    m.filled?.push(e.text)
    return { isFilled: true }
  })
  on('clock.every', (_: unknown, e: { ms: number }) => {
    // How often an update says it goes on (0223).
    if (e.ms === 20000) return new Promise(() => {})
    if (e.ms !== LOOK_EVERY_MS) return new Promise(ended => (m.beats ??= []).push(() => ended({ value: {} })))
    return new Promise(ended => (m.periods ??= []).push(() => ended({ value: {} })))
  })
  on('clock.now', async () => {
    await stuck(m)
    await isHeld(m, 'clock.now')
    return { value: m.now ?? NOW }
  })
  on('session.cwd', () => ({ value: m.cwd ?? ROOT }))
  // The kit's own bottom keeps `$.state`: these two only hold a call.
  if (m.hasStateHeld === true) {
    on('state.get', async (_: unknown, e: { key?: string }, next: (e: unknown) => unknown) => {
      await isHeld(m, `state.get ${e.key}`)
      return next(e)
    })
    on('state.set', async (_: unknown, e: { key?: string }, next: (e: unknown) => unknown) => {
      await isHeld(m, `state.set ${e.key}`)
      return next(e)
    })
  }
  on('clock.sleep', async (_: unknown, e: { ms: number }) => {
    // A chat waiting for another's update (0223) waits a moment here.
    if (e.ms === 3000) await moment(10)
    return { value: undefined }
  })
  on('store.set', async (_: unknown, e: unknown, next: (e: unknown) => unknown) => {
    await stuck(m)
    return next(e)
  })
  on('session.usage', async () => {
    await isHeld(m, 'session.usage')
    return { value: m.usage ?? {} }
  })
  on('fs.read', (_: unknown, e: { path?: string }) => {
    const path = String(e.path).replace(/\\/g, '/')
    const answered = path.match(/\/answered-(.+)$/)
    if (answered !== null) {
      m.answered?.push(answered[1]!)
      return { value: '' }
    }
    const turn = m.turn
    if (!path.endsWith(`/${TURN_PATH}`)) return { value: '{"version":"0.2.0"}' }
    if (turn === undefined) return { value: '' }
    return new Promise(ended => turn.push(() => ended({ value: '' })))
  })
  on('fs.stat', async (_: unknown, e: { path: string }) => {
    await stuck(m)
    await isHeld(m, 'fs.stat')
    // The engine resolves the path for this system (on Linux, `D:/game` is a
    // relative folder), so the stub matches its end.
    const path = e.path.replace(/\\/g, '/')
    if (m.hasRon !== false && path.endsWith('/shuyi-crew.ron') && checkoutOf(m, path.slice(0, -'/shuyi-crew.ron'.length)) !== undefined) {
      return { value: { kind: 'file', size: 10, mtimeMs: 0, isLink: false } }
    }
    if (path.endsWith('/cargo/shuyi-studio.lock') && m.windows?.lock !== undefined) {
      return { value: { kind: 'file', size: 1, isLink: false, ...m.windows.lock } }
    }
    if (m.files !== undefined) {
      const ends = { journal: '/.git/shuyi-crew/journal.jsonl', plan: '/.git/shuyi-crew/pane/plan.json', head: '/.git/HEAD' }
      for (const [name, end] of Object.entries(ends)) {
        if (!path.endsWith(end)) continue
        const file = m.files[name as keyof typeof ends]
        // The words the engine rejects with, which end on the reason.
        if (file === 'missing') return { deny: `shuyi-studio: $.fs.stat(${path}) failed: ENOENT` }
        if (file === 'unreadable') return { deny: `shuyi-studio: $.fs.stat(${path}) failed: EPERM` }
        return { value: { kind: 'file', size: file, mtimeMs: 0, isLink: false } }
      }
    }
    throw new Error('fs.stat failed: ENOENT')
  })
  on('prompt.submit', async (_: unknown, e: { text: string; context?: string[]; origin?: { asUser?: boolean } }) => {
    await stuck(m)
    m.entered?.push(e)
    m.said.push({ text: e.text, asUser: e.origin?.asUser })
    return { text: e.text }
  })
  on('process.run', async (_: unknown, e: { argv: string[]; init?: { cwd?: string } }) => {
    m.ran.push([...e.argv])
    await stuck(m)
    const [cmd, ...args] = e.argv
    if (cmd === 'git') {
      const at = checkoutOf(m, String(e.init?.cwd).replace(/[\\/]src$/, ''))
      if (at === undefined) return { value: { exitCode: 128, stdout: '', stderr: 'fatal: not a git repository\n' } }
      const common = m.checkouts?.[at] ?? CLONE
      const own = common === `${at}/.git` ? common : `${common}/worktrees/${at.split('/').at(-1)}`
      const answer = args.includes('--git-common-dir') ? `${common}\n${own}` : at
      return { value: { exitCode: 0, stdout: `${answer}\n`, stderr: '' } }
    }
    if (cmd === 'cargo') {
      if (m.cargo === 'missing') throw new Error("failed to start: ENOENT: Command 'cargo' not found")
      // `cargo install` (0115): installs shuyi-crew at the version asked,
      // or fails with cargo's last line.
      if (args[0] === 'install' && m.windows !== undefined) {
        const building = m.building
        if (building !== undefined && !args.includes('--list')) await new Promise<void>(r => building.push(r))
        return cargoOnWindows(m, m.windows, args)
      }
      if (args[0] === 'install') {
        if (m.cargo === 'fails') {
          return { value: { exitCode: 101, stdout: '', stderr: '   Compiling shuyi-crew v0.2.0\nerror: linker `cc` not found\n' } }
        }
        const building = m.building
        if (building !== undefined) await new Promise<void>(r => building.push(r))
        m.canRun = true
        const at = args.indexOf('--version')
        if (at >= 0) m.crewVersion = args[at + 1]
        return { value: { exitCode: 0, stdout: '', stderr: '  Installed package `shuyi-crew v0.2.0`\n' } }
      }
      return { value: { exitCode: 0, stdout: 'cargo 1.92.0\n', stderr: '' } }
    }
    const held = m.held
    if (args[0] === '--version' && held !== undefined) await new Promise<void>(r => held.push(r))
    if (args[0] === '--version' && m.silence === 'timeout') return { deny: 'aborted: still running after 5000ms' }
    if (args[0] === '--version' && m.silence === 'exit') return { value: { exitCode: 3, stdout: '', stderr: 'the store is locked\n' } }
    // A stub that throws is skipped, its words with it: a deny rejects the call with them.
    if (m.canRun === false || (m.windows !== undefined && m.crewVersion === undefined && m.windows.bin[CREW] === undefined)) return { deny: "failed to start: ENOENT: Command 'shuyi-crew' not found" }
    if (args[0] === '--version') return { value: { exitCode: 0, stdout: `shuyi-crew ${m.crewVersion ?? m.windows?.bin[CREW] ?? '0.2.0'}\n`, stderr: '' } }
    if (args[0] === 'announce' && m.announced !== undefined) return { value: { exitCode: 0, stdout: m.announced, stderr: '' } }
    if (args[0] === 'usage') await isHeld(m, 'usage record')
    if (args[0] === 'status') {
      m.readIn?.push(String(e.init?.cwd).replace(/\\/g, '/'))
      // What it answers is settled as it starts: a late answer is an old one.
      const answer = m.status ?? { value: { exitCode: 0, stdout: JSON.stringify(m.board ?? SKETCH), stderr: '' } }
      await isHeld(m, 'status')
      return answer
    }
    if (args[0] === 'claim') {
      const answer = { ok: false, unknown: false, last_fetch_secs: 4, refused: [], agent: 'refused', user: 'Shadows is waiting for lighting to finish the shared shader. Nothing for you to do.' }
      return { value: { exitCode: 1, stdout: JSON.stringify(answer), stderr: '' } }
    }
    return { value: { exitCode: 0, stdout: '', stderr: '' } }
  })
}

/** The machine's time where the test gives none. */
const NOW = Date.UTC(2026, 11, 23)

/** The period of the mod's slow look for shuyi-crew (0191), as `register.tsx` has it. */
const LOOK_EVERY_MS = 30000

/** What `TURN` reads to wait for the turn under way to end (0103); it reads `answered-<key>` when a press's handler answered. */
const TURN_PATH = 'turn-under-way'

/**
 * The engine around the studio (0103), in the outermost tier. A plugin's
 * prompt is let in once no turn runs, and only then heard by the plugins
 * beneath, as a submit waits for idle: it holds on a read the test's
 * machine answers when the turn ends. And a press's handler answering,
 * which the kit's press doesn't show while work it started still runs, is
 * told to the machine by a read.
 */
const TURN = {
  name: 'turn',
  tier: 'prepend',
  register: (on: any) => {
    on('prompt.submit', async ($: any, e: any, next: any) => {
      // TURN_PATH, written out: an inline plugin closes over nothing of the file.
      if (e.origin?.kind === 'plugin') await $.fs.read('turn-under-way')
      return next(e)
    })
    on('ui.press', { plugin: '*' }, async ($: any, e: any, next: any) => {
      const pressed = await next(e)
      await $.fs.read(`answered-${e.key}`)
      return pressed
    })
  },
} as const

/** Waits, in real time, until `isDone`, or fails after a moment (the test kit runs timers, which the hooks' types leave out). */
async function until(isDone: () => boolean, what: string) {
  const after = (globalThis as any).setTimeout as (run: () => void, ms: number) => unknown
  for (let i = 0; i < 100; i++) {
    if (isDone()) return
    await new Promise<void>(r => after(r, 10))
  }
  throw new Error(`not within a second: ${what}`)
}

/** The machine of the test under way. */
let machineNow: Machine | null = null

/** Starts the session, and waits for the first snapshot where one is to come. */
async function start($: any, root = ROOT) {
  await $.session.start({ cwd: `${root}/src`, surface: 'desktop', isInteractive: true })
  const m = machineNow!
  if (m.hasRon === false || m.canRun === false || m.silence !== undefined || m.hold !== undefined || m.status !== undefined) return
  await untilPane($, /How much I ask you:/)
}

/** Ends one period of the mod's 5 s timer (0197). */
async function beat(m: Machine) {
  await until(() => (m.beats ?? []).length > 0, 'the timer waits for its period')
  m.beats!.shift()!()
}

/** Lets `count` periods pass, each once the last one's work had a moment. */
async function beats(m: Machine, count: number) {
  for (let i = 0; i < count; i++) {
    await beat(m)
    await moment(20)
  }
}

/** The pane's texts on the terminal, one a line. */
async function paneText($: any): Promise<string> {
  const ui = await $.ui.mount({ ...PANE, surface: 'terminal' } as any)
  const texts = ((await ui.findAll({ type: 'Text' })) as { text?: string }[]).map(t => t.text ?? '')
  await ui.unmount()
  return texts.join('\n')
}

/** Waits until the pane's texts match `what`; the texts then. */
async function untilPane($: any, what: RegExp): Promise<string> {
  let text = ''
  for (let i = 0; i < 100; i++) {
    text = await paneText($)
    if (what.test(text)) return text
    await moment(10)
  }
  throw new Error(`the pane never said ${what}: ${text}`)
}

test('in a repository without shuyi-crew.ron the plugin draws nothing and runs no shuyi-crew', async ($, on) => {
  const m: Machine = { hasRon: false, ran: [], said: [] }
  machine(on, m)
  on('ui.render', ($: any, e: any) => {
    const { Box } = $.ui.resolve(e)
    return <Box key="engine" />
  })
  await start($)
  expect(m.ran.filter(argv => argv[0] === 'shuyi-crew')).toEqual([])
  for (const surface of SURFACES) {
    for (const site of [PANE, BAND]) {
      const ui = await $.ui.mount({ ...site, surface } as any)
      expect(await ui.find({ type: 'Text' })).toBe(undefined)
      expect(await ui.find({ type: 'Svg' })).toBe(undefined)
      await ui.unmount()
    }
  }
})

test('in a repository without shuyi-crew.ron no hook does anything: no /studio, no shuyi-crew on a turn\'s end or a refused edit, no row, no knob to drop (0108)', async ($, on) => {
  const m: Machine = { hasRon: false, ran: [], said: [], commands: [], opened: [] }
  machine(on, m)
  let id = ''
  on('tool.call', (_: unknown, e: { tool_use_id: string }) => {
    id = e.tool_use_id
    return { deny: 'refused: this write needs what another run holds:\n  own:rules.txt is held exclusively' }
  })
  on('turn.complete', () => ({ text: '' }))
  on('command.run', () => ({ text: 'the engine answers' }))
  await start($)
  expect(m.commands).toEqual([])
  expect(((await $.command.run({ command: 'studio', args: '' } as any)) as { text?: string }).text).toBe('the engine answers')
  expect(m.opened).toEqual([])
  await $.turn.complete({ answer: '', durationMs: 1, isAborted: false, reason: 'answer' } as any)
  await $.tool.call({ tool: 'Edit', file_path: 'rules.txt', old_string: 'a', new_string: 'b' } as any)
  expect(m.ran.filter(argv => argv[0] === 'shuyi-crew')).toEqual([])
  expect(m.said).toEqual([])
  const row = {
    plugin: 'shuyi-studio',
    component: 'ToolUse',
    requestId: id,
    props: { tool_use_id: id, tool: 'Edit', input: { file_path: 'rules.txt' }, isRunning: false, isErrored: true, isInterrupted: false },
  } as const
  for (const surface of SURFACES) {
    const ui = await $.ui.mount({ ...row, surface } as any)
    expect(await ui.find({ type: 'Text' })).toBe(undefined)
    await ui.unmount()
  }
  // A knob's drop comes only from its region on the pane, and none is drawn.
  const pane = await $.ui.mount({ ...PANE, surface: 'desktop' } as any)
  expect(elements(await pane.drawn()).find(el => el.key === 'level-knob')).toBe(undefined)
  await pane.unmount()
})

// One test per surface: the two in one ran past the runner's 5 seconds on a busy CI machine (0199).
for (const surface of ['desktop', 'vscode'] as const) {
  test(`the pane draws the goal, the map, up next and the level on ${surface}`, async ($, on) => {
    const m: Machine = { board: SKETCH, ran: [], said: [] }
    machine(on, m)
    await start($)
    const ui = await $.ui.mount({ ...PANE, surface } as any)
    expect((await ui.find({ type: 'Text', text: /^3D rendering$/ }))?.text).toBe('3D rendering')
    expect((await ui.find({ type: 'Text', text: /Automatic/ }))?.text).toBe('Automatic, up to 10 at once')
    const svgs = await ui.findAll({ type: 'Svg' })
    expect(svgs.length).toBeGreaterThan(2)
    expect(svgs[0]?.props.isInteractive).toBe(true)
    expect((await ui.find({ type: 'Text', text: /feel and direction/ }))?.text).toBe('I ask only about feel and direction.')
    // The level: the desktop's knob is a region over the slider (0099); VS Code, which has none, has the stops' buttons.
    const knob = elements(await ui.drawn()).find(el => el.key === 'level-knob')
    if (surface === 'desktop') expect(knob?.props.module).toBe('hooks/knob.tsx')
    else expect(knob).toBe(undefined)
    expect(await ui.find({ type: 'Button', key: 'level-director' }) !== undefined).toBe(surface === 'vscode')
    expect(await ui.find({ type: 'Button', key: 'thread-0' })).toBe(undefined)
    expect(leaks(strings(await ui.drawn()))).toEqual([])
    await ui.unmount()
  })
}

test('a pane or band the app draws before the start has found shuyi-crew.ron is drawn again once it has, the knob with it (0109)', async ($, on) => {
  // The desktop restores an open pane with the window, and reopens it after
  // a reload, before `session.start` has run git and `shuyi-crew --version`.
  // A drawing hook that hands that first draw on without reading the state
  // `session.start` writes is never asked again: the pane stays blank.
  const m: Machine = { board: SKETCH, ran: [], said: [] }
  machine(on, m)
  const pane = await $.ui.mount({ ...PANE, surface: 'desktop' } as any)
  const band = await $.ui.mount({ ...BAND, surface: 'desktop' } as any)
  expect(await pane.find({ type: 'Svg' })).toBe(undefined)
  await start($)
  await until(() => m.ran.some(argv => argv[1] === 'status'), 'the first snapshot read')
  let drawn: any[] = []
  for (let i = 0; i < 100 && drawn.length === 0; i++) {
    drawn = await pane.findAll({ type: 'Svg' })
    if (drawn.length === 0) await new Promise<void>(r => ((globalThis as any).setTimeout as (run: () => void, ms: number) => unknown)(r, 10))
  }
  expect(drawn.length).toBeGreaterThan(2)
  expect((await pane.find({ type: 'Text', text: /^3D rendering$/ }))?.text).toBe('3D rendering')
  expect(elements(await pane.drawn()).find(el => el.key === 'level-knob')?.props.module).toBe('hooks/knob.tsx')
  expect((await band.find({ type: 'Text', text: /landed/ })) !== undefined).toBe(true)
  await pane.unmount()
  await band.unmount()
})

test('a knob whose region fails on the desktop leaves the rest of the pane drawn, with the stops\' buttons in its place (0109)', async ($, on) => {
  // What the mod's `ui.fault` hook stores when the app reports the knob's
  // region failed (its module didn't load, its drawing or code failed); the
  // test kit raises no `ui.fault`, so the store answers it, as after one.
  const m: Machine = { board: SKETCH, ran: [], said: [] }
  machine(on, m)
  let isFaulted = false
  on('state.get', ($: any, e: { key?: string }, next: any) =>
    isFaulted && e.key === 'isKnobDown' ? { value: { value: true, version: 1 } } : next(e),
  )
  await start($)
  isFaulted = true
  const ui = await $.ui.mount({ ...PANE, surface: 'desktop' } as any)
  expect(elements(await ui.drawn()).find(el => el.key === 'level-knob')).toBe(undefined)
  expect((await ui.findAll({ type: 'Svg' })).length).toBeGreaterThan(2)
  expect((await ui.find({ type: 'Text', text: /^3D rendering$/ }))?.text).toBe('3D rendering')
  for (const stop of LEVELS) expect(await ui.find({ type: 'Button', key: `level-${stop.word}` })).not.toBe(undefined)
  await ui.press({ key: 'level-designer' })
  expect(m.said).toEqual([{ text: 'Set the level to Designer.', asUser: true }])
  await ui.unmount()
})

test('the terminal draws the dots, a line per group and the question as text, and mobile nothing', async ($, on) => {
  const m: Machine = { board: SKETCH, ran: [], said: [] }
  machine(on, m)
  await start($)
  const ui = await $.ui.mount({ ...PANE, surface: 'terminal' } as any)
  expect(await ui.find({ type: 'Svg' })).toBe(undefined)
  expect((await ui.findAll({ type: 'Text', text: /^●$/ })).length).toBe(SKETCH.runs.length)
  expect(await ui.find({ type: 'Text', text: /^Shadows · 3 next · after your answer$/ })).not.toBe(undefined)
  expect(await ui.find({ type: 'Text', text: /needs you/ })).not.toBe(undefined)
  expect(leaks(strings(await ui.drawn()))).toEqual([])
  await ui.unmount()
  const phone = await $.ui.mount({ ...PANE, surface: 'mobile' } as any)
  expect(await phone.find({ type: 'Text' })).toBe(undefined)
  expect(await phone.find({ type: 'Svg' })).toBe(undefined)
  await phone.unmount()
})

test('the band: a dot per piece, "N of M landed" and the needs-you pill', async ($, on) => {
  const m: Machine = { board: SKETCH, ran: [], said: [] }
  machine(on, m)
  on('ui.render', ($: any, e: any) => {
    const { Box } = $.ui.resolve(e)
    return <Box key="engine" />
  })
  await start($)
  for (const surface of ['terminal', 'desktop', 'vscode'] as const) {
    const ui = await $.ui.mount({ ...BAND, surface } as any)
    expect((await ui.findAll({ type: 'Text', text: /^●$/ })).length).toBe(SKETCH.runs.length)
    expect(await ui.find({ type: 'Text', text: /3 of 13 landed/ })).not.toBe(undefined)
    expect(await ui.find({ type: 'Button', key: 'needs' })).not.toBe(undefined)
    expect(leaks(strings(await ui.drawn()))).toEqual([])
    await ui.unmount()
  }
  const phone = await $.ui.mount({ ...BAND, surface: 'mobile' } as any)
  expect(await phone.find({ type: 'Text' })).toBe(undefined)
  await phone.unmount()
})

test('the band draws a paused run as waiting, never at work (0130)', async ($, on) => {
  const m: Machine = { board: PAUSED, ran: [], said: [] }
  machine(on, m)
  on('ui.render', ($: any, e: any) => {
    const { Box } = $.ui.resolve(e)
    return <Box key="engine" />
  })
  await start($)
  const ui = await $.ui.mount({ ...BAND, surface: 'desktop' } as any)
  const dots = await ui.findAll({ type: 'Text', text: /^●$/ })
  const colours = dots.map((dot: any) => dot.props.color)
  expect(colours.filter((c: string) => c === COLOR.waiting)).toHaveLength(7)
  expect(colours).not.toContain(COLOR.working)
  await ui.unmount()
})

test('with no course in force the band draws nothing on any surface (0110)', async ($, on) => {
  const m: Machine = { board: NO_COURSE, ran: [], said: [] }
  machine(on, m)
  on('ui.render', ($: any, e: any) => {
    const { Box } = $.ui.resolve(e)
    return <Box key="engine" />
  })
  await start($)
  for (const surface of SURFACES) {
    const ui = await $.ui.mount({ ...BAND, surface } as any)
    expect(await ui.find({ type: 'Text' })).toBe(undefined)
    expect(await ui.find({ type: 'Button' })).toBe(undefined)
    await ui.unmount()
  }
})

/** A band's width in columns at so many pixels (0179): the pane's ratio, less no margin. */
const columnsAt = (px: number) => Math.floor(px / PX_PER_COLUMN)

/** The drawn words of the row of pieces, and that it is one row: a row Box of texts with no line break. */
function rowWords(tree: any): string {
  const words = (node: any): string =>
    typeof node === 'string' || typeof node === 'number'
      ? String(node)
      : Array.isArray(node)
        ? node.map(words).join('')
        : node === null || typeof node !== 'object'
          ? ''
          : words(node.children ?? node.props?.children)
  const find = (node: any): any => {
    if (Array.isArray(node)) return node.map(find).find(found => found !== undefined)
    if (node === null || typeof node !== 'object') return undefined
    const below = find(node.children ?? node.props?.children)
    if (below !== undefined) return below
    return node.type === 'Box' && / landed/.test(words(node)) ? node : undefined
  }
  const row = find(tree)
  expect(row?.props?.flexDirection).toBe('row')
  expect(row?.props?.flexWrap).toBe(undefined)
  const text = words(row)
  expect(text).not.toMatch(/\n/)
  return text
}

const COUNTED = '● 1 at work ● 1 needs you ● 536 waiting ● 1 snag ● 1 queued'

for (const [count, px, row] of [
  [5, 240, '●●●●● 1 of 5 landed ✋ 1'],
  [5, 900, '●●●●● 1 of 5 landed ✋ 1 needs you'],
  [60, 240, '6 of 60 landed ✋ 1 needs you'],
  [60, 900, `${'●'.repeat(60)} 6 of 60 landed ✋ 1 needs you`],
  [600, 240, '60 of 600 landed ✋ 1 needs you'],
  [600, 900, `${COUNTED} 60 of 600 landed ✋ 1 needs you`],
] as const) {
  test(`the band of ${count} pieces fits its one row at ${px} px (0179)`, async ($, on) => {
    machine(on, { board: courseOf(count), ran: [], said: [] })
    await start($)
    const columns = columnsAt(px)
    for (const surface of ['terminal', 'desktop', 'vscode'] as const) {
      const ui = await $.ui.mount({ ...BAND, surface, props: { ...BAND.props, bodyColumns: columns } } as any)
      const tree = await ui.drawn()
      expect(rowWords(tree)).toBe(row)
      expect(textColumns(rowWords(tree))).toBeLessThanOrEqual(columns)
      expect(await ui.find({ type: 'Button', key: 'needs' })).not.toBe(undefined)
      expect(leaks(strings(tree))).toEqual([])
      await ui.unmount()
    }
  })
}

test('with no course in force the band draws nothing at 240 and 900 px, on every surface (0179)', async ($, on) => {
  machine(on, { board: NO_COURSE, ran: [], said: [] })
  on('ui.render', ($: any, e: any) => {
    const { Box } = $.ui.resolve(e)
    return <Box key="engine" />
  })
  await start($)
  for (const px of [240, 900]) {
    for (const surface of SURFACES) {
      const ui = await $.ui.mount({ ...BAND, surface, props: { ...BAND.props, bodyColumns: columnsAt(px) } } as any)
      expect(await ui.find({ type: 'Text' })).toBe(undefined)
      expect(await ui.find({ type: 'Button' })).toBe(undefined)
      await ui.unmount()
    }
  }
})

for (const [columns, row] of [[40, '60 of 600 landed'], [120, `${COUNTED} 60 of 600 landed`]] as const) {
  test(`the terminal pane's row of 600 pieces fits ${columns} columns (0179)`, async ($, on) => {
    machine(on, { board: courseOf(600), ran: [], said: [] })
    await start($)
    const ui = await $.ui.mount({ ...PANE, surface: 'terminal', props: { ...PANE.props, bodyColumns: columns } } as any)
    const tree = await ui.drawn()
    expect(rowWords(tree)).toBe(row)
    expect(textColumns(row)).toBeLessThanOrEqual(columns)
    expect(leaks(strings(tree))).toEqual([])
    await ui.unmount()
  })
}

test('the row of pieces at 0, 10, 32 and 120 columns, and never wider than any width (0179)', () => {
  const words = (count: number, columns: number, hasPill = true) =>
    bandRow(courseOf(count), columns, hasPill)
      .map(s => s.text + (s.kind === 'count' ? s.words : ''))
      .join('')
  for (const count of [5, 60, 600]) for (const columns of [0, 10]) expect(words(count, columns)).toBe('')
  expect(words(5, 32)).toBe('●●●●● 1 of 5 landed ✋ 1')
  expect(words(600, 32)).toBe('60 of 600 landed ✋ 1 needs you')
  expect(words(600, 120)).toBe(`${COUNTED} 60 of 600 landed ✋ 1 needs you`)
  // Landed pieces are counted once, by "N of M landed", even when all are.
  expect(words(600, 120)).not.toMatch(/● \d+ landed/)
  const done = courseOf(600)
  const landed = { ...done, questions: 0, runs: done.runs.map(run => ({ ...run, state: 'landed' as const })) }
  expect(bandRow(landed, 120, true).map(s => s.text)).toEqual(['600 of 600 landed'])
  // The pill is cut, then dropped, before "N of M landed".
  expect(words(600, 21)).toBe('60 of 600 landed ✋ 1')
  expect(words(600, 20)).toBe('60 of 600 landed')
  expect(words(600, 15)).toBe('')
  for (const count of [5, 60, 600]) {
    for (let columns = 0; columns <= 140; columns++) {
      for (const hasPill of [true, false]) expect(rowColumns(bandRow(courseOf(count), columns, hasPill))).toBeLessThanOrEqual(columns)
    }
  }
})

test('the band\'s width is its body\'s, never past the surface\'s, and the narrowest where neither is given (0179)', () => {
  expect(bandColumns(80, undefined)).toBe(80)
  expect(bandColumns(80, 60)).toBe(55)
  expect(bandColumns(undefined, 100)).toBe(95)
  expect(bandColumns(0, 0)).toBe(BAND_MIN)
  expect(bandColumns(undefined, undefined)).toBe(BAND_MIN)
})

test('a course\'s board with no goal and no group: the band counts its pieces (0110)', async ($, on) => {
  const m: Machine = { board: NO_GOAL, ran: [], said: [] }
  machine(on, m)
  await start($)
  const ui = await $.ui.mount({ ...BAND, surface: 'desktop' } as any)
  expect((await ui.findAll({ type: 'Text', text: /^●$/ })).length).toBe(NO_GOAL.runs.length)
  expect(await ui.find({ type: 'Text', text: /0 of 2 landed/ })).not.toBe(undefined)
  await ui.unmount()
})

test('with no course in force the pane draws its whole UI with no one at work: the map\'s empty room, up next, the cap and the level (0110)', async ($, on) => {
  const m: Machine = { board: NO_COURSE, ran: [], said: [] }
  machine(on, m)
  await start($)
  for (const surface of ['desktop', 'vscode'] as const) {
    const ui = await $.ui.mount({ ...PANE, surface } as any)
    expect(await ui.find({ type: 'Text', text: /Reading the studio/ })).toBe(undefined)
    expect(await ui.find({ type: 'Text', text: /Today's goal/ })).toBe(undefined)
    expect((await ui.find({ type: 'Text', text: /Automatic/ }))?.text).toBe('Automatic, up to 10 at once')
    const map = (await ui.findAll({ type: 'Svg' }))[0]
    expect(map?.props.isInteractive).toBe(true)
    expect(String(map?.props.alt)).toMatch(/^Studio map: 0 of 0 pieces landed/)
    expect(String(map?.props.source)).toContain('0/0')
    expect(await ui.find({ type: 'Text', text: /^Up next$/ })).not.toBe(undefined)
    expect(await ui.find({ type: 'Text', text: /^Director is the default until you set a level/ })).not.toBe(undefined)
    // No worker to open.
    expect(elements(await ui.drawn()).filter(el => String(el.key).startsWith('open-'))).toEqual([])
    // No legend row: nothing to count (0156).
    expect(elements(await ui.drawn()).filter(el => String(el.key).startsWith('legend-'))).toEqual([])
    const knob = elements(await ui.drawn()).find(el => el.key === 'level-knob')
    if (surface === 'desktop') expect(knob?.props.module).toBe('hooks/knob.tsx')
    expect(leaks(strings(await ui.drawn()))).toEqual([])
    await ui.unmount()
  }
  const term = await $.ui.mount({ ...PANE, surface: 'terminal' } as any)
  expect(await term.find({ type: 'Text', text: /^●$/ })).toBe(undefined)
  expect(await term.find({ type: 'Text', text: /0 of 0 landed/ })).not.toBe(undefined)
  expect(await term.find({ type: 'Text', text: /^How much I ask you: Director \(the default\)$/ })).not.toBe(undefined)
  await term.unmount()
})

test('where shuyi-crew can\'t run, the band says which checks are off', async ($, on) => {
  const m: Machine = { canRun: false, ran: [], said: [] }
  machine(on, m)
  await start($)
  const ui = await $.ui.mount({ ...BAND, surface: 'desktop' } as any)
  expect((await ui.find({ type: 'Text', text: /checks before an edit and a commit are off/ }))?.text).toBeDefined()
  await ui.press({ key: 'hide' })
  expect(await ui.find({ type: 'Text', text: /are off/ })).toBe(undefined)
  await ui.unmount()
})

test('where shuyi-crew isn\'t installed, one press in the band installs it at the plugin\'s version and the studio starts (0115)', async ($, on) => {
  const m: Machine = { canRun: false, cargo: 'installs', ran: [], said: [], toasts: [] }
  machine(on, m)
  await start($)
  for (const surface of ['desktop', 'vscode', 'terminal'] as const) {
    const ui = await $.ui.mount({ ...BAND, surface } as any)
    expect((await ui.find({ type: 'Button', key: 'install' }))?.props.label).toBe('Install Shuyi Crew 0.2.0')
    await ui.unmount()
  }
  expect(m.ran.some(argv => argv[0] === 'shuyi-crew' && argv[1] === 'status')).toBe(false)
  const ui = await $.ui.mount({ ...BAND, surface: 'desktop' } as any)
  await ui.press({ key: 'install' })
  await until(() => (m.toasts ?? []).some(t => /Shuyi Crew 0\.2\.0 is installed/.test(t)), 'the install toast')
  expect(m.ran).toContainEqual(['cargo', 'install', 'shuyi-crew', '--version', '0.2.0', '--locked'])
  await until(() => m.ran.some(argv => argv[0] === 'shuyi-crew' && argv[1] === 'status'), 'the studio reads its snapshot')
  await ui.unmount()
  const after = await $.ui.mount({ ...BAND, surface: 'desktop' } as any)
  expect(await after.find({ type: 'Button', key: 'install' })).toBe(undefined)
  expect(await after.find({ type: 'Text', text: /isn't installed/ })).toBe(undefined)
  await after.unmount()
})

test('without cargo the band names rustup, and a failed install shows cargo\'s last line, each with the press again (0115)', async ($, on) => {
  const m: Machine = { canRun: false, cargo: 'missing', ran: [], said: [] }
  machine(on, m)
  await start($)
  const ui = await $.ui.mount({ ...BAND, surface: 'desktop' } as any)
  await ui.press({ key: 'install' })
  await until(() => m.ran.some(argv => argv[0] === 'cargo'), 'cargo asked for')
  await ui.unmount()
  const again = await $.ui.mount({ ...BAND, surface: 'desktop' } as any)
  expect((await again.find({ type: 'Text', text: /rustup\.rs/ }))?.text).toBeDefined()
  expect((await again.find({ type: 'Button', key: 'install' }))?.props.label).toBe('Try again')
  m.cargo = 'fails'
  await again.press({ key: 'install' })
  await until(() => m.ran.some(argv => argv[1] === 'install'), 'cargo install ran')
  await again.unmount()
  const failed = await $.ui.mount({ ...BAND, surface: 'desktop' } as any)
  expect((await failed.find({ type: 'Text', text: /didn't install: error: linker `cc` not found/ }))?.text).toBeDefined()
  expect((await failed.find({ type: 'Button', key: 'install' }))?.props.label).toBe('Try again')
  await failed.unmount()
})

test('a shuyi-crew older than the plugin gets one press that updates it; the same version gets none (0115)', async ($, on) => {
  const m: Machine = { crewVersion: '0.1.0', cargo: 'installs', board: NO_COURSE, ran: [], said: [], toasts: [] }
  machine(on, m)
  await start($)
  const ui = await $.ui.mount({ ...BAND, surface: 'desktop' } as any)
  expect((await ui.find({ type: 'Text', text: /Shuyi Crew 0\.1\.0 is older than Shuyi Studio/ }))?.text).toBeDefined()
  expect((await ui.find({ type: 'Button', key: 'install' }))?.props.label).toBe('Update Shuyi Crew to 0.2.0')
  await ui.press({ key: 'install' })
  await until(() => (m.toasts ?? []).some(t => /installed/.test(t)), 'the update toast')
  expect(m.ran).toContainEqual(['cargo', 'install', 'shuyi-crew', '--version', '0.2.0', '--locked'])
  await ui.unmount()
  const after = await $.ui.mount({ ...BAND, surface: 'desktop' } as any)
  expect(await after.find({ type: 'Button', key: 'install' })).toBe(undefined)
  await after.unmount()
})

/** How many times the mod looked for shuyi-crew, and ran cargo. */
const looks = (m: Machine) => m.ran.filter(argv => argv[0] === 'shuyi-crew' && argv[1] === '--version').length
const cargos = (m: Machine) => m.ran.filter(argv => argv[0] === 'cargo')
const hasStarted = (m: Machine) => m.ran.some(argv => argv[0] === 'shuyi-crew' && argv[1] === 'status')

/** Ends one 30 s period of the slow look's timer. */
async function tickLook(m: Machine) {
  await until(() => (m.periods ?? []).length > 0, 'the slow look waits for its period')
  m.periods!.shift()!()
}

/** How often `shuyi-crew status` ran. */
const statuses = (m: Machine) => m.ran.filter(argv => argv[1] === 'status').length

/** A moment of real time, for what must not happen. */
async function moment(ms = 60) {
  const after = (globalThis as any).setTimeout as (run: () => void, ms: number) => unknown
  await new Promise<void>(r => after(r, ms))
}

/** The band's words and its buttons' labels, on the desktop. */
async function bandOf($: any): Promise<{ text: string; labels: string[] }> {
  const ui = await $.ui.mount({ ...BAND, surface: 'desktop' } as any)
  const text = ((await ui.findAll({ type: 'Text' })) as { text?: string }[]).map(t => t.text ?? '').join(' ')
  const labels = ((await ui.findAll({ type: 'Button' })) as { props: { label?: string } }[]).map(b => String(b.props.label))
  await ui.unmount()
  return { text, labels }
}

/** Presses the band's button `key`. */
async function pressBand($: any, key: string, surface = 'desktop') {
  const ui = await $.ui.mount({ ...BAND, surface } as any)
  await ui.press({ key })
  await ui.unmount()
}

/** What `/studio crew` answers. */
async function whyNot($: any): Promise<{ text?: string; isTextDisplayOnly?: boolean }> {
  return (await $.command.run({ command: 'studio', args: 'crew' } as any)) as { text?: string; isTextDisplayOnly?: boolean }
}

test('shuyi-crew missing at the start and there later: the next look turns the studio on, hidden notice or not, and the looking stops (0191)', async ($, on) => {
  const m: Machine = { canRun: false, ran: [], said: [] }
  machine(on, m)
  await start($)
  expect((await bandOf($)).labels).toEqual(['Install Shuyi Crew 0.2.0', 'Hide'])
  await pressBand($, 'hide')
  await tickLook(m)
  await until(() => looks(m) === 2, 'a second look')
  expect(hasStarted(m)).toBe(false)
  m.canRun = true
  await tickLook(m)
  await until(() => hasStarted(m), 'the studio reads its snapshot')
  await until(() => looks(m) === 3, 'a third look')
  expect((await bandOf($)).text).not.toMatch(/installed|didn't answer/)
  expect(cargos(m)).toEqual([])
  // Found: no period is asked for again, and one still pending starts no look.
  for (const end of m.periods!.splice(0)) end()
  await moment()
  expect(m.periods).toEqual([])
  expect(looks(m)).toBe(3)
  // The reason is still there, for the person alone.
  const why = await whyNot($)
  expect(why.isTextDisplayOnly).toBe(true)
  expect(why.text).toMatch(/First: 2026-12-23T00:00:00\.000Z, not found .*ENOENT: Command 'shuyi-crew' not found/)
})

test('a press on Install or Try again when shuyi-crew is there by then runs no cargo and turns the studio on (0191)', async ($, on) => {
  const m: Machine = { canRun: false, cargo: 'missing', ran: [], said: [], toasts: [] }
  machine(on, m)
  await start($)
  await pressBand($, 'install')
  await until(() => cargos(m).length === 1, 'cargo asked for')
  await moment()
  expect((await bandOf($)).labels).toEqual(['Try again'])
  m.canRun = true
  await pressBand($, 'install')
  await until(() => (m.toasts ?? []).some(t => /Shuyi Crew 0\.2\.0 is already here/.test(t)), 'the toast')
  await until(() => hasStarted(m), 'the studio reads its snapshot')
  expect(cargos(m).length).toBe(1)
  expect((await bandOf($)).text).not.toMatch(/rustup|installed/)
})

test('a press on Install when shuyi-crew is there by then runs no cargo (0191)', async ($, on) => {
  const m: Machine = { canRun: false, cargo: 'installs', ran: [], said: [], toasts: [] }
  machine(on, m)
  await start($)
  m.canRun = true
  await pressBand($, 'install')
  await until(() => (m.toasts ?? []).some(t => /is already here/.test(t)), 'the toast')
  await until(() => hasStarted(m), 'the studio reads its snapshot')
  expect(cargos(m)).toEqual([])
})

for (const [silence, plain, system] of [
  ['timeout', 'no answer after 5 seconds', 'aborted: still running after 5000ms'],
  ['exit', 'it stopped with exit code 3', 'exit code 3: the store is locked'],
] as const) {
  test(`a look that gets no answer (${silence}) never says not installed; a later answer turns the studio on, the reason kept (0191)`, async ($, on) => {
    const m: Machine = { silence, ran: [], said: [], toasts: [] }
    machine(on, m)
    await start($)
    const band = await bandOf($)
    expect(band.text).toContain(`Shuyi Crew didn't answer (${plain})`)
    expect(band.text).toMatch(/studio is empty for now\. It is looking again/)
    expect(band.text).not.toMatch(/installed|are off/)
    expect(band.labels).toEqual(['Look again', 'Hide'])
    // A press looks, and installs nothing.
    await pressBand($, 'look')
    await until(() => looks(m) === 2, 'the press looks')
    await moment()
    expect((await bandOf($)).labels).toEqual(['Look again', 'Hide'])
    m.silence = undefined
    await tickLook(m)
    await until(() => hasStarted(m), 'the studio reads its snapshot')
    await moment()
    expect((await bandOf($)).text).not.toMatch(/didn't answer/)
    expect(cargos(m)).toEqual([])
    const why = (await whyNot($)).text ?? ''
    expect(why).toContain(`2026-12-23T00:00:00.000Z, didn't answer (${plain})`)
    expect(why).toContain(system)
  })
}

test('"Look again" turns the studio on once shuyi-crew answers (0191)', async ($, on) => {
  const m: Machine = { silence: 'timeout', ran: [], said: [], toasts: [] }
  machine(on, m)
  await start($)
  m.silence = undefined
  await pressBand($, 'look')
  await until(() => (m.toasts ?? []).some(t => /is already here/.test(t)), 'the toast')
  await until(() => hasStarted(m), 'the studio reads its snapshot')
  expect(cargos(m)).toEqual([])
})

test('a press on Install or Update whose look gets no answer installs nothing and says so (0191)', async ($, on) => {
  const m: Machine = { crewVersion: '0.1.0', board: NO_COURSE, cargo: 'installs', ran: [], said: [] }
  machine(on, m)
  await start($)
  m.silence = 'timeout'
  await pressBand($, 'install')
  await until(() => looks(m) === 2, 'the press looks')
  await moment()
  const band = await bandOf($)
  expect(band.text).toMatch(/didn't answer \(no answer after 5 seconds\)/)
  // It ran before, so what the studio drew stands.
  expect(band.text).not.toMatch(/empty|installed/)
  expect(band.labels).toEqual(['Look again', 'Hide'])
  expect(cargos(m)).toEqual([])
  // It answers again, still older: the update is offered again.
  m.silence = undefined
  await tickLook(m)
  await until(() => looks(m) === 3, 'the next look')
  await moment()
  expect((await bandOf($)).labels).toEqual(['Update Shuyi Crew to 0.2.0'])
})

test('a press on Install whose look gets no answer installs nothing (0191)', async ($, on) => {
  const m: Machine = { canRun: false, cargo: 'installs', ran: [], said: [] }
  machine(on, m)
  await start($)
  m.silence = 'exit'
  await pressBand($, 'install')
  await until(() => looks(m) === 2, 'the press looks')
  await moment()
  expect((await bandOf($)).labels).toEqual(['Look again', 'Hide'])
  expect(cargos(m)).toEqual([])
  const why = (await whyNot($)).text ?? ''
  expect(why).toMatch(/First: .*not found/)
  expect(why).toMatch(/Last: .*exit code 3/)
})

test('an older shuyi-crew updated elsewhere: the message goes by itself (0191)', async ($, on) => {
  const m: Machine = { crewVersion: '0.1.0', board: NO_COURSE, ran: [], said: [] }
  machine(on, m)
  await start($)
  expect((await bandOf($)).text).toMatch(/0\.1\.0 is older than Shuyi Studio/)
  m.crewVersion = '0.2.0'
  await tickLook(m)
  await until(() => looks(m) === 2, 'the next look')
  await moment()
  expect((await bandOf($)).text).not.toMatch(/older/)
  expect(cargos(m)).toEqual([])
  expect(m.periods).toEqual([])
})

test('a press on Update after shuyi-crew was updated elsewhere, to a newer one too, runs no cargo (0191)', async ($, on) => {
  const m: Machine = { crewVersion: '0.1.0', board: NO_COURSE, cargo: 'installs', ran: [], said: [], toasts: [] }
  machine(on, m)
  await start($)
  m.crewVersion = '0.3.0'
  await pressBand($, 'install')
  await until(() => (m.toasts ?? []).some(t => /Shuyi Crew 0\.3\.0 is already here/.test(t)), 'the toast')
  expect(cargos(m)).toEqual([])
  expect((await bandOf($)).text).not.toMatch(/Shuyi Crew 0\.1\.0 is older/)
})

test('looks never overlap, and none runs during an install (0191)', async ($, on) => {
  const m: Machine = { canRun: false, cargo: 'installs', ran: [], said: [], toasts: [] }
  machine(on, m)
  await start($)
  m.held = []
  await tickLook(m)
  await until(() => m.held!.length === 1, 'a slow look')
  await tickLook(m)
  await until(() => m.periods!.length === 1, 'the second tick has passed')
  await moment()
  expect(looks(m)).toBe(2)
  m.held.shift()!()
  m.held = undefined
  await moment()
  m.building = []
  // The kit's press ends with the work it started, so it is awaited below.
  const pressed = pressBand($, 'install')
  await until(() => m.building!.length === 1, 'cargo builds')
  const before = looks(m)
  await tickLook(m)
  await until(() => m.periods!.length === 1, 'a tick has passed')
  await moment()
  expect(looks(m)).toBe(before)
  m.building.shift()!()
  await pressed
  await until(() => (m.toasts ?? []).some(t => /is installed/.test(t)), 'the install toast')
  // The look after the install found it: the looking is over.
  expect(looks(m)).toBe(before + 1)
  for (const end of m.periods!.splice(0)) end()
  await moment()
  expect(looks(m)).toBe(before + 1)
})

/** A Windows machine with the program at 0.1.0, older than the plugin, and running the whole time (0223). */
function onWindows(more: Partial<Windows> = {}, m: Partial<Machine> = {}): Machine & { windows: Windows } {
  return {
    cargo: 'installs',
    board: NO_COURSE,
    ran: [],
    said: [],
    toasts: [],
    ...m,
    windows: { bin: { [CREW]: '0.1.0', 'rg.exe': '14', 'shuyi-crew.old.exe': '0.0.9' }, running: '0.1.0', steps: [], ...more },
  }
}

/** The names in cargo's bin folder but the two no update touches. */
const crewBin = (m: { windows: Windows }) => {
  const { 'rg.exe': rg, 'shuyi-crew.old.exe': old, ...rest } = m.windows.bin
  expect([rg, old]).toEqual(['14', '0.0.9'])
  return rest
}

/** Waits until the band matches `what`. */
async function untilBand($: any, what: RegExp): Promise<{ text: string; labels: string[] }> {
  let band = await bandOf($)
  for (let i = 0; i < 100 && !what.test(band.text); i++) {
    await moment(10)
    band = await bandOf($)
  }
  expect(band.text).toMatch(what)
  return band
}

const ASIDE = `${CREW}.studio-${NOW}`

test('on Windows one press updates a shuyi-crew that runs: the build first, the old one aside only for the install (0223)', async ($, on) => {
  const m = onWindows()
  machine(on, m)
  await start($)
  await pressBand($, 'install')
  await until(() => m.toasts!.some(t => /Shuyi Crew 0\.2\.0 is installed/.test(t)), 'the toast')
  expect(m.windows.steps).toEqual(['build, there', 'set aside', 'install, gone'])
  // What still runs is left where it is; the lock and the build are gone.
  expect(crewBin(m)).toEqual({ [CREW]: '0.2.0', [ASIDE]: '0.1.0' })
  expect(m.windows.lock).toBe(undefined)
  const argv = (what: string) => m.ran.find(a => a.includes(what))
  expect(argv('--root')).toEqual(['cargo', 'install', 'shuyi-crew', '--version', '0.2.0', '--locked', '--force', '--target-dir', `${CARGO}/shuyi-studio/target`, '--root', `${CARGO}/shuyi-studio/build`])
  expect(argv('--offline')).toEqual(['cargo', 'install', 'shuyi-crew', '--version', '0.2.0', '--locked', '--offline', '--target-dir', `${CARGO}/shuyi-studio/target`])
  expect(argv('rmdir')).toEqual(['cmd', '/d', '/c', 'rmdir', '/s', '/q', 'shuyi-studio'])
  expect((await bandOf($)).text).not.toMatch(/older|install/)
})

for (const [fails, why, steps] of [
  ['build', /didn't install: linker `cc` not found/, ['build, there']],
  ['aside', /didn't install: the old version couldn't be set aside: .*EPERM/, ['build, there', 'set aside']],
  ['place', /didn't install: the disk is full/, ['build, there', 'set aside', 'install, gone', 'put back']],
] as const) {
  test(`on Windows an update whose step fails (${fails}) leaves the old program under its name, says why, and the next press works (0223)`, async ($, on) => {
    const m = onWindows({ fails })
    machine(on, m)
    await start($)
    await pressBand($, 'install')
    const band = await untilBand($, why)
    expect(band.labels).toEqual(['Try again'])
    expect(m.windows.steps).toEqual([...steps])
    expect(crewBin(m)).toEqual({ [CREW]: '0.1.0' })
    expect(m.windows.lock).toBe(undefined)
    m.windows.fails = undefined
    await pressBand($, 'install')
    await until(() => m.toasts!.some(t => /0\.2\.0 is installed/.test(t)), 'the toast')
    expect(m.windows.bin[CREW]).toBe('0.2.0')
  })
}

test('on Windows an old program that can\'t be put back at once is said, and a later look puts it back (0223)', async ($, on) => {
  const m = onWindows({ fails: 'back' })
  machine(on, m)
  await start($)
  await pressBand($, 'install')
  await untilBand($, /the disk is full \(the old version isn't back yet: the next look tries again\)/)
  expect(crewBin(m)).toEqual({ [ASIDE]: '0.1.0' })
  m.windows.fails = undefined
  await tickLook(m)
  await until(() => m.windows.bin[CREW] === '0.1.0', 'the old program is back')
  expect(crewBin(m)).toEqual({ [CREW]: '0.1.0' })
})

test('a start that finds a program set aside and none in place puts the newest back, before it looks (0223)', async ($, on) => {
  const m = onWindows({ bin: { 'rg.exe': '14', 'shuyi-crew.old.exe': '0.0.9', [`${CREW}.studio-9`]: '0.1.0', [`${CREW}.studio-10`]: '0.2.0' }, running: undefined })
  machine(on, m)
  await start($)
  expect(crewBin(m)).toEqual({ [CREW]: '0.2.0' })
  expect(m.windows.lock).toBe(undefined)
  expect((await bandOf($)).text).not.toMatch(/installed|older/)
})

for (const running of [undefined, '0.1.0']) {
  test(`a start that finds both removes the one set aside${running === undefined ? '' : ', and goes on where that is refused'} (0223)`, async ($, on) => {
    const m = onWindows({ bin: { 'rg.exe': '14', 'shuyi-crew.old.exe': '0.0.9', [CREW]: '0.2.0', [ASIDE]: '0.1.0' }, running })
    machine(on, m)
    await start($)
    expect(crewBin(m)).toEqual(running === undefined ? { [CREW]: '0.2.0' } : { [CREW]: '0.2.0', [ASIDE]: '0.1.0' })
    expect((await bandOf($)).text).not.toMatch(/installed|older|answer/)
  })
}

test('a look leaves another chat\'s update alone while it goes on, and mends it once that chat is gone (0223)', async ($, on) => {
  const m = onWindows({ bin: { 'rg.exe': '14', 'shuyi-crew.old.exe': '0.0.9', [ASIDE]: '0.2.0' }, lock: { version: 7, mtimeMs: NOW - 30000 } })
  machine(on, m)
  await $.session.start({ cwd: `${ROOT}/src`, surface: 'desktop', isInteractive: true })
  expect(crewBin(m)).toEqual({ [ASIDE]: '0.2.0' })
  expect(m.windows.lock?.version).toBe(7)
  m.now = NOW + 120000
  await tickLook(m)
  await until(() => m.windows.bin[CREW] === '0.2.0', 'the program is back')
  await until(() => m.windows.lock === undefined, 'the lock is let go')
})

test('a press while another chat updates waits and says so, and builds nothing once that one is done (0223)', async ($, on) => {
  const m = onWindows({ lock: { version: 7, mtimeMs: NOW } })
  machine(on, m)
  await start($)
  const pressed = pressBand($, 'install', 'vscode')
  await untilBand($, /another chat is installing it, and this one waits for it/)
  expect(m.windows.steps).toEqual([])
  m.windows.bin[CREW] = '0.2.0'
  m.windows.lock = undefined
  await pressed
  await until(() => m.toasts!.some(t => /0\.2\.0 is installed/.test(t)), 'the toast')
  expect(m.windows.steps).toEqual([])
})

test('a press that waited for another chat\'s update does it itself where that chat ended before it was done (0223)', async ($, on) => {
  const m = onWindows({ lock: { version: 7, mtimeMs: NOW } })
  machine(on, m)
  await start($)
  const pressed = pressBand($, 'install', 'vscode')
  await untilBand($, /another chat is installing it/)
  m.now = NOW + 120000
  await pressed
  await until(() => m.toasts!.some(t => /0\.2\.0 is installed/.test(t)), 'the toast')
  expect(m.windows.steps).toEqual(['build, there', 'set aside', 'install, gone'])
})

test('on Windows a program cargo\'s record doesn\'t name as shuyi-crew\'s is never set aside (0223)', async ($, on) => {
  const m = onWindows({ isCargos: false })
  machine(on, m)
  await start($)
  await pressBand($, 'install')
  await untilBand($, /didn't install: Access is denied/)
  expect(m.windows.steps).toEqual(['install, there'])
  expect(crewBin(m)).toEqual({ [CREW]: '0.1.0' })
})

test('where PATH starts another shuyi-crew than cargo\'s, an update says so and calls nothing done (0223)', async ($, on) => {
  const m = onWindows({}, { crewVersion: '0.1.0' })
  machine(on, m)
  await start($)
  await pressBand($, 'install')
  await untilBand($, /this app starts another shuyi-crew, 0\.1\.0: put Cargo's bin folder first on PATH/)
  expect(m.windows.bin[CREW]).toBe('0.2.0')
  expect(m.toasts).toEqual([])
})

test('with no level set, Director shows as the default; a press on a stop puts the person\'s words in the chat and runs nothing', async ($, on) => {
  const m: Machine = { board: NO_GOAL, ran: [], said: [] }
  machine(on, m)
  await start($)
  for (const surface of ['desktop', 'vscode'] as const) {
    const ui = await $.ui.mount({ ...PANE, surface } as any)
    expect((await ui.find({ type: 'Text', text: /^Director is the default until you set a level/ }))?.text).toMatch(/Press another stop to change it\.$/)
    expect(await ui.find({ type: 'Text', text: /No level is set yet/ })).toBe(undefined)
    const slider = (await ui.findAll({ type: 'Svg' })).find(svg => String(svg.props.alt).startsWith('How much I ask you'))
    expect(slider?.props.alt).toBe('How much I ask you: Director, the default')
    expect(String(slider?.props.source)).toContain('>default<')
    expect(await ui.find({ type: 'Text', text: /Today's goal/ })).toBe(undefined)
    await ui.unmount()
  }
  const ui = await $.ui.mount({ ...PANE, surface: 'vscode' } as any)
  const before = m.ran.length
  await ui.press({ key: 'level-designer' })
  expect(m.said).toEqual([{ text: 'Set the level to Designer.', asUser: true }])
  expect(m.ran.slice(before).filter(argv => argv[0] === 'shuyi-crew' && argv[1] !== 'status' && argv[1] !== 'usage')).toEqual([])
  await ui.unmount()
})

test('a level that is set shows as set: the knob on it, no default', async ($, on) => {
  const m: Machine = { board: { ...SKETCH, level: 'one-shot' }, ran: [], said: [] }
  machine(on, m)
  await start($)
  for (const surface of ['desktop', 'vscode', 'terminal'] as const) {
    const ui = await $.ui.mount({ ...PANE, surface } as any)
    expect((await ui.find({ type: 'Text', text: /I decide and tell you after/ }))?.text).toBe("I don't ask. I decide and tell you after.")
    expect(await ui.find({ type: 'Text', text: /default/ })).toBe(undefined)
    if (surface !== 'terminal') {
      const slider = (await ui.findAll({ type: 'Svg' })).find(svg => String(svg.props.alt).startsWith('How much I ask you'))
      expect(slider?.props.alt).toBe('How much I ask you: One-shot')
      expect(String(slider?.props.source)).not.toContain('>default<')
    } else {
      expect(await ui.find({ type: 'Text', text: /^How much I ask you: One-shot$/ })).not.toBe(undefined)
    }
    if (surface === 'desktop') {
      const knob = elements(await ui.drawn()).find(el => el.key === 'level-knob')
      expect(knob?.props.props.index).toBe(3)
      expect(knob?.props.props.isDefault).toBe(false)
    }
    await ui.unmount()
  }
})

test('the desktop slider is the control: its knob\'s region reads the stops drawn, at 40, 83 and 120 columns (0099)', async ($, on) => {
  const m: Machine = { board: NO_GOAL, ran: [], said: [] }
  machine(on, m)
  await start($)
  for (const columns of [40, 83, 120]) {
    const ui = await $.ui.mount({ ...PANE, surface: 'desktop', props: { ...PANE.props, bodyColumns: columns } } as any)
    const width = mapWidthFor(columns)
    const tree = elements(await ui.drawn())
    const slider = tree.find(el => el.type === 'Svg' && String(el.props.alt).startsWith('How much I ask you'))
    expect(slider?.props.width).toBe(width)
    expect(slider?.props.height).toBe(SLIDER_HEIGHT)
    expect(slider?.path).toEqual(['slider'])
    // The drawing leaves the knob to the region: a ring on every stop, no dot.
    const rings = [...String(slider?.props.source).matchAll(/<circle cx="([\d.]+)" cy="12" r="4"/g)].map(f => Number(f[1]))
    expect(rings).toHaveLength(LEVELS.length)
    expect(String(slider?.props.source).includes(' r="6"')).toBe(false)
    // The region lies over the slider and reads the stops the drawing draws: the guard.
    const knob = tree.find(el => el.key === 'level-knob')
    expect(knob?.path).toEqual(['slider', 'knob-over'])
    expect(knob?.props.module).toBe('hooks/knob.tsx')
    expect(knob?.props.props).toEqual(knobProps(width, 2, true))
    ;(knob?.props.props.stops as number[]).forEach((x, i) => expect(Math.abs(x - rings[i]!)).toBeLessThan(0.01))
    // No row of buttons: no level button on the desktop.
    expect(tree.filter(el => el.type === 'Button' && String(el.key).startsWith('level-'))).toEqual([])
    expect(leaks(strings(await ui.drawn()))).toEqual([])
    await ui.unmount()
  }
})

test('dragging the desktop knob and letting go puts the nearest stop in the chat; a drop on the level in force says nothing (0099)', async ($, on) => {
  const m: Machine = { board: NO_GOAL, ran: [], said: [] }
  machine(on, m)
  await start($)
  // The test kit drives a Client's pointer and posts on 2.1.345, CI's pin,
  // but its Mounted type declares them only from a later build.
  const ui = (await $.ui.mount({ ...PANE, surface: 'desktop' } as any)) as any as {
    pointer: (event: { type: string; x: number; y: number; button?: string }) => Promise<void>
    post: (data: unknown) => Promise<void>
    unmount: () => Promise<void>
  }
  const stops = knobProps(450, 2, true).stops
  // A cell whose middle lies a little past a stop, so the drop is nearest that stop.
  const cell = (i: number) => Math.floor(stops[i]! / CELL_PX)
  const drag = async (from: number, to: number) => {
    await ui.pointer({ type: 'down', x: cell(from), y: 0, button: 'left' })
    await ui.pointer({ type: 'move', x: Math.floor((cell(from) + cell(to)) / 2), y: 0, button: 'left' })
    await ui.pointer({ type: 'move', x: cell(to), y: 0, button: 'left' })
    await ui.pointer({ type: 'up', x: cell(to), y: 0, button: 'left' })
  }
  // Onto Director, the default in force: nothing.
  await drag(3, 2)
  expect(m.said).toEqual([])
  // Onto Designer: its words, as the person's.
  const before = m.ran.length
  await drag(2, 1)
  expect(m.said).toEqual([{ text: 'Set the level to Designer.', asUser: true }])
  // Onto Designer again: nothing more.
  await drag(0, 1)
  expect(m.said).toHaveLength(1)
  // A plain press on One-shot's quarter of the bar picks it.
  await ui.pointer({ type: 'down', x: cell(3), y: 0, button: 'left' })
  await ui.pointer({ type: 'up', x: cell(3), y: 0, button: 'left' })
  expect(m.said.map(s => s.text)).toEqual(['Set the level to Designer.', 'Set the level to One-shot.'])
  expect(m.ran.slice(before).filter(argv => argv[0] === 'shuyi-crew' && argv[1] !== 'status' && argv[1] !== 'usage')).toEqual([])
  // A post that isn't a stop says nothing.
  await ui.post({ type: 'drop', stop: 9 })
  await ui.post({ type: 'drop', stop: 'Designer' })
  expect(m.said).toHaveLength(2)
  await ui.unmount()
})

test('the terminal shows the level in force as text and its four stops; VS Code a row of stops under the slider (0099)', async ($, on) => {
  const m: Machine = { board: NO_GOAL, ran: [], said: [] }
  machine(on, m)
  await start($)
  const term = await $.ui.mount({ ...PANE, surface: 'terminal' } as any)
  expect(await term.find({ type: 'Text', text: /^How much I ask you: Director \(the default\)$/ })).not.toBe(undefined)
  await term.press({ key: 'level-one-shot' })
  expect(m.said).toEqual([{ text: 'Set the level to One-shot.', asUser: true }])
  expect(leaks(strings(await term.drawn()))).toEqual([])
  await term.unmount()
  const vscode = await $.ui.mount({ ...PANE, surface: 'vscode' } as any)
  const tree = elements(await vscode.drawn())
  expect(tree.filter(el => el.key === 'level-knob')).toEqual([])
  expect(tree.filter(el => el.type === 'Button' && String(el.key).startsWith('level-'))).toHaveLength(LEVELS.length)
  await vscode.unmount()
})

test('a press on a stop while a turn runs answers within a moment, and its words come in once, when the turn ends (0103)', { plugins: [TURN as any] }, async ($, on) => {
  const m: Machine = { board: NO_GOAL, ran: [], said: [], turn: [], answered: [] }
  machine(on, m)
  await start($)
  for (const surface of ['terminal', 'vscode'] as const) {
    m.said.length = 0
    m.answered!.length = 0
    const ui = await $.ui.mount({ ...PANE, surface } as any)
    // The kit's press settles with the work it left running, the submit
    // included; the press's own answer is the machine's `answered`.
    const pressing = ui.press({ key: 'level-designer' })
    await until(() => m.answered!.length === 1, 'the press answered while the turn runs')
    await until(() => m.turn!.length === 1, 'its words wait for the turn')
    expect(m.said).toEqual([])
    for (const end of m.turn!.splice(0)) end()
    await pressing
    await until(() => m.said.length > 0, 'its words come in')
    expect(m.said).toEqual([{ text: 'Set the level to Designer.', asUser: true }])
    await ui.unmount()
  }
})

test('presses on the stops while a turn runs each answer at once and come in in order, so the latest decides; a repeat of the latest waiting adds nothing (0103)', { plugins: [TURN as any] }, async ($, on) => {
  const m: Machine = { board: NO_GOAL, ran: [], said: [], turn: [], answered: [] }
  machine(on, m)
  await start($)
  const ui = await $.ui.mount({ ...PANE, surface: 'terminal' } as any)
  const keys = ['level-designer', 'level-one-shot', 'level-one-shot', 'level-designer']
  const pressing: Promise<unknown>[] = []
  for (const key of keys) {
    pressing.push(ui.press({ key }))
    await until(() => m.answered!.length === pressing.length, `the press on ${key} answered while the turn runs`)
  }
  // Three submits wait on the turn: the repeated One-shot made none.
  expect(m.turn).toHaveLength(3)
  expect(m.said).toEqual([])
  // The turn ends: the waiting words come in in the order pressed.
  for (const end of m.turn!.splice(0)) {
    const count = m.said.length
    end()
    await until(() => m.said.length === count + 1, 'the next waiting words came in')
  }
  await Promise.all(pressing)
  expect(m.said.map(s => s.text)).toEqual(['Set the level to Designer.', 'Set the level to One-shot.', 'Set the level to Designer.'])
  // With nothing waiting, a press on the stop just said comes in again.
  m.turn = undefined
  await ui.press({ key: 'level-designer' })
  expect(m.said).toHaveLength(4)
  await ui.unmount()
})

test('the largest board draws whole and leaks nothing', async ($, on) => {
  const m: Machine = { board: LARGEST, ran: [], said: [] }
  machine(on, m)
  await start($)
  const ui = await $.ui.mount({ ...PANE, surface: 'desktop' } as any)
  expect((await ui.find({ type: 'Text', text: /five-hour window/ }))?.text).toBeDefined()
  const map = (await ui.findAll({ type: 'Svg' }))[0]
  expect(String(map?.props.source).length).toBeLessThan(131072)
  expect(leaks(strings(await ui.drawn()))).toEqual([])
  await ui.unmount()
})

test('the refresh reads only the store-only snapshot and the usage window', async ($, on) => {
  const m: Machine = { board: SKETCH, ran: [], said: [] }
  machine(on, m)
  await start($)
  const ui = await $.ui.mount({ ...PANE, surface: 'desktop' } as any)
  expect(await ui.find({ type: 'Svg' })).not.toBe(undefined)
  await ui.unmount()
  const crew = m.ran.filter(argv => argv[0] === 'shuyi-crew').map(argv => argv.slice(1, 3).join(' '))
  for (const call of crew) {
    expect(['--version', 'status --pane', 'usage record']).toContain(call)
  }
  expect(crew).toContain('status --pane')
})

test('a refused edit\'s row shows the CLI\'s user text, display-only', async ($, on) => {
  const m: Machine = { board: SKETCH, ran: [], said: [] }
  machine(on, m)
  let id = ''
  on('tool.call', (_: unknown, e: { tool_use_id: string }) => {
    id = e.tool_use_id
    return { deny: 'refused: this write needs what another run holds:\n  own:rules.txt is held exclusively' }
  })
  await start($)
  await $.tool.call({ tool: 'Edit', file_path: 'rules.txt', old_string: 'a', new_string: 'b' } as any)
  expect(m.ran.some(argv => argv.join(' ') === 'shuyi-crew claim --check rules.txt --json')).toBe(true)
  const row = {
    plugin: 'shuyi-studio',
    component: 'ToolUse',
    requestId: id,
    props: { tool_use_id: id, tool: 'Edit', input: { file_path: 'rules.txt' }, isRunning: false, isErrored: true, isInterrupted: false },
  } as const
  for (const surface of ['terminal', 'desktop', 'vscode'] as const) {
    const ui = await $.ui.mount({ ...row, surface } as any)
    expect((await ui.find({ type: 'Text', text: /Nothing for you to do/ }))?.text).toBe(
      'Shadows is waiting for lighting to finish the shared shader. Nothing for you to do.',
    )
    expect(await ui.find({ type: 'Button' })).toBe(undefined)
    expect(leaks(strings(await ui.drawn()))).toEqual([])
    await ui.unmount()
  }
})

test('a refused edit draws this session\'s worker amber, waiting, until the next snapshot that changes', async ($, on) => {
  const m: Machine = { board: MINE, ran: [], said: [] }
  machine(on, m)
  let id = ''
  on('tool.call', (_: unknown, e: { tool_use_id: string }) => {
    id = e.tool_use_id
    return { deny: 'refused: this write needs what another run holds:\n  own:rules.txt is held exclusively' }
  })
  on('turn.complete', () => ({ text: '' }))
  await start($)
  const map = async () => {
    const ui = await $.ui.mount({ ...PANE, surface: 'desktop' } as any)
    const source = String((await ui.findAll({ type: 'Svg' }))[0]?.props.source)
    await ui.unmount()
    return source
  }
  const mine = /style="color:(#[0-9A-F]+)[^"]*"><title>Shared shader<\/title><use[^>]*href="#([\w-]+?)(?:-a)?"/
  expect((await map()).match(mine)?.slice(1)).toEqual(['#378ADD', 'chibi-w1-type'])
  await $.tool.call({ tool: 'Edit', file_path: 'rules.txt', old_string: 'a', new_string: 'b' } as any)
  expect((await map()).match(mine)?.slice(1)).toEqual(['#EF9F27', 'chibi-w3-wait'])
  // The row keeps the CLI's user text.
  const row = {
    plugin: 'shuyi-studio',
    component: 'ToolUse',
    requestId: id,
    props: { tool_use_id: id, tool: 'Edit', input: { file_path: 'rules.txt' }, isRunning: false, isErrored: true, isInterrupted: false },
  } as const
  const ui = await $.ui.mount({ ...row, surface: 'desktop' } as any)
  expect(await ui.find({ type: 'Text', text: /Nothing for you to do/ })).not.toBe(undefined)
  await ui.unmount()
  // A changed snapshot ends it: the worker is at work again.
  m.board = { ...MINE, digest: `sha256:${'1'.repeat(64)}`, plan_age: 4 }
  await $.turn.complete({ answer: '', durationMs: 1, isAborted: false, reason: 'answer' } as any)
  expect((await map()).match(mine)?.slice(1)).toEqual(['#378ADD', 'chibi-w1-type'])
})

test('an edit the CLI let through keeps its own row', async ($, on) => {
  const m: Machine = { board: SKETCH, ran: [], said: [] }
  machine(on, m)
  on('tool.call', () => ({ result: {} }))
  await start($)
  await $.tool.call({ tool: 'Edit', file_path: 'free.txt', old_string: 'a', new_string: 'b' } as any)
  expect(m.ran.some(argv => argv[1] === 'claim')).toBe(false)
})

test('the map takes the pane\'s width; the bar stretches; the chips keep their own small size and wrap', async ($, on) => {
  const m: Machine = { board: SKETCH, ran: [], said: [] }
  machine(on, m)
  await start($)
  const ui = await $.ui.mount({ ...PANE, surface: 'desktop' } as any)
  const svgs = await ui.findAll({ type: 'Svg' })
  // The pane's width, less its scrollbar's room (0119).
  expect(svgs[0]?.props.width).toBe(mapWidthFor(60))
  expect(svgs[0]?.props.width).toBeLessThan(60 * 7.5)
  expect(svgs[0]?.props.height).toBeGreaterThan(350)
  const bar = svgs.find(svg => String(svg.props.alt).startsWith('Up next'))
  expect(bar?.props.height).toBe(12)
  expect(svgs.filter(svg => /^\d+ (at work|needs you|waiting|snag|landed|queued)$/.test(String(svg.props.alt)))).toHaveLength(6)
  expect(String(bar?.props.source)).toContain('width="100%"')
  const chipSvgs = svgs.filter(svg => svg.props.height === 18 && / next/.test(String(svg.props.alt)))
  expect(chipSvgs.map(svg => svg.props.alt)).toEqual([
    'Lighting · 1 next',
    'Shadows · 3 next · after your answer',
    'Tests · 1 next · after your answer',
  ])
  for (const chip of chipSvgs) {
    expect(String(chip.props.source)).toContain(`width="${chip.props.width}"`)
    expect(chip.props.isInteractive).toBe(undefined)
  }
  await ui.unmount()
})

/** The app's split-view tool (0086's second way). */
const SPLIT = 'mcp__ccd_window__open_session_in'

/** Every element of a drawn tree, each with its parent's chain of keys. */
function elements(node: unknown, path: string[] = []): { type?: string; key?: string; props: any; path: string[]; children: unknown[] }[] {
  const out: { type?: string; key?: string; props: any; path: string[]; children: unknown[] }[] = []
  const walk = (value: unknown, chain: string[]): void => {
    if (Array.isArray(value)) {
      value.forEach(v => walk(v, chain))
      return
    }
    if (typeof value !== 'object' || value === null) return
    const el = value as { type?: string; key?: string; props?: any; children?: unknown[] }
    const props = el.props ?? {}
    const key = el.key ?? props.key
    const children = [...(Array.isArray(props.children) ? props.children : props.children === undefined ? [] : [props.children]), ...(el.children ?? [])]
    out.push({ type: el.type, key, props, path: chain, children })
    const next = key === undefined ? chain : [...chain, String(key)]
    children.forEach(c => walk(c, next))
  }
  walk(node, path)
  return out
}

/** The sketch with sessions, all of whose workers are this session's agents but the snag's (0109). */
const CLICKS = withSessions(SKETCH)
const LISTED = CLICKS.runs.filter(r => r.session != null && r.item !== '0109').map(r => r.session as string)

/** The line a press that opened nothing left in the pane (0186), if any. */
function whyLines(tree: unknown): string[] {
  return elements(tree)
    .filter(el => el.type === 'Text')
    .map(el => el.children.filter(c => typeof c === 'string').join(''))
    .filter(text => /(opened from here|refused to open it|is in the message box)\.$/.test(text))
}

/** A machine with the sketch's workers and the stubs 0086 reads. */
function clicks(extra: Partial<Machine> = {}): Machine {
  return { board: CLICKS, ran: [], said: [], agents: LISTED, views: [], tools: [], splits: [], filled: [], toasts: [], ...extra }
}

/**
 * The desktop map at `columns` lays one keyed button over each desk, a
 * worker's it can open or not (0186), placed from the map's own layout. One test a width (0122): the
 * three in one ran near the kit's 5 s on CI.
 */
async function laysButtons($: any, on: any, columns: number) {
  const m = clicks()
  machine(on, m)
  await start($)
  const ui = await $.ui.mount({ ...PANE, surface: 'desktop', props: { ...PANE.props, bodyColumns: columns } } as any)
  const mapWidth = mapWidthFor(columns)
  const mapHeight = Math.round(mapWidth * mapAspect(CLICKS, mapWidth))
  const place = placeMap(CLICKS, mapWidth)
  const want = hitMap(CLICKS, mapWidth)
  expect(want.map(h => h.item)).toContain('0109')
  const buttons = (await ui.findAll({ type: 'Button' })).filter(b => String(b.key ?? b.props.key).startsWith('open-'))
  expect(buttons.map(b => String(b.key ?? b.props.key)).sort()).toEqual(want.map(h => `open-${h.item}`).sort())
  // None for a queued or a landed one.
  for (const item of ['0110', '0101']) expect(await ui.find({ type: 'Button', key: `open-${item}` })).toBe(undefined)
  const tree = elements(await ui.drawn())
  for (const { item, hit } of want) {
    const span = tree.find(el => el.key === `hit-${item}`)
    expect(span?.props.position).toBe('absolute')
    expect(span?.path).toEqual(['map'])
    const [across, down] = [Math.floor((100 * (hit.x + hit.w)) / place.width), Math.floor((100 * (hit.y + hit.h)) / place.height)]
    expect(span?.props.width).toBe(`${across}%`)
    expect(span?.props.height).toBe(`${down}%`)
    const card = tree.find(el => el.type === 'Svg' && el.path.includes(`open-${item}`))
    expect(card?.props.width).toBe(Math.max(1, Math.floor((across * mapWidth) / 100 - (hit.x * mapWidth) / place.width)))
    expect(card?.props.height).toBe(Math.max(1, Math.floor((down * mapHeight) / 100 - (hit.y * mapHeight) / place.height)))
    expect(card?.props.isInteractive).toBe(undefined)
  }
  // Painted farthest first: no Box covers the hit area of a button painted before it.
  const order = tree.filter(el => String(el.key).startsWith('hit-')).map(el => String(el.key).slice(4))
  const hits = new Map(want.map(h => [h.item, h.hit]))
  order.forEach((item, i) => {
    const span = hits.get(item)!
    for (const earlier of order.slice(0, i)) {
      const h = hits.get(earlier)!
      const covers = h.x < span.x + span.w - 1e-9 && h.y < span.y + span.h - 1e-9
      expect(covers).toBe(false)
    }
  })
  // The map keeps its animation.
  expect((await ui.findAll({ type: 'Svg' }))[0]?.props.isInteractive).toBe(true)
  expect(leaks(strings(await ui.drawn()))).toEqual([])
  await ui.unmount()
}

for (const columns of [40, 83, 120]) {
  test(`the desktop map lays one keyed button over each desk, placed from the map's own layout, at ${columns} columns`, async ($, on) => {
    await laysButtons($, on, columns)
  })
}

test('the map lays no button over a worker on VS Code or the terminal', async ($, on) => {
  const m = clicks()
  machine(on, m)
  await start($)
  for (const surface of ['vscode', 'terminal'] as const) {
    const ui = await $.ui.mount({ ...PANE, surface } as any)
    expect(elements(await ui.drawn()).filter(el => String(el.key).startsWith('hit-'))).toEqual([])
    if (surface === 'vscode') expect(await ui.find({ type: 'Button', key: 'open-0103' })).toBe(undefined)
    await ui.unmount()
  }
})

test('a press opens the worker: the view, else the split view, else a draft naming it', async ($, on) => {
  const m = clicks()
  machine(on, m)
  const tools: unknown[] = []
  on('tool.call', (_: unknown, e: { tool: string }) => {
    if (e.tool !== SPLIT) return { result: {}, text: '' }
    tools.push(e)
    return m.isSplitRefused === true ? { deny: 'refused' } : { result: {}, text: 'shown' }
  })
  on('turn.complete', () => ({ text: '' }))
  await start($)
  const press = async (key: string) => {
    const ui = await $.ui.mount({ ...PANE, surface: 'desktop' } as any)
    await ui.press({ key })
    await ui.unmount()
  }
  const line = async () => {
    const ui = await $.ui.mount({ ...PANE, surface: 'desktop' } as any)
    const said = whyLines(await ui.drawn())
    await ui.unmount()
    return said
  }
  // The view.
  await press('open-0103')
  expect(m.views).toEqual([sessionOf('0103')])
  expect(await line()).toEqual([])
  expect(tools).toEqual([])
  expect(m.filled).toEqual([])
  // Denied, with the split view listed: the split view.
  m.isViewDenied = true
  m.tools = [SPLIT]
  await press('open-0104')
  expect(tools).toHaveLength(1)
  expect(tools[0]).toMatchObject({ tool: SPLIT, session_id: sessionOf('0104'), target: 'split' })
  expect(m.filled).toEqual([])
  // Refused: the draft, by its title.
  m.isSplitRefused = true
  await press('open-0105')
  expect(m.filled).toEqual(['open the session of Jump shadow'])
  expect(await line()).toEqual(["Jump shadow: its worker can't be opened, as the app no longer lists its session or refused to open it."])
  // Absent: the draft; a run with no title is named by its group.
  m.tools = []
  m.filled = []
  m.board = { ...CLICKS, digest: `sha256:${'2'.repeat(64)}`, runs: CLICKS.runs.map(r => (r.item === '0106' ? { ...r, title: null } : r)) }
  await $.turn.complete({ answer: '', durationMs: 1, isAborted: false, reason: 'answer' } as any)
  await press('open-0106')
  expect(m.filled).toEqual(['open the session of Materials'])
  for (const text of [...m.filled!, ...m.toasts!]) {
    for (const r of CLICKS.runs) if (r.session != null) expect(text.includes(r.session)).toBe(false)
  }
})

test('a worker\'s hover card is hidden, beside its button, outside the card, a column clear', async ($, on) => {
  const m = clicks()
  machine(on, m)
  await start($)
  const ui = await $.ui.mount({ ...PANE, surface: 'desktop', props: { ...PANE.props, bodyColumns: 83 } } as any)
  const tree = elements(await ui.drawn())
  const mapWidth = mapWidthFor(83)
  const place = placeMap(CLICKS, mapWidth)
  // A talking worker has lines and a label instead (0227).
  const talking = hitButtons(CLICKS, mapWidth, Math.round(mapWidth * mapAspect(CLICKS, mapWidth))).filter(b => b.talk !== null).map(b => b.item)
  expect(talking.length).toBe(2)
  for (const { item, hit } of hitMap(CLICKS, mapWidth).filter(h => LISTED.includes(sessionOf(h.item)) && !talking.includes(h.item))) {
    const card = tree.find(el => el.props.display === 'none' && el.path.at(-1) === `worker-${item}`)
    // Drawn hidden (the kit's tree carries no `hover`, which the surface applies).
    expect(card).not.toBe(undefined)
    expect(card?.props.position).toBe('absolute')
    // Not inside the button.
    expect(card?.path.some(k => k.startsWith('open-'))).toBe(false)
    const words = elements(card?.children).filter(el => el.type === 'Text').flatMap(el => el.children.filter(c => typeof c === 'string'))
    const run = CLICKS.runs.find(r => r.item === item)!
    expect(words.join('')).toContain(run.title ?? '')
    // Its words wrap in a card no wider than the map leaves on its side.
    expect(elements(card?.children).find(el => el.type === 'Text')?.props.wrap).toBe('wrap')
    expect(typeof card?.props.width).toBe('number')
    // One clear column from the hit area, on whichever side it sits: the
    // card's Box ends at the span's far corner, in whole percent.
    const kx = mapWidth / place.width
    const farX = (Math.floor((100 * (hit.x + hit.w)) / place.width) * mapWidth) / 100
    const button = tree.find(el => el.type === 'Svg' && el.path.includes(`open-${item}`))
    const cardLeft = farX - Number(button?.props.width)
    const gap =
      card?.props.left !== undefined
        ? cardLeft + card.props.left * 7.5 - (hit.x + hit.w) * kx
        : hit.x * kx - (farX - card?.props.right * 7.5)
    expect(gap).toBeGreaterThanOrEqual(7.5 - 1e-6)
  }
  await ui.unmount()
})

test('a talking worker\'s lines and label hang hidden on its own keyed Box, as a hover card does, and only on the desktop (0227)', async ($, on) => {
  const m = clicks()
  machine(on, m)
  await start($)
  const ui = await $.ui.mount({ ...PANE, surface: 'desktop', props: { ...PANE.props, bodyColumns: 83 } } as any)
  const tree = elements(await ui.drawn())
  const mapWidth = mapWidthFor(83)
  const talking = hitButtons(CLICKS, mapWidth, Math.round(mapWidth * mapAspect(CLICKS, mapWidth))).filter(b => b.talk !== null)
  expect(talking.map(b => b.item).sort()).toEqual(['0103', '0104'])
  for (const { item, talk } of talking) {
    const hidden = tree.filter(el => el.props.display === 'none' && el.path.at(-1) === `worker-${item}`)
    const pieces = [...talk!.lines, talk!.label]
    expect(hidden.map(el => [el.props.position, el.props.left, el.props.top, el.props.width])).toEqual(pieces.map(p => ['absolute', p.left, p.top, p.columns]))
    expect(hidden.map(el => elements(el.children).find(c => c.type === 'Svg')?.props.source)).toEqual(pieces.map(p => p.source))
  }
  // A Box with a key is its own hover scope: hidden, no pointer is ever on it.
  expect(tree.filter(el => el.props.display === 'none' && el.key !== undefined).map(el => el.key)).toEqual([])
  await ui.unmount()
  const code = await $.ui.mount({ ...PANE, surface: 'vscode' } as any)
  expect(elements(await code.drawn()).some(el => el.path.some(k => k.startsWith('worker-')))).toBe(false)
  await code.unmount()
})

test('on the terminal a press on a run\'s dot opens its worker, and a toast says how to come back', async ($, on) => {
  const m = clicks()
  machine(on, m)
  await start($)
  const ui = await $.ui.mount({ ...PANE, surface: 'terminal' } as any)
  expect((await ui.findAll({ type: 'Text', text: /^●$/ })).length).toBe(CLICKS.runs.length)
  await ui.press({ key: 'open-0103' })
  expect(m.views).toEqual([sessionOf('0103')])
  expect(m.toasts?.some(t => /main conversation/.test(t))).toBe(true)
  // Every desk's dot takes a press (0186); a queued or a landed one's none, nor one that only waits (0173).
  expect(await ui.find({ type: 'Button', key: 'open-0109' })).not.toBe(undefined)
  for (const item of ['0110', '0101']) expect(await ui.find({ type: 'Button', key: `open-${item}` })).toBe(undefined)
  await ui.unmount()
})

test('no session id appears in anything the pane draws or says', async ($, on) => {
  const m = clicks({ isViewDenied: true })
  machine(on, m)
  await start($)
  const said: string[] = []
  for (const surface of ['desktop', 'terminal', 'vscode'] as const) {
    for (const columns of [40, 83, 120]) {
      const ui = await $.ui.mount({ ...PANE, surface, props: { ...PANE.props, bodyColumns: columns } } as any)
      const tree = await ui.drawn()
      said.push(...strings(tree))
      for (const el of elements(tree)) {
        for (const name of ['source', 'alt', 'label', 'title']) if (typeof el.props[name] === 'string') said.push(el.props[name])
      }
      if (surface !== 'vscode') await ui.press({ key: 'open-0105' })
      await ui.unmount()
    }
  }
  const band = await $.ui.mount({ ...BAND, surface: 'desktop' } as any)
  said.push(...strings(await band.drawn()))
  await band.unmount()
  said.push(...m.filled!, ...m.toasts!, ...m.said.map(s => s.text))
  expect(m.filled!.length).toBeGreaterThan(0)
  for (const r of CLICKS.runs) {
    if (r.session == null) continue
    expect(said.filter(text => text.includes(r.session!))).toEqual([])
  }
})

/** A desktop session's id, as `get_session` of `self` gives it to `journal start --own` (0087). */
const OWN = 'local_0b5e3c1d-7a2f-4e19-9c6d-2f8a4b1e7d30'

/** The sketch with the snag's run worked by a session the user started, which no agent of this session is. */
const OWNED = { ...CLICKS, runs: CLICKS.runs.map(r => (r.item === '0109' ? { ...r, session: OWN } : r)) }

for (const tools of [[SPLIT], []]) {
  const listed = tools.length > 0
  test(`a run the user's own session works ${listed ? 'opens where the split view is listed' : 'says why where the split view isn\'t listed'}, and no id is drawn`, async ($, on) => {
    const m = clicks({ board: OWNED, tools })
    machine(on, m)
    on('tool.call', () => ({ result: {}, text: 'shown' }))
    await start($)
    for (const surface of ['desktop', 'terminal'] as const) {
      const ui = await $.ui.mount({ ...PANE, surface } as any)
      await ui.press({ key: 'open-0109' })
      expect(whyLines(await ui.drawn())).toEqual(
        listed ? [] : ["Lighting tests: its worker can't be opened, as the app no longer lists its session or refused to open it."],
      )
      // A helper's run draws as one to open either way.
      expect(await ui.find({ type: 'Button', key: 'open-0103' })).not.toBe(undefined)
      // Never a queued or a landed one.
      for (const item of ['0110', '0101']) expect(await ui.find({ type: 'Button', key: `open-${item}` })).toBe(undefined)
      const said = strings(await ui.drawn())
      for (const el of elements(await ui.drawn())) {
        for (const name of ['source', 'alt', 'label', 'title']) if (typeof el.props[name] === 'string') said.push(el.props[name])
      }
      expect(said.filter(text => text.includes(OWN))).toEqual([])
      await ui.unmount()
    }
  })
}

test('a press on a run the user\'s own session works opens it with the split view, and a helper\'s still with the view', async ($, on) => {
  const m = clicks({ board: OWNED, tools: [SPLIT] })
  machine(on, m)
  const tools: unknown[] = []
  on('tool.call', (_: unknown, e: { tool: string }) => {
    if (e.tool !== SPLIT) return { result: {}, text: '' }
    tools.push(e)
    return { result: {}, text: 'shown' }
  })
  await start($)
  for (const surface of ['desktop', 'terminal'] as const) {
    m.views = []
    tools.length = 0
    const ui = await $.ui.mount({ ...PANE, surface } as any)
    // The user's own session: the view denies an id no agent holds, the split view opens it.
    await ui.press({ key: 'open-0109' })
    expect(tools).toHaveLength(1)
    expect(tools[0]).toMatchObject({ tool: SPLIT, session_id: OWN, target: 'split' })
    // A helper's: the view, as before.
    await ui.press({ key: 'open-0103' })
    expect(m.views?.at(-1)).toBe(sessionOf('0103'))
    expect(tools).toHaveLength(1)
    expect(m.filled).toEqual([])
    await ui.unmount()
  }
  for (const text of m.toasts!) expect(text.includes(OWN)).toBe(false)
})

test('a press on a snag\'s empty desk drafts the question; a needs-you\'s drafts its own; no id in a draft (0089, 0173)', async ($, on) => {
  const listed = BETWEEN.runs.filter(r => r.session != null).map(r => r.session as string)
  const m = clicks({ board: BETWEEN, agents: listed })
  machine(on, m)
  on('turn.complete', () => ({ text: '' }))
  await start($)
  for (const surface of ['desktop', 'terminal'] as const) {
    m.filled = []
    const ui = await $.ui.mount({ ...PANE, surface } as any)
    // Each drafts its question by its title, and opens nothing.
    await ui.press({ key: 'open-0105' })
    expect(m.filled).toEqual(['What do you need from me on Jump shadow?'])
    await ui.press({ key: 'open-0109' })
    expect(m.filled).toEqual(['What do you need from me on Jump shadow?', 'What went wrong with Lighting tests?'])
    expect(whyLines(await ui.drawn())).toEqual(["Lighting tests: its worker isn't running, so there is nothing to open. A question about it is in the message box."])
    expect(m.views).toEqual([])
    // A worker at work opens as before.
    expect(await ui.find({ type: 'Button', key: 'open-0103' })).not.toBe(undefined)
    await ui.unmount()
  }
  // With no title, by its group.
  m.filled = []
  m.board = { ...BETWEEN, digest: `sha256:${'3'.repeat(64)}`, runs: BETWEEN.runs.map(r => (r.item === '0109' || r.item === '0105' ? { ...r, title: null } : r)) }
  await $.turn.complete({ answer: '', durationMs: 1, isAborted: false, reason: 'answer' } as any)
  const ui = await $.ui.mount({ ...PANE, surface: 'desktop' } as any)
  await ui.press({ key: 'open-0109' })
  await ui.press({ key: 'open-0105' })
  await ui.unmount()
  expect(m.filled).toEqual(['What went wrong with Tests?', 'What do you need from me on Shadows?'])
  for (const text of [...m.filled!, 'What went wrong with Lighting tests?', 'What do you need from me on Jump shadow?']) {
    for (const r of BETWEEN.runs) {
      expect(text.includes(r.item)).toBe(false)
      if (r.session != null) expect(text.includes(r.session)).toBe(false)
    }
  }
})

test('on the board of a course with two resumed workers and a start never launched, the two at work open and nothing else has a desk (0186, 0173)', async ($, on) => {
  const m = clicks({ board: RESUMED, agents: [sessionOf('0175'), sessionOf('0181')] })
  machine(on, m)
  await start($)
  for (const surface of ['desktop', 'terminal'] as const) {
    const ui = await $.ui.mount({ ...PANE, surface } as any)
    for (const item of ['0175', '0181']) {
      m.views = []
      await ui.press({ key: `open-${item}` })
      expect(m.views).toEqual([sessionOf(item)])
      expect(whyLines(await ui.drawn())).toEqual([])
    }
    for (const r of RESUMED.runs.filter(r => r.at_work === false)) {
      expect(await ui.find({ type: 'Button', key: `open-${r.item}` })).toBe(undefined)
    }
    // The terminal still counts every piece with a dot.
    if (surface === 'terminal') expect((await ui.findAll({ type: 'Text', text: /^●$/ })).length).toBe(RESUMED.runs.length)
    await ui.unmount()
  }
  expect(m.filled).toEqual([])
})

test('a press on a worker the app can\'t open says why: no session recorded, or one it doesn\'t list; the line goes at the next press, or when that run changes (0186)', async ($, on) => {
  // 0103 is at work with no session recorded; 0104's isn't one the app lists.
  const runs = CLICKS.runs.map(r => (r.item === '0103' ? { ...r, session: null, at_work: true } : r))
  const board = { ...CLICKS, runs }
  const m = clicks({ board, agents: LISTED.filter(id => id !== sessionOf('0104')) })
  machine(on, m)
  on('turn.complete', () => ({ text: '' }))
  await start($)
  const refresh = async (digit: string, change: (r: (typeof runs)[number]) => (typeof runs)[number]) => {
    m.board = { ...board, digest: `sha256:${digit.repeat(64)}`, runs: runs.map(change) }
    const reads = m.ran.filter(argv => argv[1] === 'status').length
    await $.turn.complete({ answer: '', durationMs: 1, isAborted: false, reason: 'answer' } as any)
    await until(() => m.ran.filter(argv => argv[1] === 'status').length > reads, 'the next snapshot read')
  }
  const unrecorded = "Shared shader: a worker is at work on it, but its session wasn't recorded, so it can't be opened from here."
  const unlisted = "Cascaded shadows: its worker can't be opened, as the app no longer lists its session or refused to open it."
  const ui = await $.ui.mount({ ...PANE, surface: 'desktop' } as any)
  const lines = async () => whyLines(await ui.drawn())
  await ui.press({ key: 'open-0103' })
  expect(await lines()).toEqual([unrecorded])
  await ui.press({ key: 'open-0104' })
  expect(await lines()).toEqual([unlisted])
  expect([...m.views!, ...m.filled!]).toEqual([])
  // A press that opens a worker takes it away.
  await ui.press({ key: 'open-0106' })
  expect(await lines()).toEqual([])
  // Another run's change leaves it; its own takes it away.
  await ui.press({ key: 'open-0104' })
  await refresh('4', r => (r.item === '0106' ? { ...r, reason: 'nearly done' } : r))
  expect(await lines()).toEqual([unlisted])
  await refresh('5', r => (r.item === '0104' ? { ...r, reason: 'nearly done' } : r))
  let left = await lines()
  for (let i = 0; i < 100 && left.length > 0; i++) {
    await new Promise<void>(r => ((globalThis as any).setTimeout as (run: () => void, ms: number) => unknown)(r, 10))
    left = await lines()
  }
  expect(left).toEqual([])
  await ui.unmount()
})

/** The sketch's pieces that need the person: 0105 as it is, with 0106 and 0107, each worker listed. */
const THREE_ASK = { ...CLICKS, questions: 3, runs: CLICKS.runs.map(r => (['0106', '0107'].includes(r.item) ? { ...r, state: 'needs-you' as const } : r)) }

/** Presses the band's "needs you" button on `surface`, on the band as it is drawn now (0208). */
async function pressNeeds($: any, surface: string = 'desktop') {
  const ui = await $.ui.mount({ ...BAND, surface } as any)
  await ui.press({ key: 'needs' })
  await ui.unmount()
}

/** Has the next snapshot be `board`, under a digest of `digit`, and waits for the band to draw `label`. */
async function nextBoard($: any, m: Machine, digit: string, board: any, label: string) {
  m.board = { ...board, digest: `sha256:${digit.repeat(64)}` }
  await $.turn.complete({ answer: '', durationMs: 1, isAborted: false, reason: 'answer' } as any)
  for (let i = 0; i < 100; i++) {
    if ((await bandOf($)).labels.includes(label)) return
    await moment(10)
  }
  throw new Error(`the band never said ${label}`)
}

/** The titles of the desks the pane marks: ringed on the desktop's map, inverse on the terminal. */
async function marked($: any, board: any, surface: 'desktop' | 'terminal'): Promise<string[]> {
  const ui = await $.ui.mount({ ...PANE, surface } as any)
  const tree = elements(await ui.drawn())
  await ui.unmount()
  if (surface === 'terminal') {
    return tree.filter(el => el.type === 'Text' && el.props.inverse === true).map(el => el.path.at(-1)!.replace('open-', ''))
  }
  const map = String(tree.find(el => el.type === 'Svg' && /class="gl"/.test(String(el.props.source)))?.props.source)
  const rings = [...map.matchAll(/class="shuyi-marked"><rect x="([\d.]+)" y="([\d.]+)"/g)].map(found => [Number(found[1]), Number(found[2])] as const)
  return rings.map(([x, y]) => hitMap(board, mapWidthFor(PANE.props.bodyColumns)).find(({ hit }) => x >= hit.x && x < hit.x + hit.w && y >= hit.y && y < hit.y + hit.h)!.item)
}

test('the "needs you" button opens the worker that needs you and leaves the pane alone (0208)', async ($, on) => {
  const m = clicks({ opened: [] })
  machine(on, m)
  await start($)
  for (const surface of ['desktop', 'terminal', 'vscode'] as const) {
    m.views = []
    await pressNeeds($, surface)
    expect(m.views).toEqual([sessionOf('0105')])
  }
  expect(m.opened).toEqual([])
  expect(m.filled).toEqual([])
})

test('each press goes to the next piece that needs you, in the board\'s order, and starts again; one answered in between keeps its place (0208)', async ($, on) => {
  const m = clicks({ board: THREE_ASK })
  machine(on, m)
  on('turn.complete', () => ({ text: '' }))
  await start($)
  for (let i = 0; i < 4; i++) await pressNeeds($)
  expect(m.views).toEqual(['0105', '0106', '0107', '0105'].map(sessionOf))
  // On to the second, which is then answered: the next is the third.
  await pressNeeds($)
  const answered = { ...THREE_ASK, questions: 2, runs: THREE_ASK.runs.map(r => (r.item === '0106' ? { ...r, state: 'working' as const } : r)) }
  await nextBoard($, m, '6', answered, '2 need you')
  m.views = []
  await pressNeeds($)
  await pressNeeds($)
  expect(m.views).toEqual(['0107', '0105'].map(sessionOf))
})

/** Each way the piece that needs you can stand: how its run reads, the machine's answers, and whether its worker opens. */
const KINDS: [string, (r: any) => any, Partial<Machine>, boolean][] = [
  ['its worker listed', r => r, {}, true],
  ['the user\'s own session, in the split view', r => ({ ...r, session: OWN }), { tools: [SPLIT] }, true],
  ['no session recorded', r => ({ ...r, session: null, at_work: true }), {}, false],
  ['a worker the app no longer lists', r => r, { agents: [] }, false],
  ['a worker the app refuses to open', r => r, { isViewDenied: true }, false],
  ['a split view that refuses', r => ({ ...r, session: OWN }), { tools: [SPLIT], isSplitRefused: true }, false],
  ['no worker at work', r => ({ ...r, session: null, at_work: false }), {}, false],
]

for (const [kind, change, extra, opens] of KINDS) {
  for (const surface of ['desktop', 'terminal'] as const) {
    test(`the button does what a press on the desk does, on the ${surface}: ${kind} (0208)`, async ($, on) => {
      const board = { ...CLICKS, runs: CLICKS.runs.map(r => (r.item === '0105' ? change(r) : r)) }
      const m = clicks({ board, opened: [], ...extra })
      machine(on, m)
      let calls: unknown[] = []
      on('tool.call', (_: unknown, e: { tool: string }) => {
        calls.push(e)
        return m.isSplitRefused === true ? { deny: 'refused' } : { result: {}, text: 'shown' }
      })
      await start($)
      const made = async (press: () => Promise<void>) => {
        calls = []
        m.views = []
        m.filled = []
        m.toasts = []
        m.opened = []
        await press()
        return { calls: JSON.stringify(calls.map(c => ({ ...(c as object), tool_use_id: null }))), views: m.views, filled: m.filled }
      }
      const desk = await made(async () => {
        const ui = await $.ui.mount({ ...PANE, surface } as any)
        await ui.press({ key: 'open-0105' })
        await ui.unmount()
      })
      // The desk marks itself too, by one rule.
      expect(await marked($, board, surface)).toEqual(opens ? [] : ['0105'])
      expect(await made(() => pressNeeds($, surface))).toEqual(desk)
      expect(await marked($, board, surface)).toEqual(opens ? [] : ['0105'])
      expect(m.opened).toEqual(opens ? [] : ['studio'])
      if (opens) return
      // The toast says the pane's own line, and neither leaks.
      expect(m.toasts).toHaveLength(1)
      expect(m.toasts![0]).toMatch(/^Jump shadow: /)
      expect(await paneText($)).toContain(m.toasts![0])
      expect(leaks([...m.toasts!, ...m.filled!])).toEqual([])
    })
  }
}

test('a question no piece holds: the button opens the pane and says so (0208)', async ($, on) => {
  const board = { ...CLICKS, questions: 2, runs: CLICKS.runs.map(r => (r.item === '0105' ? { ...r, state: 'working' as const } : r)) }
  const m = clicks({ board, opened: [] })
  machine(on, m)
  await start($)
  expect((await bandOf($)).labels).toContain('2 need you')
  await pressNeeds($)
  expect(m.opened).toEqual(['studio'])
  expect(m.toasts).toEqual(['A question waits for you, but no piece on the map holds it.'])
  expect(await marked($, board, 'desktop')).toEqual([])
  expect(await paneText($)).toContain('2 need you: each worker asks in its own session.')
})

test('the toast names the piece that came to need you, or how many, and the button\'s next press goes to it (0208)', async ($, on) => {
  const m = clicks()
  machine(on, m)
  on('turn.complete', () => ({ text: '' }))
  await start($)
  await pressNeeds($)
  expect(m.toasts).toEqual([])
  // One comes, after another in the board's order: the press goes to the one named.
  const asks = (items: string[]) => ({ ...CLICKS, questions: items.length, runs: CLICKS.runs.map(r => ({ ...r, state: items.includes(r.item) ? ('needs-you' as const) : r.item === '0105' ? ('working' as const) : r.state })) })
  await nextBoard($, m, '7', asks(['0105', '0107']), '2 need you')
  await until(() => m.toasts!.length === 1, 'the toast')
  expect(m.toasts).toEqual(['Clear coat needs you: press "2 need you" above the message box.'])
  m.views = []
  await pressNeeds($)
  await pressNeeds($)
  expect(m.views).toEqual(['0107', '0105'].map(sessionOf))
  // Two come at once: their number, and the first of them.
  await nextBoard($, m, '8', asks(['0105', '0103', '0106', '0107']), '4 need you')
  await until(() => m.toasts!.length === 2, 'the second toast')
  expect(m.toasts![1]).toBe('2 pieces need you: press "4 need you" above the message box.')
  m.views = []
  await pressNeeds($)
  expect(m.views).toEqual([sessionOf('0103')])
  expect(leaks(m.toasts!)).toEqual([])
})

test('nextAsking: a piece gone from the board starts at the first, and one the toast named that was answered is passed over (0208)', () => {
  expect(nextAsking(THREE_ASK.runs, 'gone', null)?.item).toBe('0105')
  expect(nextAsking(THREE_ASK.runs, '0105', '0101')?.item).toBe('0106')
  expect(nextAsking(NO_GOAL.runs, null, null)).toBe(null)
})

test('the pane draws a ticket marked next first, then the marked group, then the course\'s order, and no id (0282)', async ($, on) => {
  const m: Machine = { board: MARKED, ran: [], said: [] }
  machine(on, m)
  await start($)
  for (const surface of ['desktop', 'vscode'] as const) {
    const ui = await $.ui.mount({ ...PANE, surface } as any)
    const tree = elements(await ui.drawn())
    const drawn = tree.filter(el => el.type === 'Svg' && el.path.at(-1) === 'chips')
    expect(drawn.map(el => el.props.alt)).toEqual([
      'Footsteps on gravel, on wet stone and on the old wooden stairs',
      'Shadows · 3 next · after your answer',
      'Footsteps · 2 next',
      'Tests · 1 next · after your answer',
      'Lighting · 1 next',
      'Other · 1 next',
    ])
    expect(String(drawn[0]?.props.source)).toContain('>Footsteps on gravel, on wet…</text>')
    for (const chip of drawn) expect(Number(chip.props.width)).toBeLessThanOrEqual(mapWidthFor(60))
    expect(leaks(strings(await ui.drawn()))).toEqual([])
    await ui.unmount()
  }
})

test('the rows of the Up next chips and of the legend have a gap when they wrap (0155)', async ($, on) => {
  const m: Machine = { board: SKETCH, ran: [], said: [] }
  machine(on, m)
  await start($)
  // More than nothing, and no more than a chip's 18 px height.
  expect(CHIP_ROW_GAP).toBeGreaterThan(0)
  expect(CHIP_ROW_GAP * 20).toBeLessThanOrEqual(18) // a desktop row is 20 px
  for (const surface of ['desktop', 'vscode'] as const) {
    const ui = await $.ui.mount({ ...PANE, surface } as any)
    const tree = elements(await ui.drawn())
    for (const key of ['chips', 'legend']) {
      const box = tree.find(el => el.key === key)
      expect(box?.props.flexWrap).toBe('wrap')
      expect(box?.props.rowGap).toBe(CHIP_ROW_GAP)
    }
    const chip = tree.find(el => el.type === 'Svg' && / next/.test(String(el.props.alt)) && el.props.height === 18)
    expect(chip?.path.at(-1)).toBe('chips')
    await ui.unmount()
  }
})

/** A goal of more than 120 characters, and a limit in the usage's own words. */
const LONG_GOAL = 'The first release, and a quick sound check of every room, with the doors, the rain and the old lift heard from each of the floors above and below'
const LONG_WHY = 'Up to 2 at once: this week\'s usage is at 91 percent, and it starts again on Monday at nine in the morning'

const LIMITS = [
  { says: 'the machine\'s limit', cap: SKETCH.cap, limit: 'Automatic, up to 10 at once' },
  { says: 'the usage\'s long reason', cap: { ...SKETCH.cap, bound: 'usage', why: LONG_WHY }, limit: LONG_WHY },
]

for (const surface of ['terminal', 'desktop', 'vscode'] as const) {
  for (const { says, cap, limit } of LIMITS) {
    test(`a long goal wraps on a line of its own, never beside the worker limit: ${says}, on ${surface} (0199)`, async ($, on) => {
      expect(LONG_GOAL.length).toBeGreaterThanOrEqual(120)
      const m: Machine = { board: { ...SKETCH, goal: LONG_GOAL, cap }, ran: [], said: [] }
      machine(on, m)
      await start($)
      for (const bodyColumns of [30, 60, 120]) {
        const ui = await $.ui.mount({ ...PANE, surface, props: { ...PANE.props, bodyColumns } } as any)
        const tree = elements(await ui.drawn())
        const text = (words: string) => tree.find(el => el.type === 'Text' && el.children.join('') === words)
        const [goal, max, caption] = [text(LONG_GOAL), text(limit), text("Today's goal")]
        expect(goal?.props.wrap).toBe('wrap')
        expect(max?.props.wrap).toBe('wrap')
        // The goal is the column's own child; the caption and the limit are the row's.
        expect(goal?.path.at(-1)).toBe('header')
        expect(max?.path.at(-1)).toBe('caption')
        expect(caption?.path.at(-1)).toBe('caption')
        expect(tree.find(el => el.key === 'header')?.props.flexDirection).toBe('column')
        const row = tree.find(el => el.key === 'caption')
        expect(row?.path.at(-1)).toBe('header')
        expect(row?.props.flexDirection).toBe('row')
        expect(row?.props.justifyContent).toBe('space-between')
        expect(row?.props.flexWrap).toBe('wrap')
        expect(row?.props.columnGap).toBeGreaterThanOrEqual(2)
        await ui.unmount()
      }
    })
  }
}

for (const surface of ['terminal', 'desktop', 'vscode'] as const) {
  test(`the pane's header without a goal, a limit or both draws only what there is, on ${surface} (0199)`, async ($, on) => {
    const m: Machine = { ran: [], said: [] }
    machine(on, m)
    for (const [goal, cap, words, drawn] of [
      [null, SKETCH.cap, ['Automatic, up to 10 at once'], /Automatic/],
      ['3D rendering', null, ["Today's goal", '3D rendering'], /Today's goal/],
      [null, null, [], /^(?![\s\S]*(Today's goal|Automatic))/],
    ] as const) {
      m.board = { ...SKETCH, goal, cap }
      if (goal === null && cap !== null) await start($)
      else await beat(m)
      await untilPane($, drawn)
      const ui = await $.ui.mount({ ...PANE, surface } as any)
      const tree = elements(await ui.drawn())
      expect(tree.filter(el => el.type === 'Text' && el.path.includes('header')).map(el => el.children.join(''))).toEqual([...words])
      expect(tree.some(el => el.key === 'header')).toBe(words.length > 0)
      await ui.unmount()
    }
  })
}

test('the Up next bar and its chips have a gap between them (0119)', async ($, on) => {
  const m: Machine = { board: SKETCH, ran: [], said: [] }
  machine(on, m)
  await start($)
  for (const surface of ['desktop', 'vscode'] as const) {
    const ui = await $.ui.mount({ ...PANE, surface } as any)
    const tree = elements(await ui.drawn())
    const next = tree.find(el => el.key === 'next')
    // The bar and the chips' row are the two children of one column with a gap between them.
    expect(next?.props.flexDirection).toBe('column')
    expect(next?.props.rowGap).toBe(NEXT_GAP)
    expect(NEXT_GAP).not.toBe(0)
    const bar = tree.find(el => el.type === 'Svg' && String(el.props.alt).startsWith('Up next'))
    expect(bar?.path.at(-1)).toBe('next')
    const chip = tree.find(el => el.type === 'Svg' && / next/.test(String(el.props.alt)) && el.props.height === 18)
    expect(chip?.path).toContain('next')
    // The bar's drawing keeps its own room under the bar too.
    expect(String(bar?.props.source)).toContain('height="8"')
    await ui.unmount()
  }
})

test('a piece that only waits has no button on the desktop or the terminal, and every press on a desk does something (0173)', async ($, on) => {
  const board = { ...HELD, runs: HELD.runs.map(r => (r.item === '1100' ? { ...r, session: sessionOf('1100') } : r)) }
  const m = clicks({ board, agents: [sessionOf('1100')] })
  machine(on, m)
  await start($)
  for (const surface of ['desktop', 'terminal'] as const) {
    m.views = []
    m.filled = []
    const ui = await $.ui.mount({ ...PANE, surface } as any)
    const keys = (await ui.findAll({ type: 'Button' })).map(b => String(b.key ?? b.props.key)).filter(key => key.startsWith('open-'))
    expect(keys.sort()).toEqual(['open-1100', 'open-1300', 'open-1301'])
    if (surface === 'terminal') expect((await ui.findAll({ type: 'Text', text: /^●$/ })).length).toBe(board.runs.length)
    for (const key of keys) await ui.press({ key })
    expect(m.views).toEqual([sessionOf('1100')])
    expect(m.filled).toEqual(['What do you need from me on Release name?', 'What went wrong with Release check?'])
    // The last press's line says why nothing opened (0208).
    expect(whyLines(await ui.drawn())).toEqual(["Release check: its worker isn't running, so there is nothing to open. A question about it is in the message box."])
    await ui.unmount()
  }
})

test('this session\'s worker, waiting after a refused edit, still opens on a press (0173)', async ($, on) => {
  const m = clicks({ board: { ...CLICKS, me: '0103' } })
  machine(on, m)
  on('tool.call', () => ({ deny: 'refused: this write needs what another run holds:\n  own:rules.txt is held exclusively' }))
  await start($)
  await $.tool.call({ tool: 'Edit', file_path: 'rules.txt', old_string: 'a', new_string: 'b' } as any)
  const ui = await $.ui.mount({ ...PANE, surface: 'desktop' } as any)
  expect(String((await ui.findAll({ type: 'Svg' }))[0]?.props.source)).toContain('style="color:#EF9F27;--chibi-screen:#854F0B"><title>Shared shader</title>')
  await ui.press({ key: 'open-0103' })
  expect(m.views).toEqual([sessionOf('0103')])
  await ui.unmount()
})

test('the header, the map, the Up next bar and the slider end at one right edge (0173)', async ($, on) => {
  const m: Machine = { board: SKETCH, ran: [], said: [] }
  machine(on, m)
  await start($)
  for (const surface of ['desktop', 'vscode'] as const) {
    for (const columns of [35, 60, 83, 120]) {
      const ui = await $.ui.mount({ ...PANE, surface, props: { ...PANE.props, bodyColumns: columns } } as any)
      const tree = elements(await ui.drawn())
      const mapWidth = mapWidthFor(columns)
      const width = (alt: RegExp) => tree.find(el => el.type === 'Svg' && alt.test(String(el.props.alt)))?.props.width
      expect([width(/^Studio map/), width(/^Up next/), width(/^How much I ask you/)]).toEqual([mapWidth, mapWidth, mapWidth])
      for (const key of ['header', 'chips']) expect(tree.find(el => el.key === key)?.props.width).toBe(columnsFor(mapWidth))
      await ui.unmount()
    }
  }
  // The terminal has no map: its header takes the pane.
  const ui = await $.ui.mount({ ...PANE, surface: 'terminal' } as any)
  expect(elements(await ui.drawn()).find(el => el.key === 'header')?.props.width).toBe(undefined)
  await ui.unmount()
})

test('the pane\'s buttons over a room of eleven desks are each at least the minimum, at the usual and the narrow width (0153)', async ($, on) => {
  const board = withSessions(SCREENSHOT)
  const m = clicks({ board, agents: board.runs.filter(r => r.session != null).map(r => r.session as string) })
  machine(on, m)
  await start($)
  for (const columns of [83, 35]) {
    const ui = await $.ui.mount({ ...PANE, surface: 'desktop', props: { ...PANE.props, bodyColumns: columns } } as any)
    const mapWidth = mapWidthFor(columns)
    expect(mapWidth).toBeGreaterThanOrEqual(MAP_MIN)
    const tree = elements(await ui.drawn())
    const eleven = placeMap(board, mapWidth).rooms[0]!
    expect(eleven.workers.length).toBe(11)
    // Every desk of the board has its button, the eleven's among them.
    for (const { item } of hitMap(board, mapWidth)) {
      const card = tree.find(el => el.type === 'Svg' && el.path.includes(`open-${item}`))
      expect(card).not.toBe(undefined)
      expect(Number(card?.props.width)).toBeGreaterThanOrEqual(MIN_DESK)
      expect(Number(card?.props.height)).toBeGreaterThanOrEqual(MIN_DESK)
    }
    // The map is drawn as tall as its rows of rooms need.
    const svg = (await ui.findAll({ type: 'Svg' }))[0]
    expect(svg?.props.height).toBe(Math.round(mapWidth * mapAspect(board, mapWidth)))
    await ui.unmount()
  }
})

test('the pane\'s map draws a room\'s badge at the narrowest width (0161)', async ($, on) => {
  const room = SCREENSHOT.runs.find(r => r.group !== null)!.group
  const board = { ...SCREENSHOT, runs: SCREENSHOT.runs.map(r => (r.group === room && r.state !== 'landed' && r.state !== 'queued' ? { ...r, state: 'working' as const } : r)) }
  const m: Machine = { board, ran: [], said: [] }
  machine(on, m)
  await start($)
  const ui = await $.ui.mount({ ...PANE, surface: 'desktop', props: { ...PANE.props, bodyColumns: 35 } } as any)
  const placed = placeMap(board, mapWidthFor(35)).rooms.find(r => r.room.name === room)!
  const count = placed.badge[0]!
  expect(count.color).toBe('#378ADD')
  const source = String((await ui.findAll({ type: 'Svg' }))[0]?.props.source)
  expect(source).toContain(`<title>${count.count} at work</title>`)
  await ui.unmount()
})

// 0197: the pane never stays on an old reading unsaid.

/** The next course's board: another goal. */
const NEXT = { ...SKETCH, goal: 'A quick sound check', digest: `sha256:${'5'.repeat(64)}` }

/** The time the pane's line gives for the machine's clock at `at`: the person's own time zone. */
function clockAt(at: number): string {
  const then = new Date(at)
  return `${String(then.getHours()).padStart(2, '0')}:${String(then.getMinutes()).padStart(2, '0')}`
}

/** Noon and a bit, UTC, so 20 minutes later is the same day in any time zone but a few. */
const NOON = Date.UTC(2026, 11, 22, 12, 10)

const OLD = /This is from/

for (const call of [
  'fs.stat',
  'session.usage',
  'usage record',
  'state.get snapshot',
  'status',
  'clock.now',
  'state.set snapshot',
  'state.get unwatched',
  'state.get oldReading',
  'state.get unopened',
  'state.get refusal',
]) {
  test(`a refresh whose ${call} never settles is given up, and a later tick draws the new course's goal (0197)`, async ($, on) => {
    // Held once the first reading is drawn, so the state's hooks must be there from the start.
    const m: Machine = { board: SKETCH, ran: [], said: [], hasStateHeld: true }
    machine(on, m)
    if (call === 'usage record') m.usage = { fiveHour: 1 }
    await start($)
    if (call === 'usage record') m.usage = { fiveHour: 2 }
    // The board changes before the refresh that hangs, or after it where a
    // later call of it would else have drawn it already.
    m.board = { ...SKETCH, goal: 'Never mind', digest: `sha256:${'4'.repeat(64)}` }
    m.hold = call
    // Each tick first reads the refusal itself, to fade it.
    m.passing = call === 'state.get refusal' ? 1 : 0
    await beat(m)
    await until(() => m.hold === undefined, `${call} is under way`)
    m.board = NEXT
    const reads = statuses(m)
    await beats(m, 4)
    expect(statuses(m)).toBe(reads)
    await beat(m)
    await untilPane($, /A quick sound check/)
  })
}

test('the late answer of a refresh that was given up changes nothing (0197)', async ($, on) => {
  const m: Machine = { board: SKETCH, ran: [], said: [], toasts: [] }
  machine(on, m)
  await start($)
  m.board = { ...SKETCH, goal: 'An old course', digest: `sha256:${'4'.repeat(64)}`, questions: 9 }
  m.hold = 'status'
  await beat(m)
  await until(() => m.letGo !== undefined, 'the read hangs')
  m.board = NEXT
  await beats(m, 5)
  await untilPane($, /A quick sound check/)
  m.letGo!()
  await moment()
  expect(await paneText($)).toMatch(/A quick sound check/)
  expect(m.toasts).toEqual([])
  // Nor does it end the refreshing: the next tick reads.
  const reads = statuses(m)
  await beat(m)
  await until(() => statuses(m) === reads + 1, 'the next read')
})

test('a hang is said after about 30 s, though each refresh hangs (0197)', async ($, on) => {
  const m: Machine = { board: SKETCH, ran: [], said: [], now: NOON }
  machine(on, m)
  await start($)
  m.hold = 'status'
  await beats(m, 1)
  m.now = NOON + 25_000
  await beats(m, 4)
  m.hold = 'status'
  expect(await paneText($)).not.toMatch(OLD)
  await beats(m, 2)
  expect(await untilPane($, OLD)).toContain(`This is from ${clockAt(NOON)}. Shuyi Crew didn't answer in time.`)
  expect((await whyNot($)).text).toMatch(/given up after 25 seconds, still waiting on shuyi-crew status/)
})

const WORKTREE = 'D:/game/.worktrees/sound'

test('a worktree removed during the session: the pane shows the clone\'s course again, with no press (0197)', async ($, on) => {
  const m: Machine = { board: SKETCH, ran: [], said: [], readIn: [], checkouts: { [WORKTREE]: CLONE, [ROOT]: CLONE }, cwd: WORKTREE }
  machine(on, m)
  await start($, WORKTREE)
  expect(m.readIn!.map(dir => dir.endsWith(WORKTREE.slice(2)) ? '' : dir)).toEqual([''])
  m.checkouts = { [ROOT]: CLONE }
  m.board = NEXT
  await beat(m)
  await untilPane($, /A quick sound check/)
  expect(m.readIn!.at(-1)!.endsWith(ROOT.slice(2))).toBe(true)
  expect(await paneText($)).not.toMatch(OLD)
})

test('the session\'s folder of now comes before the main checkout, and only in the same clone (0197)', async ($, on) => {
  const OTHER = 'D:/game/.worktrees/other'
  const m: Machine = { board: SKETCH, ran: [], said: [], readIn: [], checkouts: { [WORKTREE]: CLONE, [OTHER]: CLONE, [ROOT]: CLONE }, cwd: OTHER }
  machine(on, m)
  await start($, WORKTREE)
  m.checkouts = { [OTHER]: CLONE, [ROOT]: CLONE }
  await beat(m)
  await until(() => m.readIn!.at(-1)!.endsWith(OTHER.slice(2)), 'a read in the folder of now')
})

test('with no checkout of the clone left the pane says the folder is gone, and shows no other project\'s course (0197)', async ($, on) => {
  const m: Machine = { board: SKETCH, ran: [], said: [], checkouts: { [ROOT]: CLONE }, now: NOON }
  machine(on, m)
  await start($)
  // The session is in another project by now, with a course of its own.
  m.checkouts = { 'D:/another': 'D:/another/.git' }
  m.cwd = 'D:/another'
  m.board = NEXT
  const reads = statuses(m)
  await beats(m, 7)
  const text = await untilPane($, OLD)
  expect(text).toContain(`This is from ${clockAt(NOON)}. The project's folder is gone.`)
  expect(text).toMatch(/3D rendering/)
  expect(statuses(m)).toBe(reads)
  // It comes back: so does the course.
  m.checkouts = { [ROOT]: CLONE }
  await beat(m)
  expect(await untilPane($, /A quick sound check/)).not.toMatch(/folder is gone/)
})

test('/studio reads again at once, also while another read hangs (0197)', async ($, on) => {
  const m: Machine = { board: SKETCH, ran: [], said: [], opened: [] }
  machine(on, m)
  await start($)
  const reads = statuses(m)
  await $.command.run({ command: 'studio', args: '' } as any)
  expect(m.opened).toEqual(['studio'])
  await until(() => statuses(m) === reads + 1, 'a read')
  await moment()
  m.hold = 'status'
  await beat(m)
  await until(() => m.hold === undefined, 'a read that hangs')
  m.board = NEXT
  await $.command.run({ command: 'studio', args: '' } as any)
  await untilPane($, /A quick sound check/)
})

const FAILED = [
  ['not-started', { deny: "failed to start: ENOENT: Command 'shuyi-crew' not found" }, "Shuyi Crew couldn't be started.", /Command 'shuyi-crew' not found/],
  ['slow', { deny: 'aborted: still running after 10000ms' }, "Shuyi Crew didn't answer in time.", /still running after 10000ms/],
  ['error', { value: { exitCode: 3, stdout: '', stderr: 'the store at D:/game/.git is locked\n' } }, 'Shuyi Crew answered with an error.', /exit code 3: the store at D:\/game/],
  ['unreadable', { value: { exitCode: 0, stdout: 'hello', stderr: '' } }, "Shuyi Crew's answer couldn't be read.", /5 characters that are no/],
] as const

for (const [kind, status, words, system] of FAILED) {
  test(`reads that fail (${kind}) are said after 30 s with the reading's age, not after one, and no longer after a good one (0197)`, async ($, on) => {
    const m: Machine = { board: SKETCH, ran: [], said: [], now: NOON }
    machine(on, m)
    await start($)
    m.status = status as any
    m.now = NOON + 20 * 60_000
    await beats(m, 1)
    expect(await paneText($)).not.toMatch(OLD)
    m.status = undefined
    await beats(m, 7)
    expect(await paneText($)).not.toMatch(OLD)
    const from = m.now
    m.now += 60_000
    m.status = status as any
    await beats(m, 7)
    await untilPane($, OLD)
    for (const surface of ['terminal', 'desktop', 'vscode'] as const) {
      const ui = await $.ui.mount({ ...PANE, surface } as any)
      expect((await ui.find({ type: 'Text', text: OLD }))?.text).toBe(`This is from ${clockAt(from)}. ${words}`)
      expect((await ui.find({ type: 'Text', text: /^3D rendering$/ })) !== undefined).toBe(true)
      expect(leaks(strings(await ui.drawn()))).toEqual([])
      await ui.unmount()
    }
    m.status = undefined
    await beat(m)
    await untilPane($, /^(?![\s\S]*This is from)/)
    // The reason stays for the person, with the system's words.
    const why = await whyNot($)
    expect(why.isTextDisplayOnly).toBe(true)
    expect(why.text).toContain(words)
    expect(why.text).toMatch(system)
  })
}

test('an answer of "unchanged" is a good read: it never says old, and takes the line away (0197)', async ($, on) => {
  const m: Machine = { board: SKETCH, ran: [], said: [] }
  machine(on, m)
  await start($)
  const unchanged = { value: { exitCode: 0, stdout: JSON.stringify({ unchanged: SKETCH.digest }), stderr: '' } }
  m.status = unchanged
  await beats(m, 8)
  expect(await paneText($)).not.toMatch(OLD)
  m.status = { deny: 'aborted: still running after 10000ms' }
  await beats(m, 7)
  await untilPane($, OLD)
  m.status = unchanged
  await beat(m)
  await untilPane($, /^(?![\s\S]*This is from)/)
})

test('a pane that never had a reading says the reason in place of "Reading the studio…" (0197)', async ($, on) => {
  const m: Machine = { status: { value: { exitCode: 1, stdout: '', stderr: 'no store\n' } }, ran: [], said: [] }
  machine(on, m)
  await start($)
  expect(await paneText($)).toBe('Reading the studio…')
  await beats(m, 7)
  expect(await untilPane($, /error/)).toBe('Shuyi Crew answered with an error.')
})

test('a shuyi-crew replaced by a newer one during the session: the band says Studio is older, on /studio and by itself, until they match (0197)', async ($, on) => {
  const m: Machine = { board: NO_COURSE, ran: [], said: [], opened: [] }
  machine(on, m)
  await start($)
  expect((await bandOf($)).text).not.toMatch(/older/)
  m.crewVersion = '0.3.0'
  await $.command.run({ command: 'studio', args: '' } as any)
  await until(() => looks(m) === 2, 'its version read again')
  await moment()
  expect((await bandOf($)).text).toMatch(/Shuyi Studio is older than the shuyi-crew it calls/)
  // By itself, at the 120th tick: ten minutes.
  m.crewVersion = '0.2.0'
  for (let i = 0; i < 119; i++) await beat(m)
  await moment()
  expect(looks(m)).toBe(2)
  await beat(m)
  await until(() => looks(m) === 3, 'its version read again')
  await moment()
  expect((await bandOf($)).text).not.toMatch(/older/)
})

// 0232: Crew is asked only when a file its answer hangs on changed, and once a minute.

/** A chat whose files are all there and still, its start's reading done. */
async function still($: any, on: any, more: Partial<Machine> = {}): Promise<Machine> {
  const m: Machine = { board: SKETCH, ran: [], said: [], now: NOON, files: { journal: 100, plan: 10, head: 21 }, ...more }
  machine(on, m)
  await start($)
  await moment()
  return m
}

/** One tick, and the refresh in it done. */
async function tick(m: Machine) {
  await beat(m)
  await moment(20)
}

for (const files of [
  { journal: 100, plan: 10, head: 21 },
  // A project where nobody has planned or run anything yet.
  { journal: 'missing', plan: 'missing', head: 21 },
] as const) {
  test(`over ten minutes with nothing changed (journal ${files.journal}) a chat asks Crew at most 11 times, and never says its reading is old (0232)`, async ($, on) => {
    const m = await still($, on, { files: { ...files } })
    const git = m.ran.filter(argv => argv[0] === 'git').length
    for (let i = 1; i <= 120; i++) {
      m.now = NOON + i * 5000
      await tick(m)
      if (i % 20 === 0) expect(await paneText($)).not.toMatch(OLD)
    }
    expect(statuses(m)).toBeLessThanOrEqual(11)
    // At least once a minute all the same.
    expect(statuses(m)).toBeGreaterThanOrEqual(10)
    expect(m.ran.filter(argv => argv[0] === 'git').length).toBe(git)
  })
}

for (const [name, file] of [['a new journal event', 'journal'], ['a new plan', 'plan'], ['a branch switch', 'head']] as const) {
  test(`${name} shows within two ticks (0232)`, async ($, on) => {
    const m = await still($, on)
    await tick(m)
    expect(statuses(m)).toBe(1)
    m.board = NEXT
    m.files![file] = 99
    await tick(m)
    await tick(m)
    expect(await paneText($)).toMatch(/A quick sound check/)
    // Asked once for the one change.
    expect(statuses(m)).toBe(2)
  })
}

test('a change while Crew answers is seen at the next tick (0232)', async ($, on) => {
  const m = await still($, on)
  m.files!.journal = 101
  m.hold = 'status'
  await beat(m)
  await until(() => m.letGo !== undefined, 'the read is under way')
  m.files!.journal = 102
  m.board = NEXT
  m.letGo!()
  await moment()
  await tick(m)
  expect(await paneText($)).toMatch(/A quick sound check/)
})

for (const file of ['journal', 'plan', 'head'] as const) {
  test(`a look at the ${file} that fails is followed by a read in the same tick (0232)`, async ($, on) => {
    const m = await still($, on)
    m.files![file] = 'unreadable'
    for (const reads of [2, 3]) {
      await tick(m)
      expect(statuses(m)).toBe(reads)
    }
  })
}

test('a checkout without a HEAD is a look that failed (0232)', async ($, on) => {
  const m = await still($, on)
  m.files!.head = 'missing'
  await tick(m)
  await tick(m)
  expect(statuses(m)).toBe(3)
})

test('a minute gone by asks again, and the pane then draws what no file told of (0232)', async ($, on) => {
  const m = await still($, on)
  m.board = NEXT
  for (let i = 0; i < 11; i++) await tick(m)
  expect(statuses(m)).toBe(1)
  await tick(m)
  expect(statuses(m)).toBe(2)
  await untilPane($, /A quick sound check/)
})

test('after a read that failed each tick asks until one goes well, though no file changes (0232)', async ($, on) => {
  const m = await still($, on)
  m.files!.journal = 101
  m.status = { deny: 'aborted: still running after 10000ms' }
  const from = m.now!
  m.now = from + 5000
  for (let i = 0; i < 7; i++) await tick(m)
  expect(statuses(m)).toBe(8)
  expect(await untilPane($, OLD)).toContain(`This is from ${clockAt(from)}.`)
  m.status = undefined
  await tick(m)
  await tick(m)
  expect(statuses(m)).toBe(9)
  expect(await paneText($)).not.toMatch(OLD)
})

test('the time an old reading gives is that of the last tick that found nothing changed (0232)', async ($, on) => {
  const m = await still($, on)
  m.now = NOON + 10 * 60_000
  await tick(m)
  expect(statuses(m)).toBe(1)
  m.files!.journal = 101
  m.status = { deny: 'aborted: still running after 10000ms' }
  m.now = NOON + 11 * 60_000
  await beats(m, 7)
  expect(await untilPane($, OLD)).toContain(`This is from ${clockAt(NOON + 10 * 60_000)}.`)
})

test('/studio asks at once, though nothing changed (0232)', async ($, on) => {
  const m = await still($, on)
  await $.command.run({ command: 'studio', args: '' } as any)
  await until(() => statuses(m) === 2, 'a read')
})

test('gitFolders: two absolute paths, and nothing else (0232)', () => {
  expect(gitFolders('D:/Game/.git\r\nD:\\Game\\.git\\worktrees\\a\r\n')).toEqual({ common: 'D:/Game/.git', own: 'D:/Game/.git/worktrees/a' })
  expect(gitFolders('/game/.git\n/game/.git\n')).toEqual({ common: '/game/.git', own: '/game/.git' })
  for (const text of ['', '/game/.git\n', '.git\n.git\n', '--path-format=absolute\n.git\n.git\n']) expect(gitFolders(text)).toBe(null)
})

// A worker that is a session of the app, and needs the person (0097).

/** The sketch, its needs-you piece worked by a session of the app. */
const ASKING = { ...CLICKS, runs: CLICKS.runs.map(r => (r.item === '0105' ? { ...r, session: OWN } : r)) }

for (const state of ['working', 'waiting', 'snag', 'needs-you'] as const) {
  test(`a worker in a session of the app opens at once while it is ${state}, though no agent of this chat has its id (0097)`, async ($, on) => {
    const m = clicks({ agents: [], tools: [SPLIT], opened: [], board: { ...ASKING, runs: ASKING.runs.map(r => (r.item === '0105' ? { ...r, state } : r)) } })
    const calls: any[] = []
    machine(on, m)
    on('turn.complete', () => ({ text: '' }))
    on('tool.call', (_: unknown, e: { tool: string }) => {
      calls.push(e)
      return { result: {}, text: 'shown' }
    })
    await start($)
    await $.turn.complete({ answer: '', durationMs: 1, isAborted: false, reason: 'answer' } as any)
    await moment(20)
    const ui = await $.ui.mount({ ...PANE, surface: 'desktop' } as any)
    await ui.press({ key: 'open-0105' })
    expect(calls).toHaveLength(1)
    expect(calls[0]).toMatchObject({ tool: SPLIT, session_id: OWN })
    // The map stays, and nothing is asked, said or drafted here.
    const drawn = elements(await ui.drawn())
    expect(drawn.some(el => el.key === 'map')).toBe(true)
    expect(drawn.some(el => el.type === 'Input')).toBe(false)
    expect(whyLines(await ui.drawn())).toEqual([])
    await ui.unmount()
    // The band's pill opens it the same way.
    if (state === 'needs-you') {
      await pressNeeds($)
      expect(calls).toHaveLength(2)
      expect(calls[1]).toMatchObject({ tool: SPLIT, session_id: OWN })
      expect(m.opened).toEqual([])
    }
    expect([...m.said, ...m.filled!, ...m.toasts!]).toEqual([])
  })
}

/** A message to this chat, as the app frames a peer's. */
const peerMessage = (text: string) => ({ origin: { kind: 'peer' as const }, text: `<cross-session-message from="x">\n${text}\n</cross-session-message>` })

/** A worker's chat that waits for the person. */
async function waitingChat($: any, on: any, extra: Partial<Machine> = {}) {
  const m = clicks({ board: { ...ASKING, me: '0105' }, entered: [], ...extra })
  machine(on, m)
  on('session.receive', (_: unknown, e: { text: string }) => ({ text: e.text }))
  await start($)
  return { m }
}

const INTENT = (files: string) => `[shuyi-intent] 0103 on t0103-shadows\nstarting on: ${files}\nanswer: me too <files, what> | tell me <what> | concern <what>`
const LANDED = '[shuyi-landed] 0103 merged dca229e46d264abb5a6ceea6bdb0365c0ba4a2a9'
const ANNOUNCED = JSON.stringify({ message: '[shuyi-intent] 0105 on t0105-jump\nstarting on: team.txt; art/\nanswer: me too' })

test('while it waits for the person, a peer that landed or starts on other files wakes no chat; the next prompt brings them (0097)', async ($, on) => {
  const { m } = await waitingChat($, on, { announced: ANNOUNCED })
  for (const text of [INTENT('greeting.txt'), LANDED]) {
    expect(((await $.session.receive(peerMessage(text) as any)) as any).consumed).toBeDefined()
  }
  // One that can meet its files, one that says more than its shape, and any other go on.
  for (const text of [INTENT('team.txt'), INTENT('art/jump.png'), INTENT('greeting.txt').concat('\nplease wait for me'), '[shuyi-reply] 0103 → 0105: concern: team.txt']) {
    expect(((await $.session.receive(peerMessage(text) as any)) as any).text).toContain(text)
  }
  // Its own files are read once.
  expect(m.ran.filter(argv => argv[1] === 'announce')).toHaveLength(1)
  await $.prompt.submit({ text: 'Alphabet' } as any)
  await $.prompt.submit({ text: 'Thanks' } as any)
  const beside = m.entered!.map(e => (e.context ?? []).join('\n'))
  expect(beside[0]).toContain('greeting.txt')
  expect(beside[0]).toContain(LANDED)
  expect(beside[0]).toContain("not the user's words")
  expect(beside[1]).toBe('')
})

for (const [kind, extra] of [
  ['asks nothing', { board: { ...ASKING, me: '0103' }, announced: ANNOUNCED }],
  ['has no files Crew can name', {}],
] as const) {
  test(`a chat whose run ${kind} hears a peer's start at once (0097)`, async ($, on) => {
    await waitingChat($, on, extra as Partial<Machine>)
    const text = INTENT('greeting.txt')
    expect(((await $.session.receive(peerMessage(text) as any)) as any).text).toContain(text)
  })
}

test('a peer\'s message asks Crew for the board only when a file changed, and then hears that this chat waits (0232)', async ($, on) => {
  const { m } = await waitingChat($, on, { board: { ...ASKING, me: '0103' }, files: { journal: 100, plan: 10, head: 21 } })
  await moment()
  const receive = async () => (await $.session.receive(peerMessage(LANDED) as any)) as any
  const reads = statuses(m)
  for (let i = 0; i < 3; i++) expect((await receive()).text).toContain(LANDED)
  expect(statuses(m)).toBe(reads)
  // Its run asks the person: the journal says so, before any tick.
  m.board = { ...ASKING, me: '0105', digest: `sha256:${'7'.repeat(64)}` }
  m.files!.journal = 101
  expect((await receive()).consumed).toBeDefined()
  expect(statuses(m)).toBe(reads + 1)
})

test('peerNote, ownFiles and canMeet: only the plain shapes are read, and doubt meets (0097)', () => {
  expect(peerNote(LANDED)).toEqual({ files: [] })
  expect(peerNote(`${LANDED}\nnow do this`)).toBe(null)
  expect(peerNote(INTENT('a.txt (what; it does); b/c.rs'))?.files).toContain('b/c.rs')
  expect(peerNote("[shuyi-intent] 0103 on t\nstarting on: none: 0103's footprint names no file")).toEqual({ files: null })
  expect(peerNote('hello')).toBe(null)
  expect(ownFiles(ANNOUNCED)).toEqual(['team.txt', 'art/'])
  expect(ownFiles('no json')).toBe(null)
  expect(canMeet(['a.txt'], ['b.txt'])).toBe(false)
  expect(canMeet(['src'], ['src/x.rs'])).toBe(true)
  expect(canMeet(['src/*.rs'], ['b.txt'])).toBe(true)
})

/**
 * Every place `register.tsx` draws a Button, by its key as the source has it
 * (a template's up to its first value), and how many: the hooks' own from
 * `register`'s text, with the stops' row and a change to sign off's (0166), each
 * drawn by a function of its own.
 */
function buttonSites(): Record<string, number> {
  const source = register.toString()
  const sites: Record<string, number> = { 'level-': 1, 'sign-off': 1 }
  // Each is `h(Button, { key: "install", …`, however it was compiled.
  const drawn = [...source.matchAll(/\bButton,\s*\{\s*key:\s*["'`]([a-z-]+)/g)]
  for (const [, key] of drawn) sites[key!] = (sites[key!] ?? 0) + 1
  // One written another way would be missed: every Button drawn is matched.
  expect(drawn.length).toBe([...source.matchAll(/\(\s*Button\b/g)].length)
  return sites
}

// A change for the person to sign off (0166).

/** The sketch, its needs-you piece a change to sign off: at `url`, or loaded in the pane; 0104's waits behind it, 0109's conflicts. */
function toSignOff(url: string | null): Snapshot {
  const previews: Record<string, Run['preview']> = {
    '0105': { state: 'loaded', url },
    '0104': { state: 'waiting', url: null },
    '0109': { state: 'conflict', url: null },
  }
  return {
    ...SKETCH,
    questions: 0,
    runs: SKETCH.runs.map(r => (previews[r.item] === undefined ? r : { ...r, reason: null, at_work: false, preview: previews[r.item] })),
  }
}

/** Checks that one text alone says something needs the person: the line of the change to sign off. The map still marks its desk, and says so on hover. */
async function saysOnce(ui: any): Promise<void> {
  expect(await ui.findAll({ type: 'Text', text: /^(✋ )?(\d+ )?needs? you/i })).toHaveLength(1)
  expect(await ui.find({ type: 'Text', text: /^Needs you: Jump shadow$/ })).not.toBe(undefined)
}

for (const surface of ['desktop', 'terminal', 'vscode'] as const) {
  test(`a change loaded in the pane is one line, which opens the pane, on ${surface} (0166)`, async ($, on) => {
    const m = clicks({ board: toSignOff(null), opened: [], toasts: [] })
    machine(on, m)
    await start($)
    const band = await $.ui.mount({ ...BAND, surface } as any)
    await saysOnce(band)
    expect(await band.find({ type: 'Button', key: 'needs' })).toBe(undefined)
    expect(await band.find({ type: 'Link' })).toBe(undefined)
    expect(leaks(strings(await band.drawn()))).toEqual([])
    m.opened!.length = 0
    await band.press({ key: 'sign-off' })
    expect(m.opened).toEqual(['studio'])
    await band.unmount()

    const pane = await $.ui.mount({ ...PANE, surface } as any)
    await saysOnce(pane)
    expect(await pane.find({ type: 'Button', key: 'sign-off' })).toBe(undefined)
    expect(await pane.find({ type: 'Text', text: /asks? in its own session/ })).toBe(undefined)
    expect(leaks(strings(await pane.drawn()))).toEqual([])
    await pane.unmount()
  })

  test(`a change at an address is one line with its link, on ${surface} (0166)`, async ($, on) => {
    const url = 'http://localhost:8123/a'
    const m = clicks({ board: toSignOff(url) })
    machine(on, m)
    await start($)
    for (const site of [BAND, PANE]) {
      const ui = await $.ui.mount({ ...site, surface } as any)
      const links = await ui.findAll({ type: 'Link' })
      expect(links.map((l: any) => [l.props.href, l.props.label])).toEqual([[url, 'Open it']])
      await saysOnce(ui)
      expect(await ui.find({ type: 'Button', key: 'sign-off' })).toBe(undefined)
      expect(leaks(strings(await ui.drawn()))).toEqual([])
      await ui.unmount()
    }
  })
}

test('a press on the desk of a change to sign off says what it needs, and drafts no question (0166)', async ($, on) => {
  const m = clicks({ board: toSignOff(null) })
  machine(on, m)
  await start($)
  const ui = await $.ui.mount({ ...PANE, surface: 'desktop' } as any)
  await ui.press({ key: 'open-0105' })
  await ui.unmount()
  const again = await $.ui.mount({ ...PANE, surface: 'desktop' } as any)
  expect(await again.find({ type: 'Text', text: /^Jump shadow needs your yes or no in the main chat\.$/ })).not.toBe(undefined)
  expect(m.filled).toEqual([])
  await again.unmount()
})

test('a change to sign off is said once: its own line, never the count too (0166)', async () => {
  const board = toSignOff(null)
  for (const columns of [120, 40]) expect(bandRow(board, columns, true).map(s => s.text + (s.kind === 'count' ? s.words : '')).join('')).not.toMatch(/needs? you/)
  expect(nextAsking(board.runs, null, '0105')).toBe(null)
  expect(legendItems(board).map(i => i.alt).filter(alt => /needs? you/.test(alt))).toEqual(['needs you'])
  // Another that asks is counted, without it.
  const two = { ...board, runs: board.runs.map(r => (r.item === '0103' ? { ...r, state: 'needs-you' as const } : r)) }
  expect(bandRow(two, 120, true).at(-1)?.text).toBe('✋ 1 needs you')
  expect(nextAsking(two.runs, null, null)?.item).toBe('0103')
  expect(arrival(board, two)?.item).toBe('0103')
})

test('a change that comes to be signed off is named in a toast (0166)', async () => {
  const before = { ...SKETCH, questions: 0, runs: SKETCH.runs.map(r => (r.item === '0105' ? { ...r, state: 'waiting' as const } : r)) }
  expect(arrival(before, toSignOff(null))).toEqual({
    item: null,
    text: 'Jump shadow needs you.',
  })
})

test("only this chat's own copy of the plugin may be changed by a preview (0166)", async () => {
  const own = 'C:\\Users\\n\\.claude\\dev-mods\\5f3c\\shuyi-studio'
  expect(previewFolder(own)).toBe(own)
  expect(previewFolder('/home/n/.claude/dev-mods/5f3c/shuyi-studio')).toBe('/home/n/.claude/dev-mods/5f3c/shuyi-studio')
  for (const shared of ['/home/n/.claude/plugins/cache/shuyi/shuyi-studio/0.3.1', '/work/shuyi-crew/studio', '/work/dev-mods/x']) {
    expect(previewFolder(shared)).toBe(null)
  }
})

// Pull requests that are the person's to merge (0304).

/** The sketch with nothing asked, and `count` pull requests to merge. */
function toMergeOf(count: number, url = (n: number): string | null => `https://github.com/o/r/pull/${n}`): Snapshot {
  const calm = { ...SKETCH, questions: 0, runs: SKETCH.runs.map(r => (r.state === 'needs-you' ? { ...r, state: 'waiting' as const } : r)) }
  if (count === 0) return calm
  const prs = Array.from({ length: count }, (_, i) => ({ number: 253 + i, title: i === 1 ? null : `Faster shadows ${i + 1}`, url: url(253 + i), why: 'it has no item' }))
  return { ...calm, digest: `sha256:merge-${count}`, to_merge: prs }
}

const MERGES = [
  ['https://github.com/o/r/pull/253', 'Merge #253: Faster shadows 1'],
  ['https://github.com/o/r/pull/254', 'Merge #254'],
  ['https://github.com/o/r/pull/255', 'Merge #255: Faster shadows 3'],
  ['https://github.com/o/r/pull/256', 'Merge #256: Faster shadows 4'],
]

const linksOf = async (ui: any) => (await ui.findAll({ type: 'Link' })).map((l: any) => [l.props.href, l.props.label])

for (const surface of ['desktop', 'terminal', 'vscode'] as const) {
  for (const count of [1, 3, 4]) {
    test(`${count} to merge: a line each that opens it, under "Needs you", on ${surface} (0304)`, async ($, on) => {
      const m = clicks({ board: toMergeOf(count), opened: [], toasts: [] })
      machine(on, m)
      await start($)
      const band = await $.ui.mount({ ...BAND, surface } as any)
      expect(await linksOf(band)).toEqual(MERGES.slice(0, Math.min(count, 3)))
      expect(await band.find({ type: 'Text', text: count === 1 ? /^✋ 1 needs you$/ : new RegExp(`^✋ ${count} need you$`) })).not.toBe(undefined)
      expect(leaks(strings(await band.drawn()))).toEqual([])
      // The button has no question to go to: it opens the pane, and says nothing.
      m.opened!.length = 0
      await band.press({ key: 'needs' })
      expect(m.opened).toEqual(['studio'])
      expect(m.toasts).toEqual([])
      await band.unmount()

      const pane = await $.ui.mount({ ...PANE, surface } as any)
      expect(await linksOf(pane)).toEqual(MERGES.slice(0, count))
      expect(await pane.findAll({ type: 'Text', text: /^Needs you$/ })).toHaveLength(1)
      expect(await pane.find({ type: 'Text', text: /asks? in its own session/ })).toBe(undefined)
      expect(leaks(strings(await pane.drawn()))).toEqual([])
      await pane.unmount()
    })
  }

  test(`none to merge, or an older Crew: nothing of it is drawn, on ${surface} (0304)`, async ($, on) => {
    const m = clicks({ board: toMergeOf(0) })
    machine(on, m)
    await start($)
    for (const site of [BAND, PANE]) {
      const ui = await $.ui.mount({ ...site, surface } as any)
      expect(await linksOf(ui)).toEqual([])
      expect(await ui.find({ type: 'Text', text: /^Needs you$|^Merge / })).toBe(undefined)
      await ui.unmount()
    }
  })
}

test('one that comes has one notice, and goes by itself once it is merged (0304)', async ($, on) => {
  const m = clicks({ board: toMergeOf(0), toasts: [] })
  machine(on, m)
  await start($)
  m.board = toMergeOf(1)
  await beat(m)
  await untilPane($, /Needs you/)
  await until(() => m.toasts!.length > 0, 'the notice')
  await beats(m, 3)
  expect(m.toasts).toEqual(['Merge #253: Faster shadows 1'])
  m.board = { ...toMergeOf(0), digest: 'sha256:merged' }
  await beat(m)
  await untilPane($, /^(?![\s\S]*Needs you)/)
  expect(m.toasts).toHaveLength(1)
})

test('the notice counts several, and a question beside them keeps its own (0304)', async () => {
  expect(mergeArrival(toMergeOf(1), toMergeOf(4))).toBe('3 pull requests need you.')
  expect(mergeArrival(toMergeOf(4), toMergeOf(1))).toBe(null)
  expect(arrival(toMergeOf(0), toMergeOf(4))).toBe(null)
  const both = { ...SKETCH, to_merge: toMergeOf(1).to_merge }
  expect(arrival(toMergeOf(0), both)?.text).toBe('Jump shadow needs you: press "2 need you" above the message box.')
  expect(needsYou(both)).toBe(2)
})

test('beside a change to sign off, "Needs you" is said once (0304)', async ($, on) => {
  const m = clicks({ board: { ...toSignOff(null), to_merge: toMergeOf(1).to_merge } })
  machine(on, m)
  await start($)
  const pane = await $.ui.mount({ ...PANE, surface: 'desktop' } as any)
  await saysOnce(pane)
  expect(await linksOf(pane)).toEqual(MERGES.slice(0, 1))
  await pane.unmount()
})

test('only a web address is a link; with any other the line is plain text (0304)', async ($, on) => {
  for (const url of [null, 'javascript:alert(1)', 'file:///C:/x', 'http://github.com/o/r/pull/253', 'https:///x']) {
    expect(mergeUrl(toMergeOf(1, () => url).to_merge![0]!)).toBe(null)
  }
  const m = clicks({ board: toMergeOf(1, () => null) })
  machine(on, m)
  await start($)
  const pane = await $.ui.mount({ ...PANE, surface: 'desktop' } as any)
  expect(await linksOf(pane)).toEqual([])
  expect(await pane.find({ type: 'Text', text: /^Merge #253: Faster shadows 1$/ })).not.toBe(undefined)
  await pane.unmount()
})

/** Each place a Button is drawn, and how a test comes to it (0223). A new Button needs its line here. */
const PRESSES: { site: string; key: string; on: 'band' | 'pane'; surface?: string; m: () => Machine; state?: Record<string, unknown>; before?: ($: any, m: Machine) => Promise<void> }[] = [
  { site: 'install', key: 'install', on: 'band', m: () => ({ canRun: false, ran: [], said: [] }) },
  { site: 'install', key: 'install', on: 'band', m: () => onWindows() },
  {
    site: 'install',
    key: 'install',
    on: 'band',
    m: () => ({ canRun: false, cargo: 'missing', ran: [], said: [] }),
    before: async $ => {
      await pressBand($, 'install')
      await untilBand($, /rustup/)
    },
  },
  {
    site: 'install',
    key: 'install',
    on: 'band',
    m: () => ({ canRun: false, cargo: 'fails', ran: [], said: [] }),
    before: async $ => {
      await pressBand($, 'install')
      await untilBand($, /didn't install/)
    },
  },
  { site: 'look', key: 'look', on: 'band', m: () => ({ silence: 'timeout', ran: [], said: [] }) },
  { site: 'hide', key: 'hide', on: 'band', m: () => ({ silence: 'timeout', ran: [], said: [] }) },
  { site: 'hide', key: 'hide', on: 'band', m: () => ({ canRun: false, ran: [], said: [] }) },
  { site: 'hide-long-chat', key: 'hide-long-chat', on: 'band', m: () => ({ ran: [], said: [] }), state: { longChat: { shape: 'longChat-1', value: 'said' }, isConductor: true } },
  { site: 'auto-update', key: 'auto-update', on: 'band', m: () => ({ ran: [], said: [] }), state: { asksAutoUpdate: true } },
  { site: 'needs', key: 'needs', on: 'band', m: () => clicks() },
  { site: 'sign-off', key: 'sign-off', on: 'band', m: () => clicks({ board: toSignOff(null) }) },
  { site: 'open-', key: 'open-0103', on: 'pane', surface: 'desktop', m: () => clicks() },
  { site: 'open-', key: 'open-0103', on: 'pane', surface: 'terminal', m: () => clicks() },
  { site: 'level-', key: 'level-designer', on: 'pane', surface: 'terminal', m: () => ({ board: NO_GOAL, ran: [], said: [] }) },
]

test('every Button Studio draws has its press below (0223)', async () => {
  const covered: Record<string, number> = {}
  for (const { site } of PRESSES) covered[site] = (covered[site] ?? 0) + 1
  expect(covered).toEqual(buttonSites())
})

PRESSES.forEach(({ key, on: where, surface = 'desktop', m: make, state, before }, i) => {
  test(`a press on ${key} (${i + 1}) answers while every call that can be slow is held for good (0223)`, { plugins: [TURN as any] }, async ($, on) => {
    const m = { ...make(), answered: [] as string[] }
    machine(on, m)
    ;(on as any)('state.get', (_: unknown, e: { key: string }, next: (e: unknown) => unknown) =>
      state !== undefined && e.key in state ? { value: { value: state[e.key], version: 1 } } : next(e),
    )
    on('tool.call', () => new Promise(() => {}))
    await start($)
    if (before !== undefined) await before($, m)
    const ui = await $.ui.mount({ ...(where === 'band' ? BAND : PANE), surface } as any)
    m.answered.length = 0
    m.isStuck = true
    void ui.press({ key }).catch(() => {})
    await until(() => m.answered.length === 1, `the press on ${key} answered`)
  })
})

/** Since when a pull request the tests call long unwatched is (0260), in seconds: ten minutes before `NOW`. */
const LONG_AGO = NOW / 1000 - 600

for (const surface of ['terminal', 'desktop', 'vscode'] as const) {
  for (const [count, line] of [
    [1, 'Not watched live: #12'],
    [3, 'Not watched live: #12, #13, #14'],
    [5, 'Not watched live: 5 pull requests'],
  ] as const) {
    test(`${count} not watched live: one row that takes no press, the reason hidden on it, on ${surface} (0260)`, async ($, on) => {
      const m: Machine = { board: SKETCH, ran: [], said: [] }
      machine(on, m)
      await start($)
      const pressed = async (ui: any) => (await ui.findAll({ type: 'Button' })).length
      const before = await $.ui.mount({ ...PANE, surface } as any)
      const buttons = await pressed(before)
      await before.unmount()
      m.board = unwatchedOf(count, LONG_AGO)
      await beat(m)
      await untilPane($, /Not watched live/)
      // The usual width, and one narrower than the narrowest map.
      for (const bodyColumns of [60, 30]) {
        const ui = await $.ui.mount({ ...PANE, surface, props: { ...PANE.props, bodyColumns } } as any)
        const drawn = await ui.drawn()
        const tree = elements(drawn)
        const texts = tree.filter(el => el.type === 'Text' && el.path.at(-1) === 'unwatched')
        const words = texts.map(el => el.children.join(''))
        expect(words[0]).toMatch(/^Not watched live: /)
        if (bodyColumns === 60) expect(words[0]).toBe(line)
        // However narrow, one row, never cut inside a number.
        expect(texts[0]?.props.wrap).toBe('truncate-end')
        if (/#/.test(words[0]!)) expect(textColumns(words[0]!)).toBeLessThanOrEqual(bodyColumns)
        expect(words.slice(1)).toEqual(['no watcher runs'])
        const card = tree.find(el => el.props.display === 'none' && el.path.at(-1) === 'unwatched')
        expect(card?.props.position).toBe('absolute')
        // Upward: a Box drawn after it would cover it.
        expect(card?.props.bottom).toBe(1)
        expect(card?.props.width).toBeLessThanOrEqual(bodyColumns)
        expect(await pressed(ui)).toBe(buttons)
        expect(leaks(strings(drawn))).toEqual([])
        await ui.unmount()
      }
    })
  }

  test(`all watched live, an older Crew or no course: the pane draws nothing of it, on ${surface} (0260)`, async ($, on) => {
    const m: Machine = { board: SKETCH, ran: [], said: [] }
    machine(on, m)
    await start($)
    const drawnOf = async () => {
      const ui = await $.ui.mount({ ...PANE, surface } as any)
      const drawn = await ui.drawn()
      await ui.unmount()
      return drawn
    }
    // The field left out is what a Crew before it answers, and a newer one with none.
    const older = await drawnOf()
    expect(elements(older).some(el => el.key === 'unwatched')).toBe(false)
    // One before 0260 says which, and not since when.
    m.board = { ...unwatchedOf(1), digest: 'sha256:older', goal: 'An older Crew' }
    await beat(m)
    await untilPane($, /An older Crew/)
    expect(elements(await drawnOf()).some(el => el.key === 'unwatched')).toBe(false)
    m.board = unwatchedOf(1, LONG_AGO)
    await beat(m)
    await untilPane($, /Not watched live/)
    m.board = { ...SKETCH, unwatched: [] }
    await beat(m)
    await untilPane($, /^(?![\s\S]*Not watched live)/)
    expect(strings(await drawnOf())).toEqual(strings(older))
    m.board = NO_COURSE
    await beat(m)
    await untilPane($, /^(?![\s\S]*3D rendering)/)
    expect(elements(await drawnOf()).some(el => el.key === 'unwatched')).toBe(false)
  })
}

test('the band says nothing of a pull request not watched live (0260)', () => {
  expect(bandRow(unwatchedOf(5, LONG_AGO), 80, true)).toEqual(bandRow(SKETCH, 80, true))
})

test('unwatchedLine: one with no number yet and numbers past the row are counted; several reasons each say whose they are (0260)', () => {
  const pr = (number: number | null, why = 'no watcher runs') => ({ number, title: null, why })
  const of = (unwatched: Snapshot['unwatched'], columns = 60) => unwatchedLine(unwatched ?? [], columns)
  expect(of([pr(null)])?.line).toBe('Not watched live: 1 pull request')
  expect(of([pr(12), pr(null)])?.line).toBe('Not watched live: 2 pull requests')
  expect(of([pr(1234), pr(1235), pr(1236)], 34)?.line).toBe('Not watched live: 3 pull requests')
  expect(of([pr(12), pr(14, 'its state can\'t be read right now'), pr(16)])).toEqual({
    line: 'Not watched live: #12, #14, #16',
    reasons: ['#12, #16: no watcher runs', '#14: its state can\'t be read right now'],
  })
})

// Every reason the CLI gives (crates/shuyi-crew/src/unwatched.rs).
for (const why of [
  'no watcher runs',
  "the watcher that runs is another chat's",
  "the watcher that runs is another course's",
  'the watcher that runs has stopped looking',
  "not checked: `gh` can't be started",
  "checked every 15 seconds: `gh` isn't signed in",
  'checked every 15 seconds: this `gh` is too old to listen',
  "checked every 15 seconds: GitHub hasn't enabled live events for this account",
  'checked every 15 seconds: GitHub allows no more live connections',
  'checked every 15 seconds: one watcher listens to 32 pull requests at most',
  "checked every 15 seconds: GitHub's live connection keeps failing",
  'checked now and then: `land.pr_wait` keeps failing',
  'checked now and then: the project names no `land.pr_wait`',
  'its live connection is still starting',
  "not checked: its state can't be read right now",
  "checked now and then: it isn't heard live",
]) {
  test(`up to five minutes unwatched the pane says nothing, past it the line: ${why} (0260)`, async ($, on) => {
    const m: Machine = { board: SKETCH, ran: [], said: [] }
    machine(on, m)
    await start($)
    const read = async (goal: string, since: number) => {
      m.board = { ...unwatchedOf(1, since, why), digest: `sha256:${goal}`, goal }
      await beat(m)
      return untilPane($, new RegExp(goal))
    }
    expect(await read('Five minutes', NOW / 1000 - 300)).not.toContain('Not watched live')
    expect(await read('Past it', NOW / 1000 - 301)).toContain('Not watched live: #12')
    // Watched again and gone again: it starts anew.
    expect(await read('A new gap', NOW / 1000 - 20)).not.toContain('Not watched live')
  })
}

test('longUnwatched: only those past five minutes, by when the CLI was asked (0260)', () => {
  const pr = (number: number, since?: number) => ({ number, title: null, why: 'no watcher runs', ...(since === undefined ? {} : { since }) })
  const board = { ...SKETCH, unwatched: [pr(12, 1000), pr(13, 1200), pr(14)] }
  expect(longUnwatched(board, 1_300_000)).toEqual([])
  expect(longUnwatched(board, 1_301_000).map(p => p.number)).toEqual([12])
  expect(longUnwatched(board, 9_000_000).map(p => p.number)).toEqual([12, 13])
  expect(longUnwatched(SKETCH, 9_000_000)).toEqual([])
})
