// Bug reports and wishes. Somebody writes them in the program, sees what's sent, and clicks *Send*. Unlike everything in
// messages.ts, they have a text by a person, so they're in a table of their own and never go to Sentry.

import { BUILD, type Check, ONCE, SYSTEM, text, whatsWrong } from './messages.ts'

/** A letter can take four bytes, and the log is mostly plain. */
export const LONGEST_REPORT = 64_000
const LONGEST_TEXT = 4_000
const LONGEST_DETAILS = 24_000
/** How many the dashboard shows. */
const SHOWN = 200
const A_YEAR = 365 * 86_400_000

export type Kind = 'bug' | 'wish'
type Sent = { once: string; version: string; build: string; system: string; text: string; details?: string }
export type Report = Omit<Sent, 'once' | 'details'> & { day: string; kind: Kind; details: string | null }

/** Something readable. Of the signs that nobody sees, only new lines and tabs. */
const readable = (most: number): Check => (value) =>
  typeof value === 'string' &&
  value.length <= most &&
  value.trim().length > 0 &&
  !/[\u0000-\u0008\u000b-\u001f\u007f\u202a-\u202e\u2066-\u2069]/.test(value)

const FIELDS = {
  once: ONCE,
  version: text(/^\d{1,3}\.\d{1,3}\.\d{1,3}(-[a-z]{1,10}\.\d{1,3})?$/),
  build: BUILD,
  system: SYSTEM,
  text: readable(LONGEST_TEXT)
}

/** The report, or which field is wrong. It never repeats the value. Only a bug can have details. */
export function checkReport(kind: Kind, value: unknown): { report: Sent } | { wrong: string } {
  if (typeof value !== 'object' || value === null || Array.isArray(value)) return { wrong: 'everything' }
  const sent = value as Record<string, unknown>
  const hasDetails = kind === 'bug' && Object.hasOwn(sent, 'details')
  const wrong = whatsWrong(sent, hasDetails ? { ...FIELDS, details: readable(LONGEST_DETAILS) } : FIELDS)
  return wrong ? { wrong } : { report: sent as Sent }
}

/** If the answer to the first try got lost, the same one comes again. */
export async function keep(db: D1Database, kind: Kind, report: Sent, now: number) {
  const { once, version, build, system, text, details } = report
  await db
    .prepare(
      `INSERT OR IGNORE INTO reports (once, day, kind, version, build, system, text, details)
       VALUES (?, ?, ?, ?, ?, ?, ?, ?)`
    )
    .bind(once, dayOf(now), kind, version, build, system, text.trim(), details ?? null)
    .run()
}

/** The newest day first. */
export async function reports(db: D1Database): Promise<Report[]> {
  const { results } = await db
    .prepare('SELECT day, kind, version, build, system, text, details FROM reports ORDER BY day DESC, once LIMIT ?')
    .bind(SHOWN)
    .all<Report>()
  return results
}

export const forget = (db: D1Database, now: number) =>
  db.prepare('DELETE FROM reports WHERE day < ?').bind(dayOf(now - A_YEAR))

export const dayOf = (ms: number) => new Date(ms).toISOString().slice(0, 10)
