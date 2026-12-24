import { useEffect, useLayoutEffect, useRef } from 'react'
import { getCurrentWindow } from '@tauri-apps/api/window'
import { usePortal } from '../engine/context'
import { TOO_SOON } from '../engine/pressing'
import type { TransferId } from '../engine/ids'
import { hostSide } from '../platform'
import stage from './stage/Stage.module.css'
import { OfferInView } from './stage/Offer'
import { WindowContext } from './WindowContext'
import s from './AcceptWindow.module.css'

/** How long to wait for an offer before deciding there's nothing to answer */
const GRACE_MS = 1500

/** The compact window the tray opens, or a press on the pop-up: the offers, one at a
    time, oldest first ("1 of 2"). Return accepts, Esc declines. Closes
    itself once nothing waits. */
export function AcceptWindow() {
  const { world, dispatch } = usePortal()
  const offers = world.sessions.filter((x) => x.direction === 'in' && x.phase === 'offer')
  const offer = offers[0]
  const shown = useRef(false)
  // One takes the other's place: a press that comes right then was meant for the one before it
  const last = useRef<TransferId>(undefined)
  const since = useRef(-Infinity)
  useLayoutEffect(() => {
    if (offer && last.current !== undefined && last.current !== offer.id) since.current = performance.now()
    if (offer) last.current = offer.id
  }, [offer])
  const tooSoon = () => performance.now() - since.current < TOO_SOON

  useEffect(() => {
    if (offer) {
      shown.current = true
      return
    }
    const close = () => void getCurrentWindow().close()
    if (shown.current) return close()
    const id = window.setTimeout(close, GRACE_MS)
    return () => window.clearTimeout(id)
  }, [offer])

  // (as soon as it's drawn, and not a moment later: whoever is quick would press into nothing)
  useLayoutEffect(() => {
    if (!offer) return
    const onKey = (e: KeyboardEvent) => {
      if (e.defaultPrevented || e.metaKey || e.ctrlKey || e.altKey) return
      // Only when no button or box has focus (they handle their own keys)
      const focused = document.activeElement
      if (focused && focused !== document.body && focused.tagName !== 'MAIN') return
      if (e.key !== 'Enter' && e.key !== 'Escape') return
      e.preventDefault()
      if (e.repeat || performance.now() - since.current < TOO_SOON) return
      dispatch({ type: e.key === 'Enter' ? 'accept' : 'decline', id: offer.id })
    }
    window.addEventListener('keydown', onKey)
    return () => window.removeEventListener('keydown', onKey)
  }, [offer, dispatch])

  return (
    <WindowContext value={hostSide}>
      <main className={s.accept} data-os={hostSide} onClickCapture={(e) => tooSoon() && e.stopPropagation()}>
        <h1 className="sr-only">Incoming files</h1>
        {offers.length > 1 && (
          <p className={s.count} aria-live="polite">
            1 of {offers.length}: the next one shows when you answer this one
          </p>
        )}
        <div className={stage.shell}>
          <div className={stage.core}>
            <div className={stage.view}>{offer && <OfferInView key={offer.id} session={offer} keysHint />}</div>
          </div>
        </div>
      </main>
    </WindowContext>
  )
}
