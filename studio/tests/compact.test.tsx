import { expect, test } from 'claude-code/testing'

import { CHATS_INSTRUCTIONS, COMPACT_INSTRUCTIONS, CONDUCTOR_COMPACT_TOKENS, LONG_CHAT_LINE, asksForCompact, asksForNext, compactsNow, goesOn, isConductSkill, isUnavailable } from '../hooks/compact'
import { SKETCH } from './fixtures'

// Ticket 0122: the conductor's chat compacts at 400K tokens, and nothing
// a worker or a sub-agent runs is ever compacted by the mod.

const ROOT = 'D:/game'

/** The conductor's mark, as the mod keeps it. */
const MARK = { plugin: 'shuyi-studio', key: 'isConductor' } as const

/** The desktop app's refusal of the call (Claude Code 2.1.353, 2026-12-23). */
const REFUSAL =
  '$.session.compact: not available in a headless (-p / SDK) session yet: compaction here runs inside a turn (a /compact prompt); catch it and carry on'

/** A conversation as it reads after a compaction. */
const SHORT = [{ role: 'user', text: 'The summary', toolUses: [] }] as const

const BAND = {
  plugin: 'shuyi-studio',
  component: 'AbovePrompt',
  requestId: 'band',
  props: { hasSurvey: false, isCollapsed: false, isWorking: false, maxRows: 4, bodyColumns: 80, view: {} },
} as const

type Machine = {
  /** The context the session's last response was answered over, in tokens. */
  tokens: number
  /** Whether the repository holds a shuyi-crew.ron. */
  hasRon?: boolean
  /** Each compaction the mod asked for, with its instructions. */
  compacted: (string | undefined)[]
  /** What the mod's call throws, where it fails (0190). */
  failure?: string
  /** Each write of the conductor's mark: its value, and how long it lasts (0190). */
  marks?: unknown[]
  /** What `shuyi-crew next <item> --go-on` prints (0238). */
  next?: string
  /** What the mod did for a chat's next item, in order (0238). */
  went?: string[]
  /** Whether `/compact` fails (0238), and how: it throws, or a hook blocks it, which only answers with text (0244). */
  failsToCompact?: boolean | 'blocked'
  /** The compaction `/compact` makes, called from the test's own `$`, as the kit lets no stub call it (0244). */
  compacts?: () => Promise<unknown>
  /** What `shuyi-crew status --pane` answers, the sketch where unset; null: it fails (0244). */
  pane?: object | null
  /** Claude Code's own window with no variable set, 1M where unset (0244). */
  window?: number
  /** Whether Claude Code's own compaction is off (0244). */
  isAutoOff?: boolean
  /** The session's `CLAUDE_CODE_AUTO_COMPACT_WINDOW` (0244). */
  variable?: string
  /** Whether Claude Code refuses to set it. */
  deniesVariable?: boolean
  /** What Claude Code's or the person's own compactions were told, by trigger (0244). */
  told?: [string, string | undefined][]
}

/** Stands for the engine and the machine beneath the mod. */
function machine(on: any, m: Machine) {
  on('session.start', (_: unknown, e: { cwd: string }) => ({ cwd: e.cwd }))
  on('command.register', () => ({ value: { command: 'studio' } }))
  on('agent.list', () => ({ value: [] }))
  on('tool.list', () => ({ value: [] }))
  on('clock.every', () => ({ value: {} }))
  on('clock.sleep', () => ({ value: undefined }))
  on('clock.now', () => ({ value: 1 }))
  on('session.usage', () => {
    const rawMaxTokens = Number(m.variable ?? m.window ?? 1_000_000)
    const breakdown = { rawMaxTokens, isAutoCompactEnabled: m.isAutoOff !== true }
    return { value: { startedAt: 0, context: { tokens: m.tokens, window: 1_000_000, breakdown }, rateLimits: [] } }
  })
  on('env.get', () => ({ value: m.variable }))
  on('env.set', (_: unknown, e: { name: string; value?: string }) => {
    expect(e.name).toBe('CLAUDE_CODE_AUTO_COMPACT_WINDOW')
    if (m.deniesVariable) return { value: { deny: 'no' } }
    m.variable = e.value
    return { value: {} }
  })
  on('session.compact', (_: unknown, e: { trigger?: string; instructions?: string }) => {
    // The kit gives the mod's own call no trigger; a test's stands for the user's or Claude Code's.
    if (e.trigger !== undefined) {
      m.told?.push([e.trigger, e.instructions])
      return { messages: SHORT }
    }
    m.compacted.push(e.instructions)
    // The kit replaces a thrown error's text with its own, so the refusal,
    // whose text the mod reads, comes as a skip: the mod reads both alike.
    if (m.failure === REFUSAL) return { skip: REFUSAL }
    if (m.failure !== undefined) throw new Error(m.failure)
    return { messages: SHORT }
  })
  on('state.set', MARK, (_: unknown, e: any, next: any) => {
    m.marks?.push([e.value, e.lasts])
    return next(e)
  })
  on('command.run', { command: 'compact' }, async (_: unknown, e: { args: string }) => {
    m.went?.push(`compact: ${e.args}`)
    if (m.failsToCompact === 'blocked') return { text: 'Compaction blocked by PreCompact hook' }
    if (m.failsToCompact) throw new Error('no')
    // As Claude Code does, the compaction's own event comes before the answer.
    await m.compacts?.()
    return {}
  })
  on('prompt.submit', (_: unknown, e: { text: string; asUser?: boolean }) => {
    m.went?.push(`${e.asUser ? 'as the user' : 'as the plugin'}: ${e.text}`)
    return { text: e.text }
  })
  on('tool.call', () => ({ result: '' }))
  on('skill.prompt', (_: unknown, e: { text: string }) => ({ text: e.text }))
  on('turn.complete', () => ({ text: '' }))
  on('fs.read', () => ({ value: '{"version":"0.2.0"}' }))
  on('fs.stat', (_: unknown, e: { path: string }) => {
    if (m.hasRon !== false && e.path.replace(/\\/g, '/').endsWith('/game/shuyi-crew.ron')) {
      return { value: { kind: 'file', size: 10, mtimeMs: 0, isLink: false } }
    }
    throw new Error('fs.stat failed: ENOENT')
  })
  on('process.run', (_: unknown, e: { argv: string[] }) => {
    const [cmd, ...args] = e.argv
    if (cmd === 'git') return { value: { exitCode: 0, stdout: `${ROOT}\n`, stderr: '' } }
    if (args[0] === '--version') return { value: { exitCode: 0, stdout: 'shuyi-crew 0.2.0\n', stderr: '' } }
    if (args[0] === 'next') {
      m.went?.push(args.join(' '))
      return { value: { exitCode: 0, stdout: m.next ?? '', stderr: '' } }
    }
    if (args[0] === 'status' && m.pane === null) return { value: { exitCode: 1, stdout: '', stderr: 'no' } }
    if (args[0] === 'status') return { value: { exitCode: 0, stdout: JSON.stringify(m.pane ?? SKETCH), stderr: '' } }
    return { value: { exitCode: 0, stdout: '', stderr: '' } }
  })
}

async function start($: any) {
  await $.session.start({ cwd: `${ROOT}/src`, surface: 'desktop', isInteractive: true })
}

/** A turn's end, on the main loop or in the sub-agent `agentId`. */
async function turnEnds($: any, agentId?: string) {
  await $.turn.complete({ answer: '', durationMs: 1, isAborted: false, reason: 'answer', turnId: 't', agentId } as any)
}

/** Waits, in real time, for the mod's background work after a turn's end. */
async function settle() {
  const after = (globalThis as any).setTimeout as (run: () => void, ms: number) => unknown
  for (let i = 0; i < 10; i++) await new Promise<void>(r => after(r, 10))
}

test('the point is 400K tokens, the conductor main loop only', async () => {
  expect(CONDUCTOR_COMPACT_TOKENS).toBe(400_000)
  expect(isConductSkill('conduct')).toBe(true)
  expect(isConductSkill('shuyi-studio:conduct')).toBe(true)
  expect(isConductSkill('work-ticket')).toBe(false)
  expect(compactsNow(true, undefined, 400_000)).toBe(true)
  expect(compactsNow(true, undefined, 399_999)).toBe(false)
  expect(compactsNow(true, 'a-worker', 900_000)).toBe(false)
  expect(compactsNow(false, undefined, 900_000)).toBe(false)
  expect(compactsNow(true, undefined, undefined)).toBe(false)
})

test("the conductor's chat compacts at the end of its own turn past 400K tokens, and not before", async ($, on) => {
  const m: Machine = { tokens: 410_000, compacted: [] }
  machine(on, m)
  await start($)
  await $.skill.prompt({ skill: 'shuyi-studio:conduct', text: 'Conduct' } as any)
  // A worker's turn, a sub-agent of this session, never compacts the chat.
  await turnEnds($, 'a-worker')
  await settle()
  expect(m.compacted).toEqual([])
  m.tokens = 399_000
  await turnEnds($)
  await settle()
  expect(m.compacted).toEqual([])
  m.tokens = 410_000
  await turnEnds($)
  await settle()
  expect(m.compacted.length).toBe(1)
  expect(m.compacted[0]).toContain('shuyi-crew status')
})

test("a worker's session, which never ran the conduct skill, keeps the harness's own point", async ($, on) => {
  const m: Machine = { tokens: 900_000, compacted: [] }
  machine(on, m)
  await start($)
  await $.skill.prompt({ skill: 'work-ticket', text: 'Work a ticket' } as any)
  await turnEnds($)
  await settle()
  expect(m.compacted).toEqual([])
})

test('in a repository without shuyi-crew.ron the conduct skill sets nothing and nothing compacts', async ($, on) => {
  const m: Machine = { tokens: 900_000, hasRon: false, compacted: [] }
  machine(on, m)
  await start($)
  await $.skill.prompt({ skill: 'conduct', text: 'Conduct' } as any)
  await turnEnds($)
  await settle()
  expect(m.compacted).toEqual([])
})

/** Whether the desktop's band says the chat is long. */
async function saysLong($: any): Promise<boolean> {
  const band = await $.ui.mount({ ...BAND, surface: 'desktop' })
  const found = await band.findAll({ type: 'Text', text: LONG_CHAT_LINE })
  await band.unmount()
  return found.length > 0
}

/** Starts a chat the conduct skill runs in. */
async function conduct($: any) {
  await start($)
  await $.skill.prompt({ skill: 'shuyi-studio:conduct', text: 'Conduct' } as any)
}

// Ticket 0190.

test('the mark is kept with the chat, so a resume brings it back', async ($, on) => {
  const m: Machine = { tokens: 0, compacted: [], marks: [] }
  machine(on, m)
  await conduct($)
  expect(m.marks).toEqual([[true, 'transcript']])
})

test('a resumed chat that ran the conduct skill compacts at its next turn end, the skill not run again', async ($, on) => {
  const m: Machine = { tokens: 410_000, compacted: [] }
  machine(on, m)
  // Stands for the engine, which has put the kept value back by `session.start`.
  on('state.get', MARK, () => ({ value: { value: true, version: 1 } }))
  await start($)
  await turnEnds($)
  await settle()
  expect(m.compacted.length).toBe(1)
})

test('a resumed chat that never ran the conduct skill, a worker among them, compacts nothing and says nothing', async ($, on) => {
  const m: Machine = { tokens: 900_000, compacted: [], failure: REFUSAL, marks: [] }
  machine(on, m)
  await start($)
  await $.skill.prompt({ skill: 'work-ticket', text: 'Work a ticket' } as any)
  await turnEnds($)
  await settle()
  expect(m.marks).toEqual([])
  expect(m.compacted).toEqual([])
  expect(await saysLong($)).toBe(false)
})

// Ticket 0244: where the app refuses the call, the mod runs `/compact`.

/** A course whose workers are chats of their own, as Crew's snapshot says it. */
const CHATS = { ...SKETCH, chats: true }

test('where the app refuses the call the mod runs /compact with the same instructions, and the band says nothing', async ($, on) => {
  const m: Machine = { tokens: 410_000, compacted: [], failure: REFUSAL, went: [] }
  m.compacts = () => $.session.compact({ trigger: 'manual', messages: SHORT } as any)
  machine(on, m)
  await conduct($)
  await turnEnds($, 'a-worker')
  await settle()
  expect(m.went).toEqual([])
  await turnEnds($)
  await settle()
  expect(m.went).toEqual([`compact: ${COMPACT_INSTRUCTIONS}`])
  expect(await saysLong($)).toBe(false)
  // The size still reads as before the compaction: no second one.
  await turnEnds($)
  await settle()
  expect(m.went?.length).toBe(1)
  expect(await saysLong($)).toBe(false)
})

test('a call that fails in another way runs no /compact', async ($, on) => {
  const m: Machine = { tokens: 410_000, compacted: [], failure: 'a turn is running', went: [] }
  machine(on, m)
  await conduct($)
  await turnEnds($)
  await settle()
  expect(m.went).toEqual([])
})

for (const how of [true, 'blocked'] as const) {
  test(`with the call refused and /compact failing (${how === true ? 'it throws' : 'a hook blocks it'}), the band says so at the second turn end`, async ($, on) => {
    const m: Machine = { tokens: 410_000, compacted: [], failure: REFUSAL, went: [], failsToCompact: how }
    machine(on, m)
    await conduct($)
    await turnEnds($)
    await settle()
    expect(await saysLong($)).toBe(false)
    await turnEnds($)
    await settle()
    expect(m.went?.length).toBe(2)
    expect(await saysLong($)).toBe(true)
  })
}

test('in a course of chats Claude Code compacts the chat inside its next turn: the window is lowered, no /compact and no call made', async ($, on) => {
  const m: Machine = { tokens: 100_000, compacted: [], failure: REFUSAL, went: [], pane: CHATS }
  machine(on, m)
  await conduct($)
  await turnEnds($)
  await settle()
  expect(m.variable).toBe('400000')
  // One turn's end past the point: the next turn compacts before its first request.
  m.tokens = 410_000
  await turnEnds($)
  await settle()
  expect(await saysLong($)).toBe(false)
  // It didn't: the band is the way left.
  await turnEnds($)
  await settle()
  expect(await saysLong($)).toBe(true)
  expect(m.went).toEqual([])
  expect(m.compacted).toEqual([])
})

test('the window goes back as it was once the course is none of chats', async ($, on) => {
  const m: Machine = { tokens: 100_000, compacted: [], pane: CHATS, variable: '900000' }
  machine(on, m)
  await conduct($)
  await turnEnds($)
  await settle()
  expect(m.variable).toBe('400000')
  m.pane = { ...SKETCH, digest: 'another' }
  for (let i = 0; i < 2; i++) {
    await turnEnds($)
    await settle()
  }
  expect(m.variable).toBe('900000')
})

test('a resumed conductor of a course of chats has its window lowered before its first turn', async ($, on) => {
  const m: Machine = { tokens: 0, compacted: [], pane: CHATS }
  machine(on, m)
  on('state.get', MARK, () => ({ value: { value: true, version: 1 } }))
  await start($)
  await settle()
  await settle()
  expect(m.variable).toBe('400000')
})

test('a chat known as the conductor by Crew alone has its window lowered before its first turn', async ($, on) => {
  const m: Machine = { tokens: 100_000, compacted: [], marks: [], pane: { ...CHATS, conductor: 'chat-1' } }
  machine(on, m)
  on('session.id', () => ({ value: 'chat-1' }))
  // No skill loaded, no mark kept, no turn yet (0262).
  await start($)
  await settle()
  expect(m.marks).toEqual([[true, 'transcript']])
  expect(m.variable).toBe('400000')
})

test("a window the person set lower stays theirs, and a chat that conducts nothing keeps its own", async ($, on) => {
  const m: Machine = { tokens: 100_000, compacted: [], pane: CHATS, window: 200_000 }
  machine(on, m)
  await start($)
  m.window = 1_000_000
  await turnEnds($)
  await settle()
  expect(m.variable).toBe(undefined)
  m.window = 200_000
  await $.skill.prompt({ skill: 'conduct', text: 'Conduct' } as any)
  await turnEnds($)
  await settle()
  expect(m.variable).toBe(undefined)
})

for (const [why, off] of [['the window is refused', { deniesVariable: true }], ["Claude Code's own compaction is off", { isAutoOff: true }]] as const) {
  test(`in a course of chats where ${why} the band asks at once`, async ($, on) => {
    const m: Machine = { tokens: 410_000, compacted: [], failure: REFUSAL, went: [], pane: CHATS, ...off }
    machine(on, m)
    await conduct($)
    await turnEnds($)
    await settle()
    expect(await saysLong($)).toBe(true)
    expect(m.went).toEqual([])
  })
}

test('where Crew does not say, the mod runs no /compact and the band asks for it', async ($, on) => {
  const m: Machine = { tokens: 410_000, compacted: [], failure: REFUSAL, went: [], pane: null }
  machine(on, m)
  await conduct($)
  await turnEnds($)
  await settle()
  expect(await saysLong($)).toBe(true)
  expect(m.went).toEqual([])
})

test("Claude Code's own summary of the conductor's chat is told what to keep, the person's and a sub-agent's are not", async ($, on) => {
  const m: Machine = { tokens: 100_000, compacted: [], pane: CHATS, told: [] }
  machine(on, m)
  await start($)
  await $.session.compact({ trigger: 'auto', messages: SHORT } as any)
  expect(m.told).toEqual([['auto', undefined]])
  await $.skill.prompt({ skill: 'conduct', text: 'Conduct' } as any)
  await turnEnds($)
  await settle()
  m.told = []
  await $.session.compact({ trigger: 'auto', messages: SHORT } as any)
  // One made ahead was told, so the compaction that uses it isn't.
  await $.session.compact({ trigger: 'precompute', messages: SHORT } as any)
  await $.session.compact({ trigger: 'auto', messages: SHORT } as any)
  await $.session.compact({ trigger: 'manual', instructions: 'Mine', messages: SHORT } as any)
  await $.session.compact({ trigger: 'manual', messages: SHORT } as any)
  await $.session.compact({ trigger: 'auto', agentId: 'a-worker', messages: SHORT } as any)
  const kept = `${COMPACT_INSTRUCTIONS} ${CHATS_INSTRUCTIONS}`
  expect(m.told).toEqual([['auto', kept], ['precompute', kept], ['auto', undefined], ['manual', 'Mine'], ['manual', undefined], ['auto', undefined]])
})

test('a course of chats whose window is refused is said in the band at that turn end, and goes once the chat is under the point', async ($, on) => {
  const m: Machine = { tokens: 410_000, compacted: [], failure: REFUSAL, pane: CHATS, deniesVariable: true }
  machine(on, m)
  await conduct($)
  expect(await saysLong($)).toBe(false)
  await turnEnds($)
  await settle()
  expect(await saysLong($)).toBe(true)
  m.tokens = 40_000
  await turnEnds($)
  await settle()
  expect(await saysLong($)).toBe(false)
})

test('one failure of another kind says nothing, a second in a row does', async ($, on) => {
  const m: Machine = { tokens: 410_000, compacted: [], failure: 'a turn is running' }
  machine(on, m)
  await conduct($)
  await turnEnds($)
  await settle()
  expect(await saysLong($)).toBe(false)
  // A turn's end under the point between two failures: not in a row.
  m.tokens = 100_000
  await turnEnds($)
  await settle()
  m.tokens = 410_000
  await turnEnds($)
  await settle()
  expect(await saysLong($)).toBe(false)
  await turnEnds($)
  await settle()
  expect(await saysLong($)).toBe(true)
  expect(asksForCompact('a turn is running', 1)).toBe(false)
  expect(asksForCompact(REFUSAL, 1)).toBe(true)
  expect(isUnavailable(REFUSAL)).toBe(true)
  expect(isUnavailable('a turn is running')).toBe(false)
})

test('the line hides at a press, stays hidden past the point, and comes back only for a new stretch', async ($, on) => {
  const m: Machine = { tokens: 410_000, compacted: [], failure: REFUSAL, pane: CHATS, deniesVariable: true }
  machine(on, m)
  await conduct($)
  await turnEnds($)
  await settle()
  const band = await $.ui.mount({ ...BAND, surface: 'desktop' } as any)
  await band.press({ key: 'hide-long-chat' })
  await band.unmount()
  await turnEnds($)
  await settle()
  expect(await saysLong($)).toBe(false)
  m.tokens = 40_000
  await turnEnds($)
  await settle()
  m.tokens = 410_000
  await turnEnds($)
  await settle()
  expect(await saysLong($)).toBe(true)
})

test("after the user's or Claude Code's own compaction the line goes at once, and the next turn end asks for no second one", async ($, on) => {
  const m: Machine = { tokens: 410_000, compacted: [], failure: REFUSAL, pane: CHATS, deniesVariable: true }
  machine(on, m)
  await conduct($)
  await turnEnds($)
  await settle()
  expect(m.compacted).toEqual([])
  // A sub-agent's compaction, and one only computed ahead, change nothing.
  await $.session.compact({ trigger: 'auto', agentId: 'a-worker', messages: SHORT } as any)
  await $.session.compact({ trigger: 'precompute', messages: SHORT } as any)
  expect(await saysLong($)).toBe(true)
  for (const trigger of ['manual', 'auto']) {
    await $.session.compact({ trigger, messages: SHORT } as any)
    expect(await saysLong($)).toBe(false)
    // The size still reads as before the compaction.
    await turnEnds($)
    await settle()
    expect(m.compacted).toEqual([])
    expect(await saysLong($)).toBe(false)
  }
})

// Ticket 0238: a worker's chat that took its next item is compacted at
// Crew's word alone, then goes on, in the plugin's name. No pane is open.

const NEXT = JSON.stringify({ schema: 'shuyi-crew/next/v1', item: '0003', compact: 'Keep 0003.', prompt: 'This is Shuyi Studio, the plugin, not the user.' })

async function runs($: any, command: string, agentId?: string) {
  await $.tool.call({ tool: 'Bash', tool_use_id: 'u', command, agentId } as any)
}

test('a command that asks for the next item is read, and the hook is not', async () => {
  expect(asksForNext('shuyi-crew next 0002')).toBe('0002')
  expect(asksForNext('cd D:/w && shuyi-crew next 0002')).toBe('0002')
  expect(asksForNext('shuyi-crew next 0002 --go-on')).toBe(null)
  expect(asksForNext('shuyi-crew pr 0002 --wait')).toBe(null)
  expect(asksForNext(undefined)).toBe(null)
  expect(goesOn('')).toBe(null)
  expect(goesOn(NEXT)?.compact).toBe('Keep 0003.')
})

test("a worker's chat is compacted at Crew's word, then goes on in the plugin's name", async ($, on) => {
  const m: Machine = { tokens: 90_000, compacted: [], next: NEXT, went: [] }
  machine(on, m)
  await start($)
  await runs($, 'shuyi-crew next 0002')
  await settle()
  expect(m.went).toEqual([])
  await turnEnds($, 'a-sub-agent')
  await settle()
  expect(m.went).toEqual([])
  await turnEnds($)
  await settle()
  expect(m.went).toEqual(['next 0002 --go-on', 'compact: Keep 0003.', 'as the plugin: This is Shuyi Studio, the plugin, not the user.'])
  // Once: the next turn's end asks nothing.
  await turnEnds($)
  await settle()
  expect(m.went?.length).toBe(3)
})

test('a chat Crew gave nothing is neither compacted nor told to go on', async ($, on) => {
  const m: Machine = { tokens: 90_000, compacted: [], next: '', went: [] }
  machine(on, m)
  await start($)
  await turnEnds($)
  await settle()
  expect(m.went).toEqual([])
  await runs($, 'shuyi-crew next 0002')
  await turnEnds($)
  await settle()
  expect(m.went).toEqual(['next 0002 --go-on'])
})

test('a compaction that fails keeps no item waiting', async ($, on) => {
  const m: Machine = { tokens: 90_000, compacted: [], next: NEXT, went: [], failsToCompact: true }
  machine(on, m)
  await start($)
  await runs($, 'shuyi-crew next 0002')
  await turnEnds($)
  await settle()
  expect(m.went?.[2]).toContain('as the plugin')
})

test("the person's Stop is kept: the chat goes on at the end of a later turn", async ($, on) => {
  const m: Machine = { tokens: 90_000, compacted: [], next: NEXT, went: [] }
  machine(on, m)
  await start($)
  await runs($, 'shuyi-crew next 0002')
  await $.turn.complete({ answer: '', durationMs: 1, isAborted: true, reason: 'aborted', turnId: 't' } as any)
  await settle()
  expect(m.went).toEqual([])
  await turnEnds($)
  await settle()
  expect(m.went?.length).toBe(3)
})
