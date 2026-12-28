import type { HubState, Question, Thread } from '../shared/types.ts'

export type ListName = 'you' | 'questions' | 'agent' | 'resolved'

const tidy = (s: string) => s.replace(/\s+/g, ' ').trim()

/** A question counts as picked up once a live thread is attached to its words. */
export function isPickedUp(question: Question, threads: Thread[]): boolean {
  const asked = tidy(question.text)
  return threads.some((t) => {
    if (t.doc !== question.doc || t.state === 'resolved' || t.anchor.kind !== 'text') return false
    const quote = tidy(t.anchor.quote)
    return quote.includes(asked) || asked.includes(quote)
  })
}

export interface Lists {
  you: Thread[]
  agent: Thread[]
  resolved: Thread[]
  questions: Question[]
}

export function buildLists({ threads, docs }: HubState): Lists {
  const order = new Map(docs.map((d, i) => [d.path, i]))
  const byDoc = (a: { doc: string }, b: { doc: string }) =>
    (order.get(a.doc) ?? 0) - (order.get(b.doc) ?? 0)
  const latest = (t: Thread) => t.messages.at(-1)?.at ?? t.createdAt
  return {
    you: threads.filter((t) => t.state === 'you').sort(byDoc),
    agent: threads.filter((t) => t.state === 'agent').sort(byDoc),
    resolved: threads
      .filter((t) => t.state === 'resolved')
      .sort((a, b) => latest(b).localeCompare(latest(a))),
    questions: docs
      .flatMap((d) => d.questions)
      .filter((q) => !isPickedUp(q, threads)),
  }
}

export const hrefFor = {
  doc: (path: string) => `#/${path}`,
  thread: (t: Thread) => `#/${t.doc}?thread=${t.id}`,
  question: (q: Question) => `#/${q.doc}?line=${q.line}`,
  list: (name: ListName) => `#/list/${name}`,
}

/** Stops for the next and previous buttons: what needs you, then what's unanswered. */
export function stops(lists: Lists): string[] {
  return [...lists.you.map(hrefFor.thread), ...lists.questions.map(hrefFor.question)]
}
