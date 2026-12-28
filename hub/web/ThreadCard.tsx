import { diffWords } from 'diff'
import MarkdownIt from 'markdown-it'
import { useEffect, useRef, useState } from 'react'
import type { Change, Message, Thread } from '../shared/types.ts'

const md = new MarkdownIt({ html: false, linkify: true, breaks: true })

function ago(iso: string): string {
  const minutes = Math.round((Date.now() - Date.parse(iso)) / 60_000)
  if (minutes < 1) return 'just now'
  if (minutes < 60) return `${minutes} min ago`
  if (minutes < 60 * 24) return `${Math.round(minutes / 60)} hr ago`
  return new Date(iso).toLocaleDateString(undefined, { month: 'short', day: 'numeric' })
}

export function Composer(props: {
  /** Unsent text is kept under this name, so switching pages never loses it. */
  name: string
  placeholder: string
  action: string
  autoFocus?: boolean
  onSend: (text: string) => Promise<void>
  onCancel?: () => void
}) {
  const key = `hub.draft.${props.name}`
  const [text, setText] = useState(() => sessionStorage.getItem(key) ?? '')
  const [sending, setSending] = useState(false)
  const ref = useRef<HTMLTextAreaElement>(null)

  useEffect(() => {
    if (props.autoFocus) ref.current?.focus({ preventScroll: true })
  }, [props.autoFocus])

  const change = (value: string) => {
    setText(value)
    if (value) sessionStorage.setItem(key, value)
    else sessionStorage.removeItem(key)
  }
  const send = async () => {
    if (!text.trim() || sending) return
    setSending(true)
    try {
      await props.onSend(text)
      change('')
    } catch {
      // The page shows what went wrong. The words stay here to try again.
    }
    setSending(false)
  }

  return (
    <form
      className="composer"
      onSubmit={(e) => {
        e.preventDefault()
        send()
      }}
    >
      <textarea
        ref={ref}
        value={text}
        rows={1}
        aria-label={props.placeholder}
        placeholder={props.placeholder}
        onChange={(e) => change(e.target.value)}
        onKeyDown={(e) => {
          if (e.key === 'Enter' && (e.metaKey || e.ctrlKey)) send()
          if (e.key === 'Escape') {
            e.stopPropagation()
            if (props.onCancel) props.onCancel()
            else e.currentTarget.blur()
          }
        }}
      />
      {(text || props.onCancel) && (
        <div className="row">
          <button type="submit" className="primary" disabled={!text.trim() || sending}>
            {props.action}
          </button>
          {props.onCancel && (
            <button type="button" onClick={props.onCancel}>
              Cancel
            </button>
          )}
          <kbd>Ctrl Enter</kbd>
        </div>
      )}
    </form>
  )
}

function Edit({ change, here }: { change: Change; here: string }) {
  return (
    <div className="edit">
      {change.doc !== here && <a href={`#/${change.doc}`}>{change.doc}</a>}
      <p>
        {diffWords(change.before, change.after).map((part, i) => {
          const key = `${i}-${part.value.slice(0, 8)}`
          if (part.added) return <ins key={key}>{part.value}</ins>
          if (part.removed) return <del key={key}>{part.value}</del>
          return <span key={key}>{part.value}</span>
        })}
      </p>
    </div>
  )
}

function Said({ message, doc }: { message: Message; doc: string }) {
  const [open, setOpen] = useState(false)
  const count = message.changes?.length ?? 0
  return (
    <div className={`said said-${message.by}`}>
      <header>
        <b>{message.by === 'you' ? 'You' : 'Agent'}</b>
        <time dateTime={message.at}>{ago(message.at)}</time>
        {message.addressed && <span className="addressed">Addressed</span>}
      </header>
      {/* markdown-it runs with raw HTML turned off */}
      <div className="words" dangerouslySetInnerHTML={{ __html: md.render(message.text) }} />
      {count > 0 && (
        <button type="button" className="link" aria-expanded={open} onClick={() => setOpen(!open)}>
          {open ? 'Hide edits' : `Show ${count} ${count === 1 ? 'edit' : 'edits'}`}
        </button>
      )}
      {open &&
        message.changes?.map((c) => (
          <Edit key={`${c.doc}${c.before}${c.after}`} change={c} here={doc} />
        ))}
    </div>
  )
}

export function ThreadCard(props: {
  thread: Thread
  active: boolean
  /** The words this was attached to are no longer on the page. */
  lost: boolean
  onActivate: () => void
  onReply: (text: string) => Promise<void>
  onResolve: () => void
  onReopen: () => void
  onRemove: () => void
}) {
  const { thread, active } = props
  const working = thread.workingSince && Date.now() - Date.parse(thread.workingSince) < 15 * 60_000
  const last = thread.messages.at(-1)
  const status = working
    ? 'The agent is on this'
    : thread.state === 'agent'
      ? 'Waiting for the agent'
      : thread.state === 'resolved'
        ? 'Resolved'
        : last?.addressed
          ? 'Check this and resolve it'
          : 'The agent is asking you'

  return (
    // focusing anything inside also opens it
    // the controls inside are real buttons
    <section
      className={`card card-${thread.state}${active ? ' active' : ''}`}
      aria-label={status}
      onClick={() => !active && props.onActivate()}
      onFocus={() => !active && props.onActivate()}
    >
      <p className="status">{status}</p>
      {props.lost && thread.anchor.kind === 'text' && (
        <p className="lost">
          These words have changed since: <q>{thread.anchor.quote}</q>
        </p>
      )}
      {(active ? thread.messages : thread.messages.slice(-1)).map((m) => (
        <Said key={m.at + m.by} message={m} doc={thread.doc} />
      ))}
      {!active && thread.messages.length > 1 && (
        <button type="button" className="link">
          {thread.messages.length - 1} earlier
        </button>
      )}
      {active && (
        <>
          {thread.state === 'you' && (
            <div className="row">
              <button
                type="button"
                className={last?.addressed ? 'primary' : undefined}
                onClick={props.onResolve}
              >
                Resolve
              </button>
              <kbd>e</kbd>
            </div>
          )}
          {thread.state === 'resolved' && (
            <div className="row">
              <button type="button" onClick={props.onReopen}>
                Reopen
              </button>
            </div>
          )}
          <Composer
            name={thread.id}
            action="Reply"
            placeholder={thread.state === 'agent' ? 'Add something' : 'Reply'}
            onSend={props.onReply}
          />
          {thread.state === 'agent' && (
            <div className="row quiet">
              <button type="button" className="link" onClick={props.onResolve}>
                Resolve anyway
              </button>
              {thread.messages.every((m) => m.by === 'you') && (
                <button type="button" className="link" onClick={props.onRemove}>
                  Delete
                </button>
              )}
            </div>
          )}
        </>
      )}
    </section>
  )
}
