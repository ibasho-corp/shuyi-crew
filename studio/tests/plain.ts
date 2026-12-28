// The string guard: no string the pane draws holds an item id, a branch,
// a file path or a hold code. It is the test's copy of the CLI's
// `plain::check` patterns (crates/shuyi-crew-plan/src/plain.rs), which
// every snapshot string passes before it reaches the pane; here it is
// held over everything the pane draws, the mod's own words included.

/** The hold codes, as `plan --json` words them. */
const CODES = [
  'blocked',
  'exclusive',
  'lift',
  'score',
  'cap',
  'question',
  'discovered',
  'cycle',
  'problem',
  'no-footprint',
  'human',
  'hands-off',
  'parked',
  'failed',
  'off-course',
  'follow-up-depth',
]

/** A file's extensions a word ending in reads as a path (plain.rs). */
const EXTENSIONS = [
  'rs', 'md', 'ron', 'json', 'jsonl', 'toml', 'yml', 'yaml', 'txt', 'lock', 'png', 'jpg', 'jpeg',
  'gif', 'svg', 'wav', 'ogg', 'mp3', 'mp4', 'glb', 'gltf', 'wgsl', 'html', 'css', 'js', 'ts',
  'py', 'sh', 'ps1', 'cfg', 'ini', 'csv', 'log', 'patch',
]

/** Why `text` isn't plain, or null when it is. */
export function leak(text: string): string | null {
  if (/\d{4}/.test(text)) return `an id (four digits): ${text}`
  if (/[a-z]+#\d+/i.test(text)) return `an id (project#number): ${text}`
  if (/\b[ER]\d+\b/.test(text)) return `an event or read id: ${text}`
  if (/refs\//.test(text)) return `a ref: ${text}`
  // The hub's count, "3/13", is a fraction, not a path.
  if (/[\\/]/.test(text.replace(/\b\d+\/\d+\b/g, ''))) return `a path: ${text}`
  if (/(^|\s)\.[A-Za-z]/.test(text)) return `a dot-file: ${text}`
  const ext = new RegExp(`\\w\\.(${EXTENSIONS.join('|')})\\b`, 'i')
  if (ext.test(text)) return `a file: ${text}`
  for (const code of CODES) {
    if (code.includes('-') && new RegExp(`\\b${code}\\b`, 'i').test(text)) return `a hold code: ${text}`
    const asCode = new RegExp(`(^${code}$)|(\`${code}\`)|(\\[${code}\\])|(\\b${code}:)|(code: ?${code}\\b)`, 'i')
    if (asCode.test(text.trim())) return `a hold code: ${text}`
  }
  return null
}

/** Every string in a drawn tree: texts, labels, alts, and the words inside each Svg. */
export function strings(node: unknown): string[] {
  const out: string[] = []
  const walk = (value: unknown): void => {
    if (typeof value === 'string') {
      out.push(value)
      return
    }
    if (Array.isArray(value)) {
      value.forEach(walk)
      return
    }
    if (typeof value !== 'object' || value === null) return
    const element = value as { props?: Record<string, unknown>; children?: unknown[] }
    const props = element.props ?? {}
    for (const name of ['label', 'alt', 'title']) {
      if (typeof props[name] === 'string') out.push(props[name] as string)
    }
    if (typeof props.source === 'string') out.push(...svgWords(props.source))
    walk(props.children)
    walk(element.children)
  }
  walk(node)
  return out.filter(s => s.trim() !== '')
}

/** The words an SVG document shows: its texts and its titles. */
export function svgWords(source: string): string[] {
  const words: string[] = []
  for (const found of source.matchAll(/<(text|title|tspan)\b[^>]*>([^<]*)</g)) {
    if (found[2] !== undefined) words.push(unescape(found[2]))
  }
  return words
}

function unescape(text: string): string {
  return text.replace(/&lt;/g, '<').replace(/&gt;/g, '>').replace(/&quot;/g, '"').replace(/&amp;/g, '&')
}

/** Every leak in `texts`. */
export function leaks(texts: readonly string[]): string[] {
  return texts.map(leak).filter((why): why is string => why !== null)
}
