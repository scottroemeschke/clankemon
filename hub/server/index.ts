import fs from 'node:fs'
import http from 'node:http'
import path from 'node:path'
import { pipeline } from 'node:stream'
import { build } from 'vite'
import type { Anchor, HubState } from '../shared/types.ts'
import { listDocs, readSource, renderDoc } from './docs.ts'
import { DOCS, inside, insideDocs } from './paths.ts'
import { addresses, createGate, phoneKey, spaced } from './phone.ts'
import {
  allThreads,
  createThread,
  getPresence,
  prepareThreads,
  remove,
  reopen,
  replyAsYou,
  resolve,
} from './threads.ts'
import { watchTree } from './watch.ts'

const PORT = Number(process.env.HUB_PORT ?? 4440)
/** A second port for a phone in the same network. It asks for a key, and is off unless asked for. */
const PHONE = process.argv.includes('--phone')
const PHONE_PORT = PORT + 1

/** What a page may show. Nothing else in the docs folder is ever sent as a file. */
const MEDIA: Record<string, string> = {
  '.svg': 'image/svg+xml',
  '.png': 'image/png',
  '.jpg': 'image/jpeg',
  '.webp': 'image/webp',
  '.wav': 'audio/wav',
  '.ogg': 'audio/ogg',
  '.mp3': 'audio/mpeg',
  '.mp4': 'video/mp4',
  '.webm': 'video/webm',
}
const WEB_TYPES: Record<string, string> = {
  '.html': 'text/html; charset=utf-8',
  '.js': 'text/javascript',
  '.css': 'text/css',
  '.woff2': 'font/woff2',
}
/** Git ignores this folder already, and it's made again at each start. */
const WEB = path.join(import.meta.dirname, '../node_modules/.web')

class BadRequest extends Error {}

/**
 * Only this computer's own pages may talk to this server. Comments become instructions to an
 * agent, so another website must not be able to post one through your browser.
 */
function allowed(req: http.IncomingMessage): boolean {
  const host = req.headers.host ?? ''
  return /^(localhost|127\.0\.0\.1):\d+$/.test(host) && fromThisPage(req)
}

function fromThisPage(req: http.IncomingMessage): boolean {
  if (req.method === 'GET') return true
  return (
    req.headers.origin === `http://${req.headers.host}` &&
    (req.headers['content-type'] ?? '').startsWith('application/json')
  )
}

async function readBody(req: http.IncomingMessage, most = 100_000): Promise<string> {
  let body = ''
  for await (const chunk of req) {
    body += chunk
    if (body.length > most) throw new BadRequest('That comment is too long')
  }
  return body
}

async function readJson(req: http.IncomingMessage): Promise<Record<string, unknown>> {
  const value: unknown = JSON.parse((await readBody(req)) || '{}')
  if (!value || typeof value !== 'object') throw new BadRequest('Expected an object')
  return value as Record<string, unknown>
}

function text(value: unknown): string {
  if (typeof value !== 'string' || !value.trim()) throw new BadRequest('Write something first')
  return value.trim()
}

function anchor(value: unknown): Anchor {
  const a = value as Partial<Record<string, unknown>> | undefined
  const heading = typeof a?.heading === 'string' ? { heading: a.heading } : {}
  if (a?.kind === 'page') return { kind: 'page' }
  if (a?.kind === 'text' && typeof a.quote === 'string' && a.quote.trim())
    return {
      kind: 'text',
      quote: a.quote,
      prefix: String(a.prefix ?? ''),
      suffix: String(a.suffix ?? ''),
      ...heading,
    }
  if (a?.kind === 'figure' && typeof a.figure === 'string')
    return {
      kind: 'figure',
      figure: a.figure,
      x: Number(a.x) || 0,
      y: Number(a.y) || 0,
      ...heading,
    }
  throw new BadRequest('Nothing was selected')
}

const listeners = new Set<http.ServerResponse>()
const announce = () => {
  for (const res of listeners) res.write('data: changed\n\n')
}

async function api(req: http.IncomingMessage, res: http.ServerResponse, url: URL) {
  const send = (value: unknown, status = 200) => {
    res.writeHead(status, { 'content-type': 'application/json', 'cache-control': 'no-store' })
    res.end(JSON.stringify(value))
  }
  const route = `${req.method} ${url.pathname}`

  if (route === 'GET /api/state') {
    const state: HubState = {
      docs: listDocs(),
      threads: allThreads(),
      presence: getPresence(),
    }
    return send(state)
  }
  if (route === 'GET /api/doc') {
    const doc = renderDoc(url.searchParams.get('path') ?? '')
    return doc ? send(doc) : send({ error: 'That page no longer exists' }, 404)
  }
  if (route === 'GET /api/events') {
    res.writeHead(200, { 'content-type': 'text/event-stream', 'cache-control': 'no-store' })
    res.write(': connected\n\n')
    listeners.add(res)
    req.on('close', () => listeners.delete(res))
    return
  }
  if (route === 'POST /api/threads') {
    const body = await readJson(req)
    const doc = String(body.doc)
    if (readSource(doc) === null) throw new BadRequest('That page no longer exists')
    return send(createThread('you', doc, anchor(body.anchor), text(body.text)), 201)
  }
  const [, id = '', action = ''] =
    /^\/api\/threads\/([a-z0-9]{6})(?:\/(\w+))?$/.exec(url.pathname) ?? []
  if (id && req.method === 'POST') {
    const body = await readJson(req)
    if (action === 'reply') return send(replyAsYou(id, text(body.text)))
    if (action === 'resolve') return send(resolve(id))
    if (action === 'reopen') return send(reopen(id))
  }
  if (id && req.method === 'DELETE') {
    remove(id)
    return send({})
  }
  send({ error: 'Not found' }, 404)
}

const isFile = (full: string) => fs.statSync(full, { throwIfNoEntry: false })?.isFile()

/** A picture, a sound or a video from the docs. */
function media(req: http.IncomingMessage, res: http.ServerResponse, url: URL) {
  const wanted = decodeURIComponent(url.pathname.slice('/files/'.length))
  const full = insideDocs(wanted)
  const type = MEDIA[path.extname(wanted)]
  if (!full || !type || !isFile(full)) return res.writeHead(404).end()
  // Sandboxed: an SVG opened directly must not run scripts here.
  const headers = {
    'content-type': type,
    'content-security-policy': "sandbox; default-src 'none'; style-src 'unsafe-inline'",
    'cache-control': 'no-cache',
  }
  if (type.startsWith('image/')) return sendFile(res.writeHead(200, headers), full)
  sendInParts(req, res, full, headers)
}

const sendFile = (res: http.ServerResponse, full: string, part = {}) =>
  // When it can't be read, or the browser leaves early, only this answer ends.
  void pipeline(fs.createReadStream(full, part), res, () => {})

/** An iPhone only plays what it may ask for in parts. */
function sendInParts(
  req: http.IncomingMessage,
  res: http.ServerResponse,
  full: string,
  headers: http.OutgoingHttpHeaders
) {
  const size = fs.statSync(full).size
  const always = { ...headers, 'accept-ranges': 'bytes' }
  const [asked, from = '', to = ''] = /^bytes=(\d*)-(\d*)$/.exec(req.headers.range ?? '') ?? []
  if (!asked || (!from && !to))
    return sendFile(res.writeHead(200, { ...always, 'content-length': size }), full)
  const start = from ? Number(from) : Math.max(0, size - Number(to))
  const end = from && to ? Math.min(Number(to), size - 1) : size - 1
  if (start > end) return res.writeHead(416, { 'content-range': `bytes */${size}` }).end()
  res.writeHead(206, {
    ...always,
    'content-range': `bytes ${start}-${end}/${size}`,
    'content-length': end - start + 1,
  })
  sendFile(res, full, { start, end })
}

/** The page itself, as Vite built it. */
function web(res: http.ServerResponse, url: URL) {
  const wanted = decodeURIComponent(url.pathname.slice(1)) || 'index.html'
  const full = inside(WEB, wanted)
  const type = WEB_TYPES[path.extname(wanted)]
  if (!full || !type || !isFile(full)) return res.writeHead(404).end()
  res.writeHead(200, {
    'content-type': type,
    'cache-control': 'no-cache',
    // No other website may show this page in a frame, and nothing on it may load from elsewhere.
    'content-security-policy':
      "default-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data:; font-src 'self' data:; frame-ancestors 'none'",
  })
  sendFile(res, full)
}

async function serve(req: http.IncomingMessage, res: http.ServerResponse) {
  const url = new URL(`http://localhost${req.url}`)
  if (url.pathname.startsWith('/api/')) return api(req, res, url)
  if (req.method !== 'GET') return void res.writeHead(405).end()
  if (url.pathname.startsWith('/files/')) return void media(req, res, url)
  web(res, url)
}

/** Whatever goes wrong with one request is the answer to it, and never stops the server. */
const listener =
  (handle: (req: http.IncomingMessage, res: http.ServerResponse) => Promise<void>) =>
  (req: http.IncomingMessage, res: http.ServerResponse) => {
    handle(req, res).catch((error: Error) => {
      const theirs = [BadRequest, SyntaxError, URIError].some((kind) => error instanceof kind)
      if (!res.headersSent)
        res.writeHead(theirs ? 400 : 500, { 'content-type': 'application/json' })
      res.end(JSON.stringify({ error: error.message }))
    })
  }

function openToPhone() {
  const key = phoneKey()
  const gate = createGate(key)
  const phone = http.createServer(
    listener(async (req, res) => {
      if (gate.knows(req)) {
        if (!fromThisPage(req)) return void res.writeHead(403).end('Forbidden')
        return serve(req, res)
      }
      const html = { 'content-type': 'text/html; charset=utf-8', 'cache-control': 'no-store' }
      if (req.method !== 'POST' || req.url !== '/unlock')
        return void res.writeHead(401, html).end(gate.page(''))
      const given = new URLSearchParams(await readBody(req, 1_000)).get('key') ?? ''
      const result = gate.unlock(given)
      if ('error' in result)
        return void res.writeHead(result.status, html).end(gate.page(result.error))
      res.writeHead(303, { location: '/', 'set-cookie': result.cookie }).end()
    })
  )
  phone.listen(PHONE_PORT, '0.0.0.0', () => {
    const at = addresses().map((address) => `http://${address}:${PHONE_PORT}`)
    process.stdout.write(`For your phone: ${at.join(' or ')}, key ${spaced(key)}\n`)
  })
}

prepareThreads()
await build({
  configFile: false,
  root: path.join(import.meta.dirname, '../web'),
  logLevel: 'warn',
  // Mermaid is large, and this page only ever comes from your own computer.
  build: { outDir: WEB, emptyOutDir: true, chunkSizeWarningLimit: 5_000 },
})

watchTree(DOCS, announce)
let presence = getPresence()
setInterval(() => {
  const current = getPresence()
  if (current !== presence) announce()
  presence = current
}, 2_000)

const server = http.createServer(
  listener(async (req, res) => {
    if (!allowed(req)) return void res.writeHead(403).end('Forbidden')
    return serve(req, res)
  })
)
server.listen(PORT, '127.0.0.1', () => {
  process.stdout.write(`Docs hub: http://localhost:${PORT}\n`)
  if (PHONE) openToPhone()
})
