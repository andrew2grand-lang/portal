/* The thumbnail loader behind the Ready to send grid (Mission 10 §10).
   A grid of 500 photos must not ask for 500 thumbnails at once, nor hold 500
   in memory. So: the grid says what's in view (`show`), the first in view
   first; at most a few requests are in flight; a request still waiting for its
   turn is dropped when its tile leaves; the pictures kept are a bounded, least-recently-wanted set
   (what is in view is never dropped). A file that can't have a thumbnail
   (the answer is null, or the call fails) keeps its type icon, and is not
   asked again.

   Pure (no React, no timers): the hook in `useThumb.ts` wires it to the
   core's `portal_thumbnail`. */

export interface ThumbLoader {
  /** undefined: not made yet. null: there is none (the type icon stays). Else a data: URL */
  get(path: string): string | null | undefined
  /** A tile came into view */
  want(path: string): void
  /** A tile left the view */
  unwant(path: string): void
  /** These are in view now, or nearly, and no others: made in this order */
  show(paths: readonly string[]): void
  /** The file was removed from the list: drop everything about it */
  forget(path: string): void
  /** Let go of every picture that isn't in view (the grid closing) */
  trim(): void
  subscribe(listener: () => void): () => void
  stats(): { inFlight: number; queued: number; kept: number }
}

export interface ThumbOptions {
  /** Requests at the same moment (the core makes three at a time too) */
  concurrency?: number
  /** Pictures kept beyond what is in view */
  keep?: number
}

/** "Has no thumbnail" is a few bytes; it is kept for this many files */
const MAX_NONE = 4096

export function createThumbLoader(fetchOne: (path: string) => Promise<string | null>, opts: ThumbOptions = {}): ThumbLoader {
  const concurrency = opts.concurrency ?? 3
  const keep = opts.keep ?? 150
  /** Answers, oldest use first (re-inserting on use makes this the LRU order) */
  const done = new Map<string, string | null>()
  const wanted = new Set<string>()
  const queue: string[] = []
  const loading = new Set<string>()
  /** In flight, then forgotten: its answer is thrown away */
  const dropped = new Set<string>()
  const listeners = new Set<() => void>()
  const notify = () => listeners.forEach((l) => l())

  const kept = () => {
    let n = 0
    for (const v of done.values()) if (v !== null) n++
    return n
  }

  function evict() {
    let pictures = kept()
    let nones = done.size - pictures
    for (const [path, v] of done) {
      if (pictures <= keep && nones <= MAX_NONE) break
      if (wanted.has(path)) continue
      if (v !== null && pictures > keep) {
        done.delete(path)
        pictures--
      } else if (v === null && nones > MAX_NONE) {
        done.delete(path)
        nones--
      }
    }
  }

  function pump() {
    while (loading.size < concurrency && queue.length) {
      const path = queue.shift()!
      loading.add(path)
      fetchOne(path).then(
        (url) => finish(path, url),
        () => finish(path, null),
      )
    }
  }

  function finish(path: string, url: string | null) {
    loading.delete(path)
    if (dropped.delete(path)) {
      pump()
      return
    }
    done.set(path, url)
    evict()
    notify()
    pump()
  }

  const loader: ThumbLoader = {
    get: (path) => done.get(path),
    show(paths) {
      const now = new Set(paths)
      for (const path of [...wanted]) if (!now.has(path)) loader.unwant(path)
      queue.length = 0
      for (const path of paths) {
        wanted.add(path)
        if (!done.has(path) && !loading.has(path)) queue.push(path)
      }
      // (in use, or under way: not let go of)
      for (const path of paths) if (done.has(path) || loading.has(path)) loader.want(path)
      pump()
    },
    want(path) {
      wanted.add(path)
      if (done.has(path)) {
        // In use: the newest in the LRU order
        const v = done.get(path)!
        done.delete(path)
        done.set(path, v)
        return
      }
      if (loading.has(path)) {
        dropped.delete(path)
        return
      }
      if (!queue.includes(path)) queue.push(path)
      pump()
    },
    unwant(path) {
      wanted.delete(path)
      const i = queue.indexOf(path)
      if (i >= 0) queue.splice(i, 1)
    },
    forget(path) {
      wanted.delete(path)
      const i = queue.indexOf(path)
      if (i >= 0) queue.splice(i, 1)
      if (loading.has(path)) dropped.add(path)
      if (done.delete(path)) notify()
    },
    trim() {
      let changed = false
      for (const path of [...done.keys()]) {
        if (!wanted.has(path)) {
          done.delete(path)
          changed = true
        }
      }
      if (changed) notify()
    },
    subscribe(listener) {
      listeners.add(listener)
      return () => listeners.delete(listener)
    },
    stats: () => ({ inFlight: loading.size, queued: queue.length, kept: kept() }),
  }
  return loader
}
