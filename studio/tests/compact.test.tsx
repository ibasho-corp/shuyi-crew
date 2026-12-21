import { expect, test } from 'claude-code/testing'

import { CONDUCTOR_COMPACT_TOKENS, compactsNow, isConductSkill } from '../hooks/compact'
import { SKETCH } from './fixtures'

// Ticket 0122: the conductor's chat compacts at 400K tokens, and nothing
// a worker or a sub-agent runs is ever compacted by the mod.

const ROOT = 'D:/game'

type Machine = {
  /** The context the session's last response was answered over, in tokens. */
  tokens: number
  /** Whether the repository holds a shuyi-crew.ron. */
  hasRon?: boolean
  /** Each compaction the mod asked for, with its instructions. */
  compacted: (string | undefined)[]
}

/** Stands for the engine and the machine beneath the mod. */
function machine(on: any, m: Machine) {
  on('session.start', (_: unknown, e: { cwd: string }) => ({ cwd: e.cwd }))
  on('command.register', () => ({ value: { command: 'studio' } }))
  on('agent.list', () => ({ value: [] }))
  on('tool.list', () => ({ value: [] }))
  on('clock.every', () => ({ value: {} }))
  on('clock.sleep', () => ({ value: undefined }))
  on('session.usage', () => ({ value: { startedAt: 0, context: { tokens: m.tokens, window: 1_000_000 }, rateLimits: [] } }))
  on('session.compact', (_: unknown, e: { instructions?: string }) => {
    m.compacted.push(e.instructions)
    return { skip: 'the test only records the call' }
  })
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
    if (args[0] === 'status') return { value: { exitCode: 0, stdout: JSON.stringify(SKETCH), stderr: '' } }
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
