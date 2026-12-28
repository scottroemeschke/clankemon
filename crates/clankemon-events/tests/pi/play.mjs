// Plays recorded events of pi to our plugin: node play.mjs <plugin> <version> <events>
// They were recorded in a terminal with a plugin that writes each event down, and with a pretend model.
import { readFileSync } from "node:fs"
import { pathToFileURL } from "node:url"

const [, , plugin, , file] = process.argv
const { default: clankemon } = await import(pathToFileURL(plugin))
const handlers = new Map()
clankemon({ on: (name, handler) => handlers.set(name, handler) })
for (const line of readFileSync(file, "utf8").trim().split("\n")) {
  const { event, cwd, session } = JSON.parse(line)
  const context = { cwd, sessionManager: { getSessionId: () => session } }
  // pi waits for what a handler gives back, and only a handler that says something changes what it does.
  const said = await handlers.get(event.type)?.(event, context)
  if (said !== undefined) throw new Error(`${event.type} said something`)
}
// Something that we don't expect mustn't reach pi either.
for (const handler of handlers.values()) await handler({}, {})
