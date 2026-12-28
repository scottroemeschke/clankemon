// Written by Clankemon, so that it sees what OpenCode is doing.
// Disconnecting OpenCode takes it away again. If you change it, the next connect overwrites it.
import { spawn } from "node:child_process"

const PROGRAM = "clankemon"
const HARNESS = "opencode"

// Only one hook program runs at a time. What happens meanwhile goes into the next one,
// so everything stays in its order. OpenCode never waits for it.
let waiting = []
let sending

function send(report) {
  waiting.push(report)
  sending ??= sendAll().finally(() => (sending = undefined))
}

async function sendAll() {
  while (waiting.length > 0) await run(JSON.stringify({ reports: waiting.splice(0) }))
}

function run(text) {
  return new Promise((done) => {
    try {
      const options = { stdio: ["pipe", "ignore", "ignore"], windowsHide: true, detached: process.platform !== "win32" }
      const hook = spawn(PROGRAM, ["hook", HARNESS], options)
      hook.on("error", done)
      hook.on("close", done)
      hook.stdin.on("error", () => {})
      hook.stdin.end(text)
    } catch {
      done()
    }
  })
}

const short = (text, start = 1500, end = 2500) =>
  typeof text !== "string" || text.length <= start + end ? text : `${text.slice(0, start)} … ${text.slice(-end)}`

/** Only what says what the tool is about, and not the whole text of a file. */
function small(input) {
  const texts = Object.entries(input ?? {}).filter(([, value]) => typeof value === "string")
  const result = Object.fromEntries(texts.map(([key, value]) => [key, key === "patchText" ? short(value, 20000, 0) : short(value, 1000, 200)]))
  const question = input?.questions?.[0]?.question
  return question ? { ...result, questions: [{ question: short(question) }] } : result
}

/** Before the program ends, what's still waiting has to go out. That never takes long. */
const sent = () => Promise.race([sending, new Promise((done) => setTimeout(done, 1500))])
