import { expect, test } from 'claude-code/testing'

import { SVG_LIMIT, chipSvg, chipWords, chips, legendItems, mapAlt, mapSvg, nextBarSvg, sliderSvg } from '../hooks/map'
import { LEVELS, capLine, crewVersion, isOlder, levelIndex, parseSnapshot, threadLabel } from '../hooks/model'
import { LARGEST, LEAKY, NO_GOAL, SKETCH } from './fixtures'
import { leak, leaks, svgWords } from './plain'

test('the map at the largest board stays under one Svg\'s limit', async () => {
  const source = mapSvg(LARGEST)
  expect(source.length).toBeLessThan(SVG_LIMIT)
  for (const emote of ['chibi-em-needs', 'chibi-em-wait', 'chibi-em-snag', 'chibi-em-landed', 'chibi-em-talk']) {
    expect(source.includes(`href="#${emote}"`)).toBe(true)
    expect(legendItems(LARGEST).some(item => item.source.includes(`href="#${emote}"`))).toBe(true)
  }
  expect(legendItems(SKETCH).map(item => item.alt)).toEqual([
    '3 at work', '1 needs you', '1 waiting', '1 snag', '3 landed', '4 queued', 'talking',
  ])
})

test('the map draws one ring segment per piece, a room per group, a thread per pair', async () => {
  const source = mapSvg(SKETCH)
  expect(source.match(/stroke-width="6" stroke-dasharray/g)?.length).toBe(SKETCH.runs.length)
  for (const name of ['Lighting', 'Shadows', 'Materials', 'Tests']) {
    expect(source.includes(`>${name}</text>`)).toBe(true)
  }
  expect(source.match(/class="th"/g)?.length).toBe(1)
  expect(svgWords(source)).toContain('3/13')
  expect(mapSvg(NO_GOAL).match(/class="th"/g)).toBe(null)
})

test('no word the drawings show leaks an id, a branch, a path or a hold code', async () => {
  for (const board of [SKETCH, LARGEST, NO_GOAL]) {
    const words = [
      ...svgWords(mapSvg(board)),
      ...svgWords(nextBarSvg(board)),
      ...chips(board).map(({ group }) => chipWords(group)),
      ...LEVELS.flatMap((_, i) => svgWords(sliderSvg(i))),
      mapAlt(board),
      ...legendItems(board).flatMap(item => svgWords(item.source)),
    ]
    expect(leaks(words)).toEqual([])
  }
})

test('the guard fails a board that would leak', async () => {
  const words = [...svgWords(mapSvg(LEAKY)), ...chips(LEAKY).map(({ group }) => chipWords(group)), LEAKY.goal ?? '']
  expect(leaks(words).length).toBeGreaterThan(0)
  expect(leak('Finish 0046')).not.toBe(null)
  expect(leak('on t0046-shuyi-studio')).not.toBe(null)
  expect(leak('Edit src/registry.rs')).not.toBe(null)
  expect(leak('reply E212')).not.toBe(null)
  expect(leak('blocked: waits')).not.toBe(null)
  expect(leak('no-footprint')).not.toBe(null)
  expect(leak('after your answer')).toBe(null)
  expect(leak('A question needs you')).toBe(null)
})

test('the cap says the usage window when it binds, and the count otherwise', async () => {
  expect(capLine(SKETCH.cap)).toBe('Automatic, up to 10 at once')
  expect(capLine(LARGEST.cap)).toBe('Up to 3 at once while most of this five-hour window is used')
  expect(capLine(null)).toBe(null)
})

test('the level names its stop, and none until one is set', async () => {
  expect(levelIndex('director')).toBe(2)
  expect(levelIndex(null)).toBe(-1)
  expect(levelIndex('something else')).toBe(-1)
})

test('a snapshot is read, an unchanged answer kept, anything else refused', async () => {
  expect(parseSnapshot(JSON.stringify(SKETCH))).toEqual(SKETCH)
  expect(parseSnapshot(`{"unchanged":"sha256:${'0'.repeat(64)}"}`)).toBe('unchanged')
  expect(parseSnapshot('not json')).toBe(null)
  expect(parseSnapshot('{"schema":"other/v9","runs":[],"groups":[]}')).toBe(null)
})

test('the band names a plugin older than its shuyi-crew', async () => {
  expect(crewVersion('shuyi-crew 0.3.0\n')).toBe('0.3.0')
  expect(isOlder('0.2.0', '0.3.0')).toBe(true)
  expect(isOlder('0.3.0', '0.3.0')).toBe(false)
  expect(isOlder('0.10.0', '0.9.1')).toBe(false)
})

test('up next: a chip only for a group with work to come, and a bar that stretches', async () => {
  expect(chips(SKETCH).map(({ group }) => chipWords(group))).toEqual([
    'Lighting · 1 next',
    'Shadows · 3 next · after your answer',
    'Tests · 1 next · after your answer',
  ])
  const bar = nextBarSvg(SKETCH)
  expect(bar).toContain('width="100%" height="8"')
  expect(bar.includes('viewBox')).toBe(false)
  expect(sliderSvg(2)).toContain('width="100%" height="20"')
  const chip = chipSvg(SKETCH.groups[1]!, 1)
  expect(chip.source).toContain('textLength=')
  expect(chip.width).toBeLessThan(240)
})

test('an emote never covers its room\'s name', async () => {
  // The sketch's Tests room: its one worker has a snag, whose cloud would rise into the name row.
  const source = mapSvg(SKETCH)
  const room = /<text x="([\d.]+)" y="([\d.]+)"[^>]*>Tests<\/text>/.exec(source)
  const cloud = /<use class="chibi-drift" href="#chibi-em-snag" x="([\d.]+)" y="([\d.]+)"/.exec(source)
  expect(room).not.toBe(null)
  expect(cloud).not.toBe(null)
  const [nameX, nameY] = [Number(room![1]), Number(room![2])]
  const [cloudX, cloudY] = [Number(cloud![1]), Number(cloud![2])]
  expect(cloudY >= nameY + 4 || cloudX > nameX + 30).toBe(true)
})

test('a thread button says who talks and what a press does', async () => {
  const [a, b] = [SKETCH.runs[3], SKETCH.runs[2]]
  expect(threadLabel(a, b)).toBe("Shadows is talking with Lighting: ask the chat to open Lighting's session")
})
