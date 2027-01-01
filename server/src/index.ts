// What Clankemon sends arrives here, if somebody said yes. See docs/program/analytics.md.
//
// POST /send     one message, from anybody
// POST /bug      a bug report that somebody wrote, and /wish for a wish
// GET  /         the dashboard, only after Cloudflare's login. With /?fake, it shows made-up numbers
// GET  /reports  the bug reports and wishes
// GET  /numbers  the numbers as data

import { A_DAY } from './a-day.ts'
import { dashboard, reportsPage, viewOf } from './dashboard.ts'
import { askGitHub } from './downloads.ts'
import { fake, fakeReports } from './fake.ts'
import { type Crash, check, type Message } from './messages.ts'
import { checkReport, dayOf, type Kind, keep, LONGEST_REPORT, reports } from './reports.ts'
import { handOver } from './sentry.ts'
import { numbers, tidyUp } from './sums.ts'
import { weekOf } from './week.ts'

/** A crash with all its names has about 5 KB. */
const LONGEST = 16_000
/** Of one place, in one week. Sentry's free plan has 5,000 a month, and nobody needs the same crash more often. */
const SAME_CRASH = 100
/** So one hour with many crashes doesn't take all requests that a Worker may make. */
const AT_ONCE = 40

/** Where a report arrives, and what it is then. */
const REPORTS: Record<string, Kind> = { '/bug': 'bug', '/wish': 'wish' }

type Settings = Env & { SENTRY_DSN?: string }

export default {
  async fetch(request, env, context): Promise<Response> {
    try {
      const address = new URL(request.url)
      const { pathname, hostname } = address
      if (pathname === '/send') {
        return request.method === 'POST' ? await receive(request, env, context) : no(405)
      }
      const kind = Object.hasOwn(REPORTS, pathname) && REPORTS[pathname]
      if (kind) return request.method === 'POST' ? await receiveReport(kind, request, env) : no(405)
      // Cloudflare's login is in front of it, and says so here. Without that, there's nothing to see, also if somebody
      // forgets to turn it on. On your own computer, there's no login.
      if (!context.access && hostname !== 'localhost') return no(404)
      if (!['/', '/numbers', '/reports'].includes(pathname)) return no(404)
      if (request.method !== 'GET') return no(405)
      const headers = {
        'cache-control': 'private, no-store',
        'x-content-type-options': 'nosniff',
        'x-robots-tag': 'noindex',
        'referrer-policy': 'no-referrer'
      }
      if (pathname === '/numbers') {
        return Response.json(await numbers(env.DB), { headers })
      }
      const now = Date.now()
      const view = viewOf(address, now)
      const policy = "default-src 'none'; style-src 'unsafe-inline'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'"
      const page =
        pathname === '/reports'
          ? reportsPage(view.fake ? fakeReports(now) : await reports(env.DB), view)
          : dashboard(view.fake ? fake(now) : await numbers(env.DB), view)
      return new Response(page, {
        headers: { ...headers, 'content-security-policy': policy, 'content-type': 'text/html; charset=utf-8' }
      })
    } catch (error) {
      say('it broke', error)
      return no(503)
    }
  },

  async scheduled(event, env): Promise<void> {
    await tidyUp(env.DB, event.scheduledTime)
    try {
      await askGitHub(env.DB, event.scheduledTime)
    } catch (error) {
      say('GitHub can’t be reached', error)
    }
    if (!env.SENTRY_DSN) return
    const { results } = await env.DB.prepare('SELECT body FROM messages WHERE waits = 1 LIMIT ?')
      .bind(AT_ONCE)
      .all<{ body: string }>()
    for (const { body } of results) await toSentry(JSON.parse(body), env)
  }
} satisfies ExportedHandler<Settings>

async function receive(request: Request, env: Settings, context: ExecutionContext): Promise<Response> {
  const sent = await read(request, env.SLOWLY, LONGEST)
  if (sent instanceof Response) return sent
  const checked = check(sent.value)
  if ('wrong' in checked) return Response.json(checked, { status: 400 })
  const { message } = checked
  if (!(await hasRoom(isCrash(message) ? ['crash', 'all'] : ['all'], env))) return no(429, { 'retry-after': '3600' })
  if ((await save(message, env)) && isCrash(message)) context.waitUntil(toSentry(message, env))
  return new Response(null, { status: 204 })
}

async function receiveReport(kind: Kind, request: Request, env: Settings): Promise<Response> {
  const sent = await read(request, env.RARELY, LONGEST_REPORT)
  if (sent instanceof Response) return sent
  const checked = checkReport(kind, sent.value)
  if ('wrong' in checked) return Response.json(checked, { status: 400 })
  if (!(await hasRoom(['report'], env))) return no(429, { 'retry-after': '3600' })
  await keep(env.DB, kind, checked.report, Date.now())
  return new Response(null, { status: 204 })
}

/** What was sent, or the answer if it's too much, too long or no JSON. */
async function read(request: Request, limit: RateLimit, longest: number): Promise<{ value: unknown } | Response> {
  // It's only looked at here, to slow somebody down, and it isn't saved.
  const { success } = await limit.limit({ key: network(request.headers.get('cf-connecting-ip') ?? '') })
  if (!success) return no(429, { 'retry-after': '60' })
  if (Number(request.headers.get('content-length') ?? longest + 1) > longest) return no(413)
  try {
    return { value: await request.json() }
  } catch {
    return Response.json({ wrong: 'everything' }, { status: 400 })
  }
}

/** The day that's full, so that a flood doesn't even reach the database anymore. */
const full: Partial<Record<keyof typeof A_DAY, string>> = {}

/** Counts it, or says that there's no room anymore today. The program keeps the message and tries again later. */
async function hasRoom(kinds: (keyof typeof A_DAY)[], env: Settings): Promise<boolean> {
  const day = dayOf(Date.now())
  for (const what of kinds) {
    if (full[what] === day) return false
    const count = await env.DB.prepare(
      `INSERT INTO today (day, what, count) VALUES (?1, ?2, 1)
       ON CONFLICT DO UPDATE SET count = count + 1 WHERE count < ?3 RETURNING count`
    )
      .bind(day, what, A_DAY[what])
      .first<number>('count')
    if (count === null) {
      full[what] = day
      console.error(`no more room today: ${what}`)
      return false
    }
  }
  return true
}

/** Says if it's new. If the answer to the first try got lost, the program sends it again. */
async function save(message: Message, env: Settings): Promise<boolean> {
  const week = weekOf(Date.now())
  let waits = 0
  if (isCrash(message)) {
    const same = await env.DB.prepare(
      "SELECT count(*) AS count FROM messages WHERE week = ? AND kind = 'crash' AND json_extract(body, '$.place') = ?"
    )
      .bind(week, message.place)
      .first<number>('count')
    waits = Number((same ?? 0) < SAME_CRASH)
  }
  const { meta } = await env.DB.prepare(
    'INSERT OR IGNORE INTO messages (once, week, kind, body, waits) VALUES (?, ?, ?, ?, ?)'
  )
    .bind(message.once, week, message.message, JSON.stringify(message), waits)
    .run()
  return meta.changes > 0
}

function isCrash(message: Message): message is Crash {
  return message.message === 'crash'
}

/** If it doesn't work, it stays in the database, and the next hour tries again. */
async function toSentry(crash: Crash, env: Settings) {
  if (!env.SENTRY_DSN) return
  try {
    const week = await env.DB.prepare('SELECT week FROM messages WHERE once = ? AND waits = 1')
      .bind(crash.once)
      .first<string>('week')
    if (week && (await handOver(crash, week, env.SENTRY_DSN, Date.now()))) {
      await env.DB.prepare('UPDATE messages SET waits = 0 WHERE once = ?').bind(crash.once).run()
    }
  } catch (error) {
    say('Sentry can’t be reached', error)
  }
}

/** With IPv6, everybody has a whole network of addresses, and could use a new one each time. */
function network(address: string): string {
  if (!address.includes(':')) return address
  const [start = '', end] = address.split('::')
  const [left, right] = [start, end ?? ''].map((part) => part.split(':').filter(Boolean)) as [string[], string[]]
  const missing = end === undefined ? 0 : 8 - left.length - right.length
  return [...left, ...Array(Math.max(missing, 0)).fill('0'), ...right].slice(0, 4).join(':')
}

function no(status: number, headers?: HeadersInit): Response {
  return new Response(null, { status, headers })
}

/** Only what kind of problem it is. Its text could have something of the message in it. */
function say(what: string, error: unknown) {
  console.error(`${what}: ${error instanceof Error ? error.name : 'something'}`)
}
