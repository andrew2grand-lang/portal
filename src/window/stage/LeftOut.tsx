import type { Peer } from '../../engine/types'
import { names } from '../../engine/words'
import { statusSentences } from '../deviceWords'
import s from './Stage.module.css'

/** Who doesn't get the files on the list, and what to do about it:
    "Desk PC is busy with another transfer…", "Old Laptop is asleep, so it
    won't get these", "Kitchen Mac mini is still connecting…" */
export function LeftOut({ busy, away }: { busy: Peer[]; away: Peer[] }) {
  const connecting = away.filter((p) => p.status === 'connecting')
  const off = away.filter((p) => p.status === 'disconnected' || p.status === 'incompatible')
  const gone = away.filter((p) => !connecting.includes(p) && !off.includes(p))
  const are = (ps: Peer[]) => (ps.length > 1 ? 'are' : 'is')
  // (a line for each reason: only what's known of each, Mission 12 §12)
  const reasons = [...new Set(gone.map((p) => p.why))].map((why) => gone.filter((p) => p.why === why))
  const lines = [
    busy.length > 0 && `${names(busy.map((p) => p.name))} ${are(busy)} busy: these go next.`,
    ...reasons.map((ps) => `${statusSentences(ps)}, so ${ps.length > 1 ? 'they won’t' : 'it won’t'} get these.`),
    connecting.length > 0 && `${names(connecting.map((p) => p.name))} ${are(connecting)} still connecting.`,
    off.length > 0 && `${names(off.map((p) => p.name))} ${are(off)} not connected, so ${off.length > 1 ? 'they won’t' : 'it won’t'} get these.`,
  ].filter(Boolean)
  if (!lines.length) return null
  return (
    <>
      {lines.map((l) => (
        <p key={l as string} className={s.aside}>
          {l}
        </p>
      ))}
    </>
  )
}
