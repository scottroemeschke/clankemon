import type { DocSummary, Thread } from '../shared/types.ts'
import { hrefFor, type ListName, type Lists } from './queue.ts'

const COPY: Record<ListName, { title: string; about: string; empty: string }> = {
  you: {
    title: 'Needs you',
    about: 'The agent has replied. Resolve these, or answer back.',
    empty: 'Nothing is waiting on you. The open questions are a good place to go next.',
  },
  questions: {
    title: 'Open questions',
    about: 'What the docs say is still undecided. Pick one to answer it where it’s written.',
    empty: 'Every open question has been answered or is being discussed.',
  },
  agent: {
    title: 'With the agent',
    about: 'Comments that haven’t been dealt with yet.',
    empty: 'Nothing is waiting for the agent. Select any text on a page to leave a comment.',
  },
  resolved: {
    title: 'Resolved',
    about: 'What’s been settled in conversation, newest first.',
    empty: 'Comments you resolve are kept here.',
  },
}

const said = (t: Thread) => t.messages.at(-1)?.text.replace(/[*_`]/g, '') ?? ''
const about = (t: Thread) =>
  t.anchor.kind === 'text'
    ? t.anchor.quote
    : t.anchor.kind === 'figure'
      ? 'A point on a diagram'
      : 'The whole page'

export function ListPage({
  name,
  lists,
  docs,
}: {
  name: ListName
  lists: Lists
  docs: DocSummary[]
}) {
  const { title, about: intro, empty } = COPY[name]
  const titleOf = (path: string) => docs.find((d) => d.path === path)?.title ?? path

  const question = (q: Lists['questions'][number]) => (
    <li key={`${q.doc}${q.line}`}>
      <a href={hrefFor.question(q)}>
        <span className="lead">{q.text}</span>
        <span className="where">{titleOf(q.doc)}</span>
      </a>
    </li>
  )

  return (
    <main className="list-page">
      <h1>{title}</h1>
      <p>{lists[name].length ? intro : empty}</p>
      {name === 'questions' ? (
        <ul>{lists.questions.map(question)}</ul>
      ) : (
        <ul>
          {lists[name].map((t) => (
            <li key={t.id}>
              <a href={hrefFor.thread(t)}>
                <span className="lead">{said(t)}</span>
                <span className="on">{about(t)}</span>
                <span className="where">{titleOf(t.doc)}</span>
              </a>
            </li>
          ))}
        </ul>
      )}
    </main>
  )
}
