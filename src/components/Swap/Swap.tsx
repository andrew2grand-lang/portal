/* Words that change in place (Mission 11 §2.8): the old ones fade out while
   the new ones fade in, in 200 ms, and the room they take glides along, so
   what stands under them never jumps. `k` says when they're other words. */
import { useLayoutEffect, useRef, useState } from 'react'
import type { ReactNode } from 'react'
import { AnimatePresence, motion } from 'motion/react'
import s from './Swap.module.css'

export function Swap({ k, children }: { k: string; children?: ReactNode }) {
  const now = useRef<HTMLDivElement>(null)
  const [height, setHeight] = useState<number>()
  useLayoutEffect(() => {
    const el = now.current
    if (!el) return
    const measure = () => setHeight(el.offsetHeight)
    measure()
    const ro = new ResizeObserver(measure)
    ro.observe(el)
    return () => ro.disconnect()
  }, [k])
  return (
    <div className={s.swap} style={{ height }}>
      <AnimatePresence initial={false}>
        <motion.div key={k} ref={now} className={s.words} initial={{ opacity: 0 }} animate={{ opacity: 1 }} exit={{ opacity: 0 }} transition={{ duration: 0.2 }}>
          {children}
        </motion.div>
      </AnimatePresence>
    </div>
  )
}
