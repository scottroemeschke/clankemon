import path from 'node:path'

/** The folder with the pages. `HUB_DOCS` names another one. */
export const DOCS = path.resolve(
  process.env.HUB_DOCS ?? path.join(import.meta.dirname, '../../docs')
)
/** All comments. They stay on this computer: Git ignores this folder. */
export const THREADS = path.join(DOCS, '.threads')
/** What isn't worth keeping: who's here, the pages before an edit, and the key for a phone. */
export const WORK = path.join(THREADS, '.work')

/** The whole path of something in a folder, or nothing if it would be outside of it. */
export function inside(folder: string, name: string): string | null {
  const full = path.resolve(folder, name)
  return full.startsWith(folder + path.sep) ? full : null
}

/** Pages are named by their path in the docs folder, such as `program/eggs.md`. */
export const insideDocs = (name: string) => inside(DOCS, name)
