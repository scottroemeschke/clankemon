import { randomInt, timingSafeEqual } from 'node:crypto'
import fs from 'node:fs'
import type http from 'node:http'
import { networkInterfaces } from 'node:os'
import path from 'node:path'
import { WORK } from './paths.ts'
import { prepareThreads } from './threads.ts'

const COOKIE = 'docs_hub_key'
const MONTH_S = 30 * 24 * 60 * 60
// No 0, 1, i, l or o, because the key gets typed on a phone.
const LETTERS = '23456789abcdefghjkmnpqrstuvwxyz'
const LENGTH = 12
const MAX_WRONG = 10
const PAUSE_MS = 60_000

const tidy = (key: string) => key.toLowerCase().replace(/[^a-z0-9]/g, '')

/** Made once and kept, so the phone stays signed in after a restart. */
export function phoneKey(): string {
  const file = path.join(WORK, 'phone-key')
  if (fs.existsSync(file)) return fs.readFileSync(file, 'utf8').trim()
  const key = Array.from({ length: LENGTH }, () => LETTERS[randomInt(LETTERS.length)]).join('')
  prepareThreads()
  fs.writeFileSync(file, `${key}\n`, { mode: 0o600 })
  return key
}

/** `abcdefghjkmn` reads better as `abcd efgh jkmn`. */
export const spaced = (key: string) => key.replace(/(.{4})(?=.)/g, '$1 ')

/** Where a phone in the same network finds this computer. */
export const addresses = () =>
  Object.values(networkInterfaces())
    .flatMap((all) => all ?? [])
    .filter((one) => one.family === 'IPv4' && !one.internal)
    .map((one) => one.address)

const page = (message: string) => `<!doctype html>
<meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1">
<title>Docs hub</title>
<style>
  body { font: 17px/1.5 system-ui, sans-serif; margin: 15vh auto; max-width: 20rem; padding: 0 20px }
  label, input, button { display: block; width: 100%; box-sizing: border-box }
  input, button { font: inherit; padding: 12px; margin-top: 10px; border-radius: 6px; border: 1px solid #889 }
  button { background: #1f4a40; color: #fff; border: 0; font-weight: 600 }
</style>
<form method="post" action="/unlock">
  <label for="key">The key that the terminal shows</label>
  <input id="key" name="key" autocapitalize="none" autocomplete="off" autocorrect="off" spellcheck="false" required>
  <button>Open</button>
  <p role="alert">${message}</p>
</form>`

/** Anyone on the same network can reach the phone's port, so nothing is served without the key. */
export function createGate(key: string, now = Date.now) {
  let wrong = 0
  let pausedUntil = 0

  const matches = (given: string) => {
    const [a, b] = [Buffer.from(tidy(given)), Buffer.from(key)]
    return a.length === b.length && timingSafeEqual(a, b)
  }

  return {
    knows(req: http.IncomingMessage): boolean {
      const cookie = new RegExp(`(?:^|;\\s*)${COOKIE}=([^;]*)`).exec(req.headers.cookie ?? '')
      return matches(cookie?.[1] ?? '')
    },

    /** What to answer when someone sends a key: the cookie, or why not. */
    unlock(given: string): { cookie: string } | { error: string; status: number } {
      if (now() < pausedUntil)
        return { error: 'Too many wrong keys. Wait a minute, then try again.', status: 429 }
      if (matches(given)) {
        wrong = 0
        return {
          cookie: `${COOKIE}=${key}; Path=/; HttpOnly; SameSite=Strict; Max-Age=${MONTH_S}`,
        }
      }
      wrong++
      if (wrong >= MAX_WRONG) {
        wrong = 0
        pausedUntil = now() + PAUSE_MS
      }
      return { error: 'That key is wrong. Check it and try again.', status: 401 }
    },

    page,
  }
}
