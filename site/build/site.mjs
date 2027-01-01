// node site/build/site.mjs: makes everything in site/art and site/music from the drawings and the program.
// The page itself is site/index.html. When a drawing, a name, a hint or a tune changes, run it again, and that's all.
//
// - Only what's marked `approved` in docs/clankemon/reviews.json is shown or counted.
// - Who's shown is in STARTERS, PAIR, CAST, DREAM, LOOKS, WALL and MIXED below, by id. The page takes all names from here.
// - The page loads in parts: core.js has the numbers, the names and the first starter, and each other part is a
//   file of its own that the page adds when it's needed. Everything made here has a hash of its content in its
//   name, so it can be cached for a year, and the name of core.js is written into site/index.html.
// - Of a starter, the page shows the baby, and in its card at the end also the grown-up. Its last form is only ever a
//   black shape, and no child of two starters is shown. Everything else stops this with an error. The last forms of
//   others are only shown if they're in REVEALED.
// - A black shape is black in its file too: black() takes out every color and gradient, so nobody finds the drawing
//   in the page's source.
// - art.js has the drawings that move, as text, so that the page also works when it's opened as a file.
//   Each is one SVG with several movements, and the page chooses with data-move on it.
// - The numbers on the page are rounded down, so that it can say "more than".
// - The tunes are copied from crates/clankemon/music, and their moments are read from music.rs and together.rs,
//   so that the clips on the page follow the same clock as the scenes in the program.
// - Everybody who can be clicked has its chirp, as a small .wav in site/music. `clankemon-tools sounds make` makes them
//   from the recipes each time, so nobody has to run `just cries` before.
// - The eggs come from the example `eggs` of clankemon-art. If it's built already, that's used, and cargo isn't started.
//   EGGS=/path/to/eggs names another one.
import { execFileSync } from 'node:child_process'
import { createRequire } from 'node:module'
import crypto from 'node:crypto'
import fs from 'node:fs'
import os from 'node:os'
import path from 'node:path'
if (!process.env.PLAYWRIGHT) {
  console.error('This needs Playwright. Run: npm install playwright && npx playwright install chromium-headless-shell')
  console.error('Then say where it is, with the whole path: PLAYWRIGHT="$PWD/node_modules/playwright" node ...')
  process.exit(1)
}
const from = `${process.env.PLAYWRIGHT}/`
const { chromium } = createRequire(from)('playwright-core')
const exe = fs.globSync(`${process.env.HOME}/.cache/ms-playwright/chromium_headless_shell-*/*/chrome-headless-shell`).at(-1)
const root = path.join(import.meta.dirname, '../..')
const art = `${root}/docs/clankemon/art`
const final = `${root}/site/art`
// Everything is made here first, so that the page keeps its pictures if something goes wrong.
const out = fs.mkdtempSync(path.join(os.tmpdir(), 'clankemon-site-'))
process.on('exit', () => fs.rmSync(out, { recursive: true, force: true }))

// The three that you can choose from at the top. Only their eggs and their babies are shown.
const STARTERS = ['tugg', 'purrrl', 'clay']
// The four at the top of the page, each as a baby from its own egg. Which one is first is random at each visit.
const TOP = ['pompaw', 'roofus', 'mycel', 'starch']
// The two that have a child on the page, from left to right. Their child, its egg and all texts about them follow.
const PAIR = ['coily', 'patchypus']
// Who else plays in the clips. None of them is a starter.
// - `watches` stands on the taskbar, grown up, while the agent works.
// - `grows` goes from baby to grown-up, and next to it all three forms are shown. `colors` are for its pillar of light.
// - `right` are those whose grown-up form looks to the right in its drawing. All others look to the left.
const CAST = {
  watches: 'ace',
  grows: { id: 'moppup', colors: ['#e8a9b0', '#fff8ec'] },
  right: ['coily'],
}
// Whose dream comes true on the page, in its last form.
const DREAM = 'pangmoo'
// One creature in several looks, as the program's own example `looks` draws them: `-` is as it usually is, `rare`
// is in rare colors, and everything else is the id of a rare trait that exists already.
const LOOKS = { id: 'shufflet', form: 'grown', looks: ['-', 'starry', 'ghost-costume', 'crafty', 'cool'] }
// The kinds of work that the top of the page names, and the short word for each.
const WORK = { Bugs: 'bug hunts', 'Porting and migrations': 'migrations', 'Code review': 'code reviews', 'Releases and deployments': 'releases' }
// Which of the sixteen mixed eggs of `eggs mix` the pair gets.
const MIXED = 2
// The tune for the dark. The program turns through all of its tunes, and the page always plays this one.
const TUNE = 'sax-1'
// The black shapes. Each lights up with its egg and its first hint, which gives away the least. 56 of them and the wide
// tile that counts the others fill five rows of twelve, six of ten, or on a phone eight of seven with the tile below.
const WALL = [
  'antic', 'cindra', 'spiffy', 'krakka', 'cent', 'brumo', 'chime', 'ava', 'gigg', 'grin', 'clatter', 'drizz',
  'corny', 'cubby', 'ferro', 'kiteling', 'kiln', 'kiwee', 'curl', 'twist', 'tune', 'fulgo', 'earl', 'jabbit',
  'jib', 'thredd', 'moli', 'axel', 'stomp', 'clamp', 'haz', 'gala', 'neigh', 'posey', 'razz', 'nod',
  'pando', 'hermie', 'revel', 'merri', 'swirl', 'swoon', 'shramp', 'cawn', 'hart', 'tint', 'sigh', 'lulla',
  'zigg', 'toot', 'murk', 'nom', 'pollo', 'zar', 'riff', 'brravo',
]
const child = (a, b) => [a, b].sort().join('+')
const safe = (id) => id.replace('+', '_')
// The drawings that move on the page, and which movements each needs.
const kid = child(...PAIR)
const SHOWN = {
  [`${CAST.watches}-grown`]: ['idle', 'working', 'needs-you', 'celebrating', 'stuck', 'sleeping'],
  [`${CAST.grows.id}-baby`]: ['idle'],
  [`${CAST.grows.id}-grown`]: ['idle', 'celebrating'],
  [`${CAST.grows.id}-last`]: ['idle', 'celebrating'],
  [`${DREAM}-last`]: ['idle', 'celebrating'],
  [`${PAIR[0]}-grown`]: ['idle', 'celebrating'],
  [`${PAIR[1]}-grown`]: ['idle', 'celebrating'],
}
// Nothing may give away what a starter becomes in the end, or what two of them have together.
const REVEALED = [`${CAST.grows.id}-last`, `${DREAM}-last`]
const spoils = (id) => id.split('+').some((part) => STARTERS.includes(part))
for (const name of Object.keys(SHOWN)) if (spoils(name.slice(0, name.lastIndexOf('-')))) throw new Error(`${name} would spoil a starter`)
// The starters: their babies everywhere, and where they open up at the end, the grown-up in color and the last form
// as a black shape that moves (BLACK). Nobody else gets in here.
const BLACK = []
for (const id of TOP) SHOWN[`${id}-baby`] = ['idle', 'celebrating']
for (const id of STARTERS) {
  SHOWN[`${id}-baby`] = ['idle', 'celebrating']
  SHOWN[`${id}-grown`] = ['idle', 'celebrating']
  SHOWN[`${id}-last`] = ['idle', 'celebrating']
  BLACK.push(`${id}-last`)
}
for (const name of Object.keys(SHOWN)) {
  const at = name.lastIndexOf('-'), id = name.slice(0, at), form = name.slice(at + 1)
  if (id.includes('+') && spoils(id)) throw new Error(`${name} is a child of a starter`)
  if (form === 'last' && !BLACK.includes(name) && !REVEALED.includes(name)) throw new Error(`${name} is a last form, and would be shown in color`)
}
for (const id of [...WALL, CAST.watches, CAST.grows.id, ...PAIR, kid, DREAM, LOOKS.id]) if (spoils(id)) throw new Error(`${id} would spoil a starter`)
for (const id of WALL) if (id === LOOKS.id || Object.keys(SHOWN).some((name) => name.startsWith(`${id}-`))) throw new Error(`${id} is a black shape, and would be shown in color`)

const read = (id, file) => fs.readFileSync(`${art}/${id}/${file}`, 'utf8')
// One drawing with several movements. Its ids start with its own name, because the page has several drawings in it.
const large = (id, form, moves) => {
  const own = `${id.replace('+', '_')}-${form}-`
  const svg = read(id, `${form}.svg`).replace(/\bid="/g, `id="${own}`).replaceAll('url(#', `url(#${own}`).replaceAll('href="#', `href="#${own}`)
  // The points that parts turn around stay the same in all movements, so that one can go over into the other.
  const points = {}
  const css = moves.map((move) => read(id, `${form}-${move}.css`)
    .replace(/(\d)\.0+(?!\d)/g, '$1')
    .replace(/@keyframes\s+/g, `$&${own}`)
    .replace(/animation:\s*/g, `$&${own}`)
    .replace(/(^|\})\s*#([\w-]+)\s*\{(?:transform-origin:([^;}]*);)?/g, (_, before, part, point) => {
      const other = point && (points[part] ??= point) !== point
      return `${before}[data-move=${move}] #${own}${part}{${other ? `transform-origin:${point};` : ''}`
    }))
  const fixed = Object.entries(points).map(([part, point]) => `#${own}${part}{transform-origin:${point}}`)
  return svg.replace('<svg ', '<svg data-move="idle" preserveAspectRatio="xMidYMax" ').replace('</svg>', `<style>${[...fixed, ...css].join('')}</style></svg>`)
}

const reviews = JSON.parse(fs.readFileSync(`${root}/docs/clankemon/reviews.json`, 'utf8'))
const approved = (id) => reviews[id]?.state === 'approved'
const work = [...fs.readFileSync(`${root}/crates/clankemon-core/data/categories.toml`, 'utf8').matchAll(/^name = "(.*)"/gm)].map((m) => m[1])

// The eggs.
// The program's own examples draw the eggs and the looks. One that's built already is used, and cargo isn't started.
const common = path.join(execFileSync('git', ['rev-parse', '--path-format=absolute', '--git-common-dir'], { cwd: root, encoding: 'utf8' }).trim(), '..')
const tool = (name) => {
  const built = [process.env[name.toUpperCase()], `${root}/target/release/examples/${name}`, `${common}/target/release/examples/${name}`].find((file) => file && fs.existsSync(file))
  return (...args) => built ? execFileSync(built, args, { cwd: root, stdio: ['ignore', 'pipe', 'ignore'] }) : execFileSync('cargo', ['run', '-q', '--release', '-p', 'clankemon-art', '--example', name, '--', ...args], { cwd: root })
}
const eggTool = tool('eggs')
const sheet = (...args) => {
  const file = path.join(out, 'sheet.svg')
  eggTool(file, ...args)
  const eggs = [...fs.readFileSync(file, 'utf8').matchAll(/href="data:image\/svg\+xml,([^"]*)"/g)].map((m) => decodeURIComponent(m[1]))
  fs.rmSync(file)
  return eggs
}
const json = path.join(out, 'eggs.json')
eggTool(json, 'json')
const eggs = JSON.parse(fs.readFileSync(json, 'utf8'))
fs.rmSync(json)

const about = (id) => {
  const toml = read(id, 'about.toml')
  const text = (key) => toml.match(new RegExp(`^${key} = "(.*)"`, 'm'))?.[1]
  return { name: text("name"), what: text("what"), place: text('place')?.replace(/, the rare one$/, ''), hints: JSON.parse(toml.match(/^hints = (\[.*\])/m)?.[1] ?? '[]'), order: Number(toml.match(/^order = (\d+)/m)?.[1] ?? 1e9) }
}
// Those without an egg can't be found in the program yet, so they aren't counted.
const kinds = [], children = []
for (const id of fs.readdirSync(art)) {
  if (!approved(id) || !fs.existsSync(`${art}/${id}/grown-idle.css`)) continue
  if (id.includes('+')) children.push(id)
  else if (eggs[id]) kinds.push({ id, ...about(id) })
}
kinds.sort((a, b) => a.order - b.order)

const mine = new Set([...STARTERS, ...TOP, CAST.watches, CAST.grows.id, ...PAIR, kid, DREAM, LOOKS.id, ...WALL])
// A starter with a new drawing that waits for a verdict (`again`) stays in the picker, because there are always
// three. That goes for nobody else, and this says so each time.
for (const id of mine) {
  if (approved(id)) continue
  if (!STARTERS.includes(id) || reviews[id]?.state !== 'again') throw new Error(`${id} is on the page, but it isn't approved`)
  console.warn(`${id} is a starter, so its baby is on the page, but its drawing isn't approved yet`)
}

fs.copyFileSync(`${root}/crates/clankemon/icon/icon.svg`, `${out}/icon.svg`)
// The tab of a browser is 16 pixels, and that size has a drawing of its own. `clankemon-tools pictures icon` makes these.
for (const size of [16, 32, 192]) fs.copyFileSync(`${root}/crates/clankemon/icon/favicon-${size}.png`, `${out}/favicon-${size}.png`)
const rust = (file) => fs.readFileSync(`${root}/crates/clankemon/src/${file}`, 'utf8')
const numbers = (text) => {
  const all = {}
  for (const [, key, a, b] of text.matchAll(/(\w+): (?:Some\()?\((-?[\d.]+), (-?[\d.]+)\)/g)) all[key] = [Number(a), Number(b)]
  for (const [, key, list] of text.matchAll(/(\w+): \[([\d., ]+)\]/g)) all[key] = list.split(',').map(Number)
  for (const [, key, value] of text.matchAll(/(\w+): (-?[\d.]+),/g)) all[key] = Number(value)
  all.file = text.match(/file!\("([^"]+)"\)/)?.[1]
  return all
}
const constants = (text) => Object.fromEntries([...text.matchAll(/const (\w+): f32 = (-?[\d.]+);/g)].map(([, key, value]) => [key, Number(value)]))
// Everything that's made here gets a hash of its content into its name, and goes into art/h.
fs.mkdirSync(`${out}/h`)
const keep = (name, content) => {
  const at = name.lastIndexOf('.'), hash = crypto.createHash('sha256').update(content).digest('hex').slice(0, 10)
  const file = `h/${name.slice(0, at)}.${hash}${name.slice(at)}`
  fs.writeFileSync(`${out}/${file}`, content)
  return `art/${file}`
}
// Smaller drawings: a tenth of a unit is far less than a pixel at the sizes on the page.
const slim = (svg) => svg
  .replace(/\s(d|points)=(["'])([^"']*)\2/g, (_, name, quote, value) => ` ${name}=${quote}${value.replace(/-?\d*\.\d+/g, (n) => String(Math.round(Number(n) * 10) / 10)).replace(/\s+/g, ' ').trim()}${quote}`)
  .replace(/<!--[\s\S]*?-->/g, '').replace(/>\s+</g, '><').replace(/\s+\/>/g, '/>')

// The egg that hatches plays once. Its ids get a name of their own too.
const hatching = {}
for (const id of TOP) {
  hatching[id] = slim(sheet('hatch', id)[0]
    .replace(/ -[\d.]+s infinite paused/g, ' 1 both')
    .replace(/\bid='/g, "id='egg-").replaceAll('url(#', 'url(#egg-').replaceAll("href='#", "href='#egg-")
    .replace(/([>}])#([\w-]+)\{/g, '$1#egg-$2{'))
}
// Only a black shape is left: no colors, no gradients, nothing see-through, and no light or shadow that a filter
// makes. The shapes and what moves them stay. It stops if a color is left.
const black = (svg) => {
  const out = svg
    .replace(/<(linearGradient|radialGradient|pattern|filter)\b[\s\S]*?<\/\1>/g, '')
    .replace(/\s(?:fill|stroke)-opacity=(["'])[^"']*\1|\sopacity=(["'])[^"']*\2|\sfilter=(["'])[^"']*\3|\sstop-color=(["'])[^"']*\4/g, '')
    .replace(/\s(fill|stroke)=(["'])(?!none\b)[^"']*\2/g, ' $1="#000"')
    .replace(/\b(fill|stroke)\s*:\s*(?!none\b)[^;"'}]+/g, '$1:#000')
  const left = out.replace(/url\(#[^)]*\)/g, '').match(/#(?!000\b)[0-9a-fA-F]{3,8}\b|rgba?\(|hsla?\(/)
  if (left) throw new Error(`a black shape still has the color ${left[0]}`)
  return out
}
// The names of its three forms. A baby without a name of its own has the same one as the grown-up here.
const named = (id) => {
  const text = (key) => read(id, 'about.toml').match(new RegExp(`^${key} = "(.*)"`, 'm'))?.[1]
  return [text('baby_name') ?? text('name'), text('name'), text('last_name')]
}
// The first number of each kind is its baby's. The next one is the grown-up's, and the one after that the last form's.
const numbering = Object.fromEntries([...fs.readFileSync(`${root}/crates/clankemon-core/data/numbers.toml`, 'utf8').matchAll(/^"([^"]+)" = (\d+)/gm)].map(([, id, n]) => [id, Number(n)]))
// The two colors that a drawing has the most of, without the dark outlines and the whites.
const colorsOf = (id) => {
  const many = {}
  for (const [, hex] of read(id, 'grown.svg').matchAll(/(?:fill|stop-color)="(#[0-9a-fA-F]{6})"/g)) many[hex.toLowerCase()] = (many[hex.toLowerCase()] ?? 0) + 1
  const hsl = (hex) => { const [r, g, b] = [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16) / 255), max = Math.max(r, g, b), min = Math.min(r, g, b), d = max - min; const h = !d ? 0 : max === r ? ((g - b) / d + 6) % 6 : max === g ? (b - r) / d + 2 : (r - g) / d + 4; return [h * 60, max ? d / max : 0, (max + min) / 2] }
  const good = Object.entries(many).map(([hex, n]) => ({ hex, n, hsl: hsl(hex) })).filter((c) => c.hsl[2] > 0.3 && c.hsl[2] < 0.85).sort((a, b) => b.n * (0.3 + b.hsl[1]) - a.n * (0.3 + a.hsl[1]))
  const first = good[0], far = (c) => Math.min(Math.abs(c.hsl[0] - first.hsl[0]), 360 - Math.abs(c.hsl[0] - first.hsl[0]))
  const second = good.slice(1).sort((a, b) => far(b) * (0.3 + b.hsl[1]) * Math.sqrt(b.n) - far(a) * (0.3 + a.hsl[1]) * Math.sqrt(a.n))[0] ?? first
  return [first.hex, second.hex]
}
// What the page says about a starter where it opens up: its three numbers, its names, what it is, and a sentence about
// the baby and about the grown-up. About its last form only the name, and never what it looks like.
const starters = STARTERS.map((id) => {
  const toml = read(id, 'about.toml'), text = (key) => toml.match(new RegExp(`^${key} = "(.*)"`, 'm'))?.[1]
  if (!numbering[id] || !text('last_name') || !text('baby') || !text('grown')) throw new Error(`${id} has no number, or about.toml lacks something`)
  return { id, small: named(id)[0], name: named(id)[1], last: named(id)[2], what: about(id).what, baby: text('baby'), grown: text('grown'), number: numbering[id], colors: colorsOf(id) }
})
const who = (id) => ({ id: safe(id), small: named(id)[0], name: named(id)[1], what: about(id).what, faces: CAST.right.includes(id) ? 'right' : 'left' })
const cast = { watches: who(CAST.watches), grows: { ...who(CAST.grows.id), colors: CAST.grows.colors }, pair: PAIR.map(who), child: who(kid) }
// The one that watches, typed with symbols for a terminal: its picture, the same shape again as letters for the colors
// (e its eyes, s and x what's special, everything else its main color), and the colors from the first line of its baby.
{
  const all = fs.readFileSync(`${root}/crates/clankemon-art/data/typed.txt`, 'utf8'), id = CAST.watches
  const block = all.match(new RegExp(`^# ${id} grown\\n([\\s\\S]*?)(?=^# )`, 'm'))?.[1], colors = all.match(new RegExp(`^# ${id} baby (.*)$`, 'm'))?.[1]
  if (!block || !colors) throw new Error(`${id} isn't in typed.txt`)
  const [picture, mask] = block.split(/^~\n/m).map((part) => part.replace(/\n+$/, '').split('\n'))
  cast.watches.typed = { picture, mask, colors: Object.fromEntries(colors.split(' ').map((c) => c.split('='))) }
}
// The signs that the program shows above it, in its color.
cast.watches.signs = tool('signs_of')(CAST.watches, 'grown').toString().trim().split('\n').map((l) => { const [does, above, wide, svg] = l.split('\t'); return { does, above: Number(above), wide: Number(wide), svg: `data:image/svg+xml,${encodeURIComponent(svg)}` } })
cast.grows.last = named(CAST.grows.id)[2]
cast.child.egg = keep(`egg-${safe(kid)}.svg`, slim(sheet('mix', ...PAIR)[2 + MIXED]))

// What it dreams of.
const dreams = fs.readFileSync(`${root}/crates/clankemon-core/data/dreams.toml`, 'utf8')
const of = dreams.slice(dreams.indexOf(`\n[${DREAM}]\n`)).match(/^of = "(.*)"/m)?.[1]
if (!dreams.includes(`\n[${DREAM}]\n`) || !of) throw new Error(`${DREAM} has no dream`)
const dream = { ...who(DREAM), name: named(DREAM)[2], form: 'last', of, rises: constants(rust('actor.rs')).RISES, around: constants(rust('actor.rs')).AROUND, quiet: constants(rust('actor.rs')).QUIET }
if (!dream.rises || !dream.around || !dream.quiet) throw new Error('actor.rs has no moments for a holo anymore')

// The rare traits that exist already.
const traits = fs.readFileSync(`${root}/crates/clankemon-core/data/traits.toml`, 'utf8').split('[[trait]]').slice(1)
  .map((text) => ({ id: text.match(/^id = "(.*)"/m)[1], name: text.match(/^name = "(.*)"/m)[1], see: text.match(/^see = "(.*)"/m)?.[1], later: /^is_later = true/m.test(text) }))
  .filter((t) => !t.later)
const looks = LOOKS.looks.map((id) => {
  if (id === '-') return { id, name: 'As it usually is' }
  if (id === 'rare') return { id, name: 'In rare colors' }
  const trait = traits.find((t) => t.id === id)
  if (!trait) throw new Error(`${id} isn't a rare trait that exists already`)
  return { id, name: trait.name, see: trait.see }
})

// The tunes, and the moments of the scenes, as the program has them.
const table = (name) => {
  const found = rust('music.rs').match(new RegExp(`pub static ${name}: \\w+ = \\w+ \\{([\\s\\S]*?)\\n\\};`))
  if (!found) throw new Error(`music.rs has no ${name} anymore`)
  return numbers(found[1])
}
const cut = rust('music.rs').match(/lasts: Self::LASTS, fades: \(([\d.]+), ([\d.]+)\)/)
const lasts = constants(rust('music.rs')).LASTS
const dark = [...rust('music.rs').matchAll(/Dark::new\("([\w-]+)", file!\("([^"]+)"\), ([\d.]+), ([\d.]+), ([\d.]+)\)/g)].map(([, name, file, from, gain, egg]) => ({ name, file, from: Number(from), gain: Number(gain), egg: Number(egg), lasts, fades: [Number(cut[1]), Number(cut[2])] }))
const tune = dark.find((d) => d.name === TUNE)
if (!tune) throw new Error(`music.rs has no ${TUNE} anymore`)
// `quieter` makes music as loud as a chirp, and `under` is how quiet it gets below one, and how long that takes.
const { UNDER, DUCKS } = constants(rust('music.rs')), quieter = constants(rust('sound.rs')).MUSIC
if (!UNDER || !DUCKS || !quieter) throw new Error('music.rs and sound.rs have no loudness for the music anymore')
const music = { quieter, under: [UNDER, DUCKS], grow: table('GROW'), hatch: table('HATCH'), dark: tune, lights: constants(rust('together.rs').match(/impl Lights \{([\s\S]*?)pub fn out/)[1]) }
for (const [what, keys] of Object.entries({ grow: ['white', 'shrinks', 'point', 'line', 'pillar', 'falls', 'lands', 'chirp', 'under_chirp', 'ends', 'lasts', 'gain'], hatch: ['hit', 'baby', 'chirp', 'cheers', 'lasts', 'gain'], lights: ['DIMS', 'MUSIC', 'DARK', 'BEHIND', 'BRIGHT', 'NOT_SHY'] })) for (const key of keys) if (music[what][key] === undefined) throw new Error(`${what} has no ${key} anymore`)
if (!lasts) throw new Error('music.rs has no length for the tunes of the dark anymore')
// Only the tunes that the page plays, also with a hash in the name.
const tunes = `${root}/site/music`
fs.rmSync(tunes, { recursive: true, force: true })
fs.mkdirSync(tunes, { recursive: true })
const keepSound = (name, content) => {
  const at = name.lastIndexOf('.'), hash = crypto.createHash('sha256').update(content).digest('hex').slice(0, 10)
  const file = `music/${name.slice(0, at)}.${hash}${name.slice(at)}`
  fs.writeFileSync(`${root}/site/${file}`, content)
  return file
}
for (const one of [music.grow, music.hatch, music.dark]) one.file = keepSound(one.file, fs.readFileSync(`${root}/crates/clankemon/music/${one.file}`))
// How the orb sounds that brings the one who watches. Its film is site/video/summon, from orb.sh.
const orb = keepSound('summon.mp3', fs.readFileSync(`${root}/crates/clankemon/sounds/classic.mp3`))

// The chirps: one for each drawing, and the one of the holo. `lasts` is in seconds.
const chirping = [...Object.keys(SHOWN), `${DREAM}-holo`, `${LOOKS.id}-${LOOKS.form}`]
const cries = path.join(out, 'cries')
const whose = [...new Set(chirping.map((name) => name.slice(0, name.lastIndexOf('-'))))]
execFileSync('cargo', ['run', '-q', '-p', 'clankemon-tools', '--', 'sounds', 'make', ...whose, '--out', cries], { cwd: root, stdio: ['ignore', 'ignore', 'inherit'] })
// `-holo` is the one of a grown-up. This one is in its last form.
fs.renameSync(`${cries}/${DREAM}-last-holo.wav`, `${cries}/${DREAM}-holo.wav`)
const chirps = {}
for (const name of new Set(chirping)) {
  const content = fs.readFileSync(`${cries}/${name}.wav`)
  // 44 bytes are its header, and at 28 is how many bytes a second has.
  chirps[safe(name)] = { file: keepSound(`chirp-${safe(name)}.wav`, content), lasts: Math.round((content.length - 44) / content.readUInt32LE(28) * 100) / 100 }
}
fs.rmSync(cries, { recursive: true })

const browser = await chromium.launch({ executablePath: exe })

// Where the floor is. Drawings have different empty space below them, and one that lies on its back reaches
// further down or less far than one that stands. So each drawing is played here, movement by movement, and the
// lowest painted pixel is looked for: `gap` is how far that usually is above the lower edge of the drawing (the
// middle one of all moments, so a jump or a foot that kicks doesn't count), `deep` is the same at its deepest
// moment, and `from` and `to` are the left and right end of what touches the floor. All in the drawing's own units.
const SCALE = 0.75, SAMPLES = 30, TOUCHES = 14
const ruler = await browser.newPage({ viewport: { width: 1200, height: 1000 } })
const lowest = async (box) => {
  const png = await ruler.screenshot({ omitBackground: true, clip: box })
  return ruler.evaluate(async ([data, band]) => {
    const picture = new Image()
    picture.src = data
    await picture.decode()
    const w = picture.width, h = picture.height
    const canvas = Object.assign(document.createElement('canvas'), { width: w, height: h }), c = canvas.getContext('2d', { willReadFrequently: true })
    c.drawImage(picture, 0, 0)
    const p = c.getImageData(0, 0, w, h).data
    const painted = (y) => { let first = -1, last = -1, many = 0; for (let x = 0; x < w; x++) if (p[(y * w + x) * 4 + 3] > 110) { if (first < 0) first = x; last = x; many++ } return many >= 2 ? [first, last] : null }
    for (let y = h - 1; y >= 0; y--) {
      if (!painted(y)) continue
      let from = w, to = 0
      for (let up = y; up >= Math.max(0, y - band); up--) { const row = painted(up); if (row) { from = Math.min(from, row[0]); to = Math.max(to, row[1]) } }
      return { y: y + 1, from, to: to + 1 }
    }
    return null
  }, ['data:image/png;base64,' + png.toString('base64'), Math.round(TOUCHES * SCALE)])
}
const measure = async (svg, moves) => {
  const [, , w, h] = svg.match(/viewBox=["']([^"']*)["']/)[1].split(/[ ,]+/).map(Number)
  const pad = Math.round(h * SCALE * 0.45), W = Math.round(w * SCALE), H = Math.round(h * SCALE)
  await ruler.setViewportSize({ width: W + 2 * pad, height: H + 2 * pad })
  await ruler.setContent(`<body style="margin:0;background:transparent"><div style="position:absolute;left:${pad}px;top:${pad}px;width:${W}px;height:${H}px">${svg.replace('<svg ', '<svg style="width:100%;height:100%;display:block;overflow:visible" ')}</div>`)
  const box = { x: 0, y: 0, width: W + 2 * pad, height: H + 2 * pad }, found = {}
  for (const move of moves ?? [null]) {
    const lasts = await ruler.evaluate(async (move) => {
      const svg = document.querySelector('svg')
      if (move) svg.setAttribute('data-move', move)
      await new Promise((then) => requestAnimationFrame(() => requestAnimationFrame(then)))
      const all = document.getAnimations()
      for (const a of all) a.pause()
      return move ? Math.min(12000, Math.max(0, ...all.map((a) => Number(a.effect.getComputedTiming().duration) || 0))) : 0
    }, move)
    const all = []
    for (let i = 0; i < (lasts ? SAMPLES : 1); i++) {
      await ruler.evaluate((t) => { for (const a of document.getAnimations()) a.currentTime = t }, lasts * i / SAMPLES)
      const low = await lowest(box)
      if (!low) throw new Error('a drawing is empty')
      all.push(low)
    }
    all.sort((a, b) => a.y - b.y)
    const unit = (px) => Math.round((px - pad) / SCALE * 10) / 10, usual = all[all.length >> 1]
    found[move ?? 'still'] = { gap: Math.round((h - unit(usual.y)) * 10) / 10, deep: Math.round((h - unit(all.at(-1).y)) * 10) / 10, from: unit(usual.from), to: unit(usual.to), w, h }
  }
  return found
}
// What the page gets: the whole drawing is moved down by `gap`, so that it stands or lies on the lower edge, and
// the shadow next to it knows where the floor is touched. Standing is measured once, while it does nothing, and
// goes for every movement on its feet, so that it doesn't slide when it starts to jump. Whoever lies down (LIES)
// has a floor of its own.
const LIES = ['stuck', 'sleeping']
const floors = {}
const grounded = async (name, svg, moves) => {
  const found = floors[name] = await measure(svg, moves)
  const rules = ['idle', ...moves.filter((move) => LIES.includes(move))].map((move) => {
    const { gap, from, to, w } = found[move], pc = (n) => `${Math.round(n / w * 1000) / 10}%`, when = `svg[data-who=${name}]${move === 'idle' ? '' : `[data-move=${move}]`}`
    return `${when}>g{translate:0 ${gap}px}${when}+.sh{--from:${pc(from)};--wide:${pc(to - from)}}`
  })
  // Everything that's drawn goes into one group, and that's what is moved. The drawing itself stays as it is.
  return svg.replace(/<svg [^>]*>/, (tag) => `${tag.replace('<svg ', `<svg data-who="${name}" `)}<g>`).replace(/<style>(?![\s\S]*<style>)/, `</g><style>${rules.join('')}`)
}
const made = {}
for (const name of Object.keys(SHOWN)) {
  const at = name.lastIndexOf('-')
  const svg = slim(large(name.slice(0, at), name.slice(at + 1), SHOWN[name]))
  made[name] = await grounded(safe(name), BLACK.includes(name) ? black(svg) : svg, SHOWN[name])
}
const drawn = (name) => made[name]
// The eggs that hatch at the top stand on the same floor: how far the shell is above the lower edge, and where it
// touches, as parts of the drawing's height and width.
const eggFloor = {}
for (const id of TOP) {
  const { gap, from, to, w, h } = (await measure(hatching[id])).still, part = (n, of) => Math.round(n / of * 1000) / 1000
  eggFloor[id] = [part(gap, h), part(from, w), part(to - from, w)]
}
// The parts that the page adds one by one. Each calls ART_ADD with its drawings.
const part = (name, names, more = {}) => keep(`${name}.js`, `ART_ADD(${JSON.stringify({ svg: Object.fromEntries(names.map((n) => [safe(n), drawn(n)])), ...more })})\n`)
const parts = {
  watch: part('watch', [`${CAST.watches}-grown`]),
  grow: part('grow', [`${CAST.grows.id}-baby`, `${CAST.grows.id}-grown`, `${CAST.grows.id}-last`]),
  dream: part('dream', [`${DREAM}-last`]),
  breed: part('breed', [`${PAIR[0]}-grown`, `${PAIR[1]}-grown`]),
}
// The other two starters come as babies. Their eggs that hatch are parts of their own, for whoever asks to see it.
// What the decision model answers, to show it: messages with the kinds of work that it weighed. They're made with the
// real model, in decisions.json next to this file.
{
  const all = JSON.parse(fs.readFileSync(`${import.meta.dirname}/decisions.json`, 'utf8'))
  for (const d of all) if (!d.text || d.answers?.length !== 4 || d.answers[0][0] !== d.kind) throw new Error(`decisions.json: "${d.text}" needs four answers, with its own kind first`)
  parts.decisions = keep('decisions.js', `ART_ADD(${JSON.stringify({ decisions: all.map((d) => [d.text, d.answers.map(([kind, sure]) => [kind, Math.round(sure * 100) / 100])]) })})\n`)
}
// The card of a starter: its grown-up, and its last form as a black shape. Only when somebody gets there.
for (const id of STARTERS) parts[`book-${id}`] = part(`book-${id}`, [`${id}-grown`, `${id}-last`])
for (const id of STARTERS) parts[`starter-${id}`] = part(`starter-${id}`, [`${id}-baby`])
// Each of the four at the top is one part, with its baby and its egg that hatches. The page asks for one at once.
for (const id of TOP) parts[`top-${id}`] = part(`top-${id}`, [`${id}-baby`], { hatching: { [id]: hatching[id] }, eggs: { [id]: eggFloor[id] } })

const toWebp = (page, png, quality) => page.evaluate(async ([data, quality]) => {
  const picture = new Image()
  picture.src = data
  await picture.decode()
  const canvas = Object.assign(document.createElement('canvas'), { width: picture.width, height: picture.height })
  canvas.getContext('2d').drawImage(picture, 0, 0)
  return canvas.toDataURL('image/webp', quality).split(',')[1]
}, ['data:image/png;base64,' + png.toString('base64'), quality])

// The wall of black shapes, as one picture. The browser can also write WebP, which is much smaller.
const wall = WALL.map((id) => ({ id, place: about(id).place, hint: about(id).hints[0], egg: keep(`egg-${id}.svg`, slim(eggs[id])) }))
const COLUMNS = 12, SIZE = 180
const url = (text) => 'data:image/svg+xml;base64,' + Buffer.from(text).toString('base64')
const page = await browser.newPage({ viewport: { width: COLUMNS * SIZE, height: Math.ceil(wall.length / COLUMNS) * SIZE } })
const cells = wall.map((k) => `<img src="${url(read(k.id, 'last.svg'))}" style="width:${SIZE}px;height:${SIZE}px;padding:${SIZE * 0.06}px;box-sizing:border-box;object-fit:contain;object-position:bottom;filter:brightness(0)">`)
await page.setContent(`<body style="margin:0;display:grid;grid-template-columns:repeat(${COLUMNS},${SIZE}px);line-height:0">${cells.join('')}`)
await page.waitForTimeout(500)
const shapes = keep('shadows.webp', Buffer.from(await toWebp(page, await page.screenshot({ omitBackground: true }), 0.7), 'base64'))

// The looks, as one picture. The example paints them on gray, so the gray is taken out again: everything gray that
// touches the edge goes, and the soft rim around a drawing becomes its own color, half see-through.
const CELL = 720, SHOWS = 360
const sheetOf = path.join(out, 'looks.png')
tool('looks')(sheetOf, LOOKS.looks.join('/'), String(looks.length), String(CELL), `${LOOKS.id}-${LOOKS.form}`)
await page.setViewportSize({ width: looks.length * SHOWS, height: SHOWS })
const sprite = await page.evaluate(async ([data, many, cell, shows]) => {
  const picture = new Image()
  picture.src = data
  await picture.decode()
  const w = picture.width, h = picture.height
  const canvas = Object.assign(document.createElement('canvas'), { width: w, height: h }), c = canvas.getContext('2d', { willReadFrequently: true })
  c.drawImage(picture, 0, 0)
  const image = c.getImageData(0, 0, w, h), p = image.data
  const B = [p[0], p[1], p[2]]
  const gray = (i) => Math.abs(p[i] - B[0]) < 3 && Math.abs(p[i + 1] - B[1]) < 3 && Math.abs(p[i + 2] - B[2]) < 3
  const out = new Uint8Array(w * h), stack = []
  for (let x = 0; x < w; x++) stack.push(x, x + (h - 1) * w)
  for (let y = 0; y < h; y++) stack.push(y * w, y * w + w - 1)
  while (stack.length) {
    const at = stack.pop()
    if (out[at] || !gray(at * 4)) continue
    out[at] = 1
    const x = at % w
    if (x > 0) stack.push(at - 1)
    if (x < w - 1) stack.push(at + 1)
    if (at >= w) stack.push(at - w)
    if (at < w * (h - 1)) stack.push(at + w)
  }
  const near = (at, far, what) => { const x = at % w, y = (at - x) / w, found = []; for (let dy = -far; dy <= far; dy++) for (let dx = -far; dx <= far; dx++) { const nx = x + dx, ny = y + dy; if (nx >= 0 && ny >= 0 && nx < w && ny < h && what(ny * w + nx)) found.push(ny * w + nx) } return found }
  const rim = new Uint8Array(w * h)
  for (let at = 0; at < w * h; at++) if (!out[at] && near(at, 1, (n) => out[n]).length) rim[at] = 1
  const copy = new Uint8ClampedArray(p)
  for (let at = 0; at < w * h; at++) {
    if (out[at]) { p[at * 4 + 3] = 0; continue }
    if (!rim[at]) continue
    // The color further inside that's the least like the gray is what this pixel was mixed from.
    let best = -1, far = 0
    for (const n of near(at, 2, (n) => !out[n] && !rim[n])) { const d = Math.hypot(copy[n * 4] - B[0], copy[n * 4 + 1] - B[1], copy[n * 4 + 2] - B[2]); if (d > far) { far = d; best = n } }
    if (best < 0) { p[at * 4 + 3] = Math.min(255, Math.hypot(copy[at * 4] - B[0], copy[at * 4 + 1] - B[1], copy[at * 4 + 2] - B[2]) * 3); continue }
    let dot = 0
    for (let k = 0; k < 3; k++) dot += (copy[at * 4 + k] - B[k]) * (copy[best * 4 + k] - B[k])
    for (let k = 0; k < 3; k++) p[at * 4 + k] = copy[best * 4 + k]
    p[at * 4 + 3] = Math.max(0, Math.min(1, dot / (far * far))) * 255
  }
  c.putImageData(image, 0, 0)
  const small = Object.assign(document.createElement('canvas'), { width: many * shows, height: shows }), s = small.getContext('2d')
  s.imageSmoothingQuality = 'high'
  s.drawImage(canvas, 0, 0, many * cell, cell, 0, 0, many * shows, shows)
  // Where the first look stands in its cell: how far above the lower edge, and where it touches the floor.
  const cell0 = s.getImageData(0, 0, shows, shows).data, row = (y) => { let first = -1, last = -1; for (let x = 0; x < shows; x++) if (cell0[(y * shows + x) * 4 + 3] > 110) { if (first < 0) first = x; last = x } return first < 0 ? null : [first, last] }
  let low = shows - 1
  while (low > 0 && !row(low)) low--
  let from = shows, to = 0
  for (let y = low; y >= Math.max(0, low - 8); y--) { const r = row(y); if (r) { from = Math.min(from, r[0]); to = Math.max(to, r[1]) } }
  const part = (n) => Math.round(n / shows * 1000) / 1000
  return { webp: small.toDataURL('image/webp', 0.82).split(',')[1], floor: [part(shows - 1 - low), part(from), part(to + 1 - from)] }
}, ['data:image/png;base64,' + fs.readFileSync(sheetOf).toString('base64'), looks.length, CELL, SHOWS])
fs.rmSync(sheetOf)
const looksPicture = keep('looks.webp', Buffer.from(sprite.webp, 'base64'))
await browser.close()

// Rounded down, so that the page can say "more than". `all` counts each of the three forms, as their numbers do.
const under = (n) => { const step = 10 ** Math.floor(Math.log10(Math.max(n - 1, 1))); return Math.floor((n - 1) / step) * step }
for (const name of Object.keys(WORK)) if (!work.includes(name)) throw new Error(`"${name}" isn't a kind of work anymore`)
const data = {
  counts: { all: Math.floor((3 * (kinds.length + children.length) - 1) / 100) * 100, rest: Math.floor((3 * (kinds.length + children.length) - WALL.length - 1) / 100) * 100, kinds: under(kinds.length), children: under(children.length), work: under(work.length), traits: Math.floor((traits.length - 1) / 50) * 50 },
  work: Object.values(WORK), starters, top: TOP.map((id) => ({ id, name: named(id)[0] })), cast, dream, looks: { ...who(LOOKS.id), form: LOOKS.form, picture: looksPicture, floor: sprite.floor, looks },
  // What the starters are, a new word every few seconds.
  adjectives: fs.readFileSync(`${import.meta.dirname}/adjectives.txt`, 'utf8').split('\n').map((w) => w.trim()).filter(Boolean),
  wall: { columns: COLUMNS, picture: shapes, shapes: wall }, music, chirps, parts,
  svg: {}, hatching: {}, eggs: {},
}
const core = keep('core.js', `// Made by site/build/site.mjs\nconst ART = ${JSON.stringify(data)}\n`)
// The page names core.js and the sound of the orb, and nothing else that's made here.
const html = `${root}/site/index.html`, before = fs.readFileSync(html, 'utf8')
if (!/art\/(?:h\/core\.\w+|art)\.js/.test(before)) throw new Error('site/index.html has no place for core.js anymore')
if (!/music\/summon\.\w+\.mp3/.test(before)) throw new Error('site/index.html has no place for the sound of the orb anymore')
fs.writeFileSync(html, before.replace(/art\/(?:h\/core\.\w+|art)\.js/g, core).replace(/music\/summon\.\w+\.mp3/g, orb))
fs.rmSync(final, { recursive: true, force: true })
fs.cpSync(out, final, { recursive: true })
const kb = (file) => `${Math.round(fs.statSync(`${root}/site/${file}`).size / 1024)} KB`
console.log(`${kinds.length} kinds, ${children.length} children, ${work.length} kinds of work, ${traits.length} rare traits.`)
console.log(`core.js has ${kb(core)}, ${Object.entries(parts).map(([name, file]) => `${name} ${kb(file)}`).join(', ')}, the looks ${kb(looksPicture)}, the wall ${kb(shapes)}.`)
console.log(`The floor, as gap/deepest/from/to: ${Object.entries(floors).map(([name, moves]) => `${name} ${Object.entries(moves).map(([move, f]) => `${move} ${f.gap}/${f.deep}/${f.from}/${f.to}`).join(' ')}`).join(', ')}.`)
console.log(`The chirps: ${Object.entries(chirps).map(([name, { file }]) => `${name} ${kb(file)}`).join(', ')}.`)
