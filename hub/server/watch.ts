import fs from 'node:fs'
import path from 'node:path'

/**
 * Call back shortly after anything under a folder changes.
 *
 * This watches each folder itself. On Linux, `fs.watch` with `recursive` stops noticing a file
 * once it has been replaced by a rename, which is how every comment is saved.
 */
export function watchTree(root: string, onChange: () => void): () => void {
  const watchers = new Map<string, fs.FSWatcher>()
  let pending: NodeJS.Timeout | undefined

  const changed = (name: string | null) => {
    if (name?.endsWith('.tmp')) return
    clearTimeout(pending)
    pending = setTimeout(() => {
      follow()
      onChange()
    }, 80)
  }

  function follow() {
    const folders = fs
      .readdirSync(root, { recursive: true, withFileTypes: true })
      .filter((entry) => entry.isDirectory() && entry.name !== '.work')
      .map((entry) => path.join(entry.parentPath, entry.name))
    const current = new Set([root, ...folders])
    for (const [folder, watcher] of watchers) {
      if (current.has(folder)) continue
      watcher.close()
      watchers.delete(folder)
    }
    for (const folder of current) {
      if (watchers.has(folder)) continue
      const watcher = fs.watch(folder, (_event, name) => changed(name))
      watcher.on('error', () => watchers.delete(folder))
      watchers.set(folder, watcher)
    }
  }

  follow()
  return () => {
    clearTimeout(pending)
    for (const watcher of watchers.values()) watcher.close()
  }
}
