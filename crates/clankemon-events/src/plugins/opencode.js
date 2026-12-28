const count = (tokens) =>
  (tokens?.input ?? 0) + (tokens?.output ?? 0) + (tokens?.reasoning ?? 0) + (tokens?.cache?.write ?? 0)

// OpenCode can load this file more than once in the same program. Only one of them follows a session.
const owners = (globalThis[Symbol.for("clankemon.opencode")] ??= new Map())

/** `look` finds a session that we don't know yet. `isOurs` says if we follow the ones of this folder. */
function follow(look, isOurs = () => true) {
  const sessions = new Map()
  const me = {}
  let queue = Promise.resolve()

  async function find(id, info) {
    if (!id || (owners.has(id) && owners.get(id) !== me)) return
    if (sessions.has(id)) return sessions.get(id)
    info ??= await look(id)
    if (!info?.directory) return
    const parent = info.parentID ? await find(info.parentID) : undefined
    if (info.parentID && !parent) return
    const session = { id, name: info.agent ?? info.title ?? "", folder: info.directory, calls: new Map(), asks: new Map() }
    session.root = parent?.root ?? session
    sessions.set(id, session)
    if (isOurs(session.root.folder)) owners.set(id, me)
    return session
  }

  const isHelper = (s) => s.root !== s
  const tell = (s, type, more) =>
    send({ at: Date.now(), type, session: s.root.id, helper: isHelper(s) ? s.id : undefined, directory: s.root.folder, ...more })

  const does = {
    created(s) {
      if (isHelper(s)) tell(s, "helper.started", { name: s.name })
      else tell(s, "started")
    },
    /** The agent writes to its helpers too, and that isn't you. */
    message(s, text) {
      Object.assign(s, { busy: true, answer: "", refused: false, stuck: false })
      if (!isHelper(s)) tell(s, "message", { text: short(text) })
    },
    toolStarted(s, id, tool, input) {
      // After you stopped it, a late one can still arrive.
      if (s.calls.has(id) || s.busy === false) return
      s.calls.set(id, { tool, input: small(input), at: Date.now() })
      Object.assign(s, { busy: true, refused: false, stuck: false })
      if (tool !== "question") tell(s, "tool.started", { tool, input: small(input) })
    },
    toolEnded(s, id, result) {
      const call = s.calls.get(id)
      s.calls.delete(id)
      if (!call || call.tool === "question") return
      const { tool, input, at } = call
      const took = Date.now() - at
      tell(s, "tool.ended", { ...result, tool, input, took, output: short(result.output), error: short(result.error) })
    },
    asked(s, id, about, callId) {
      const ask = () => tell(s, "asked", about)
      s.root.asks.set(id, { by: s, ask, callId })
      ask()
    },
    answered(s, id, refused) {
      const asked = s.root.asks.get(id)
      if (!asked) return
      s.root.asks.delete(id)
      // The time that a tool waited for you doesn't count.
      const call = asked.by.calls.get(asked.callId)
      if (call) call.at = Date.now()
      if (refused) s.refused = true
      const other = [...s.root.asks.values()].at(-1)
      if (other) other.ask()
      else tell(s, "answered")
    },
    /** It tries again by itself. That only matters when it takes long. */
    retry(s, attempt, at, error) {
      if (s.stuck || isHelper(s) || (attempt < 5 && at - Date.now() < 60_000)) return
      s.stuck = true
      tell(s, "failed", error)
    },
    ended(s, type, more) {
      if (!s.busy) return
      s.busy = false
      s.calls.clear()
      for (const [id, { by }] of s.root.asks) if (by === s) s.root.asks.delete(id)
      if (isHelper(s)) tell(s, "helper.ended", { name: s.name })
      else tell(s, type, more)
    },
    finished(s) {
      does.ended(s, s.refused ? "stopped" : "finished", { answer: short(s.answer) })
    },
    tokens(s, tokens) {
      if (count(tokens) > 0) tell(s, "tokens", { tokens: count(tokens) })
    },
    compacting(s) {
      if (!isHelper(s)) tell(s, "compacting")
    },
    seen(s) {
      if (!isHelper(s)) tell(s, "seen")
    },
    gone(s, why) {
      if (!isHelper(s)) tell(s, "gone", { why })
      sessions.delete(s.id)
      owners.delete(s.id)
    },
  }

  return {
    does,
    /** One after the other, because finding a session takes a moment. */
    handle(id, info, action) {
      queue = queue
        .then(async () => {
          const session = await find(id, info)
          if (session && isOurs(session.root.folder)) action(session)
        })
        .catch(() => {})
    },
    async stop() {
      await queue
      for (const session of [...sessions.values()]) if (owners.get(session.id) === me) does.gone(session, "closed")
      await sent()
    },
  }
}

/** OpenCode 1. */
function server({ client }) {
  const { does, handle, stop } = follow(async (id) => (await client.session.get({ path: { id } })).data)

  const parts = {
    tool(s, { callID, tool, state }) {
      if (state.status === "running") does.toolStarted(s, callID, tool, state.input)
      if (state.status === "completed") does.toolEnded(s, callID, { output: state.output, exit: state.metadata?.exit })
      if (state.status === "error") does.toolEnded(s, callID, { error: state.error })
    },
    text(s, { text, time, synthetic }) {
      if (time?.end && !synthetic) Object.assign(s, { answer: text, refused: false })
    },
    "step-finish"(s, { tokens }) {
      does.tokens(s, tokens)
    },
    compaction: (s) => does.compacting(s),
  }

  const events = {
    "session.created": (s) => does.created(s),
    "session.deleted": (s) => does.gone(s, "deleted"),
    "session.idle": (s) => does.finished(s),
    "session.status"(s, { status }) {
      if (status.type === "retry") return does.retry(s, status.attempt, status.next, { message: status.message })
      if (status.type !== "busy") return
      if (s.said !== undefined) does.message(s, s.said)
      s.said = undefined
      s.busy = true
    },
    "session.error"(s, { error }) {
      if (error?.name === "MessageAbortedError") return does.ended(s, "stopped")
      does.ended(s, "failed", { error: error?.name, status: error?.data?.statusCode, message: short(error?.data?.message) })
    },
    "message.part.updated": (s, { part }) => parts[part.type]?.(s, part),
    "permission.asked"(s, { id, permission, patterns, metadata, tool }) {
      const about = { command: metadata?.command, filePath: metadata?.filepath, pattern: patterns?.join(", ") }
      const call = s.calls.get(tool?.callID) ?? { tool: permission, input: small(about) }
      does.asked(s, id, { reason: "permission", tool: call.tool, input: call.input }, tool?.callID)
    },
    "permission.replied": (s, { requestID, reply }) => does.answered(s, requestID, reply === "reject"),
    "question.asked": (s, { id, questions }) => does.asked(s, id, { reason: "question", input: small({ questions }) }),
    "question.replied": (s, { requestID }) => does.answered(s, requestID),
    "question.rejected": (s, { requestID }) => does.answered(s, requestID, true),
  }

  return {
    async event({ event: { type, properties: p } }) {
      const id = p?.sessionID ?? p?.info?.id ?? p?.part?.sessionID
      if (Object.hasOwn(events, type)) handle(id, p.info, (s) => events[type](s, p))
    },
    async "chat.message"({ sessionID }, { parts }) {
      const said = parts.filter((part) => part.type === "text" && !part.synthetic).map((part) => part.text).join("\n")
      handle(sessionID, undefined, (s) => {
        // The agent only starts with it at its next status.
        if (s.busy) does.message(s, said)
        else s.said = said
      })
    },
    dispose: stop,
  }
}

/** OpenCode 2. */
function setup({ event, session, location }) {
  // Some versions of OpenCode 1 also call this, but without events.
  if (!event?.subscribe) return
  const find = async (id) => {
    const info = await session.get({ sessionID: id })
    return { ...info, directory: info.location.directory }
  }
  // Every folder has its own copy of us, and each copy hears about all folders.
  const { does, handle, stop } = follow(find, (folder) => folder === location.directory)

  const events = {
    "session.created": (s) => does.created(s),
    "session.deleted": (s) => does.gone(s, "deleted"),
    "session.archived": (s) => does.gone(s, "archived"),
    "session.viewed": (s) => does.seen(s),
    "session.inbox.enqueued": (s, { item }) => item.type === "user" && does.message(s, item.payload.text),
    "session.execution.started": (s) => (s.busy = true),
    "session.execution.succeeded": (s) => does.finished(s),
    "session.execution.failed"(s, { error }) {
      does.ended(s, "failed", { error: error.type, status: error.status, message: short(error.message) })
    },
    // Another one takes over when it's superseded.
    "session.execution.interrupted": (s, { reason }) => reason !== "superseded" && does.ended(s, "stopped"),
    "session.tool.input.started": (s, { id, name }) => (s.names ??= new Map()).set(id, name),
    "session.tool.called"(s, { id, input }) {
      does.toolStarted(s, id, s.names?.get(id) ?? "", input)
      s.names?.delete(id)
    },
    "session.tool.success"(s, { id, content, metadata }) {
      const output = content?.map((part) => part.text ?? "").join("\n")
      does.toolEnded(s, id, { output, exit: metadata?.exit })
    },
    "session.tool.failed"(s, { id, error, metadata }) {
      does.toolEnded(s, id, { error: metadata?.interrupted ? "aborted" : error.message, kind: error.type })
    },
    "session.text.ended": (s, { text }) => Object.assign(s, { answer: text, refused: false }),
    "session.step.ended": (s, { tokens }) => does.tokens(s, tokens),
    "session.step.failed": (s, { tokens }) => does.tokens(s, tokens),
    "session.retry.scheduled": (s, { attempt, at, error }) =>
      does.retry(s, attempt, at, { error: error.type, status: error.status, message: short(error.message) }),
    "session.compaction.started": (s) => does.compacting(s),
    "permission.asked"(s, { id, action, resources, source }) {
      const about = { tool: action, input: small({ pattern: resources?.join(", ") }) }
      const { tool, input } = s.calls.get(source?.id) ?? about
      does.asked(s, id, { reason: "permission", tool, input }, source?.id)
    },
    "permission.replied": (s, { requestID, reply }) => does.answered(s, requestID, reply === "reject"),
    "form.created"(s, { form: { id, title, fields } }) {
      const link = fields?.some((field) => field.type === "external")
      const question = fields?.[0]?.description ?? fields?.[0]?.title ?? title
      does.asked(s, id, { reason: link ? "link" : "question", input: small({ questions: [{ question }] }) })
    },
    "form.replied": (s, { id }) => does.answered(s, id),
    "form.cancelled": (s, { id }) => does.answered(s, id, true),
  }

  const stopped = new AbortController()
  const listen = async () => {
    for await (const { type, data } of event.subscribe({ signal: stopped.signal })) {
      if (!Object.hasOwn(events, type)) continue
      const info = type === "session.created" ? { ...data, directory: data.location.directory } : undefined
      handle(data.sessionID ?? data.form?.sessionID, info, (s) => events[type](s, data))
    }
  }
  listen().catch(() => {})
  return async () => {
    stopped.abort()
    await stop()
  }
}

export default { id: "clankemon", server: async (input) => server(input), setup }
