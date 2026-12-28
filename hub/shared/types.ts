/** Only what isn't settled is marked. No mark means settled. */
export type Mark = 'proposed' | 'open'

export interface Section {
  id: string
  title: string
  level: number
  mark: Mark | null
  line: number
}

/** Something a page says still needs an answer. */
export interface Question {
  doc: string
  line: number
  text: string
}

export interface DocSummary {
  path: string
  title: string
  /** Its folder. Empty for a page directly in the docs folder. */
  group: string
  /** Changes whenever the file's text does. */
  version: string
  sections: Section[]
  questions: Question[]
  /** Fingerprints by source line. */
  blocks: Record<number, string>
}

export interface RenderedDoc extends DocSummary {
  html: string
  /** A moment, as an ISO date. */
  updated: string
}

/** Where a comment points. Text anchors are found again by their words, not their position. */
export type Anchor =
  | { kind: 'text'; quote: string; prefix?: string; suffix?: string; heading?: string }
  | { kind: 'figure'; figure: string; x: number; y: number; heading?: string }
  | { kind: 'page' }

/** One edit the agent made to a page while addressing a comment. */
export interface Change {
  doc: string
  before: string
  after: string
}

export interface Message {
  by: 'you' | 'agent'
  at: string
  text: string
  /** The agent says this comment has been dealt with. */
  addressed?: boolean
  changes?: Change[]
}

/** Whose turn it is. Only the person moves a thread to `resolved`. */
export type ThreadState = 'agent' | 'you' | 'resolved'

export interface Thread {
  id: string
  doc: string
  anchor: Anchor
  state: ThreadState
  /** Set while the agent is acting on it. */
  workingSince?: string
  createdAt: string
  messages: Message[]
}

export type Presence = 'listening' | 'working' | 'away'

export interface HubState {
  docs: DocSummary[]
  threads: Thread[]
  presence: Presence
}
