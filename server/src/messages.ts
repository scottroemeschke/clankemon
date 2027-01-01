// The whole list of what may arrive. Whatever isn't here is refused, also a field too many. The program has the same
// list in `crates/clankemon-counts/src/message.rs`, and the tests of both read the same examples.
//
// To stop a message without a new version of the program, delete it from `LIST` and deploy.

import { isWeek, weekOf } from './week.ts'

/** Says whether a value may be there. */
export type Check = (value: unknown) => boolean

export const text = (pattern: RegExp): Check => (value) => typeof value === 'string' && pattern.test(value)
const oneOf = (...words: string[]): Check => (value) => typeof value === 'string' && words.includes(value)
const number = (least: number, most: number): Check => (value) =>
  Number.isInteger(value) && (value as number) >= least && (value as number) <= most
const listOf = (most: number, check: Check): Check => (value) =>
  Array.isArray(value) && value.length <= most && value.every(check) && new Set(value).size === value.length

export const ONCE = text(/^[0-9a-f]{32}$/)
export const BUILD = oneOf('download', 'source')
export const SYSTEM = text(
  /^(windows-1[01]|macos-[1-9]\d|linux-(gnome|kde|xfce|cinnamon|mate|cosmic|sway|hyprland|other)|other)$/
)

const EVERY = {
  message: oneOf('started', 'first-egg', 'week', 'crash'),
  once: ONCE,
  version: text(/^\d{1,3}\.\d{1,3}\.\d{1,3}$/),
  build: BUILD,
  system: SYSTEM
}
const AI = oneOf('openrouter', 'local', 'other', 'off')
/** In our code, or in a library: `crates/clankemon/src/game.rs:308`. Never a whole path. */
const PLACE = text(/^(?=.{4,160}$)[A-Za-z][\w.+-]*(\/[\w.+-]+)*\.rs:\d{1,6}$/)
/** `<clankemon::home::Home as gpui::Render>::render::{{closure}}` */
const FUNCTION = text(/^[\w<&*[({][\w .,:;'<>&*()[\]{}=$#+-]{0,299}$/)

const LIST: Record<string, Record<string, Check>> = {
  started: { connected: (value) => typeof value === 'boolean', ai: AI },
  'first-egg': {},
  week: {
    started_in: (value) => isWeek(value) && value >= '2026-W50' && value <= weekOf(Date.now() + 86_400_000),
    agents: listOf(20, oneOf('claude-code', 'codex', 'opencode', 'copilot', 'antigravity', 'pi', 'qwen-code')),
    eggs: oneOf('0', '1-2', '3-5', 'more'),
    ended_badly: number(0, 99),
    ai: AI
  },
  crash: {
    place: PLACE,
    part: text(/^[A-Za-z][\w -]{0,39}$/),
    // Without quotes, slashes and @, so there's no path, address or email in it.
    reason: text(/^[A-Za-z][\w .,:;'`()&<>=!?+-]{0,199}$/),
    // Who called whom, the last one first. All of them are names from the code.
    frames: (value) => Array.isArray(value) && value.length <= 30 && value.every(isFrame)
  }
}

function isFrame(value: unknown): boolean {
  if (typeof value !== 'object' || value === null) return false
  const { function: name, place, ...more } = value as Record<string, unknown>
  return FUNCTION(name) && (place === undefined || PLACE(place)) && Object.keys(more).length === 0
}

export type Message = { message: string; once: string }

export type Crash = Message & {
  message: 'crash'
  version: string
  build: string
  system: string
  place: string
  part: string
  reason: string
  frames: { function: string; place?: string }[]
}

/** The message, or which field is wrong. It never repeats the value: somebody could read it in a log. */
export function check(value: unknown): { message: Message } | { wrong: string } {
  if (typeof value !== 'object' || value === null || Array.isArray(value)) return { wrong: 'everything' }
  const sent = value as Record<string, unknown>
  const own = typeof sent.message === 'string' && Object.hasOwn(LIST, sent.message) && LIST[sent.message]
  if (!own) return { wrong: 'message' }
  const wrong = whatsWrong(sent, { ...EVERY, ...own })
  return wrong ? { wrong } : { message: sent as Message }
}

/** The first field that's missing, wrong or too much. */
export function whatsWrong(sent: Record<string, unknown>, fields: Record<string, Check>): string | undefined {
  for (const [field, isFine] of Object.entries(fields)) {
    if (!Object.hasOwn(sent, field) || !isFine(sent[field])) return field
  }
  if (Object.keys(sent).some((field) => !Object.hasOwn(fields, field))) return 'a field that isn’t on the list'
}
