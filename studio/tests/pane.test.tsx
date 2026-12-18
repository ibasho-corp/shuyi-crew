import { expect, test } from 'claude-code/testing'

import { LARGEST, MINE, NO_GOAL, SKETCH } from './fixtures'
import { leaks, strings } from './plain'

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
  /** The snapshot status answers. */
  board?: unknown
  /** Every command the mod ran. */
  ran: string[][]
  /** Every prompt the mod submitted. */
  said: { text: string; asUser?: boolean }[]
}

/** Stands for the engine and the machine beneath the mod. */
function machine(on: any, m: Machine) {
  on('session.start', (_: unknown, e: { cwd: string }) => ({ cwd: e.cwd }))
  on('command.register', () => ({ value: { command: 'studio' } }))
  on('ui.open', () => ({ value: { isPlaced: true } }))
  on('ui.toast', () => ({ value: undefined }))
  on('clock.every', () => ({ value: {} }))
  on('session.usage', () => ({ value: {} }))
  on('fs.read', () => ({ value: '{"version":"0.2.0"}' }))
  on('fs.stat', (_: unknown, e: { path: string }) => {
    // The engine resolves the path for this system (on Linux, `D:/game` is a
    // relative folder), so the stub matches its end.
    if (m.hasRon !== false && e.path.replace(/\\/g, "/").endsWith("/game/shuyi-crew.ron")) {
      return { value: { kind: 'file', size: 10, mtimeMs: 0, isLink: false } }
    }
    throw new Error('fs.stat failed: ENOENT')
  })
  on('prompt.submit', (_: unknown, e: { text: string; origin?: { asUser?: boolean } }) => {
    m.said.push({ text: e.text, asUser: e.origin?.asUser })
    return { text: e.text }
  })
  on('process.run', (_: unknown, e: { argv: string[] }) => {
    m.ran.push([...e.argv])
    const [cmd, ...args] = e.argv
    if (cmd === 'git') return { value: { exitCode: 0, stdout: `${ROOT}\n`, stderr: '' } }
    if (m.canRun === false) throw new Error("failed to start: ENOENT: Command 'shuyi-crew' not found")
    if (args[0] === '--version') return { value: { exitCode: 0, stdout: 'shuyi-crew 0.2.0\n', stderr: '' } }
    if (args[0] === 'status') return { value: { exitCode: 0, stdout: JSON.stringify(m.board ?? SKETCH), stderr: '' } }
    if (args[0] === 'claim') {
      const answer = { ok: false, unknown: false, last_fetch_secs: 4, refused: [], agent: 'refused', user: 'Shadows is waiting for lighting to finish the shared shader. Nothing for you to do.' }
      return { value: { exitCode: 1, stdout: JSON.stringify(answer), stderr: '' } }
    }
    return { value: { exitCode: 0, stdout: '', stderr: '' } }
  })
}

async function start($: any) {
  await $.session.start({ cwd: `${ROOT}/src`, surface: 'desktop', isInteractive: true })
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

test('the pane draws the goal, the map, up next and the level on desktop and VS Code', async ($, on) => {
  const m: Machine = { board: SKETCH, ran: [], said: [] }
  machine(on, m)
  await start($)
  for (const surface of ['desktop', 'vscode'] as const) {
    const ui = await $.ui.mount({ ...PANE, surface } as any)
    expect((await ui.find({ type: 'Text', text: /^3D rendering$/ }))?.text).toBe('3D rendering')
    expect((await ui.find({ type: 'Text', text: /Automatic/ }))?.text).toBe('Automatic, up to 10 at once')
    const svgs = await ui.findAll({ type: 'Svg' })
    expect(svgs.length).toBeGreaterThan(2)
    expect(svgs[0]?.props.isInteractive).toBe(true)
    expect((await ui.find({ type: 'Text', text: /feel and direction/ }))?.text).toBe('I ask only about feel and direction.')
    expect(await ui.find({ type: 'Button', key: 'level-director' })).not.toBe(undefined)
    expect(await ui.find({ type: 'Button', key: 'thread-0' })).toBe(undefined)
    expect(leaks(strings(await ui.drawn()))).toEqual([])
    await ui.unmount()
  }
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

test('a level press puts the person\'s words in the chat and runs nothing', async ($, on) => {
  const m: Machine = { board: NO_GOAL, ran: [], said: [] }
  machine(on, m)
  await start($)
  const ui = await $.ui.mount({ ...PANE, surface: 'desktop' } as any)
  expect((await ui.find({ type: 'Text', text: /No level is set yet/ }))?.text).toBeDefined()
  expect(await ui.find({ type: 'Text', text: /Today's goal/ })).toBe(undefined)
  const before = m.ran.length
  await ui.press({ key: 'level-designer' })
  expect(m.said).toEqual([{ text: 'Set the level to Designer.', asUser: true }])
  expect(m.ran.slice(before).filter(argv => argv[0] === 'shuyi-crew' && argv[1] !== 'status' && argv[1] !== 'usage')).toEqual([])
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

test('the map takes the pane\'s width; the bar and the slider stretch; the chips keep their own small size and wrap', async ($, on) => {
  const m: Machine = { board: SKETCH, ran: [], said: [] }
  machine(on, m)
  await start($)
  const ui = await $.ui.mount({ ...PANE, surface: 'desktop' } as any)
  const svgs = await ui.findAll({ type: 'Svg' })
  expect(svgs[0]?.props.width).toBe(60 * 7.5)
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
