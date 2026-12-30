/* How far a transfer is (Mission 08 §4.1, Mission 11 §3.3): the big percentage
   with the orb beside it, the bar, and one line of numbers. With the list of
   what's sent open, or in a short window, all of it folds into one line above
   the bar. The orb stands in one place whatever the number says, and the slim
   pause mark takes that place while a person has it paused. */
import { useState } from 'react'
import type { ReactNode } from 'react'
import { AnimatePresence, motion, useMotionValueEvent, useTransform } from 'motion/react'
import { Orb } from '../../components/Orb/Orb'
import { orbSpeed } from '../../components/Orb/speed'
import { cloudNumbers, useLive } from '../../engine/context'
import { etaWords, formatBytes, formatSpeed, ofTotal, overLink, plural } from '../../engine/format'
import { slowWords } from '../../engine/report'
import { cloudFirst } from '../../engine/transferState'
import type { TransferState } from '../../engine/transferState'
import type { FromCloud, Link, Session } from '../../engine/types'
import { payloadFiles, payloadTitle } from '../../engine/words'
import { SpeedInfo, SpeedInfoPicture } from './SpeedInfo'
import t from './Transfer.module.css'

/** While it waits: the orb turns, slowly */
const SLOW = 0.35

const percentOf = (share: number) => Math.floor(share * 100 + 1e-6)

/** "Over Wi-Fi", until a speed is known */
const over = (link: Link) => overLink[link].replace(/^o/, 'O')

const FINISHING = etaWords({ kind: 'finishing' })

/** What a screen reader hears changes in steps of ten; what's drawn, every frame */
const coarse = (share: number) => Math.floor(share * 10) * 10

export function Meter({ session, state, name, link, folded = false, again }: { session: Session; state: TransferState; name: string; link: Link; folded?: boolean; again?: ReactNode }) {
  const out = session.direction === 'out'
  // Files come from the cloud first (Mission 12 §36): here that has this meter for itself; the other computer has nothing to count yet
  const first = cloudFirst(session)
  const { progress, bytes, rate, eta } = useLive(first && out ? cloudNumbers(session.id) : session.id)
  const total = first && out ? first.total : session.payload.totalBytes
  /** After a crash the sender may only know how far it got once the other side says */
  const known = first ? out : session.percentKnown !== false
  const percent = useTransform(progress, (p) => String(percentOf(p)))
  // These change a few times in a whole transfer: nothing else draws it again
  const look = (p: number) => ({ said: coarse(p), some: p > 0, full: percentOf(p) >= 100 })
  const [at, setAt] = useState(() => look(progress.get()))
  // (the next transfer of the same send has numbers of its own)
  const [of, setOf] = useState(progress)
  if (of !== progress) {
    setOf(progress)
    setAt(look(progress.get()))
  }
  useMotionValueEvent(progress, 'change', (p) => {
    const now = look(p)
    setAt((was) => (was.said === now.said && was.some === now.some && was.full === now.full ? was : now))
  })
  const [pace, setPace] = useState(() => orbSpeed(rate.get()))
  useMotionValueEvent(rate, 'change', (r) => setPace(orbSpeed(r)))

  const live = state.numbers === 'live'
  const sizes = useTransform(() => (first && !out ? '' : known ? ofTotal(bytes.get(), total, !!first) : ofTotal(total, total).replace(/^.* of /, '')))
  const rest = useTransform(() => {
    if (state.numbers !== 'live') return state.numbers
    const [r, left] = [rate.get(), eta.get()]
    // (everything is there: nothing has a speed any more)
    if (left === FINISHING) return left
    return [r > 0 ? formatSpeed(r) : left ? '' : over(link), left].filter(Boolean).join(' · ')
  })
  // (figures of one width are for what counts; with them the hyphen of "Wi-Fi" is as wide as a figure)
  const figures = useTransform(() => (rate.get() > 0 || eta.get() ? 'tabular-nums' : 'normal'))
  // Both places have the same words, and one of them is seen. In the other the ⓘ is only its picture
  const numbers = (seen: boolean) => (
    <>
      {first && <span>{out ? `${filesOf(first)} · ` : whatComes(session)}</span>}
      <span className={t.sizes} data-live={live ? '' : undefined}>
        <motion.span>{sizes}</motion.span>
        {state.numbers !== '' && ' · '}
      </span>
      <motion.span style={{ fontVariantNumeric: figures }}>{rest}</motion.span>
      {/* Mission 10 §4: what the speed depends on, and a way to report a bad one */}
      {live && (seen ? <SpeedInfo link={link} about={() => slowWords({ direction: session.direction, name, rate: rate.get(), link })} /> : <SpeedInfoPicture />)}
    </>
  )
  return (
    <div
      className={t.meter}
      data-meter=""
      data-folded={folded ? '' : undefined}
      data-dim={state.dim ? '' : undefined}
      data-first={first && (out ? 'here' : 'there')}
      data-again={again ? '' : undefined}
    >
      <span className={t.digits} data-some={at.some ? '' : undefined} data-full={at.full ? '' : undefined} data-unknown={known ? undefined : ''} aria-hidden>
        <motion.span>{percent}</motion.span>
        <span className={t.unit}>%</span>
      </span>
      <span className={t.mark} aria-hidden>
        <AnimatePresence initial={false}>
          <motion.span key={state.orb === 'paused' ? 'pause' : 'orb'} className={t.markPlace} initial={{ opacity: 0 }} animate={{ opacity: 1 }} exit={{ opacity: 0 }} transition={{ duration: 0.2 }}>
            {state.orb === 'paused' ? (
              <PauseMark />
            ) : (
              <span className={t.orb} data-still={state.orb === 'still' ? '' : undefined}>
                <Orb state={out ? 'working' : 'connecting'} size={64} paused={state.orb === 'still'} speed={state.orb === 'slow' ? SLOW : pace} />
              </span>
            )}
          </motion.span>
        </AnimatePresence>
      </span>
      {/* The bar alone: what's inside a progress bar is decoration to a screen reader, and the ⓘ is a key */}
      <div
        className={t.bar}
        role="progressbar"
        aria-label={first && out ? state.title : out ? `Sending to ${name}` : `Receiving from ${name}`}
        aria-valuemin={0}
        aria-valuemax={100}
        aria-valuenow={known ? at.said : undefined}
      >
        <motion.span className={t.fill} style={{ scaleX: progress }} />
      </div>
      <p className={t.under} aria-hidden={folded || undefined}>
        {numbers(!folded)}
      </p>
      <p className={t.beside} aria-hidden={!folded || !!again || undefined}>
        {numbers(folded && !again)}
      </p>
      {/* At the end of the orb's row, where nothing makes room for it; in the one line it takes the place
          of the numbers, which stand still while nobody answers (Mission 12 §5) */}
      <AnimatePresence initial={false}>
        {again && (
          <motion.span key="again" className={t.again} initial={{ opacity: 0 }} animate={{ opacity: 1 }} exit={{ opacity: 0 }} transition={{ duration: 0.2 }}>
            {again}
          </motion.span>
        )}
      </AnimatePresence>
    </div>
  )
}

/** "3 of 27 files" */
const filesOf = (c: FromCloud) => `${c.files} of ${plural(c.of, 'file')}`

/** "Client photos · 27 files · 58.8 MB": what the other computer gets ready to send */
function whatComes({ payload }: Session): string {
  const files = payloadFiles(payload)
  return [payloadTitle(payload), files > 1 && plural(files, 'file'), formatBytes(payload.totalBytes)].filter(Boolean).join(' · ')
}

/** Two slim bars in the middle of the orb's place (§3.6): a sign, not a key */
function PauseMark() {
  return (
    <svg className={t.pause} viewBox="0 0 17 24" aria-hidden>
      <rect width="5" height="24" rx="2.5" />
      <rect x="12" width="5" height="24" rx="2.5" />
    </svg>
  )
}
