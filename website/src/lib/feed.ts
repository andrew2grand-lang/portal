/* The version beside the download keys: the beta feed as it was when the
   page was built (so the first paint already says it), then read again
   live. If both fail, the line says "Free beta" without a number. */
import { useEffect, useState } from 'react'
import built from 'virtual:feed'
import { BETA_FEED } from '../site'
import { whenIdle } from './idle'

export interface Feed {
  version: string | null
  date: string | null
}

const day = new Intl.DateTimeFormat('en-GB', { day: 'numeric', month: 'short', year: 'numeric', timeZone: 'UTC' })

export function feedWords(f: Feed): string {
  if (!f.version) return 'Free beta'
  const date = f.date ? ` · ${day.format(new Date(f.date))}` : ''
  return `Free beta · Version ${f.version}${date}`
}


/** One live read per page, however many places show the version */
let live: Promise<Feed | null> | undefined
const readLive = () =>
  (live ??= new Promise<Feed | null>((done) =>
    whenIdle(() =>
      fetch(BETA_FEED, { cache: 'no-cache' })
        .then((r) => (r.ok ? r.json() : null))
        .then((j: { version?: string; pub_date?: string } | null) => done(j?.version ? { version: j.version, date: j.pub_date ?? null } : null))
        .catch(() => done(null)),
    ),
  ))

export function useFeed(): Feed {
  const [feed, setFeed] = useState<Feed>(built)
  useEffect(() => {
    let on = true
    void readLive().then((f) => on && f && setFeed(f))
    return () => {
      on = false
    }
  }, [])
  return feed
}
