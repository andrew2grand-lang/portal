import { useEffect } from 'react'

/** WebKit doesn't always draw the frame that ends a fade when nothing else moves on the page: the old screen stayed
    half there, and the new one half faded, until the mouse moved. So a frame is asked for once it must be over. */
export function useLastFrame(of: string, over = 600) {
  useEffect(() => {
    let frame = 0
    const timer = setTimeout(() => (frame = requestAnimationFrame(() => {})), over)
    return () => {
      clearTimeout(timer)
      cancelAnimationFrame(frame)
    }
  }, [of, over])
}
