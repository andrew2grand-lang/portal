import { AnimatePresence, motion } from 'motion/react'
import { ArrowsLeftRightIcon } from '@phosphor-icons/react'
import { Key } from '../components/Key/Key'
import { usePortal, useReducedMotionPref } from '../engine/context'
import { easeOut, fadeOnly, materialize } from '../styles/motion'
import s from './UpdateNotice.module.css'

/** A paired device turned on automatic clipboard sync and asks this one.
    Nothing syncs until this computer says yes; Not now turns it off for
    that pair on both. One question at a time (the oldest first). */
export function ClipSyncAsk() {
  const { world, dispatch } = usePortal()
  const reduced = useReducedMotionPref()
  const asking = world.peers.find((p) => p.paired && p.clip?.asks)
  const name = asking?.name
  const t = reduced ? fadeOnly : materialize
  const answer = (on: boolean) => asking && dispatch({ type: 'setClipSync', id: asking.id, on })
  return (
    <AnimatePresence initial={false}>
      {name && (
        <motion.div
          key={`clip-ask-${asking?.id}`}
          className={s.notice}
          role="status"
          initial={t.initial}
          animate={t.animate}
          exit={t.exit}
          transition={{ duration: reduced ? 0.2 : 0.4, ease: easeOut }}
        >
          <ArrowsLeftRightIcon className={s.icon} weight="light" aria-hidden />
          <div className={s.text}>
            <p className={s.title}>{name} asks to sync the clipboard</p>
            <p className={s.sub}>Nothing syncs unless you turn it on.</p>
          </div>
          <div className={s.keys}>
            <Key size="sm" variant="ink" onClick={() => answer(true)}>
              Turn on
            </Key>
            <Key size="sm" onClick={() => answer(false)}>
              Not now
            </Key>
          </div>
        </motion.div>
      )}
    </AnimatePresence>
  )
}

