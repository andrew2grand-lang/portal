import { AnimatePresence, motion } from 'motion/react'
import { ArrowsLeftRightIcon } from '@phosphor-icons/react'
import { Key } from '../components/Key/Key'
import { ASK_LINE } from '../engine/clipboard'
import { usePortal, useReducedMotionPref } from '../engine/context'
import { easeOut, fadeOnly, materialize } from '../styles/motion'
import s from './UpdateNotice.module.css'

/** Once a computer is marked as yours (the owner's round), one question:
    "Share your clipboard with <device>?" (Yes / Not now), asked once. It
    decides only what this computer sends; nothing waits for the other side. */
export function ClipSyncAsk() {
  const { world, dispatch } = usePortal()
  const reduced = useReducedMotionPref()
  const asking = world.peers.find((p) => p.paired && p.clip?.ask)
  const name = asking?.name
  const t = reduced ? fadeOnly : materialize
  const answer = (on: boolean) => asking && dispatch(on ? { type: 'setClipSync', id: asking.id, on } : { type: 'clipNotNow', id: asking.id })
  return (
    // (`wait`: the answered one has gone before the next comes. Together they'd stand one under the other for a
    // moment, and the next would jump up)
    <AnimatePresence mode="wait" initial={false}>
      {name && (
        <motion.div
          key={`clip-ask-${asking?.id}`}
          data-notice={`clip-ask-${asking?.id}`}
          className={s.notice}
          role="status"
          initial={t.initial}
          animate={t.animate}
          exit={t.exit}
          transition={{ duration: reduced ? 0.2 : 0.4, ease: easeOut }}
        >
          <ArrowsLeftRightIcon className={s.icon} weight="light" aria-hidden />
          <div className={s.text}>
            <p className={s.title}>Share your clipboard with {name}?</p>
            <p className={s.sub}>{ASK_LINE}</p>
          </div>
          <div className={s.keys}>
            <Key size="sm" variant="ink" onClick={() => answer(true)}>
              Yes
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

