import { createExecutionContext, createScheduledController, waitOnExecutionContext } from 'cloudflare:test'
import { env } from 'cloudflare:workers'
import { afterEach, describe, expect, it, vi } from 'vitest'
import examples from '../../crates/clankemon-counts/examples.json'
import written from '../../crates/clankemon-counts/reports.json'
import { A_DAY } from '../src/a-day.ts'
import { countedIn } from '../src/downloads.ts'
import { fake } from '../src/fake.ts'
import server from '../src/index.ts'
import type { Numbers } from '../src/sums.ts'
import { startOf, weekOf } from '../src/week.ts'

type Sent = Record<string, unknown>

const DSN = 'https://abc123@o1.ingest.de.sentry.io/42'
const DAY = 86_400_000
const [started, firstEgg, week, fromSource, fromDownload] = examples as unknown as [Sent, Sent, Sent, Sent, Sent]

let sender = 0
const once = () => crypto.randomUUID().replaceAll('-', '')

/** Somebody who came through Cloudflare's login. */
const access = { aud: 'ours', getIdentity: async () => undefined }

async function call(path: string, init: RequestInit = {}, settings: object = {}, by: object = { access }) {
  const context = Object.defineProperties(createExecutionContext(), Object.getOwnPropertyDescriptors(by))
  const request = new Request(`https://counts.test${path}`, init) as Request<unknown, IncomingRequestCfProperties>
  const answer = await server.fetch(request, { ...env, ...settings }, context)
  await waitOnExecutionContext(context)
  return answer
}

/** Each one comes from another address, unless you say which. */
async function send(message: unknown, settings: object = {}, from = `10.0.0.${++sender}`) {
  const body = typeof message === 'string' ? message : JSON.stringify(message)
  const headers = { 'cf-connecting-ip': from, 'content-length': String(new TextEncoder().encode(body).length) }
  return call('/send', { method: 'POST', body, headers }, settings)
}

async function nextHour(at = Date.now(), settings: object = {}) {
  // No test asks the real GitHub.
  if (!vi.isMockFunction(globalThis.fetch)) vi.spyOn(globalThis, 'fetch').mockResolvedValue(new Response('', { status: 403 }))
  await server.scheduled(createScheduledController({ scheduledTime: new Date(at), cron: '7 * * * *' }), {
    ...env,
    ...settings
  })
}

const saved = async () => (await env.DB.prepare('SELECT * FROM messages').all<Sent>()).results
const numbers = async () => (await (await call('/numbers')).json<Numbers>()).weeks

/** What would have gone to Sentry. Nothing really goes there. */
function pretendSentry(status = 200) {
  const requests: { url: string; headers: Headers; event: any; text: string }[] = []
  vi.spyOn(globalThis, 'fetch').mockImplementation(async (url, init) => {
    if (String(url).startsWith('https://api.github.com/')) return new Response('', { status: 403 })
    const text = String(init?.body)
    requests.push({ url: String(url), headers: new Headers(init?.headers), event: JSON.parse(text.split('\n')[2]!), text })
    return new Response('{}', { status })
  })
  return requests
}

afterEach(() => {
  vi.restoreAllMocks()
  vi.useRealTimers()
})

describe('what may arrive', () => {
  it('takes every message that the program can send, and saves it as it is', async () => {
    for (const example of examples) expect((await send(example)).status, example.message).toBe(204)
    const rows = await saved()
    expect(rows.map((row) => JSON.parse(String(row.body)))).toEqual(expect.arrayContaining(examples))
    expect(rows).toHaveLength(examples.length)
  })

  it('refuses a field that isn’t on the list, in every message', async () => {
    for (const example of examples) {
      for (const field of ['prompt', 'project', 'user', 'ip', '__proto__', 'toString']) {
        const answer = await send(`{"${field}": "secret", ${JSON.stringify(example).slice(1)}`)
        expect(answer.status, `${example.message} with ${field}`).toBe(400)
        expect(await answer.text()).not.toContain('secret')
      }
    }
    expect(await saved()).toEqual([])
  })

  it('refuses a message without one of its fields', async () => {
    for (const example of examples) {
      for (const field of Object.keys(example)) {
        const { [field]: _, ...rest } = example as Sent
        expect((await send(rest)).status, `${example.message} without ${field}`).toBe(400)
      }
    }
  })

  it.each([
    ['version', '1.0.0-me@example.com'],
    ['system', 'Windows 11 of Ada'],
    ['once', 'ada'],
    ['build', 'checkout-api']
  ])('refuses a wrong %s', async (field, value) => {
    const answer = await send({ ...started, [field]: value })
    expect([answer.status, await answer.json()]).toEqual([400, { wrong: field }])
  })

  it.each([
    ['place', '/home/ada/secret/src/main.rs:1'],
    ['place', 'C:/Users/ada/main.rs:1'],
    ['place', '../ada/main.rs:1'],
    ['part', 'main\nmy prompt'],
    ['reason', 'can’t read "my secret plan"'],
    ['reason', 'no such file: /home/ada'],
    ['reason', 'ada@example.com'],
    ['reason', 'a'.repeat(201)]
  ])('refuses a crash with a wrong %s: %s', async (field, value) => {
    expect(await (await send({ ...fromSource, [field]: value })).json()).toEqual({ wrong: field })
  })

  it.each([
    { function: 'open "my plan"' },
    { function: '/home/ada/run' },
    { function: 'a'.repeat(301) },
    { function: 'main', place: '/home/ada/main.rs:1' },
    { function: 'main', text: 'my prompt' },
    { place: 'main.rs:1' },
    'main'
  ])('refuses a crash with a wrong frame: %j', async (frame) => {
    expect(await (await send({ ...fromSource, frames: [frame] })).json()).toEqual({ wrong: 'frames' })
    expect((await send({ ...fromSource, frames: Array(31).fill({ function: 'main' }) })).status).toBe(400)
  })

  it('refuses weeks that can’t be, and agents that nobody knows', async () => {
    for (const wrong of [
      { started_in: '2031-W01' },
      { started_in: '2026-W01' },
      { agents: ['my-agent'] },
      { agents: ['codex', 'codex'] },
      { ended_badly: 1.5 },
      { eggs: '4' }
    ]) {
      expect((await send({ ...week, ...wrong })).status, JSON.stringify(wrong)).toBe(400)
    }
  })

  it('refuses what’s no message, too long, or somewhere else', async () => {
    for (const text of ['', 'hello', 'null', '[]', '{}', '{"message":"constructor"}']) {
      expect((await send(text)).status, text).toBe(400)
    }
    expect((await send({ ...started, more: 'x'.repeat(17_000) })).status).toBe(413)
    expect((await call('/send')).status).toBe(405)
    expect((await call('/numbers', { method: 'POST' })).status).toBe(405)
    expect((await call('/admin')).status).toBe(404)
  })
})

describe('what’s kept', () => {
  it('counts a message once, also when it comes twice', async () => {
    expect((await send(started)).status).toBe(204)
    expect((await send(started)).status).toBe(204)
    expect(await saved()).toHaveLength(1)
  })

  it('never saves or logs the address of whoever sent it', async () => {
    const log = ['log', 'error', 'warn', 'info'] as const
    const lines = log.map((how) => vi.spyOn(console, how).mockImplementation(() => {}))
    const sentry = pretendSentry(500)
    await send(fromDownload, { SENTRY_DSN: DSN }, '203.0.113.77')
    await nextHour(Date.now(), { SENTRY_DSN: DSN })
    const everything = JSON.stringify([
      await saved(),
      (await env.DB.prepare('SELECT * FROM sums').all()).results,
      lines.map((line) => line.mock.calls),
      sentry.map(({ url, text, headers }) => [url, text, [...headers]])
    ])
    expect(sentry).toHaveLength(2)
    expect(everything).toContain('Sentry said 500')
    expect(everything).not.toContain('203.0.113')
  })

  it('only knows the week a message came in', async () => {
    await send(started)
    expect(Object.keys((await saved())[0]!)).toEqual(['once', 'week', 'kind', 'body', 'waits'])
    expect((await saved())[0]!.week).toBe(weekOf(Date.now()))
  })

  it('slows down whoever sends too much, also with many addresses of one network', async () => {
    const answers = []
    for (let i = 0; i < 40; i++) answers.push((await send({ ...started, once: once() }, {}, `2001:db8:1:2::${i}`)).status)
    expect(answers.filter((status) => status === 429).length).toBeGreaterThan(5)
    expect((await send({ ...started, once: once() }, {}, '2001:db8:1:3::1')).status).toBe(204)
  })

  it('deletes single messages after three months, and keeps the sums', async () => {
    vi.useFakeTimers({ toFake: ['Date'], now: Date.UTC(2027, 0, 4, 9) })
    await send(started)
    await send({ ...week, once: once() })
    await nextHour()
    const before = await numbers()
    expect(before['2027-W01']).toMatchObject({ messages: { started: 1, week: 1 }, agents: { codex: 1 } })

    await nextHour(Date.UTC(2027, 2, 28, 23))
    expect(await saved()).toHaveLength(2)
    await nextHour(Date.UTC(2027, 3, 5, 0, 7))
    expect(await saved(), '91 days after it came').toHaveLength(0)
    expect(await numbers()).toEqual(before)
  })
})

describe('the numbers', () => {
  it('has the sums, and counts the same week again and again', async () => {
    for (const example of examples) await send(example)
    await send({ ...week, once: once(), agents: ['codex'], ended_badly: 2, eggs: '0' })
    await nextHour()
    await nextHour()
    expect((await numbers())[weekOf(Date.now())]).toEqual({
      messages: { crash: 2, week: 2, 'first-egg': 1, started: 1 },
      system: { 'linux-gnome': 2, 'windows-11': 1 },
      version: { '1.0.0': 3 },
      build: { source: 2, download: 1 },
      ai: { off: 2, openrouter: 1 },
      connected: { yes: 1 },
      agents: { codex: 2, 'claude-code': 1 },
      eggs: { '0': 1, '3-5': 1 },
      ended_badly: { yes: 1, no: 1 },
      started_in: { '2026-W52': 2 },
      crashes: { '1.0.0': 2 }
    })
    const text = await (await call('/')).text()
    expect(text).toContain('<p class="big">3</p>')
    expect(text).toContain('Linux, GNOME')
    expect(text).not.toContain('game.rs')
  })

  it('starts with nothing', async () => {
    expect(await numbers()).toEqual({})
    expect(await (await call('/')).text()).toContain('Nothing yet')
  })

  it('knows in which week a day is', () => {
    const weeks = { '2026-12-26': '2026-W52', '2027-01-03': '2026-W53', '2027-01-04': '2027-W01', '2028-01-02': '2027-W52' }
    for (const [day, name] of Object.entries(weeks)) {
      expect([day, weekOf(Date.parse(day)), weekOf(Date.parse(day) + DAY - 1)]).toEqual([day, name, name])
    }
  })
})

describe('the dashboard', () => {
  it('is only there after the login, and sending works without it', async () => {
    const stranger = {}
    for (const path of ['/', '/?fake', '/numbers', '/send/../', '//', '/admin']) {
      const answer = await call(path, {}, {}, stranger)
      expect([path, answer.status, await answer.text()]).toEqual([path, 404, ''])
    }
    // Whoever only claims it, isn't in.
    const headers = { 'cf-access-jwt-assertion': 'a.b.c', cookie: 'CF_Authorization=a.b.c', host: 'localhost' }
    expect((await call('/', { headers }, {}, stranger)).status).toBe(404)
    const body = JSON.stringify(started)
    const sent = { method: 'POST', body, headers: { 'content-length': String(body.length) } }
    expect((await call('/send', sent, {}, stranger)).status).toBe(204)
  })

  it('isn’t kept anywhere, and runs no script', async () => {
    const answer = await call('/?fake')
    expect(answer.headers.get('cache-control')).toBe('private, no-store')
    expect(answer.headers.get('content-security-policy')).toContain("default-src 'none'")
    expect(answer.headers.has('access-control-allow-origin')).toBe(false)
    expect(await answer.text()).not.toMatch(/<script|<link|<img|src=|NaN|undefined|Infinity/)
  })

  it('shows fake data only when asked, and says so', async () => {
    await send(started)
    await nextHour()
    const [real, made] = await Promise.all(['/', '/?fake'].map(async (path) => (await call(path)).text()))
    expect(real).toContain('<p class="big">1</p>')
    expect(real).not.toContain('This is fake data')
    expect(real).toContain('aria-checked="false" href="/?fake"')
    expect(made).toContain('This is fake data')
    expect(made).toContain('aria-checked="true" href="/"')
    expect(await numbers(), 'it saves nothing').toEqual({ [weekOf(Date.now())]: expect.anything() })
  })

  it('has fake data that fits together', () => {
    for (const now of [Date.UTC(2026, 11, 29), Date.UTC(2027, 0, 4), Date.UTC(2027, 7, 1)]) {
      const { weeks } = fake(now)
      expect(Object.keys(weeks).at(-1)).toBe(weekOf(now))
      for (const [name, all] of Object.entries(weeks)) {
        const sum = (what: string) => Object.values(all[what] ?? {}).reduce((a, b) => a + b, 0)
        const people = all.messages!.started! + all.messages!.week!
        expect([sum('system'), sum('version'), sum('build'), sum('ai')], name).toEqual(Array(4).fill(people))
        expect([sum('started_in'), sum('eggs')], name).toEqual(Array(2).fill(all.messages!.week))
        expect(sum('crashes')).toBe(all.messages!.crash)
        for (const [from, count] of Object.entries(all.started_in!)) {
          expect(count).toBeLessThanOrEqual(weeks[from]!.messages!.started!)
        }
      }
    }
  })

  it('works with every number of weeks, and with strange addresses', async () => {
    for (const path of ['/?weeks=8', '/?weeks=26', '/?weeks=0', '/?weeks=-1', '/?weeks=abc', '/?weeks=1e9', '/?fake=%3Cscript%3E&weeks=%22']) {
      const answer = await call(`${path}&fake`)
      expect([path, answer.status]).toEqual([path, 200])
      expect(await answer.text()).not.toMatch(/<script|NaN|undefined|Infinity/)
    }
  })

  it('knows when a week starts', () => {
    for (const day of ['2026-01-01', '2026-12-28', '2027-01-03', '2027-01-04', '2028-02-29', '2020-12-31']) {
      const start = startOf(weekOf(Date.parse(day)))
      expect(new Date(start).getUTCDay(), day).toBe(1)
      expect(Date.parse(day) - start, day).toBeGreaterThanOrEqual(0)
      expect(Date.parse(day) - start, day).toBeLessThan(7 * DAY)
    }
  })
})

describe('the downloads', () => {
  const file = (name: string, download_count: unknown) => ({ name, download_count })
  const releases = [
    {
      assets: [
        file('Clankemon-Setup-0.2.0.exe', 5),
        file('Clankemon-0.2.0-linux-x86_64.tar.gz', 3),
        file('Clankemon-0.2.0-mac-arm64.zip', 2),
        file('something-else.txt', 900)
      ]
    },
    { assets: [file('Clankemon-Setup-0.1.0-prealpha.1.exe', 7), file('Clankemon-Setup-0.0.9.exe', 'many'), {}] },
    {}
  ]
  const says = (answer: unknown, status = 200) =>
    vi.spyOn(globalThis, 'fetch').mockImplementation(async () => Response.json(answer, { status }))

  it('are counted by system, whatever GitHub says', () => {
    expect(countedIn(releases)).toEqual({ windows: 12, linux: 3, mac: 2 })
    expect(countedIn([])).toEqual({ windows: 0, linux: 0, mac: 0 })
    for (const strange of [null, 'no', { message: 'too often' }]) expect(countedIn(strange)).toBeUndefined()
  })

  it('come once an hour, without anything about us, and next to who said yes', async () => {
    vi.useFakeTimers({ toFake: ['Date'], now: Date.UTC(2027, 2, 2, 9) })
    const asked = says(releases)
    await nextHour()
    const [address, init] = asked.mock.calls[0]!
    expect(String(address)).toBe('https://api.github.com/repos/scottroemeschke/clankemon/releases?per_page=100')
    expect(Object.keys(init!.headers!)).toEqual(['accept', 'user-agent'])
    expect(await (await call('/')).text(), 'nobody knows when those were').toContain('This needs two weeks')

    vi.setSystemTime(Date.UTC(2027, 2, 9, 9))
    says([...releases, { assets: [file('Clankemon-Setup-0.3.0.exe', 4)] }])
    await send(started)
    await nextHour()
    const text = await (await call('/')).text()
    expect(text).toContain('<b>4 downloads</b><span>1 new person with statistics on</span>')
    expect(text).toContain('<b>1 of 4</b><span>Turned statistics on</span>')
    expect((await (await call('/numbers')).json<Numbers>()).downloads).toEqual({
      '2027-W09': { windows: 12, linux: 3, mac: 2 },
      '2027-W10': { windows: 16, linux: 3, mac: 2 }
    })
  })

  it('never stop the rest when GitHub says no, or nothing', async () => {
    vi.spyOn(console, 'error').mockImplementation(() => {})
    await send(started)
    says({ message: 'rate limit' }, 403)
    await nextHour()
    vi.spyOn(globalThis, 'fetch').mockRejectedValue(new Error('gone'))
    await nextHour()
    expect((await numbers())[weekOf(Date.now())]).toMatchObject({ messages: { started: 1 } })
    expect((await (await call('/numbers')).json<Numbers>()).downloads).toEqual({})
  })
})

describe('a flood', () => {
  const rows = async () => (await env.DB.prepare('SELECT count(*) AS n FROM messages').first<number>('n'))!
  const isFull = (day: string, what: string, count: number) =>
    env.DB.prepare('INSERT INTO today (day, what, count) VALUES (?, ?, ?)').bind(day, what, count).run()

  it('ends when the day is full, for everybody, and the next day it goes on', async () => {
    vi.spyOn(console, 'error').mockImplementation(() => {})
    vi.useFakeTimers({ toFake: ['Date'], now: Date.UTC(2027, 1, 1, 12) })
    await isFull('2027-02-01', 'all', A_DAY.all - 1)
    expect((await send({ ...started, once: once() })).status).toBe(204)
    for (let i = 0; i < 3; i++) expect((await send({ ...started, once: once() })).status).toBe(429)
    expect(await rows()).toBe(1)
    vi.setSystemTime(Date.UTC(2027, 1, 2, 0, 1))
    expect((await send({ ...started, once: once() })).status).toBe(204)
    await nextHour()
    const days = await env.DB.prepare('SELECT DISTINCT day FROM today').all<Sent>()
    expect(days.results).toEqual([{ day: '2027-02-02' }])
  })

  it('of crashes doesn’t stop the rest', async () => {
    vi.spyOn(console, 'error').mockImplementation(() => {})
    vi.useFakeTimers({ toFake: ['Date'], now: Date.UTC(2027, 1, 3, 12) })
    await isFull('2027-02-03', 'crash', A_DAY.crash)
    expect((await send(fromSource)).status).toBe(429)
    expect((await send(fromDownload)).status).toBe(429)
    expect((await send(started)).status).toBe(204)
    expect(await rows()).toBe(1)
  })
})

describe('Sentry', () => {
  it('gets a crash of a download, with the names of the functions', async () => {
    const sentry = pretendSentry()
    await send(fromDownload, { SENTRY_DSN: DSN })
    const [{ url, headers, event }] = sentry as [(typeof sentry)[number]]
    expect(url).toBe('https://o1.ingest.de.sentry.io/api/42/envelope/')
    expect(headers.get('x-sentry-auth')).toContain('sentry_key=abc123')
    expect([...headers.keys()].sort()).toEqual(['content-type', 'x-sentry-auth'])
    const { timestamp, ...rest } = event
    expect(timestamp).toBeCloseTo(Date.now() / 1000, -1)
    expect(rest).toEqual({
      event_id: fromDownload.once,
      platform: 'native',
      level: 'fatal',
      release: 'clankemon@1.0.0',
      environment: 'download',
      transaction: 'gpui-0.3.0/src/window.rs',
      tags: { system: 'windows-11', part: 'main', place: fromDownload.place, week: weekOf(Date.now()) },
      contexts: { os: { name: 'Windows', version: '11' } },
      exception: {
        values: [
          {
            type: 'panic',
            value: fromDownload.reason,
            mechanism: { type: 'panic', handled: false },
            // The oldest call first.
            stacktrace: {
              frames: [
                { function: 'gpui::window::Window::draw', filename: 'gpui-0.3.0/src/window.rs', lineno: 2210, in_app: false },
                { function: '<clankemon::home::Home as gpui::element::Render>::render', in_app: true },
                {
                  function: 'clankemon::home::collection::Home::rows::{{closure}}',
                  filename: 'crates/clankemon/src/home/collection.rs',
                  lineno: 212,
                  in_app: true
                }
              ]
            }
          }
        ]
      },
      sdk: { name: 'clankemon-server', version: '1', settings: { infer_ip: 'never' } }
    })
  })

  it('gets a crash without names, with its place', async () => {
    const sentry = pretendSentry()
    await send(fromSource, { SENTRY_DSN: DSN })
    const { event } = sentry[0]!
    expect(event.fingerprint).toEqual([fromSource.place, fromSource.reason])
    expect(event.exception.values[0].stacktrace.frames).toEqual([
      { filename: 'crates/clankemon/src/game.rs', lineno: 308, in_app: true }
    ])
  })

  it('gets nothing but crashes, and each one once', async () => {
    const sentry = pretendSentry()
    for (const example of [started, firstEgg, week, fromSource, fromSource]) await send(example, { SENTRY_DSN: DSN })
    await nextHour(Date.now(), { SENTRY_DSN: DSN })
    expect(sentry.map(({ event }) => event.event_id)).toEqual([fromSource.once])
  })

  it('gets it an hour later if it didn’t answer, or once somebody has set it up', async () => {
    vi.spyOn(console, 'error').mockImplementation(() => {})
    await send(fromSource)
    pretendSentry(429)
    await send(fromDownload, { SENTRY_DSN: DSN })
    vi.restoreAllMocks()
    const sentry = pretendSentry()
    await nextHour(Date.now(), { SENTRY_DSN: DSN })
    expect(sentry.map(({ event }) => event.event_id).sort()).toEqual([fromSource.once, fromDownload.once].sort())
    await nextHour(Date.now(), { SENTRY_DSN: DSN })
    expect(sentry).toHaveLength(2)
  })

  it('doesn’t get the same crash more than 100 times a week', async () => {
    const sentry = pretendSentry()
    for (let i = 0; i < 103; i++) await send({ ...fromSource, once: once() }, { SENTRY_DSN: DSN })
    await send(fromDownload, { SENTRY_DSN: DSN })
    expect(sentry).toHaveLength(101)
    expect(await saved(), 'all of them are counted').toHaveLength(104)
  })
})

describe('bug reports and wishes', () => {
  const wrote: Sent = { once: once(), version: '0.1.0-prealpha.4', build: 'download', system: 'windows-11', text: 'It <b>hides</b>.\n\nSometimes.' }
  const report = (path: string, body: unknown, from = `10.1.0.${++sender}`, settings: object = {}) => {
    const text = JSON.stringify(body)
    const headers = { 'cf-connecting-ip': from, 'content-length': String(new TextEncoder().encode(text).length) }
    return call(path, { method: 'POST', body: text, headers }, settings, {})
  }
  const kept = async () => (await env.DB.prepare('SELECT * FROM reports').all<Sent>()).results

  it('are taken as the program sends them', async () => {
    expect((await report('/bug', written.bug)).status).toBe(204)
    expect((await report('/wish', written.wish)).status).toBe(204)
    expect(await kept()).toEqual(expect.arrayContaining([expect.objectContaining(written.bug), expect.objectContaining(written.wish)]))
  })

  it('are kept with the day, and once, also when they come twice', async () => {
    for (let i = 0; i < 2; i++) expect((await report('/bug', { ...wrote, details: 'the log' })).status).toBe(204)
    expect((await report('/wish', { ...wrote, once: once(), text: ' 更多的狗 🐶 ' })).status).toBe(204)
    const rows = await kept()
    expect(rows).toHaveLength(2)
    expect(rows.find((row) => row.kind === 'bug')).toEqual({ ...wrote, kind: 'bug', day: new Date().toISOString().slice(0, 10), details: 'the log' })
    expect(rows.find((row) => row.kind === 'wish')).toMatchObject({ text: '更多的狗 🐶', details: null })
    expect(JSON.stringify(rows)).not.toContain('10.1.0.')
    expect(await saved()).toEqual([])
  })

  it.each<[string, string, unknown]>([
    ['/bug', 'text', ''],
    ['/bug', 'text', ' \n '],
    ['/bug', 'text', 'x'.repeat(4001)],
    ['/bug', 'text', 'a\u0000b'],
    ['/bug', 'text', 'a\u202eb'],
    ['/bug', 'text', 7],
    ['/bug', 'details', 'x'.repeat(24_001)],
    ['/bug', 'version', '1.0.0-me@example.com'],
    ['/bug', 'system', 'the one of Ada'],
    ['/bug', 'email', 'ada@example.com'],
    ['/wish', 'details', 'the log']
  ])('to %s with a wrong %s are refused', async (path, field, value) => {
    const answer = await report(path, { ...wrote, [field]: value })
    expect(answer.status).toBe(400)
    expect(await answer.text()).not.toContain('example.com')
    expect(await kept()).toEqual([])
  })

  it('are refused without a text, or when they’re far too long', async () => {
    const { text: _, ...rest } = wrote
    expect((await report('/bug', rest)).status).toBe(400)
    expect((await report('/bug', { ...wrote, details: 'x'.repeat(70_000) })).status).toBe(413)
    expect((await call('/bug')).status).toBe(405)
  })

  it('come slowly, and end when the day is full, without stopping the numbers', async () => {
    const answers = []
    for (let i = 0; i < 5; i++) answers.push((await report('/wish', { ...wrote, once: once() }, '10.2.0.1')).status)
    expect(answers.slice(0, 3)).toEqual([204, 204, 204])
    expect(answers).toContain(429)
    await env.DB.prepare("UPDATE today SET count = ? WHERE what = 'report'").bind(A_DAY.report).run()
    expect((await report('/bug', { ...wrote, once: once() })).status).toBe(429)
    expect((await send(started)).status).toBe(204)
  })

  it('are on a page behind the login, and nothing in them runs', async () => {
    vi.useFakeTimers({ now: Date.now() + 2 * DAY, toFake: ['Date'] })
    await report('/bug', { ...wrote, once: once(), details: '</pre><script>alert(1)</script>' })
    expect((await call('/reports', {}, {}, {})).status).toBe(404)
    const answer = await call('/reports')
    const page = await answer.text()
    expect(answer.headers.get('content-security-policy')).toContain("default-src 'none'")
    expect(page).toContain('It &#60;b&#62;hides&#60;/b&#62;.')
    expect(page).not.toContain('<script')
    expect(await (await call('/reports?fake')).text()).toContain('This is fake data.')
  })

  it('are deleted after a year', async () => {
    vi.useFakeTimers({ now: Date.now() + 4 * DAY, toFake: ['Date'] })
    await report('/wish', { ...wrote, once: once() })
    await nextHour(Date.now() + 364 * DAY)
    expect(await kept()).toHaveLength(1)
    await nextHour(Date.now() + 367 * DAY)
    expect(await kept()).toEqual([])
  })
})
