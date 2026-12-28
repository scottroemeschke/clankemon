// Plays recorded events of OpenCode to our plugin: node play.mjs <plugin> <1 or 2> <events>
import { readFileSync } from "node:fs"
import { pathToFileURL } from "node:url"

const [, , plugin, version, file] = process.argv
const { default: clankemon } = await import(pathToFileURL(plugin))
const events = readFileSync(file, "utf8").trim().split("\n").map((line) => JSON.parse(line))
const directory = (id) => (id === "ses_elsewhere" ? "/tmp/other" : "/tmp/project")

if (version === "1") {
  // Some versions of OpenCode 1 call this too. Nothing may happen then.
  clankemon.setup({ session: {} })
  const get = async ({ path: { id } }) => ({ data: { id, directory: directory(id) } })
  const hooks = await clankemon.server({ client: { session: { get } }, directory: "/tmp/project" })
  for (const event of events) {
    if (event.message) await hooks["chat.message"](event.message.i, event.message.o)
    else await hooks.event({ event })
  }
  await hooks.dispose()
} else {
  const get = async ({ sessionID: id }) => ({ id, location: { directory: directory(id) } })
  const context = {
    session: { get },
    location: { directory: "/tmp/project" },
    event: { subscribe: () => events.values() },
  }
  // OpenCode can load the plugin twice for one folder. Then only one of them reports.
  const stops = [clankemon.setup(context), clankemon.setup(context)]
  await new Promise((done) => setTimeout(done, 100))
  for (const stop of stops) await stop()
}
