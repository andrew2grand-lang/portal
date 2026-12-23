/* A tile's thumbnail (Mission 10 §10): the shared loader, wired to the core's
   `portal_thumbnail`, and the hook a tile reads it with. The loader's limits
   (a few at a time, a bounded set kept) are in thumbLoader.ts. */
import { useSyncExternalStore } from 'react'
import { core } from '../../core/bridge'
import { createThumbLoader } from './thumbLoader'

export const thumbs = createThumbLoader((path) => core.thumbnail(path))

/** undefined: not made yet. null: none (show the type icon). Else a data: URL */
export function useThumb(path: string): string | null | undefined {
  const now = () => thumbs.get(path)
  return useSyncExternalStore(thumbs.subscribe, now, now)
}
