/* A picture takes its page's place (Mission 11 §4.3, §5.4). While a photo's picture is being made,
   the drawing of a page stands there: in its tile in the send list, and on Received. Then nothing
   may blink or jump: the page stays until the picture can be painted whole, the two fade into each
   other (the CSS beside each of them), and only then the page goes. scripts/picture-arrives.mjs
   looks at every frame of it. */
import { useState } from 'react'

/** What's there: the page alone, the picture coming in over it, the picture alone */
export type Shows = 'page' | 'both' | 'picture'

export function useArrival(picture: string | null | undefined) {
  // One that's known from the start (Received, opened again) needs no page first
  const [shows, setShows] = useState<Shows>(picture ? 'picture' : 'page')
  // Let go again: the grid keeps only so many pictures that are out of view
  if (!picture && shows !== 'page') setShows('page')
  return {
    shows,
    /** It has its size and can be painted. A damaged one never gets here: its page stays. */
    onLoad: () => setShows((s) => (s === 'page' ? 'both' : s)),
    onAnimationEnd: () => setShows('picture'),
  }
}
