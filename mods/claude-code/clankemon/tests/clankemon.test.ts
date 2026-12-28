import { expect, mock, test } from 'claude-code/testing'

const HOME = '/home/you/.clankemon/terminal/now.json'
const WINDOWS = '/mnt/c/Users/you/.clankemon/terminal/now.json'

const face = (eyes: string, sign = ' ') => ({
  ms: 400,
  lines: [`    ${sign}      `, '  .---.    ', ` ( ${eyes} )   `, '  "---"    '],
  colors: [[1, 2, 5, '#8899aa'], [2, 1, 1, '#8899aa'], [2, 3, 3, '#ffcc00']],
})

const LUGG = {
  version: 1,
  is_running: true,
  who: 'clankemon',
  kind: 'tugg',
  form: 'baby',
  name: 'Lugg',
  level: 3,
  does: 'idle',
  wide: 11,
  high: 4,
  moves: { idle: [face('o o'), face('- -')], 'needs-you': [face('O O', '!'), face('O O')] },
  something_new: { x: [1, null] },
}

/** A computer with these files, and a Claude Code that just started. */
async function starts($: any, on: any, files: Record<string, unknown>, more: Record<string, string> = {}) {
  const now = 1_000_000_000
  const clock = mock.clock(on, { now })
  const disk = new Map<string, { text: string; at: number }>()
  const seen: string[] = []
  const write = (file: string, what: unknown, at = clock.now()) =>
    disk.set(file, { text: typeof what === 'string' ? what : JSON.stringify(what), at })
  Object.entries(files).forEach(([file, what]) => write(file, what))
  mock.env(on, { HOME: '/home/you', ...more })
  mock.store(on)
  on('fs.stat', (_: unknown, e: any) => {
    const file = disk.get(e.path)

    if (file === undefined) {
      throw new Error('fs.stat failed: ENOENT')
    }

    return { value: { kind: 'file', size: file.text.length, mtimeMs: file.at, isLink: false } }
  })
  on('fs.read', (_: unknown, e: any) => {
    seen.push(e.path)

    return { value: disk.get(e.path)?.text ?? '' }
  })
  on('fs.list', () => ({ value: ['Public', 'you'].map(name => ({ name, kind: 'dir', size: 0, mtimeMs: 0, isLink: false })) }))
  on('command.register', () => ({ value: { command: 'clankemon' } }))
  on('session.start', (_: unknown, e: any) => ({ cwd: e.cwd }))
  await $.session.start({ cwd: '/', surface: 'terminal', isInteractive: true })
  await clock.settle()

  const mount = (room = 40) =>
    $.ui.mount({
      plugin: 'clankemon',
      component: 'BesidePrompt',
      surface: 'terminal',
      requestId: 'beside',
      props: { maxColumns: room, floatRows: 8, floatColumns: 40, isWorking: false, view: {} },
    })
  /** What's beside the prompt now. Without anybody, it's nothing. */
  const looks = async (room?: number) => {
    const ui = await mount(room)
    const text = (await ui.find({ key: 'who' })) === undefined ? '' : await drawn(ui)
    await ui.unmount()

    return text
  }
  const says = async (args = '') =>
    $.command.run({
      command: 'clankemon',
      args,
      origin: { kind: 'composer' },
      presentation: { isFullscreen: true, columns: 120 },
    })

  return { clock, write, seen, mount, looks, says, disk }
}

/** All that it draws, without its lines. */
async function drawn(ui: any): Promise<string> {
  return (await ui.findAll({ type: 'Text', in: 'who' })).map((one: any) => one.text).join('')
}

test('it stands beside the prompt, blinks, and does what the file says', async ($, on) => {
  const { clock, write, mount } = await starts($, on, { [HOME]: LUGG })
  const ui = await mount()
  const text = await drawn(ui)
  expect(text).toContain('o o')
  expect(text).toContain('Lugg')
  await ui.advance(400)
  expect(await drawn(ui)).toContain('- -')

  await clock.advance(1000)
  write(HOME, { ...LUGG, does: 'needs-you' })
  await clock.advance(1000)
  const wants = await drawn(ui)
  expect(wants).toContain('O O')
  expect(wants).toContain('!')

  write(HOME, { ...LUGG, does: 'dances' })
  await clock.advance(1000)
  expect(await drawn(ui)).toContain('o o')
  await ui.unmount()
})

test('with text behind it or little room, you only see its face', async ($, on) => {
  const { looks, mount } = await starts($, on, { [HOME]: { ...LUGG, does: 'needs-you' } })
  const ui = await mount()
  await ui.resize({ columns: 11, rows: 5 })
  await ui.setBeneath([{ x: 0, y: 1, columns: 11, rows: 1, kind: 'conversation' }])
  const face = await drawn(ui)
  expect(face).toContain('O O')
  expect(face).toContain('Lugg!')
  await ui.unmount()

  expect(await looks(10)).toContain('O O')
  expect(await looks(9)).toBe('')
})

test('it goes when Clankemon stops, and comes back by itself', async ($, on) => {
  const { clock, write, looks } = await starts($, on, {})
  expect(await looks()).toBe('')
  write(HOME, LUGG)
  await clock.advance(6000)
  expect(await looks()).toContain('Lugg')

  write(HOME, { version: 1, is_running: false })
  await clock.advance(1000)
  expect(await looks()).toBe('')
  write(HOME, LUGG)
  await clock.advance(6000)
  expect(await looks()).toContain('Lugg')

  // It crashed. Nobody gives the file a new time anymore.
  await clock.advance(80_000)
  expect(await looks()).toContain('Lugg')
  await clock.advance(20_000)
  expect(await looks()).toBe('')
  // The clock of WSL can be late, and that of Windows too. It's the change that counts.
  write(HOME, LUGG, 5)
  await clock.advance(6000)
  expect(await looks()).toContain('Lugg')
})

test('it only reads the file again when it changed', async ($, on) => {
  const { clock, seen } = await starts($, on, { [HOME]: LUGG, '/home/you/.clankemon/save.json': {} })
  await clock.advance(20_000)
  expect(seen).toEqual([HOME])
})

test('in WSL, it finds the one on Windows', async ($, on) => {
  const { looks } = await starts($, on, { [WINDOWS]: LUGG }, { WSL_DISTRO_NAME: 'Ubuntu' })
  expect(await looks()).toContain('Lugg')
})

test('nothing that can be in the file breaks anything', async ($, on) => {
  const { clock, write, looks, says } = await starts($, on, { [HOME]: LUGG })
  const odd = [
    '',
    '{"version": 1, "is_run',
    'null',
    '[]',
    { ...LUGG, moves: null },
    { ...LUGG, moves: { idle: [] } },
    { ...LUGG, moves: { idle: [null] } },
    { ...LUGG, wide: 1e9 },
    { ...LUGG, high: -1 },
    { ...LUGG, who: 'nobody' },
    { ...LUGG, version: 2 },
  ]

  for (const text of odd) {
    await clock.advance(500)
    write(HOME, text)
    await clock.advance(6000)
    expect(await looks()).toBe('')
  }
  expect((await says()).text).toContain('newer')

  // Orders to the terminal, colors that aren't any, and letters that have two columns.
  const picture = { ms: 'x', lines: ['\u001b[31m龍', 7], colors: [[0, 0, 1e9, 'red'], [99, 0, 1, '#ffffff'], [0, 1, 2, '#ffffff']] }
  write(HOME, { ...LUGG, name: 'Bo\u001b[31m\n', moves: { idle: [picture] } })
  await clock.advance(6000)
  const text = await looks()
  expect(text).toContain('Bo[31m')
  expect(text).not.toContain('\u001b')
})

test('a small one still shows its whole name', async ($, on) => {
  const { mount } = await starts($, on, { [HOME]: { ...LUGG, name: 'Clobberlobster' } })
  const ui = await mount()
  expect((await ui.find({ key: 'who' }))?.props.width).toBe(14)
  await ui.unmount()
})

test('a new level takes the place of its name for a moment', async ($, on) => {
  const { clock, write, mount } = await starts($, on, { [HOME]: { ...LUGG, says: 'Level 4!\u001b[31m' } })
  const ui = await mount()
  const text = await drawn(ui)
  expect(text).toContain('Level 4![31m')
  expect(text).not.toContain('Lugg')
  await clock.advance(1000)
  write(HOME, LUGG)
  await clock.advance(1000)
  expect(await drawn(ui)).toContain('Lugg')
  await ui.unmount()
})

test('an egg has no name', async ($, on) => {
  const { kind, form, name, level, ...egg } = LUGG
  const { looks } = await starts($, on, { [HOME]: { ...egg, who: 'egg' } })
  expect(await looks()).toContain('o o')
})

test('the command hides it and shows it, and the model reads none of it', async ($, on) => {
  const { clock, looks, says, disk } = await starts($, on, { [HOME]: LUGG })
  const hidden = await says()
  expect(hidden).toEqual({ text: hidden.text, isTextDisplayOnly: true })
  await clock.advance(6000)
  expect(await looks()).toBe('')

  expect((await says()).text).toContain('here')
  expect(await looks()).toContain('Lugg')

  // When nobody is there, it doesn't hide what you don't see.
  disk.clear()
  await clock.advance(1000)
  expect((await says()).text).toContain('nobody is on your desktop')
  expect((await says('off')).text).toContain('hidden')
})
