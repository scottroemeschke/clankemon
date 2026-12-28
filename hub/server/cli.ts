/**
 * How an agent works through comments. ../README.md says when to use what.
 *
 *   list [--all]                       threads waiting for the agent, or every thread
 *   show <id>                          one thread in full
 *   start <id>                         mark it in progress and snapshot the docs
 *   reply <id> --addressed|--question  reply from stdin; --at "text" moves the highlight
 *   move <id> <page> --at "text"      pin a thread somewhere else, on any page
 *   ask <page> --at "text"             start a thread, message from stdin
 *   wait                               block until new comments arrive, print them, exit
 */
import fs from 'node:fs'
import { parseArgs } from 'node:util'
import type { Thread } from '../shared/types.ts'
import { plainText, readSource } from './docs.ts'
import {
  allThreads,
  createThread,
  getThread,
  moveThread,
  replyAsAgent,
  setPresence,
  startWork,
} from './threads.ts'

/** Long enough to finish a run of comments before the agent starts on the first. */
const QUIET_MS = 15_000

const { values, positionals } = parseArgs({
  allowPositionals: true,
  options: {
    all: { type: 'boolean' },
    addressed: { type: 'boolean' },
    question: { type: 'boolean' },
    at: { type: 'string' },
  },
})
const [command, target = '', destination = ''] = positionals

const print = (s: string) => process.stdout.write(`${s}\n`)
function fail(message: string): never {
  process.stderr.write(`${message}\n`)
  process.exit(1)
}

function describe(t: Thread): string {
  const where =
    t.anchor.kind === 'text'
      ? `on "${t.anchor.quote.replace(/\s+/g, ' ').slice(0, 300)}"`
      : t.anchor.kind === 'figure'
        ? `on figure ${t.anchor.figure} at ${Math.round(t.anchor.x)}% across, ${Math.round(t.anchor.y)}% down`
        : 'on the whole page'
  const heading =
    t.anchor.kind !== 'page' && t.anchor.heading ? ` (under "${t.anchor.heading}")` : ''
  const messages = t.messages.map((m) => `  ${m.by}: ${m.text.replace(/\n/g, '\n    ')}`).join('\n')
  return `[${t.id}] ${t.state} | ${t.doc}\n  ${where}${heading}\n${messages}`
}

const waiting = () => allThreads().filter((t) => t.state === 'agent')
const lastWord = (t: Thread) => Date.parse(t.messages.at(-1)?.at ?? '')
/** Not started yet, or you wrote something more after that. */
const isNew = (t: Thread) => !t.workingSince || lastWord(t) > Date.parse(t.workingSince)

/** Refuse a highlight that isn't on the page, rather than leave a comment pointing nowhere. */
function checkQuote(doc: string, quote: string) {
  const source = readSource(doc)
  if (source === null) fail(`No such page: ${doc}`)
  if (!plainText(source).includes(quote.replace(/\s+/g, ' ').trim()))
    fail(`That text isn't on ${doc}. Copy it as it reads on screen, without markdown.`)
}

function stdin(): string {
  const message = fs.readFileSync(0, 'utf8').trim()
  return message || fail('Pass the message on stdin.')
}

switch (command) {
  case 'list': {
    const threads = values.all ? allThreads() : waiting()
    print(threads.length ? threads.map(describe).join('\n\n') : 'Nothing is waiting.')
    break
  }
  case 'show': {
    const thread = getThread(target)
    print(thread ? JSON.stringify(thread, null, 2) : fail(`No thread ${target}`))
    break
  }
  case 'start':
    startWork(target)
    print(`Started ${target}.`)
    break
  case 'reply': {
    if (values.addressed === values.question) fail('Pass either --addressed or --question.')
    const thread = getThread(target) ?? fail(`No thread ${target}`)
    if (values.at) checkQuote(thread.doc, values.at)
    replyAsAgent(target, stdin(), { addressed: !!values.addressed, quote: values.at })
    print(`Replied to ${target}.`)
    break
  }
  case 'move': {
    const quote = values.at ?? fail('Pass --at "text" to say where it goes.')
    checkQuote(destination, quote)
    moveThread(target, destination, quote)
    print(`Moved ${target} to ${destination}.`)
    break
  }
  case 'ask': {
    if (values.at) checkQuote(target, values.at)
    else if (readSource(target) === null) fail(`No such page: ${target}`)
    const anchor = values.at
      ? { kind: 'text' as const, quote: values.at }
      : { kind: 'page' as const }
    print(`Started ${createThread('agent', target, anchor, stdin()).id}.`)
    break
  }
  case 'wait': {
    for (;;) {
      setPresence('listening')
      const threads = waiting().filter(isNew)
      const latest = Math.max(...threads.map(lastWord))
      if (threads.length && Date.now() - latest > QUIET_MS) {
        setPresence('working')
        print(threads.map(describe).join('\n\n'))
        break
      }
      await new Promise((r) => setTimeout(r, 1_000))
    }
    break
  }
  default:
    fail('Commands: list, show, start, reply, move, ask, wait. See README.md.')
}
