// The events: https://docs.earendil.com/pi/latest/extensions. pi runs this file inside of itself,
// so a mistake in here mustn't reach it.
export default function follow(pi) {
  const calls = new Map()
  let busy = false
  let asking = 0
  let last

  const on = (name, act) =>
    pi.on(name, (event, ctx) => {
      try {
        const tell = (type, more) =>
          send({ at: Date.now(), type, session: ctx.sessionManager.getSessionId(), directory: ctx.cwd, ...more })
        return act(event, tell)
      } catch {}
    })
  const text = (content) =>
    (Array.isArray(content) ? content : []).filter((part) => part.type === "text").map((part) => part.text).join("\n")

  // When you reload its plugins, the same session goes on.
  on("session_start", ({ reason }, tell) => {
    if (reason !== "reload") tell("started", { resumed: reason === "resume" })
  })
  on("session_shutdown", ({ reason }, tell) => {
    if (reason !== "reload") tell("gone", { why: reason })
    return sent().then(() => {})
  })
  on("input", ({ source, text }, tell) => {
    // Another plugin can write too, and that isn't you.
    if (source === "extension") return
    busy = true
    last = undefined
    tell("message", { text: short(text) })
  })
  on("tool_execution_start", ({ toolCallId, toolName: tool, args }, tell) => {
    busy = true
    calls.set(toolCallId, { input: small(args), at: Date.now() })
    tell("tool.started", { tool, input: small(args) })
  })
  on("tool_execution_end", ({ toolCallId, toolName: tool, result, isError, durationMs }, tell) => {
    const { input, at } = calls.get(toolCallId) ?? { at: Date.now() }
    calls.delete(toolCallId)
    const said = text(result?.content)
    const about = { tool, input, took: durationMs ?? Date.now() - at }
    if (!isError) tell("tool.ended", { ...about, output: short(said) })
    else tell("tool.ended", { ...about, error: /Command aborted\s*$/.test(said) ? "aborted" : short(said) })
  })
  on("message_end", ({ message }, tell) => {
    if (message?.role !== "assistant") return
    last = message
    const { input = 0, output = 0, cacheWrite = 0 } = message.usage ?? {}
    if (input + output + cacheWrite > 0) tell("tokens", { tokens: input + output + cacheWrite })
  })
  // `agent_end` isn't the end, because it may try again. After this one, it only goes on when you write.
  on("agent_settled", ({ aborted }, tell) => {
    busy = false
    asking = 0
    calls.clear()
    const why = last?.errorMessage ?? ""
    const status = Number(/^\d{3}\b/.exec(why)?.[0]) || undefined
    if (aborted ?? last?.stopReason === "aborted") tell("stopped")
    else if (last?.stopReason === "error") tell("failed", { message: short(why), status })
    else tell("finished", { answer: short(text(last?.content)) })
  })
  on("session_before_compact", (_, tell) => {
    // Nothing says that it's over. When you ask for it yourself, no turn would end it either.
    if (busy) tell("compacting")
  })
  // pi itself never asks, but a plugin can, and then the agent waits.
  on("ui_prompt_start", ({ title }, tell) => {
    if (!busy) return
    asking++
    tell("asked", { reason: "question", input: small({ questions: [{ question: title }] }) })
  })
  on("ui_prompt_end", (_, tell) => {
    if (asking > 0 && --asking === 0) tell("answered")
  })
}
