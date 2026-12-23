import { useMemo, useState } from 'react'
import { useMotionValueEvent } from 'motion/react'
import { useLive } from '../../engine/context'
import type { TransferId } from '../../engine/ids'
import type { FileItem } from '../../engine/types'

/** Which top-level item is in flight (-1: all done), following the bytes */
export function useCurrentItem(id: TransferId, items: FileItem[]): number {
  const { progress } = useLive(id)
  const ends = useMemo(() => {
    const total = items.reduce((n, i) => n + i.bytes, 0) || 1
    const out: number[] = []
    for (const item of items) out.push(((out.at(-1) ?? 0) * total + item.bytes) / total)
    return out
  }, [items])
  const indexAt = (p: number) => ends.findIndex((end) => p < end - 1e-6)
  const [current, setCurrent] = useState(() => indexAt(progress.get()))
  useMotionValueEvent(progress, 'change', (p) => {
    const next = indexAt(p)
    setCurrent((prev) => (prev === next ? prev : next))
  })
  return current
}
