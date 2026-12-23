import { AnimatePresence, motion } from 'motion/react'
import { useReducedMotionPref, usePortal } from '../../engine/context'
import type { Session } from '../../engine/types'
import { askYours, shownSessions, viewFor } from '../../engine/views'
import type { ViewKind } from '../../engine/views'
import { easeOut, fadeOnly, materialize } from '../../styles/motion'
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
import { OfferInView, OfferOutView } from './Offer'
import { AboutView, AdvancedView, SettingsView } from './Settings'
import { PausedView, TransferView } from './Transfer'
import { TransferList } from './TransferList'
import { SendMoreContext } from './sendMore'
import { ClipboardView } from './Clipboard'
import { HelpView } from './Help'
import { HistoryView } from './History'
import { ShelfView } from './Shelf'
import { OwnerAsk } from './Owner'
import { DetailsView } from '../Details'
import s from './Stage.module.css'

/** One transfer's own screen, by phase and direction */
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
      return out ? <OfferOutView session={session} /> : <OfferInView session={session} />
    case 'transfer':
      return <TransferView session={session} />
    case 'paused':
      return <PausedView session={session} />
    case 'done':
      return out ? <DoneOutView session={session} /> : <DoneInView session={session} />
  }
}

/* The session is passed as a prop so an exiting view keeps the data it was
   rendered with while it animates out. */
function renderView(view: ViewKind, sessions: Session[], searchStartedAt: number, more: boolean) {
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
      if (!sessions[0]) return <IdleView />
      // With other devices to send to, a transfer's screen offers that too
      return (
        <SendMoreContext.Provider value={more && ['transfer', 'paused', 'offer'].includes(sessions[0].phase) && !(sessions[0].phase === 'offer' && sessions[0].direction === 'in')}>
          <SessionView session={sessions[0]} />
        </SendMoreContext.Provider>
      )
    case 'sessions':
      return <TransferList sessions={sessions} more={more} />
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

/** The main area: a white card one bezel inside a translucent shell */
export function Stage() {
  const { world } = usePortal()
  const reduced = useReducedMotionPref()
  const view = viewFor(world)
  const sessions = shownSessions(world)
  const key = view === 'session' ? `session-${sessions[0]?.id}-${sessions[0]?.phase}-${sessions[0]?.direction}` : view
  const t = reduced ? fadeOnly : materialize

  const views = (
    <AnimatePresence mode="sync" initial={false}>
      <motion.div
        key={key}
        data-stage-view={key}
        className={s.view}
        initial={t.initial}
        animate={t.animate}
        exit={t.exit}
        transition={{ duration: reduced ? 0.2 : 0.4, ease: easeOut }}
      >
        {renderView(view, sessions, world.searchStartedAt, world.peers.filter((p) => p.paired).length > 1)}
      </motion.div>
    </AnimatePresence>
  )
  // Settings and its pages: white cards straight on the window (board 11)
  if (BARE.includes(view)) return <div className={s.bare} data-stage-card>{views}</div>
  return (
    <div className={s.shell}>
      <div className={s.core} data-stage-card>{views}</div>
    </div>
  )
}

/** "Is this your computer?" for the next paired one not answered yet */
function OwnerView() {
  const { world } = usePortal()
  const peer = askYours(world)
  return peer ? <OwnerAsk key={peer.id} peer={peer} /> : null
}
