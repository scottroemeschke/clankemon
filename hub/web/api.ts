import type { Anchor, HubState, RenderedDoc, Thread } from '../shared/types.ts'

export const GONE = "The server doesn't answer. Start it again with pnpm start."

async function call<T>(method: string, url: string, body?: unknown): Promise<T> {
  const res = await fetch(url, {
    method,
    headers: { 'content-type': 'application/json' },
    ...(method !== 'GET' && { body: JSON.stringify(body ?? {}) }),
  }).catch(() => {
    throw new Error(GONE)
  })
  const value = await res.json()
  if (!res.ok) throw new Error(value.error ?? 'Something went wrong')
  return value as T
}

export const api = {
  state: () => call<HubState>('GET', '/api/state'),
  doc: (path: string) => call<RenderedDoc>('GET', `/api/doc?path=${encodeURIComponent(path)}`),
  comment: (doc: string, anchor: Anchor, text: string) =>
    call<Thread>('POST', '/api/threads', { doc, anchor, text }),
  reply: (id: string, text: string) => call<Thread>('POST', `/api/threads/${id}/reply`, { text }),
  resolve: (id: string) => call<Thread>('POST', `/api/threads/${id}/resolve`),
  reopen: (id: string) => call<Thread>('POST', `/api/threads/${id}/reopen`),
  remove: (id: string) => call<object>('DELETE', `/api/threads/${id}`),
}
