/* The one picture that stands large on Ready to send in a wide window (Mission 12, item 6). It's asked for once, and let
   go with its item; a picture that's smaller than its frame isn't blown up: then the drawn page stands there. */
import { useEffect, useState } from 'react'
import { core } from '../../core/bridge'
import { largeEnough } from './readyLogic'

export function useLargePicture(path: string | null, frame: { w: number; h: number } | undefined) {
  const [has, setHas] = useState<{ path: string; url: string | null; size?: { w: number; h: number } } | null>(null)
  useEffect(() => {
    if (!path) return
    let gone = false
    core.picture(path).then(
      (url) => gone || setHas({ path, url }),
      () => gone || setHas({ path, url: null }),
    )
    return () => {
      gone = true
    }
  }, [path])
  const mine = path && has?.path === path ? has : null
  const enough = (size: { w: number; h: number }) => !frame || largeEnough(size, frame, window.devicePixelRatio)
  const small = !!mine?.size && !enough(mine.size)
  return {
    url: small ? null : (mine?.url ?? null),
    /** It's there, this large: false if that isn't enough */
    came: (img: HTMLImageElement) => {
      const size = { w: img.naturalWidth, h: img.naturalHeight }
      setHas((h) => (h?.path === path ? { ...h, size } : h))
      return enough(size)
    },
  }
}
