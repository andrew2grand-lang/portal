import { AnimatePresence, motion } from 'motion/react'
import { useState } from 'react'
import { useReducedMotionPref, usePortal } from '../../engine/context'
import type { Session } from '../../engine/types'
import { askYours, shownSessions, stageKey, viewFor } from '../../engine/views'
import type { ViewKind } from '../../engine/views'
import { easeOut, fadeOnly, materialize } from '../../styles/motion'
import { KeptContext } from './KeptContext'
import { BlockedPeerView } from './Blocked'
import {
  AddView,
  ConnectView,
  ConnectingView,
  DisconnectedView,
  DoctorView,
  IncompatibleView,
  NearbyView,
  OfflineView,
  PairingView,
  SearchingView,
} from './Connection'
import { DeclinedView, DoneInView, DoneOutView, FailedView } from './Done'
import { IdleView } from './Idle'
import { OfferInView } from './Offer'
import { AboutView, AdvancedView, SettingsView } from './Settings'
import { TransferView } from './Transfer'
import { TransferList } from './TransferList'
import { ClipboardView } from './Clipboard'
import { HelpView } from './Help'
import { HistoryView } from './History'
import { ShelfView } from './Shelf'
import { OwnerAsk } from './Owner'
import { DetailsView } from '../Details'
import s from './Stage.module.css'

/** One transfer's own screen. Everything under way is one and the same (Mission 11
    §3.1); what somebody here has to answer, and how it ended, have their own */
export function SessionView({ session }: { session: Session }) {
  const out = session.direction === 'out'
  switch (session.phase) {
    case 'failed':
      return <FailedView session={session} />
    case 'blocked':
      return <BlockedPeerView session={session} />
    case 'declined':
      return <DeclinedView session={session} />
    case 'offer':
      return out ? <TransferView session={session} /> : <OfferInView session={session} />
    case 'transfer':
    case 'paused':
      return <TransferView session={session} />
    case 'done':
      return out ? <DoneOutView session={session} /> : <DoneInView session={session} />
  }
}

/* The session is passed as a prop so an exiting view keeps the data it was
   rendered with while it animates out. */
function renderView(view: ViewKind, sessions: Session[], searchStartedAt: number) {
  switch (view) {
    case 'searching':
      return <SearchingView key={searchStartedAt} />
    case 'nearby':
      return <NearbyView />
    case 'pairing':
      return <PairingView />
    case 'connecting':
      return <ConnectingView />
    case 'offline':
      return <OfflineView />
    case 'disconnected':
      return <DisconnectedView />
    case 'incompatible':
      return <IncompatibleView />
    case 'settings':
      return <SettingsView />
    case 'about':
      return <AboutView />
    case 'advanced':
      return <AdvancedView />
    case 'connect':
      return <ConnectView />
    case 'add':
      return <AddView />
    case 'doctor':
      return <DoctorView />
    case 'clipboard':
      return <ClipboardView />
    case 'shelf':
      return <ShelfView />
    case 'help':
      return <HelpView />
    case 'details':
      return <DetailsView />
    case 'history':
      return <HistoryView />
    case 'session':
      return sessions[0] ? <SessionView session={sessions[0]} /> : <IdleView />
    case 'sessions':
      return <TransferList sessions={sessions} />
    case 'idle':
      return <IdleView />
    case 'owner':
      return <OwnerView />
    case 'starting':
      return null
  }
}

/** Views drawn as cards on the window, without the stage card */
const BARE: ViewKind[] = ['settings', 'about', 'advanced']

/** The main area: a white card one bezel inside a translucent shell. A page that Received came over (`world.back`)
    stays where it is, out of sight, so that Done leads back to it as it was: its tab, how far it was scrolled, what was
    typed in it (Mission 12, item 10) */
export function Stage() {
  const { world } = usePortal()
  const reduced = useReducedMotionPref()
  const view = viewFor(world)
  const sessions = shownSessions(world)
  const t = reduced ? fadeOnly : materialize
  const screens = [
    ...(world.back && world.back !== 'send' && world.back !== view && sessions.length ? [{ key: world.back as string, view: world.back as ViewKind, kept: true }] : []),
    { key: stageKey(world), view, kept: false },
  ]
  // A Mac draws nothing while its window is closed or minimised, so a page that's turned then stood at the first
  // moment of its fade: whoever opened the window saw the old one go. It's there at once instead, as on the first
  // start (Mission 12, item 39). Not over a page that's kept: that one would begin anew
  const key = stageKey(world)
  const [turned, setTurned] = useState({ key, unseen: 0 })
  if (turned.key !== key) setTurned({ key, unseen: turned.unseen + (document.hidden && screens.length === 1 ? 1 : 0) })

  const layer = (bare: boolean) => {
    const here = screens.filter((x) => BARE.includes(x.view) === bare)
    if (!here.length) return null
    const behind = here.every((x) => x.kept)
    const views = (
      <AnimatePresence key={turned.unseen} mode="sync" initial={false}>
        {here.map((x) => (
          <motion.div
            key={x.key}
            data-stage-view={x.kept ? undefined : x.key}
            data-kept={x.kept ? '' : undefined}
            className={s.view}
            inert={x.kept}
            initial={t.initial}
            animate={x.kept ? { ...t.exit, transitionEnd: { display: 'none' } } : { ...t.animate, display: 'flex' }}
            exit={t.exit}
            transition={{ duration: reduced ? 0.2 : 0.4, ease: easeOut }}
          >
            <KeptContext value={x.kept}>{renderView(x.view, sessions, world.searchStartedAt)}</KeptContext>
          </motion.div>
        ))}
      </AnimatePresence>
    )
    // Settings and its pages: white cards straight on the window (board 11)
    if (bare)
      return (
        <div key="bare" className={s.bare} data-stage-card={behind ? undefined : ''} hidden={behind}>
          {views}
        </div>
      )
    return (
      <div key="card" className={s.shell} hidden={behind}>
        <div className={s.core} data-stage-card={behind ? undefined : ''}>
          {views}
        </div>
      </div>
    )
  }
  return [layer(true), layer(false)]
}

/** "Is this your computer?" for the next paired one not answered yet */
function OwnerView() {
  const { world } = usePortal()
  const peer = askYours(world)
  return peer ? <OwnerAsk key={peer.id} peer={peer} /> : null
}
